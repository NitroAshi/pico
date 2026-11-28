# Island Flight

Run from the workspace with `cargo run --locked -p flight-app`.

| Control | Action |
| --- | --- |
| 1 / 2 / 3 | Overhead / chase / cockpit |
| A / D or Left / Right | Roll |
| W / S or Up / Down | Pitch up / down |
| Q / E | Yaw |
| Z / X | Lower / raise throttle |
| Hold right mouse button and move | Pitch and yaw |
| R | Reset the flight |
| Esc | Exit |

The lower-left bar shows throttle. The window title shows the current view
and indicates a crash.

## macOS download

Download `flight-app-macos-arm64.dmg` from GitHub Releases or from the
`flight-app-macos-arm64` artifact on a successful **Flight CI** run. This
build is for Apple Silicon. Open the disk image, drag **Island Flight** to
**Applications**, then double-click **Island Flight** in Finder.

This preview uses ad-hoc signing and has no Developer ID signature or
notarization. For a trusted download from this repository, try opening
the installed app once, then choose **Open Anyway** in **System Settings
→ Privacy & Security**. If needed, remove quarantine from the installed
app only:

```sh
xattr -rd com.apple.quarantine "/Applications/Island Flight.app"
```

For terminal use, download the `.tar.gz`, extract it, and run `./flight-app`
from the extracted folder. Pushing a `v*` tag publishes both downloads on
GitHub Releases after Linux tests and macOS packaging pass.

Try the three views, resize the window, and switch away while holding a
control on a Mac to verify Metal rendering and focus handling.
