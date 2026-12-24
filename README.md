# Ruztpi Picture Viewer (`rpv`)

A lightweight image viewer in classic Windows NT style for Alpine Linux on Raspberry Pi 1 (ARMv6) with X11. The window and framebuffer output use the same pure-Rust x11rb backend as RFM; no GTK, Qt, Xlib, or GPU toolkit is required.

![RPV with an image at 100% and the Open dialog](docs/rpv.png)

## Features

- JPEG, PNG, BMP and GIF image loading, recognised by content rather than file extension
- EXIF orientation, so phone photos appear upright
- Menu bar, toolbar, scroll bars and status bar; Open dialog; full screen
- Next/previous image navigation within the same directory
- Large images are shrunk to the window and small ones shown at actual size; fit, 100% and zoom controls
- 90-degree rotation and optional slideshow
- A file that cannot be opened shows its error in the window and does not block navigation
- Interface in Indonesian, or in English when the locale is English (`LANG=en_US.UTF-8`)
- CPU framebuffer rendering that sends only changed areas and sleeps while idle; works on 16, 24 and 32-bit displays

## Keyboard

| Key | Action |
|---|---|
| Ctrl+O | Open an image |
| Left / Page Up / P | Previous image |
| Right / Page Down / N | Next image |
| Home / End | First / last image |
| F | Fit to window |
| 1 | Actual size (100%) |
| + / - | Zoom in / out |
| Up / Down, Shift + arrows | Move around a zoomed image |
| L / R | Rotate 90 degrees left / right |
| F11 | Full screen |
| Space | Toggle slideshow (3 seconds) |
| Alt + letter, F10 | Open a menu |
| Esc | Close the menu, leave full screen, stop the slideshow, or quit |
| Q | Quit |

## Mouse

Drag the picture or use the scroll bars and the wheel to move around it. Ctrl + wheel zooms, and a double click switches full screen.

## Run

```sh
rpv /path/to/image.jpg
```

Without a file, rpv starts empty and Ctrl+O opens one.

The viewer scans only the image's parent directory for supported files. It does not recursively scan folders. RFM can invoke rpv directly for supported image files.

## Alpine Linux runtime

RPV connects directly to the active X server using the X11 socket and the current session's X authority. It does not require Xlib runtime packages. Texts use DejaVu Sans (`apk add font-dejavu`); without it pictures still open, but menus and messages stay blank. `packaging/rpv.desktop` adds rpv to application menus. The X server must be available to the user running RPV.

## Build

The GitHub Actions workflow runs the tests and builds an ARMv6 hard-float musl binary for Raspberry Pi 1 on every pull request and push to main.

## Release

The version in `Cargo.toml` decides the release. When a build on main succeeds and the tag `v<version>` does not exist yet, the workflow creates that tag and its GitHub Release. Other pushes, such as documentation changes, publish nothing. A version with a suffix, such as `0.2.0-rc1`, becomes a prerelease. Published tags are never moved or reused.

## License

MIT

## Project responsibilities

See [PROJECT-RESPONSIBILITIES.md](PROJECT-RESPONSIBILITIES.md) for this repository's ownership, work boundaries, release requirements, and hand-off rules within the Raspi + Alpine + Rust App ecosystem.
