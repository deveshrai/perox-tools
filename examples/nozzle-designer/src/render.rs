//! The flow map: the nozzle's section coloured by Mach number, drawn into pixels. (The 3D
//! page is a 3D View, which draws itself.)

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Image {
    fn new(w: u32, h: u32, top: [u8; 3], bottom: [u8; 3]) -> Image {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let t = y as f32 / h.max(1) as f32;
            let c: Vec<u8> = (0..3)
                .map(|k| (f32::from(top[k]) * (1.0 - t) + f32::from(bottom[k]) * t) as u8)
                .collect();
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Image { w, h, px }
    }
}

/// A colour for Mach `m` from 0 to `max`: blue, cyan, green, yellow, red.
pub fn mach_colour(m: f64, max: f64) -> [u8; 3] {
    let t = (m / max.max(1.0)).clamp(0.0, 1.0);
    let stops: [(f64, [f64; 3]); 5] = [
        (0.0, [30.0, 64.0, 175.0]),
        (0.25, [14.0, 165.0, 233.0]),
        (0.5, [34.0, 197.0, 94.0]),
        (0.75, [250.0, 204.0, 21.0]),
        (1.0, [239.0, 68.0, 68.0]),
    ];
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let u = (t - w[0].0) / (w[1].0 - w[0].0);
            return [0, 1, 2].map(|k| (w[0].1[k] + u * (w[1].1[k] - w[0].1[k])) as u8);
        }
    }
    [239, 68, 68]
}

/// The nozzle's section (above and below the axis), each column coloured by the Mach
/// number there, the wall drawn over it.
pub fn flow_map(contour: &[(f64, f64)], machs: &[f64], w: u32, h: u32) -> Image {
    let mut img = Image::new(w, h, [7, 13, 24], [7, 13, 24]);
    if contour.len() < 2 || w < 8 || h < 8 {
        return img;
    }
    let len = contour.last().map_or(1.0, |p| p.0).max(1e-9);
    let rmax = contour.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-9);
    let s = (f64::from(w) * 0.94 / len).min(f64::from(h) * 0.46 / rmax);
    let x0 = (f64::from(w) - len * s) / 2.0;
    let mid = f64::from(h) / 2.0;
    let max_m = machs.iter().copied().fold(1.0, f64::max);
    for px in 0..w {
        let x = (f64::from(px) - x0) / s;
        if x < 0.0 || x > len {
            continue;
        }
        let k = contour
            .partition_point(|p| p.0 < x)
            .clamp(1, contour.len() - 1);
        let (a, b) = (contour[k - 1], contour[k]);
        let t = if b.0 > a.0 {
            (x - a.0) / (b.0 - a.0)
        } else {
            0.0
        };
        let r = a.1 + t * (b.1 - a.1);
        let m = machs[k - 1] + t * (machs[k] - machs[k - 1]);
        let col = mach_colour(m, max_m);
        let half = r * s;
        let (top, bottom) = (
            (mid - half).max(0.0) as u32,
            (mid + half).min(f64::from(h - 1)) as u32,
        );
        for py in top..=bottom {
            let i = ((py * w + px) * 4) as usize;
            img.px[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
        }
        for edge in [top, bottom] {
            for d in 0..3u32 {
                let py = if edge == top {
                    edge.saturating_sub(d)
                } else {
                    (edge + d).min(h - 1)
                };
                let i = ((py * w + px) * 4) as usize;
                img.px[i..i + 4].copy_from_slice(&[226, 232, 240, 255]);
            }
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_something() {
        let map = flow_map(
            &[(0.0, 0.05), (0.2, 0.02), (0.4, 0.08)],
            &[0.1, 1.0, 3.0],
            300,
            120,
        );
        assert_eq!(map.px.len(), 300 * 120 * 4);
        assert_eq!(mach_colour(0.0, 3.0), [30, 64, 175]);
    }
}
