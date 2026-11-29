//! Frames of the opening animation, for videos: `cargo run -p perox-brand --release
//! --example frames -- <out folder> <size px> <frames>` writes `anim-0000.png`… (square,
//! transparent), the last frame being the icon.

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().unwrap_or_else(|| "frames".into()));
    let size: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(720);
    let n: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(90);
    std::fs::create_dir_all(&out).expect("out dir");
    let art = perox_brand::Art::new(size, perox_brand::Detail::Full);
    for k in 0..n {
        let t = k as f32 / (n.max(2) - 1) as f32;
        art.frame(t)
            .save_png(out.join(format!("anim-{k:04}.png")))
            .expect("png");
    }
    println!("{n} frames of {size} px in {}", out.display());
}
