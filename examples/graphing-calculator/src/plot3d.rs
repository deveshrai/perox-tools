//! The 3D graph: z = f(x, y) as a surface coloured by height, in a box, shown in the
//! window's 3D View (which draws it with the GPU and turns, slides and zooms by itself).

use perox_ui::view3d::{Lines, Mesh};
use slint::Color;

use crate::expr::{Env, Expr};

/// Grid cells per side.
const N: usize = 96;
/// Half the box's height, in the box's units (its width is 2).
pub const HEIGHT: f32 = 0.75;

/// The surface over −range … range, scaled into the box, and a line about its ranges.
pub struct Surface {
    pub mesh: Mesh,
    pub frame: Lines,
    pub info: String,
}

/// Height → colour, from deep indigo through magenta to warm yellow.
pub fn ramp(t: f64) -> [f64; 3] {
    const STOPS: [[f64; 3]; 5] = [
        [40.0, 30.0, 120.0],
        [110.0, 50.0, 190.0],
        [210.0, 70.0, 150.0],
        [250.0, 140.0, 80.0],
        [250.0, 225.0, 110.0],
    ];
    let t = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f64;
    let i = (t.floor() as usize).min(STOPS.len() - 2);
    let f = t - i as f64;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    [
        a[0] + (b[0] - a[0]) * f,
        a[1] + (b[1] - a[1]) * f,
        a[2] + (b[2] - a[2]) * f,
    ]
}

pub fn build(expr: &Expr, range: f64) -> Surface {
    // Sample, and find the height range.
    let mut z = vec![f64::NAN; (N + 1) * (N + 1)];
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for j in 0..=N {
        for i in 0..=N {
            let x = -range + 2.0 * range * i as f64 / N as f64;
            let y = -range + 2.0 * range * j as f64 / N as f64;
            let v = expr.eval(&Env {
                x,
                y,
                ..Default::default()
            });
            if v.is_finite() {
                lo = lo.min(v);
                hi = hi.max(v);
            }
            z[j * (N + 1) + i] = v;
        }
    }
    if !lo.is_finite() {
        (lo, hi) = (-1.0, 1.0);
    }
    if hi - lo < 1e-9 {
        lo -= 1.0;
        hi += 1.0;
    }
    let height =
        |v: f64| (-f64::from(HEIGHT) + 2.0 * f64::from(HEIGHT) * (v - lo) / (hi - lo)) as f32;
    let at = |x: f32, y: f32| {
        let i = (((x + 1.0) / 2.0 * N as f32).round() as usize).min(N);
        let j = (((y + 1.0) / 2.0 * N as f32).round() as usize).min(N);
        let v = z[j * (N + 1) + i];
        if v.is_finite() { height(v) } else { f32::NAN }
    };
    let mut mesh = Mesh::surface([-1.0, -1.0], [1.0, 1.0], N, N, at);
    let colours = mesh
        .positions
        .iter()
        .map(|p| {
            let c = ramp(f64::from((p[2] + HEIGHT) / (2.0 * HEIGHT)));
            Color::from_rgb_u8(c[0] as u8, c[1] as u8, c[2] as u8)
        })
        .collect();
    mesh = mesh.vertex_colors(colours);
    let frame = Lines::box_edges([-1.0, -1.0, -HEIGHT], [1.0, 1.0, HEIGHT])
        .color(Color::from_argb_u8(255, 70, 80, 100))
        .width(1.0);
    let info = format!(
        "x, y: −{0} … {0}    z: {1} … {2}",
        crate::expr::format(range),
        crate::expr::format((lo * 1000.0).round() / 1000.0),
        crate::expr::format((hi * 1000.0).round() / 1000.0)
    );
    Surface { mesh, frame, info }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surface_in_its_box() {
        let e = crate::expr::parse("sin(x)*cos(y)").unwrap();
        let s = build(&e, 6.0);
        assert_eq!(s.mesh.indices.len(), N * N * 6);
        let b = s.mesh.bounds();
        assert!(
            (b.min[2] + HEIGHT).abs() < 1e-3 && (b.max[2] - HEIGHT).abs() < 1e-3,
            "{b:?}"
        );
        assert_eq!(s.mesh.colors.len(), s.mesh.positions.len());
        assert!(s.info.contains("−6 … 6"), "{}", s.info);
        // Where it isn't defined there's a hole, not a spike.
        let hole = build(&crate::expr::parse("sqrt(x)").unwrap(), 6.0);
        assert!(hole.mesh.indices.len() < N * N * 6);
    }

    #[test]
    fn colours_run_cool_to_warm() {
        let (a, b) = (ramp(0.0), ramp(1.0));
        assert!(a[2] > a[0] && b[0] > b[2]);
    }
}
