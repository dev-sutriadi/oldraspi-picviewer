# OldRaspi Picture Viewer

A lightweight, keyboard-driven image viewer for Alpine Linux on Raspberry Pi 1 (ARMv6) with X11. The window and framebuffer output use the same pure-Rust x11rb backend as RFM; no GTK, Qt, Xlib, or GPU toolkit is required.

## Features

- JPEG, PNG, BMP and GIF image loading, recognised by content rather than file extension
- EXIF orientation, so phone photos appear upright
- Next/previous image navigation within the same directory
- Fit-to-window, 100% and zoom controls, with panning when the image is larger than the window
- 90-degree rotation
- Optional slideshow
- X11 window size adapts to the active display resolution, and the image follows window resizing
- A file that cannot be opened shows its error in the window and does not block navigation
- CPU framebuffer rendering; redraws only when the image or window needs it

## Keyboard

| Key | Action |
|---|---|
| Left / P | Previous image |
| Right / N | Next image |
| F | Fit to window |
| 1 | Actual size (100%) |
| + / - | Zoom in / out |
| Up / Down, Shift + arrows | Move around a zoomed image |
| R | Rotate 90 degrees |
| Space | Toggle slideshow (3 seconds) |
| Esc / Q | Quit |

Dragging with the left mouse button also moves a zoomed image.

## Run

```sh
rpv /path/to/image.jpg
```

The viewer scans only the image's parent directory for supported files. It does not recursively scan folders. RFM can invoke rpv directly for supported image files.

## Alpine Linux runtime

RPV connects directly to the active X server using the X11 socket and the current session's X authority. It does not require Xlib runtime packages. Error messages in the window use DejaVu Sans (`apk add font-dejavu`); without it the error appears only in the title and on the terminal. The X server must be available to the user running RPV.

## Build

The GitHub Actions workflow runs the tests and builds an ARMv6 hard-float musl binary for Raspberry Pi 1 on every pull request and push to main.

## Release

The version in `Cargo.toml` decides the release. When a build on main succeeds and the tag `v<version>` does not exist yet, the workflow creates that tag and its GitHub Release. Other pushes, such as documentation changes, publish nothing. A version with a suffix, such as `0.2.0-rc1`, becomes a prerelease. Published tags are never moved or reused.

## License

MIT

## Project responsibilities

See [PROJECT-RESPONSIBILITIES.md](PROJECT-RESPONSIBILITIES.md) for this repository's ownership, work boundaries, release requirements, and hand-off rules within the Raspi + Alpine + Rust App ecosystem.
