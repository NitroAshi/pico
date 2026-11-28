# Island Flight

Run from the workspace with `cargo run --locked -p flight-app`.

| Control | Action |
| --- | --- |
| 1 / 2 / 3 | Overhead / chase / cockpit |
| A / D | Roll |
| Up / Down | Pitch |
| Q / E | Yaw |
| W / S | Raise / lower throttle |
| Hold right mouse button and move | Pitch and yaw |
| R | Reset the flight |
| Esc | Exit |

The lower-left bar shows throttle. The window title shows the current view
and indicates a crash.

## macOS download

Open a successful **Flight CI** run in GitHub Actions and download
`flight-app-macos-arm64` for Apple Silicon or `flight-app-macos-x86_64`
for Intel. Unzip the Actions download, extract the enclosed `.tar.gz`, and
run `./flight-app` from the extracted folder in Terminal.

For versioned downloads, pushing a `v*` tag starts the same checks and
publishes both `.tar.gz` files under **Assets** on GitHub Releases after
they pass. Extract the archive for your Mac and run `./flight-app`. The archive
contains the executable with the sprites included. The preview is not notarized.

The macOS jobs verify the architecture, tests, and release build. Try the
three views, resize the window, and switch away while holding a control
on a Mac to verify Metal rendering and focus handling.
