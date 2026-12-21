//! The models the built-in engine can run: Qwen2.5 GGUF files from Hugging Face, kept in
//! the app's data folder. Downloaded on request, with progress, into a `.part` file that's
//! renamed when complete (so a broken download is never taken for a model).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    pub name: &'static str,
    pub detail: &'static str,
    pub repo: &'static str,
    pub file: &'static str,
    pub bytes: u64,
}

pub const MODELS: &[Model] = &[
    Model {
        name: "Qwen2.5 0.5B Instruct",
        detail: "The quickest; fine for short answers and simple tool calls",
        repo: "Qwen/Qwen2.5-0.5B-Instruct-GGUF",
        file: "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        bytes: 491_400_032,
    },
    Model {
        name: "Qwen2.5 1.5B Instruct",
        detail: "A good all-rounder that calls tools reliably",
        repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
        file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        bytes: 1_117_320_736,
    },
    Model {
        name: "Qwen2.5 Coder 1.5B Instruct",
        detail: "Tuned for code: explaining it, writing it, fixing it",
        repo: "Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF",
        file: "qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
        bytes: 1_117_320_768,
    },
    Model {
        name: "Qwen2.5 3B Instruct",
        detail: "Smarter answers, about half the speed of 1.5B",
        repo: "Qwen/Qwen2.5-3B-Instruct-GGUF",
        file: "qwen2.5-3b-instruct-q4_k_m.gguf",
        bytes: 2_104_932_768,
    },
];

/// All of Qwen2.5's models share this tokenizer.
const TOKENIZER: &str =
    "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct/resolve/main/tokenizer.json";

pub fn path(dir: &Path, m: &Model) -> PathBuf {
    dir.join(m.file)
}

pub fn tokenizer(dir: &Path) -> PathBuf {
    dir.join("qwen2.5-tokenizer.json")
}

pub fn ready(dir: &Path, m: &Model) -> bool {
    path(dir, m).is_file() && tokenizer(dir).is_file()
}

pub fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / f64::from(1u32 << 30))
    } else {
        format!("{:.0} MB", bytes as f64 / f64::from(1u32 << 20))
    }
}

fn fetch(
    url: &str,
    to: &Path,
    expected: u64,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), String> {
    let part = to.with_extension("part");
    let mut resp = ureq::Agent::config_builder()
        .user_agent("PeroxIDE Assistant sample")
        .build()
        .new_agent()
        .get(url)
        .call()
        .map_err(|e| format!("Couldn't download it: {e}"))?;
    let total = resp.body().content_length().unwrap_or(expected).max(1);
    let mut body = resp.body_mut().as_reader();
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 16];
    let mut done = 0u64;
    let mut last = 0u64;
    loop {
        if stop.load(Ordering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("Cancelled".into());
        }
        let n = body
            .read(&mut buf)
            .map_err(|e| format!("The download broke off: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Couldn't save it: {e}"))?;
        done += n as u64;
        if done - last > (1 << 20) {
            last = done;
            progress((done as f64 / total as f64) as f32);
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    if done < total {
        return Err("The download stopped early.".into());
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// Downloads `m` (and the tokenizer, if it's missing) into `dir`.
pub fn download(
    dir: &Path,
    m: &Model,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    if !tokenizer(dir).is_file() {
        fetch(TOKENIZER, &tokenizer(dir), 7_031_645, stop, &mut |_| {})?;
    }
    let url = format!("https://huggingface.co/{}/resolve/main/{}", m.repo, m.file);
    fetch(&url, &path(dir, m), m.bytes, stop, progress)
}
