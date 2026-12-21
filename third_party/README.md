# Patched dependencies

Crates PeroxIDE builds from a copy here instead of crates.io, each with a small fix.
They're wired in by `[patch.crates-io]` in the root Cargo.toml. Each fix is marked
"PeroxIDE patch" in the source; remove the copy once a release upstream has the fix.

## egui-wgpu 0.37.0

`src/winit.rs`, `Painter::paint_and_update_textures`: when there's no surface texture to
draw into (the window hidden or minimised, the screen locked) it returned before freeing
the textures egui had released that frame, and those requests were lost: the GPU
textures were never freed. Each designer preview replaced while the IDE wasn't drawn
leaked its textures (measured: about 2 MB per form opened, 3,951 live textures after 80).
The patch submits pending uploads and frees them on that path too.

## i-slint-backend-android-activity 1.19.0

How the apps PeroxIDE makes run on Android.

- `build.rs`: upstream compiles the Java helper with javac and d8, which an Android device
  doesn't have, so `java/classes.dex` ships prebuilt and is only copied. After changing
  `java/SlintAndroidJavaHelper.java`, rebuild it on a computer with a JDK and the Android
  SDK: `javac --release 8 -classpath <android-35 android.jar>`, then
  `d8 --release --min-api 23 --lib <android.jar>` on the classes.
- `androidwindowadapter.rs`, `javahelper.rs`, the Java helper's `get_caption_height`: in a
  desktop-style window (Samsung DeX, Android's desktop windowing) the system draws its
  caption bar over the top of the app's surface. Upstream leaves that to each app's
  `safe-area-insets`; apps that didn't pad for it had their top 70 px or so hidden. The
  app is now drawn below the caption bar, in a window that much shorter, with touch and
  mouse positions moved to match, as on a desktop system. The height is asked for
  ignoring visibility too: after a resize DeX marks the caption consumed.
- `androidwindowadapter.rs` (`min_size`, `fit_scale`): DeX and Android's windowed mode let
  a window be made smaller than the app's smallest layout, which cut the app off at the
  right and bottom. The app is drawn at a smaller scale until it fits (the width always;
  the height in a desktop-style window), never below half the density's scale.
- `androidwindowadapter.rs` (`touched`): a field focused at start brought up the soft
  keyboard as soon as the app opened, covering half a phone's screen. It now waits for
  the first touch; tapping the field brings it up as before.
- `androidwindowadapter.rs` (`is_mouse`, the mouse arm in `process_input`): a mouse went
  in as touches too, so one click was two presses (a menu or a dropdown opened and closed
  again), long press and the selection handles started, and the wheel reached a
  `todo!()`. A mouse is now a mouse, as on a desktop: hover and drag move the pointer,
  BUTTON_PRESS/RELEASE click (left, right, middle), a bare DOWN/UP (injected taps, some
  mice) is a left click, the click's own HOVER_EXIT isn't a leave, and the wheel scrolls
  (60 px a notch, as Slint's winit backend).

## i-slint-compiler 1.19.0

`passes/lower_menus.rs`: a `MenuBar` drawn in the window (Android, Linux; macOS and
Windows use the system's) was placed at the very top of the window. On a phone the window
reaches under the status bar, so the menu bar sat under the clock and couldn't be tapped.
The layout holding the menu bar and the window's contents is now padded by
`safe-area-insets` at the top and sides, and the contents see only the bottom inset (their
`root.safe-area-insets` reads a child's), so a window that pads itself isn't padded twice.
Where the insets are 0 nothing changes. Apps get it through the same `[patch]` as the
other crates here.

## winit 0.30.13

`src/platform_impl/android/mod.rs`: winit stopped redrawing when the activity was paused
and started again on resume. On a phone paused means hidden, but in desktop windowing
(Samsung DeX), split screen and under a dialog-like activity such as Android's installer,
a paused window is still on screen: PeroxIDE froze there (no frames, so its MCP server
answered "not on screen"). It now keeps drawing until the activity is stopped.

Also in `src/platform_impl/android/mod.rs`, for keyboards and mice (Samsung DeX, USB and
Bluetooth): winit never sent `ModifiersChanged` on Android, so no Ctrl/Alt/Shift shortcut
worked; it now follows each key's meta state. And a mouse was turned into touches, with
hovering, the wheel and the other buttons dropped: mouse events now give `CursorMoved`
(hover too), `CursorEntered`/`CursorLeft`, `MouseWheel` and `MouseInput` for the left,
right, middle, back and forward buttons. Fingers and pens are touches as before.
A click arrives as HOVER_EXIT (with the button already down), DOWN, BUTTON_PRESS,
BUTTON_RELEASE, UP, HOVER_ENTER: that exit isn't the pointer leaving (egui drops a press
after a leave, which lost every click), and hovering never presses or releases.

Also there: no window event before the window exists. Android can deliver focus, a
configuration change or (in DeX, with the pointer where the window opens) mouse input
before `InitWindow`; eframe takes any window event before `Resumed` as the end and quit
40-80 ms after starting. winit now holds focus until `Resumed` (sending `Focused` after
it), drops configuration changes and input until then, and stops again before
`Suspended`.
