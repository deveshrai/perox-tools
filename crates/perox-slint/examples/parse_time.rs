//! How long parsing takes on a form, whole and broken (a measuring tool).
fn main() {
    for path in std::env::args().skip(1) {
        let src = std::fs::read_to_string(&path).unwrap();
        for (label, s) in [
            ("whole", src.clone()),
            ("cut in half", src[..src.len() / 2].to_owned()),
            (
                "quote added",
                format!("{}\"{}", &src[..src.len() / 3], &src[src.len() / 3..]),
            ),
            (
                "brace added",
                format!("{}{{{}", &src[..src.len() / 3], &src[src.len() / 3..]),
            ),
        ] {
            let t = std::time::Instant::now();
            for _ in 0..20 {
                std::hint::black_box(perox_slint::parse(&s));
            }
            println!(
                "{:>6} B {label:12} {:.2} ms",
                s.len(),
                t.elapsed().as_secs_f64() * 1000.0 / 20.0
            );
        }
    }
}
