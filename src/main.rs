use image::{ImageFormat, codecs::bmp::BmpEncoder};
use std::{
    collections::HashMap,
    io::{self, Read},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{Event, xproto::*},
    wrapper::ConnectionExt as _,
};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        clipboard: b"CLIPBOARD".as_slice(),
        targets: b"TARGETS".as_slice(),
        timestamp: b"TIMESTAMP".as_slice(),
        incr: b"INCR".as_slice(),
        png: b"image/png".as_slice(),
        bmp: b"image/bmp".as_slice(),
        xbmp: b"image/x-bmp".as_slice(),
        msbmp: b"image/x-MS-bmp".as_slice(),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut png = Vec::new();
    io::stdin().lock().read_to_end(&mut png)?;
    if png.is_empty() {
        return Ok(());
    }
    let mut bmp = Vec::new();
    {
        let image = image::load_from_memory_with_format(&png, ImageFormat::Png)?;
        image.write_with_encoder(BmpEncoder::new(&mut bmp))?;
    }

    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    let (conn, screen) = x11rb::connect(Some(&display))?;
    let win = conn.generate_id()?;
    conn.create_window(
        0,
        win,
        conn.setup().roots[screen].root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;
    let atoms = Atoms::new(&conn)?.reply()?;
    let targets = [
        atoms.targets,
        atoms.timestamp,
        atoms.png,
        atoms.bmp,
        atoms.xbmp,
        atoms.msbmp,
    ];
    let chunk_size = (conn.maximum_request_bytes() - 28).min(1024 * 1024);

    conn.change_property8(
        PropMode::REPLACE,
        win,
        atoms.timestamp,
        AtomEnum::INTEGER,
        &[],
    )?;
    conn.flush()?;
    let timestamp = loop {
        if let Event::PropertyNotify(event) = conn.wait_for_event()? {
            break event.time;
        }
    };
    conn.set_selection_owner(win, atoms.clipboard, timestamp)?;
    if conn.get_selection_owner(atoms.clipboard)?.reply()?.owner != win {
        return Err("Failed to acquire CLIPBOARD ownership".into());
    }

    let mut transfers: HashMap<(Window, Atom), (Atom, &[u8])> = HashMap::new();
    loop {
        match conn.wait_for_event()? {
            Event::SelectionClear(event) if event.selection == atoms.clipboard => break,
            Event::SelectionRequest(req) if req.selection == atoms.clipboard => {
                let window = req.requestor;
                let target = req.target;
                let property = if req.property == x11rb::NONE {
                    target
                } else {
                    req.property
                };
                let mode = PropMode::REPLACE;
                let mut reply = property;

                if target == atoms.targets {
                    conn.change_property32(mode, window, property, AtomEnum::ATOM, &targets)?;
                } else if target == atoms.timestamp {
                    conn.change_property32(
                        mode,
                        window,
                        property,
                        AtomEnum::INTEGER,
                        &[timestamp],
                    )?;
                } else if targets[2..].contains(&target) {
                    let data = if target == atoms.png { &png } else { &bmp };
                    if data.len() <= chunk_size {
                        conn.change_property8(mode, window, property, target, data)?;
                    } else if let Ok(size) = u32::try_from(data.len()) {
                        conn.change_window_attributes(
                            window,
                            &ChangeWindowAttributesAux::new().event_mask(
                                EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY,
                            ),
                        )?;
                        conn.change_property32(mode, window, property, atoms.incr, &[size])?;
                        transfers.insert((window, property), (target, data));
                    } else {
                        reply = x11rb::NONE;
                    }
                } else {
                    reply = x11rb::NONE;
                }

                conn.send_event(
                    false,
                    window,
                    EventMask::NO_EVENT,
                    SelectionNotifyEvent {
                        response_type: SELECTION_NOTIFY_EVENT,
                        sequence: 0,
                        time: req.time,
                        requestor: window,
                        selection: req.selection,
                        target,
                        property: reply,
                    },
                )?;
                conn.flush()?;
            }
            Event::PropertyNotify(event) if event.state == Property::DELETE => {
                let key = (event.window, event.atom);
                if let Some((target, remaining)) = transfers.get_mut(&key) {
                    let (chunk, rest) = remaining.split_at(remaining.len().min(chunk_size));
                    conn.change_property8(PropMode::REPLACE, key.0, key.1, *target, chunk)?;
                    *remaining = rest;
                    if chunk.is_empty() {
                        transfers.remove(&key);
                    }
                    conn.flush()?;
                }
            }
            Event::DestroyNotify(event) => {
                transfers.retain(|(window, _), _| *window != event.window)
            }
            _ => {}
        }
    }

    Ok(())
}
