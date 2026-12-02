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
