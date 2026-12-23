# OldRaspi Picture Viewer

A lightweight, keyboard-driven image viewer for Alpine Linux on Raspberry Pi 1 (ARMv6) with X11. The window and framebuffer output use the same pure-Rust x11rb backend as RFM; no GTK, Qt, Xlib, or GPU toolkit is required.

## Features

- JPEG, PNG, BMP and GIF image loading
- Next/previous image navigation within the same directory
- Fit-to-window, 100% and zoom controls
- 90-degree rotation
- Optional slideshow
- X11 window size adapts to the active display resolution
- CPU framebuffer rendering; redraws only when the image or window needs it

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
rpv /path/to/image.jpg
```

The viewer scans only the image's parent directory for supported files. It does not recursively scan folders. RFM can invoke rpv directly for supported image files.

## Alpine Linux runtime

RPV connects directly to the active X server using the X11 socket and the current session's X authority. It does not require Xlib runtime packages. The X server must be available to the user running RPV.

## Build

The GitHub Actions workflow builds an ARMv6 hard-float musl binary for Raspberry Pi 1 and publishes a prerelease for each successful main-branch build.

## License

MIT

## Project responsibilities

See [PROJECT-RESPONSIBILITIES.md](PROJECT-RESPONSIBILITIES.md) for this repository's ownership, work boundaries, release requirements, and hand-off rules within the Raspi + Alpine + Rust App ecosystem.
