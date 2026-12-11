# copy2bmp

<p align="center">
  <img src="main.webp" alt="copy2bmp icon" width="384" height="384">
</p>

copy2bmp makes images easier to paste into KakaoTalk running under Wine. KakaoTalk accepts bitmap clipboard data but does not accept PNG clipboard data in this environment.

CopyQ converts images into many clipboard formats, adding unnecessary overhead for this use case. copy2bmp keeps only the essentials: it reads a PNG image and offers it on the X11 clipboard as PNG and BMP.

## Installation

Install [Rust and Cargo](https://www.rust-lang.org/tools/install), then run:

```sh
git clone https://github.com/kmbzn/copy2bmp.git
cd copy2bmp
cargo install --path .
```

## Usage

Pipe a PNG image into copy2bmp:

```sh
copy2bmp < image.png
```

The process keeps the image on the X11 clipboard until another application takes ownership. It requires a running X11 display.
