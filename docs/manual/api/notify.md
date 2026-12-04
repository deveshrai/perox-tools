# notify

```rust
use perox_ui::notify;
```

A notification: a message from the app in the system's notification area. It stays there when the app's window is hidden or in the background, so it's the way to say something happened while the person was elsewhere: a download finished, a timer ran out, a weather alert was issued.

```rust
pub fn show(title: &str, text: &str) -> Result<(), String>
```

```rust
if let Err(e) = perox_ui::notify::show("Download finished", "report.pdf is in Downloads.") {
    // No notification service, or the person turned notifications off for the app.
    perox_ui::toast::show(ui, &e);
}
```

## On each system

| System | Where it goes | Asking first |
|---|---|---|
| Windows | The notification centre (a toast in the corner of the screen) | No |
| macOS | Notification Center | The first one asks the person to allow them |
| Linux | The desktop's notification service (freedesktop, over D-Bus) | No |
| Android | The notification shade; tapping it brings the app back | The first one asks the person to allow them, and is shown if they do |

On Android the packager declares the permission (`POST_NOTIFICATIONS`) for every app; Android only asks the person when the app first posts one. On macOS, a program run from the IDE (not yet packaged as an app) shows its notifications as coming from Terminal; the packaged app shows its own name and icon.

Weather Dashboard sends one for each new official weather alert.
