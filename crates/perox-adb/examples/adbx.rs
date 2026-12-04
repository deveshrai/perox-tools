//! Trying perox-adb against a real device:
//!   adbx KEYFILE pair HOST:PAIRPORT CODE
//!   adbx KEYFILE shell HOST:PORT COMMAND...
//!   adbx KEYFILE install HOST:PORT APK
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: adbx KEYFILE pair|shell|install HOST:PORT ...");
        std::process::exit(2);
    }
    let key = perox_adb::Key::load_or_create(std::path::Path::new(&a[1])).expect("key");
    let addr: std::net::SocketAddr = a[3].parse().expect("HOST:PORT");
    let r = match a[2].as_str() {
        "pair" => perox_adb::pair(addr, &a[4], &key).map(|id| format!("paired with {id:?}")),
        "shell" => perox_adb::Device::connect(addr, &key).and_then(|mut d| {
            eprintln!("banner: {}", d.banner);
            d.shell(&a[4..].join(" "))
        }),
        "install" => perox_adb::Device::connect(addr, &key)
            .and_then(|mut d| d.install(std::path::Path::new(&a[4]))),
        _ => Ok("unknown command".into()),
    };
    match r {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1)
        }
    }
}
