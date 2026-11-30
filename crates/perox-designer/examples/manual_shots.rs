//! Pictures for the manual's element pages: renders each `docs/manual/elements/*.slint`
//! (component `Example`) with Slint, light and dark, into `docs/manual/img/elements/`.
//!
//!     cargo run -p perox-designer --example manual_shots [-- NAME…]

use std::path::Path;

const STYLE: &str = "cupertino";
const SCALE: f32 = 2.0;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual");
    let src_dir = root.join("elements");
    let out_dir = root.join("img/elements");
    std::fs::create_dir_all(&out_dir).expect("make the output folder");
    let only: Vec<String> = std::env::args().skip(1).collect();
    let mut names: Vec<String> = std::fs::read_dir(&src_dir)
        .expect("docs/manual/elements")
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "slint" {
                return None;
            }
            Some(p.file_stem()?.to_string_lossy().into_owned())
        })
        .filter(|n| only.is_empty() || only.contains(n))
        .collect();
    names.sort();
    let mut failed = 0;
    for name in names {
        let path = src_dir.join(format!("{name}.slint"));
        let source = std::fs::read_to_string(&path).expect("read the example");
        for (dark, suffix) in [(false, "light"), (true, "dark")] {
            match perox_designer::preview::render_component(
                &source, &path, "Example", STYLE, dark, None, SCALE,
            ) {
                Ok((w, h, px)) => {
                    let img = image::RgbaImage::from_raw(w as u32, h as u32, px).expect("size");
                    let out = out_dir.join(format!("{}-{suffix}.png", name.to_lowercase()));
                    img.save(&out).expect("save the picture");
                    println!("{} ({w}x{h})", out.display());
                }
                Err(e) => {
                    failed += 1;
                    eprintln!("{name}: {e}");
                }
            }
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}
