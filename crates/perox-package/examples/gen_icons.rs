//! Writes generated icons for the names given as PNGs into the folder given first
//! (to look at them): `cargo run -p perox-package --example gen_icons OUT name...`.
fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("OUT"));
    std::fs::create_dir_all(&out).unwrap();
    for name in args {
        let svg = perox_package::icon::generate(&name);
        let img = perox_package::icon::render_svg(svg.as_bytes(), 256).unwrap();
        img.save(out.join(format!("{name}.png"))).unwrap();
    }
}
