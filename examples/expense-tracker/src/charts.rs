//! The charts' shapes: donut slices as SVG path commands (in a 100 × 100 view box, which
//! the form's `Path`s scale), and bar heights as fractions of a rounded-up top.

use std::f64::consts::PI;

/// An annular sector from `a0` to `a1` (radians, clockwise from the top).
pub fn sector(a0: f64, a1: f64) -> String {
    let (outer, inner) = (46.0, 30.0);
    let pt = |r: f64, a: f64| format!("{:.2} {:.2}", 50.0 + r * a.sin(), 50.0 - r * a.cos());
    let large = i32::from(a1 - a0 > PI);
    format!(
        "M {} A {outer} {outer} 0 {large} 1 {} L {} A {inner} {inner} 0 {large} 0 {} Z",
        pt(outer, a0),
        pt(outer, a1),
        pt(inner, a1),
        pt(inner, a0)
    )
}

/// Slices for `values` (positive): each one's path, in order, with a small gap
/// between them. A single value is a whole ring.
pub fn donut(values: &[i64]) -> Vec<String> {
    let total: i64 = values.iter().sum();
    if total <= 0 {
        return Vec::new();
    }
    let gap = if values.len() > 1 {
        1.5_f64.to_radians()
    } else {
        0.0
    };
    let mut a = 0.0;
    values
        .iter()
        .map(|v| {
            let span = 2.0 * PI * (*v as f64) / (total as f64);
            // A whole ring can't be one arc: two halves.
            let p = if span >= 2.0 * PI - 1e-6 {
                format!("{} {}", sector(0.0, PI), sector(PI, 2.0 * PI - 1e-4))
            } else {
                sector(a + gap / 2.0, a + (span - gap / 2.0).max(gap / 2.0 + 1e-3))
            };
            a += span;
            p
        })
        .collect()
}

/// A round number at or above `max` (cents) for a chart's top: 1, 2, 2.5 or 5 times a
/// power of ten.
pub fn nice_top(max: i64) -> i64 {
    let m = max.max(100) as f64;
    let p = 10f64.powf(m.log10().floor());
    let top = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|k| k * p)
        .find(|t| *t >= m)
        .unwrap_or(10.0 * p);
    top as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_and_tops() {
        let s = donut(&[50, 30, 20]);
        assert_eq!(s.len(), 3);
        assert!(s[0].starts_with("M ") && s[0].ends_with('Z'));
        assert_eq!(donut(&[]).len(), 0);
        assert!(donut(&[7]).len() == 1);
        assert_eq!(nice_top(612_000), 1_000_000);
        assert_eq!(nice_top(180_000), 200_000);
        assert_eq!(nice_top(240_000), 250_000);
        assert_eq!(nice_top(0), 100);
    }
}
