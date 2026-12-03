//! The nozzle as a solid: its contour turned about the axis, with the wall's thickness,
//! closed at both ends. Written out as STL (binary) and as STEP (AP214, a faceted B-rep),
//! in millimetres.

use std::f64::consts::TAU;

pub type V3 = [f64; 3];

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub v: Vec<V3>,
    pub t: Vec<[u32; 3]>,
}

impl Mesh {
    fn add(&mut self, p: V3) -> u32 {
        self.v.push(p);
        (self.v.len() - 1) as u32
    }

    /// Another mesh's triangles, moved by `d`.
    pub fn append(&mut self, o: &Mesh, d: V3) {
        let base = self.v.len() as u32;
        self.v
            .extend(o.v.iter().map(|p| [p[0] + d[0], p[1] + d[1], p[2] + d[2]]));
        self.t
            .extend(o.t.iter().map(|t| [t[0] + base, t[1] + base, t[2] + base]));
    }

    /// The bounding box: (min, max).
    pub fn bounds(&self) -> (V3, V3) {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for p in &self.v {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }
}

/// Turns `contour` (x along the axis, r; metres) into a closed solid `wall` thick, with
/// `segments` around. The axis is x; millimetres out.
pub fn revolve(contour: &[(f64, f64)], wall: f64, segments: usize) -> Mesh {
    let mut m = Mesh::default();
    let n = contour.len();
    let s = segments.max(8);
    let ring = |m: &mut Mesh, x: f64, r: f64| -> Vec<u32> {
        (0..s)
            .map(|k| {
                let a = TAU * k as f64 / s as f64;
                m.add([x * 1000.0, r * a.cos() * 1000.0, r * a.sin() * 1000.0])
            })
            .collect()
    };
    let inner: Vec<Vec<u32>> = contour.iter().map(|(x, r)| ring(&mut m, *x, *r)).collect();
    let outer: Vec<Vec<u32>> = contour
        .iter()
        .map(|(x, r)| ring(&mut m, *x, r + wall))
        .collect();
    let quad = |m: &mut Mesh, a: u32, b: u32, c: u32, d: u32| {
        m.t.push([a, b, c]);
        m.t.push([a, c, d]);
    };
    for i in 0..n - 1 {
        for k in 0..s {
            let k2 = (k + 1) % s;
            // Outer faces outwards, inner inwards (towards the axis).
            quad(
                &mut m,
                outer[i][k],
                outer[i][k2],
                outer[i + 1][k2],
                outer[i + 1][k],
            );
            quad(
                &mut m,
                inner[i][k],
                inner[i + 1][k],
                inner[i + 1][k2],
                inner[i][k2],
            );
        }
    }
    // The two annular ends.
    for k in 0..s {
        let k2 = (k + 1) % s;
        quad(&mut m, inner[0][k], inner[0][k2], outer[0][k2], outer[0][k]);
        quad(
            &mut m,
            inner[n - 1][k],
            outer[n - 1][k],
            outer[n - 1][k2],
            inner[n - 1][k2],
        );
    }
    m
}

/// Where each engine of a cluster of `count` goes (y, z), mm: one in the middle, then
/// rings, `pitch` apart.
pub fn cluster(count: usize, pitch: f64) -> Vec<(f64, f64)> {
    match count {
        0 | 1 => vec![(0.0, 0.0)],
        2..=7 => {
            // A ring whose neighbours are `pitch` apart.
            let r = pitch / (2.0 * (std::f64::consts::PI / count as f64).sin());
            (0..count)
                .map(|k| {
                    let a = TAU * k as f64 / count as f64;
                    (r * a.cos(), r * a.sin())
                })
                .collect()
        }
        _ => {
            let ring = count - 1;
            let r = (pitch / (2.0 * (std::f64::consts::PI / ring as f64).sin())).max(pitch);
            std::iter::once((0.0, 0.0))
                .chain((0..ring).map(|k| {
                    let a = TAU * k as f64 / ring as f64;
                    (r * a.cos(), r * a.sin())
                }))
                .collect()
        }
    }
}

fn normal(a: V3, b: V3, c: V3) -> V3 {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    [n[0] / l, n[1] / l, n[2] / l]
}

/// Binary STL.
pub fn stl(m: &Mesh, name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + m.t.len() * 50);
    let mut header = format!("PeroxIDE Nozzle Designer: {name}").into_bytes();
    header.resize(80, b' ');
    out.extend(header);
    out.extend((m.t.len() as u32).to_le_bytes());
    for t in &m.t {
        let (a, b, c) = (m.v[t[0] as usize], m.v[t[1] as usize], m.v[t[2] as usize]);
        for x in normal(a, b, c)
            .iter()
            .chain(a.iter())
            .chain(b.iter())
            .chain(c.iter())
        {
            out.extend((*x as f32).to_le_bytes());
        }
        out.extend([0u8, 0]);
    }
    out
}

/// STEP AP214: the solid as a faceted B-rep (each triangle a planar face), in mm.
pub fn step(m: &Mesh, name: &str) -> String {
    let mut e: Vec<String> = Vec::new();
    let id = |s: String, e: &mut Vec<String>| {
        e.push(s);
        e.len()
    };
    let ctx = id("APPLICATION_CONTEXT('automotive design')".into(), &mut e);
    id(
        format!(
            "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{ctx})"
        ),
        &mut e,
    );
    let pctx = id(format!("PRODUCT_CONTEXT('',#{ctx},'mechanical')"), &mut e);
    let product = id(format!("PRODUCT('{name}','{name}','',(#{pctx}))"), &mut e);
    let pdf = id(
        format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"),
        &mut e,
    );
    let pdctx = id(
        format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{ctx},'design')"),
        &mut e,
    );
    let pd = id(
        format!("PRODUCT_DEFINITION('design','',#{pdf},#{pdctx})"),
        &mut e,
    );
    let pds = id(format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"), &mut e);
    let mm = id(
        "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))".into(),
        &mut e,
    );
    let rad = id(
        "(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))".into(),
        &mut e,
    );
    let sr = id(
        "(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT())".into(),
        &mut e,
    );
    let unc = id(
        format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-03),#{mm},'distance_accuracy_value','')"
        ),
        &mut e,
    );
    let gctx = id(
        format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{unc})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr})) REPRESENTATION_CONTEXT('',''))"
        ),
        &mut e,
    );
    let pts: Vec<usize> =
        m.v.iter()
            .map(|p| {
                id(
                    format!("CARTESIAN_POINT('',({:.4},{:.4},{:.4}))", p[0], p[1], p[2]),
                    &mut e,
                )
            })
            .collect();
    let mut faces = Vec::with_capacity(m.t.len());
    for t in &m.t {
        let lp = id(
            format!(
                "POLY_LOOP('',(#{},#{},#{}))",
                pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]
            ),
            &mut e,
        );
        let b = id(format!("FACE_OUTER_BOUND('',#{lp},.T.)"), &mut e);
        faces.push(id(format!("FACE('',(#{b}))"), &mut e));
    }
    let list = faces
        .iter()
        .map(|f| format!("#{f}"))
        .collect::<Vec<_>>()
        .join(",");
    let shell = id(format!("CLOSED_SHELL('',({list}))"), &mut e);
    let brep = id(format!("FACETED_BREP('{name}',#{shell})"), &mut e);
    let origin = id("CARTESIAN_POINT('',(0.,0.,0.))".into(), &mut e);
    let zdir = id("DIRECTION('',(0.,0.,1.))".into(), &mut e);
    let xdir = id("DIRECTION('',(1.,0.,0.))".into(), &mut e);
    let axis = id(
        format!("AXIS2_PLACEMENT_3D('',#{origin},#{zdir},#{xdir})"),
        &mut e,
    );
    let rep = id(
        format!("FACETED_BREP_SHAPE_REPRESENTATION('{name}',(#{axis},#{brep}),#{gctx})"),
        &mut e,
    );
    id(
        format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"),
        &mut e,
    );
    let body: String = e
        .iter()
        .enumerate()
        .map(|(i, s)| format!("#{}={s};\n", i + 1))
        .collect();
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('PeroxIDE Nozzle Designer'),'2;1');\nFILE_NAME('{name}.step','{}',(''),(''),'PeroxIDE Nozzle Designer','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n{body}ENDSEC;\nEND-ISO-10303-21;\n",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_solid_and_its_files() {
        let c = vec![(0.0, 0.05), (0.1, 0.05), (0.15, 0.02), (0.3, 0.06)];
        let m = revolve(&c, 0.002, 16);
        assert_eq!(m.v.len(), 2 * 4 * 16);
        assert_eq!(m.t.len(), (3 * 16 * 2) * 2 + 2 * 16 * 2);
        // Closed: every edge is shared by exactly two triangles.
        let mut edges = std::collections::HashMap::new();
        for t in &m.t {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(edges.values().all(|n| *n == 2));
        let s = stl(&m, "n");
        assert_eq!(s.len(), 84 + m.t.len() * 50);
        let p = step(&m, "nozzle");
        assert!(
            p.starts_with("ISO-10303-21;")
                && p.contains("FACETED_BREP('nozzle'")
                && p.trim_end().ends_with("END-ISO-10303-21;")
        );
        assert_eq!(cluster(1, 100.0).len(), 1);
        let ring = cluster(4, 100.0);
        let d = ((ring[0].0 - ring[1].0).powi(2) + (ring[0].1 - ring[1].1).powi(2)).sqrt();
        assert!((d - 100.0).abs() < 1e-6);
        assert_eq!(cluster(9, 100.0).len(), 9);
        let (lo, hi) = m.bounds();
        assert!((hi[0] - lo[0] - 300.0).abs() < 1e-6);
    }
}
