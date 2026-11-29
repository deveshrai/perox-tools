//! Where the designer's frame time goes: named scopes, timed, summed until read.
//! The IDE reports them with `perf.stats` (`designer_ms`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

thread_local! {
    static TIMES: RefCell<BTreeMap<&'static str, (Duration, u32)>> = const { RefCell::new(BTreeMap::new()) };
}

/// Times until dropped.
#[derive(Debug)]
pub struct Scope(&'static str, Instant);

pub fn scope(name: &'static str) -> Scope {
    Scope(name, Instant::now())
}

impl Drop for Scope {
    fn drop(&mut self) {
        let took = self.1.elapsed();
        TIMES.with(|t| {
            let mut t = t.borrow_mut();
            let e = t.entry(self.0).or_default();
            e.0 += took;
            e.1 += 1;
        });
    }
}

/// Each scope's mean time in milliseconds and how many times it ran; then starts over.
pub fn take() -> Vec<(&'static str, f64, u32)> {
    TIMES.with(|t| {
        std::mem::take(&mut *t.borrow_mut())
            .into_iter()
            .map(|(k, (d, n))| (k, d.as_secs_f64() * 1000.0 / n.max(1) as f64, n))
            .collect()
    })
}
