# OldRaspi Picture Viewer

A small, keyboard-driven picture viewer for Alpine Linux on Raspberry Pi 1 (ARMv6) with X11.

## Features

- JPEG, PNG, BMP and GIF image loading
- Next/previous image navigation within the same directory
- Fit-to-window, 100% and zoom controls
- 90-degree rotation
- Optional slideshow
- No GTK, Qt, database or background service

## Keyboard

| Key | Action |
|---|---|
| Left / P | Previous image |
| Right / N | Next image |
| F | Fit to window |
| 1 | Actual size (100%) |
| + / - | Zoom in / out |
| R | Rotate 90 degrees |
| Space | Toggle slideshow (3 seconds) |
| Esc / Q | Quit |

## Run

```sh
./oldraspi-picture-viewer-armv6-musl /path/to/image.jpg
```

The viewer scans only the image's parent directory for supported files. It does not recursively scan folders.

## Alpine Linux runtime

Install X11 libraries if they are not already present:

```sh
apk add libx11 libxext libxrandr libxcursor libxinerama libxi
```

## Build

The GitHub Actions workflow builds an ARMv6 hard-float musl binary and publishes it when a version tag (for example `v0.1.0`) is pushed.

## License

MIT
