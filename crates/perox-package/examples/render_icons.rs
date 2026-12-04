//! Renders SVG icons to PNGs (to look at them): `render_icons OUT PX file.svg...`.
fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("OUT"));
    let px: u32 = args.next().expect("PX").parse().expect("a size");
    std::fs::create_dir_all(&out).unwrap();
    for f in args {
        let p = std::path::PathBuf::from(&f);
        let img = perox_package::icon::render(&p, px).unwrap();
        img.save(out.join(p.file_stem().unwrap()).with_extension("png"))
            .unwrap();
    }
}
