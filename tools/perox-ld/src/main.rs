//! `perox-ld`: the linker rustc calls on Android (`-C linker=perox-ld`).
//!
//! rustc talks to its linker as it would to `cc`: gcc-style arguments. On a PC that's
//! clang, which adds Android's start and end objects, its libc and libunwind, and calls
//! lld. There's no clang on the device, so this does that part (what `clang -###`
//! shows for aarch64-linux-android, API 30) and calls rust-lld, which comes with rustc.
//!
//! Where things are, by default next to this program in PeroxIDE's toolchain:
//! - rust-lld: `../lib/rustlib/aarch64-linux-android/bin/rust-lld` (or `PEROX_LLD`)
//! - the NDK pieces: `../lib/android-ndk/` (or `PEROX_ANDROID_NDK`), holding
//!   `crtbegin_*.o`/`crtend_*.o`, the API 30 libraries (`libc.so`, ...), `libunwind.a`
//!   and `libclang_rt.builtins-aarch64-android.a`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let here = exe.parent().unwrap_or(Path::new("."));
    let lld = std::env::var_os("PEROX_LLD")
        .map(PathBuf::from)
        .unwrap_or_else(|| here.join("../lib/rustlib/aarch64-linux-android/bin/rust-lld"));
    let ndk = std::env::var_os("PEROX_ANDROID_NDK")
        .map(PathBuf::from)
        .unwrap_or_else(|| here.join("../lib/android-ndk"));
    let line = match expand(&args) {
        Ok(a) => link_line(&a, &ndk),
        Err(e) => {
            eprintln!("perox-ld: {e}");
            std::process::exit(1);
        }
    };
    if std::env::var_os("PEROX_LD_VERBOSE").is_some() {
        eprintln!("perox-ld: {} {}", lld.display(), line.join(" "));
    }
    // rust-lld (LLVM) needs libc++_shared.so, which sits in the toolchain's lib/.
    let mut libs = vec![here.join("../lib")];
    if let Some(old) = std::env::var_os("LD_LIBRARY_PATH") {
        libs.extend(std::env::split_paths(&old));
    }
    let mut cmd = Command::new(&lld);
    if let Ok(p) = std::env::join_paths(libs) {
        cmd.env("LD_LIBRARY_PATH", p);
    }
    match cmd.arg("-flavor").arg("gnu").args(&line).status() {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("perox-ld: couldn't run {}: {e}", lld.display());
            std::process::exit(1);
        }
    }
}

/// Expands `@file` response files (gcc quoting: backslash escapes, quotes, whitespace).
fn expand(args: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for a in args {
        if let Some(file) = a.strip_prefix('@') {
            let text = std::fs::read_to_string(file)
                .map_err(|e| format!("couldn't read response file {file}: {e}"))?;
            out.extend(expand(&split_response(&text))?);
        } else {
            out.push(a.clone());
        }
    }
    Ok(out)
}

fn split_response(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', _) => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                    has = true;
                }
            }
            (q, None) if q == '"' || q == '\'' => {
                quote = Some(q);
                has = true;
            }
            (q, Some(open)) if q == open => quote = None,
            (w, None) if w.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (c, _) => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

/// rustc's gcc-style arguments as an lld command line, with what clang adds.
fn link_line(args: &[String], ndk: &Path) -> Vec<String> {
    let mut shared = false;
    let mut default_libs = true;
    let mut start_files = true;
    let mut user: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-shared" => {
                shared = true;
                user.push(a.clone());
            }
            "-nodefaultlibs" => default_libs = false,
            "-nostdlib" => {
                default_libs = false;
                start_files = false;
            }
            "-nostartfiles" => start_files = false,
            "-pie" | "-no-pie" | "-static" | "-static-pie" | "-rdynamic" => {
                // -pie is clang's default for Android executables (below).
                if a == "-rdynamic" {
                    user.push("--export-dynamic".into());
                }
            }
            "-Xlinker" => {
                if let Some(v) = it.next() {
                    user.push(v.clone());
                }
            }
            "-o" | "-L" | "-l" | "-u" | "-T" => {
                user.push(a.clone());
                if let Some(v) = it.next() {
                    user.push(v.clone());
                }
            }
            "-target" | "-arch" => {
                it.next();
            }
            _ => {
                if let Some(list) = a.strip_prefix("-Wl,") {
                    user.extend(list.split(',').filter(|s| !s.is_empty()).map(String::from));
                } else if a.starts_with("-fuse-ld")
                    || a.starts_with("-B")
                    || a.starts_with("--target")
                    || a.starts_with("-m")
                    || a.starts_with("-f")
                    || a.starts_with("-O")
                    || a.starts_with("-g")
                    || a.starts_with("--sysroot")
                {
                    // Compiler options with no meaning to the linker.
                } else {
                    user.push(a.clone());
                }
            }
        }
    }
    let p = |name: &str| ndk.join(name).display().to_string();
    let mut line: Vec<String> = [
        "-EL",
        "--fix-cortex-a53-843419",
        "-z",
        "now",
        "-z",
        "relro",
        "-z",
        "max-page-size=16384",
        "--use-android-relr-tags",
        "--pack-dyn-relocs=relr",
        "--hash-style=gnu",
        "--eh-frame-hdr",
        "-m",
        "aarch64linux",
    ]
    .map(String::from)
    .to_vec();
    if shared {
        // -shared itself comes with the user's arguments.
    } else {
        line.extend(["-pie", "-dynamic-linker", "/system/bin/linker64"].map(String::from));
    }
    if start_files {
        line.push(p(if shared {
            "crtbegin_so.o"
        } else {
            "crtbegin_dynamic.o"
        }));
    }
    line.push(format!("-L{}", ndk.display()));
    line.extend(user);
    if default_libs {
        let builtins = p("libclang_rt.builtins-aarch64-android.a");
        line.extend([
            builtins.clone(),
            "-l:libunwind.a".into(),
            "-ldl".into(),
            "-lc".into(),
            builtins,
            "-l:libunwind.a".into(),
            "-ldl".into(),
        ]);
    } else {
        // rustc lists the libraries itself; compiler-rt's builtins still come from here.
        line.push(p("libclang_rt.builtins-aarch64-android.a"));
    }
    if start_files {
        line.push(p(if shared {
            "crtend_so.o"
        } else {
            "crtend_android.o"
        }));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_files_split_like_gcc() {
        assert_eq!(
            split_response("-o \"a b\"\n-L/x\\ y 'c d'\n"),
            ["-o", "a b", "-L/x y", "c d"]
        );
    }

    #[test]
    fn an_executable_gets_android_start_files() {
        let a: Vec<String> = [
            "-Wl,--as-needed",
            "-lc",
            "-o",
            "out",
            "-pie",
            "-Wl,-z,relro,-z,now",
            "-nodefaultlibs",
            "main.o",
        ]
        .map(String::from)
        .to_vec();
        let l = link_line(&a, Path::new("/ndk"));
        assert!(l.iter().any(|x| x == "/system/bin/linker64"));
        assert_eq!(
            l.iter()
                .filter(|x| x.ends_with("crtbegin_dynamic.o"))
                .count(),
            1
        );
        assert!(l.last().unwrap().ends_with("crtend_android.o"));
        assert!(l.contains(&"--as-needed".to_string()));
        assert!(!l.contains(&"-nodefaultlibs".to_string()));
    }

    #[test]
    fn a_shared_library_gets_so_start_files() {
        let a: Vec<String> = ["-shared", "-o", "libx.so", "x.o"]
            .map(String::from)
            .to_vec();
        let l = link_line(&a, Path::new("/ndk"));
        assert!(l.iter().any(|x| x.ends_with("crtbegin_so.o")));
        assert!(!l.iter().any(|x| x == "-pie"));
    }
}
