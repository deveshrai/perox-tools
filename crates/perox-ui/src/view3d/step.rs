//! STEP (ISO 10303-21) to triangles, for looking at: faceted B-reps (`FACETED_BREP`,
//! `POLY_LOOP`), AP242 tessellations (`TRIANGULATED_FACE`, `TRIANGULATED_SURFACE_SET`) and
//! B-rep faces on planes, cylinders, cones, spheres, tori and B-spline surfaces, bounded
//! by lines, circles, ellipses and B-spline curves.
//!
//! Each face's boundary is sampled, mapped to the surface's parameters, triangulated
//! there (ear clipping, holes bridged in) and refined until the triangles follow the
//! surface. Parts are shown where their own coordinates put them: an assembly's
//! placements aren't applied. Faces on other surfaces are filled flat, and say so.

use std::collections::HashMap;

use super::load::{LoadError, Loaded};
use super::math::{self, Bounds, V3};
use super::scene::{Item, Mesh};

// ---- the file ----

#[derive(Debug, Clone, PartialEq)]
enum V {
    Ref(u32),
    Num(f64),
    Str(String),
    Enum(String),
    List(Vec<V>),
    Typed(String, Vec<V>),
    Null,
}

impl V {
    fn num(&self) -> Option<f64> {
        match self {
            V::Num(n) => Some(*n),
            V::Typed(_, a) => a.first()?.num(),
            _ => None,
        }
    }
    fn r(&self) -> Option<u32> {
        match self {
            V::Ref(r) => Some(*r),
            _ => None,
        }
    }
    fn list(&self) -> &[V] {
        match self {
            V::List(l) => l,
            _ => &[],
        }
    }
    fn truth(&self) -> bool {
        !matches!(self, V::Enum(e) if e == "F")
    }
}

/// An entity: one part (`NAME(…)`) or several (a complex entity).
type Ent = Vec<(String, Vec<V>)>;

struct File {
    ents: HashMap<u32, Ent>,
}

fn parse(text: &[u8]) -> Result<File, LoadError> {
    let s = text;
    let start = find(s, b"DATA;").ok_or(LoadError("not a STEP file (no DATA section)".into()))? + 5;
    let mut ents = HashMap::new();
    let mut i = start;
    loop {
        skip_ws(s, &mut i);
        if i >= s.len() || s[i..].starts_with(b"ENDSEC") {
            break;
        }
        if s[i] != b'#' {
            // Not an entity: skip the statement.
            skip_statement(s, &mut i);
            continue;
        }
        i += 1;
        let id = number_u32(s, &mut i);
        skip_ws(s, &mut i);
        if s.get(i) != Some(&b'=') {
            skip_statement(s, &mut i);
            continue;
        }
        i += 1;
        skip_ws(s, &mut i);
        let mut parts = Vec::new();
        if s.get(i) == Some(&b'(') {
            // Complex: (A(…) B(…) …)
            i += 1;
            loop {
                skip_ws(s, &mut i);
                if i >= s.len() || s[i] == b')' {
                    i += 1;
                    break;
                }
                match value(s, &mut i) {
                    V::Typed(n, a) => parts.push((n, a)),
                    _ => break,
                }
            }
        } else if let V::Typed(n, a) = value(s, &mut i) {
            parts.push((n, a));
        }
        skip_statement(s, &mut i);
        if let Some(id) = id {
            ents.insert(id, parts);
        }
    }
    Ok(File { ents })
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

fn skip_ws(s: &[u8], i: &mut usize) {
    loop {
        while *i < s.len() && s[*i].is_ascii_whitespace() {
            *i += 1;
        }
        if s[*i..].starts_with(b"/*") {
            *i = find(&s[*i..], b"*/").map_or(s.len(), |k| *i + k + 2);
        } else {
            return;
        }
    }
}

fn skip_statement(s: &[u8], i: &mut usize) {
    while *i < s.len() {
        match s[*i] {
            b';' => {
                *i += 1;
                return;
            }
            b'\'' => {
                string(s, i);
            }
            _ => *i += 1,
        }
    }
}

fn number_u32(s: &[u8], i: &mut usize) -> Option<u32> {
    let st = *i;
    while *i < s.len() && s[*i].is_ascii_digit() {
        *i += 1;
    }
    std::str::from_utf8(&s[st..*i]).ok()?.parse().ok()
}

fn string(s: &[u8], i: &mut usize) -> String {
    *i += 1;
    let mut out = Vec::new();
    while *i < s.len() {
        if s[*i] == b'\'' {
            if s.get(*i + 1) == Some(&b'\'') {
                out.push(b'\'');
                *i += 2;
                continue;
            }
            *i += 1;
            break;
        }
        out.push(s[*i]);
        *i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn value(s: &[u8], i: &mut usize) -> V {
    skip_ws(s, i);
    let Some(&c) = s.get(*i) else { return V::Null };
    match c {
        b'#' => {
            *i += 1;
            number_u32(s, i).map_or(V::Null, V::Ref)
        }
        b'\'' => V::Str(string(s, i)),
        b'"' => {
            *i += 1;
            while *i < s.len() && s[*i] != b'"' {
                *i += 1;
            }
            *i += 1;
            V::Null
        }
        b'$' | b'*' => {
            *i += 1;
            V::Null
        }
        b'.' => {
            *i += 1;
            let st = *i;
            while *i < s.len() && s[*i] != b'.' {
                *i += 1;
            }
            let e = String::from_utf8_lossy(&s[st..*i]).into_owned();
            *i += 1;
            V::Enum(e)
        }
        b'(' => {
            *i += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(s, i);
                match s.get(*i) {
                    None => break,
                    Some(b')') => {
                        *i += 1;
                        break;
                    }
                    Some(b',') => *i += 1,
                    _ => {
                        let before = *i;
                        items.push(value(s, i));
                        if *i == before {
                            *i += 1;
                        }
                    }
                }
            }
            V::List(items)
        }
        b'-' | b'+' | b'0'..=b'9' => {
            let st = *i;
            *i += 1;
            while *i < s.len()
                && (s[*i].is_ascii_digit() || matches!(s[*i], b'.' | b'E' | b'e' | b'-' | b'+'))
            {
                *i += 1;
            }
            std::str::from_utf8(&s[st..*i])
                .ok()
                .and_then(|t| t.parse().ok())
                .map_or(V::Null, V::Num)
        }
        c if c.is_ascii_alphabetic() || c == b'_' => {
            let st = *i;
            while *i < s.len() && (s[*i].is_ascii_alphanumeric() || s[*i] == b'_') {
                *i += 1;
            }
            let name = String::from_utf8_lossy(&s[st..*i]).to_ascii_uppercase();
            skip_ws(s, i);
            match value(s, i) {
                V::List(a) => V::Typed(name, a),
                _ => V::Null,
            }
        }
        _ => {
            *i += 1;
            V::Null
        }
    }
}

impl File {
    /// The entity's first part: its type and arguments.
    fn get(&self, id: u32) -> Option<(&str, &[V])> {
        self.ents
            .get(&id)
            .and_then(|e| e.first())
            .map(|(n, a)| (n.as_str(), a.as_slice()))
    }

    fn part(&self, id: u32, name: &str) -> Option<&[V]> {
        self.ents
            .get(&id)?
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, a)| a.as_slice())
    }

    fn point(&self, id: u32) -> Option<V3> {
        let (n, a) = self.get(id)?;
        match n {
            "CARTESIAN_POINT" => {
                let c = a.get(1)?.list();
                Some([
                    c.first()?.num()? as f32,
                    c.get(1).and_then(V::num).unwrap_or(0.0) as f32,
                    c.get(2).and_then(V::num).unwrap_or(0.0) as f32,
                ])
            }
            "VERTEX_POINT" => self.point(a.get(1)?.r()?),
            _ => None,
        }
    }

    fn direction(&self, id: u32) -> Option<V3> {
        let (n, a) = self.get(id)?;
        if n != "DIRECTION" {
            return None;
        }
        let c = a.get(1)?.list();
        Some(math::normalize([
            c.first()?.num()? as f32,
            c.get(1).and_then(V::num).unwrap_or(0.0) as f32,
            c.get(2).and_then(V::num).unwrap_or(0.0) as f32,
        ]))
    }

    /// An AXIS2_PLACEMENT_3D: origin, x, y, z.
    fn frame(&self, id: u32) -> Option<Frame> {
        let (n, a) = self.get(id)?;
        if n != "AXIS2_PLACEMENT_3D" {
            return None;
        }
        let o = self.point(a.get(1)?.r()?)?;
        let z = a
            .get(2)
            .and_then(V::r)
            .and_then(|d| self.direction(d))
            .unwrap_or([0.0, 0.0, 1.0]);
        let xr = a
            .get(3)
            .and_then(V::r)
            .and_then(|d| self.direction(d))
            .unwrap_or_else(|| {
                if z[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                }
            });
        // x: the reference direction made square to z.
        let x = math::normalize(math::sub(xr, math::scale(z, math::dot(xr, z))));
        Some(Frame {
            o,
            x,
            y: math::cross(z, x),
            z,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Frame {
    o: V3,
    x: V3,
    y: V3,
    z: V3,
}

impl Frame {
    fn at(&self, a: f32, b: f32, c: f32) -> V3 {
        std::array::from_fn(|k| self.o[k] + self.x[k] * a + self.y[k] * b + self.z[k] * c)
    }
    fn local(&self, p: V3) -> V3 {
        let d = math::sub(p, self.o);
        [
            math::dot(d, self.x),
            math::dot(d, self.y),
            math::dot(d, self.z),
        ]
    }
}

// ---- curves ----

const FULL_TURN_SAMPLES: f32 = 72.0;

/// Points along an edge's curve from `s` to `e`, in the curve's direction (`forward`) or
/// against it. Includes both ends.
fn sample_curve(f: &File, curve: u32, s: V3, e: V3, forward: bool) -> Vec<V3> {
    let Some((name, a)) = f.get(curve) else {
        return vec![s, e];
    };
    match name {
        "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "TRIMMED_CURVE" => {
            match a.get(1).and_then(V::r) {
                Some(c) => sample_curve(f, c, s, e, forward),
                None => vec![s, e],
            }
        }
        "CIRCLE" | "ELLIPSE" => {
            let Some(fr) = a.get(1).and_then(V::r).and_then(|p| f.frame(p)) else {
                return vec![s, e];
            };
            let r1 = a.get(2).and_then(V::num).unwrap_or(1.0) as f32;
            let r2 = if name == "ELLIPSE" {
                a.get(3).and_then(V::num).unwrap_or(1.0) as f32
            } else {
                r1
            };
            let ang = |p: V3| {
                let l = fr.local(p);
                (l[1] / r2).atan2(l[0] / r1)
            };
            let (a0, a1) = (ang(s), ang(e));
            let tau = std::f32::consts::TAU;
            let closed = math::length(math::sub(s, e)) < 1e-6 * r1.max(1e-9);
            let mut sweep = if forward { a1 - a0 } else { a0 - a1 };
            sweep = sweep.rem_euclid(tau);
            if closed || sweep < 1e-6 {
                sweep = tau;
            }
            let n = ((sweep / tau * FULL_TURN_SAMPLES).ceil() as usize).max(2);
            let dir = if forward { 1.0 } else { -1.0 };
            let mut pts: Vec<V3> = (0..=n)
                .map(|k| {
                    let t = a0 + dir * sweep * k as f32 / n as f32;
                    fr.at(r1 * t.cos(), r2 * t.sin(), 0.0)
                })
                .collect();
            // Exact ends.
            pts[0] = s;
            *pts.last_mut().unwrap_or(&mut [0.0; 3]) = e;
            pts
        }
        _ => match bspline_curve(f, curve) {
            Some(c) => {
                let samples = c.samples(64 * c.spans().max(1));
                slice_between(&samples, s, e, forward)
            }
            None => vec![s, e],
        },
    }
}

/// The run of `samples` from the one nearest `s` to the one nearest `e`, going forwards
/// (or backwards); a closed curve wraps.
fn slice_between(samples: &[V3], s: V3, e: V3, forward: bool) -> Vec<V3> {
    if samples.len() < 2 {
        return vec![s, e];
    }
    let near = |p: V3| {
        (0..samples.len())
            .min_by(|a, b| {
                math::length(math::sub(samples[*a], p))
                    .total_cmp(&math::length(math::sub(samples[*b], p)))
            })
            .unwrap_or(0)
    };
    let (i, j) = (near(s), near(e));
    let n = samples.len();
    let closed =
        math::length(math::sub(samples[0], samples[n - 1])) < 1e-6 * Bounds::of(samples).radius();
    let mut out = vec![s];
    let mut k = i;
    let mut guard = 0;
    while k != j && guard <= n {
        k = if forward {
            if k + 1 < n {
                k + 1
            } else if closed {
                1
            } else {
                break;
            }
        } else if k > 0 {
            k - 1
        } else if closed {
            n - 2
        } else {
            break;
        };
        out.push(samples[k]);
        guard += 1;
    }
    out.push(e);
    out
}

struct NurbsCurve {
    deg: usize,
    ctrl: Vec<V3>,
    w: Vec<f64>,
    knots: Vec<f64>,
}

fn expand_knots(mults: &[V], knots: &[V]) -> Vec<f64> {
    let mut out = Vec::new();
    for (m, k) in mults.iter().zip(knots) {
        for _ in 0..m.num().unwrap_or(1.0) as usize {
            out.push(k.num().unwrap_or(0.0));
        }
    }
    out
}

fn bspline_curve(f: &File, id: u32) -> Option<NurbsCurve> {
    let pts = |l: &[V]| {
        l.iter()
            .filter_map(|p| p.r().and_then(|r| f.point(r)))
            .collect::<Vec<V3>>()
    };
    let (deg, ctrl, knots) = if let Some(a) = f
        .part(id, "B_SPLINE_CURVE_WITH_KNOTS")
        .filter(|a| a.len() >= 8)
    {
        if let Some(b) = f.part(id, "B_SPLINE_CURVE") {
            // Complex: the degree and points are in B_SPLINE_CURVE, the knots here.
            (
                b.first()?.num()? as usize,
                pts(b.get(1)?.list()),
                expand_knots(a.first()?.list(), a.get(1)?.list()),
            )
        } else {
            (
                a.get(1)?.num()? as usize,
                pts(a.get(2)?.list()),
                expand_knots(a.get(6)?.list(), a.get(7)?.list()),
            )
        }
    } else {
        let b = f.part(id, "B_SPLINE_CURVE")?;
        let k = f.part(id, "B_SPLINE_CURVE_WITH_KNOTS")?;
        (
            b.first()?.num()? as usize,
            pts(b.get(1)?.list()),
            expand_knots(k.first()?.list(), k.get(1)?.list()),
        )
    };
    let w = f
        .part(id, "RATIONAL_B_SPLINE_CURVE")
        .and_then(|r| r.first())
        .map(|l| l.list().iter().map(|v| v.num().unwrap_or(1.0)).collect())
        .unwrap_or_else(|| vec![1.0; ctrl.len()]);
    (ctrl.len() > deg && knots.len() == ctrl.len() + deg + 1 && w.len() == ctrl.len()).then_some(
        NurbsCurve {
            deg,
            ctrl,
            w,
            knots,
        },
    )
}

/// The B-spline basis functions at `t`: the span and the deg+1 non-zero values.
fn basis(knots: &[f64], deg: usize, n: usize, t: f64) -> (usize, Vec<f64>) {
    let t = t.clamp(knots[deg], knots[n]);
    let mut span = deg;
    while span < n - 1 && t >= knots[span + 1] {
        span += 1;
    }
    let mut nb = vec![0.0; deg + 1];
    let mut left = vec![0.0; deg + 1];
    let mut right = vec![0.0; deg + 1];
    nb[0] = 1.0;
    for j in 1..=deg {
        left[j] = t - knots[span + 1 - j];
        right[j] = knots[span + j] - t;
        let mut saved = 0.0;
        for r in 0..j {
            let den = right[r + 1] + left[j - r];
            let tmp = if den.abs() > 1e-300 { nb[r] / den } else { 0.0 };
            nb[r] = saved + right[r + 1] * tmp;
            saved = left[j - r] * tmp;
        }
        nb[j] = saved;
    }
    (span, nb)
}

impl NurbsCurve {
    fn spans(&self) -> usize {
        self.knots.windows(2).filter(|w| w[1] > w[0]).count()
    }
    fn at(&self, t: f64) -> V3 {
        let n = self.ctrl.len();
        let (span, b) = basis(&self.knots, self.deg, n, t);
        let mut p = [0.0f64; 3];
        let mut wsum = 0.0;
        for (k, bk) in b.iter().enumerate() {
            let i = span - self.deg + k;
            let w = bk * self.w[i];
            for d in 0..3 {
                p[d] += f64::from(self.ctrl[i][d]) * w;
            }
            wsum += w;
        }
        let wsum = if wsum.abs() > 1e-300 { wsum } else { 1.0 };
        [
            (p[0] / wsum) as f32,
            (p[1] / wsum) as f32,
            (p[2] / wsum) as f32,
        ]
    }
    fn samples(&self, n: usize) -> Vec<V3> {
        let (a, b) = (self.knots[self.deg], self.knots[self.ctrl.len()]);
        (0..=n)
            .map(|k| self.at(a + (b - a) * k as f64 / n as f64))
            .collect()
    }
}

// ---- surfaces ----

enum Surface {
    Plane(Frame),
    Cylinder(Frame, f32),
    Cone(Frame, f32, f32),
    Sphere(Frame, f32),
    Torus(Frame, f32, f32),
    Nurbs(Box<NurbsSurface>),
}

struct NurbsSurface {
    du: usize,
    dv: usize,
    /// Rows: u, then v.
    ctrl: Vec<Vec<V3>>,
    w: Vec<Vec<f64>>,
    ku: Vec<f64>,
    kv: Vec<f64>,
    /// A grid of samples, for finding parameters.
    grid: Vec<(f64, f64, V3)>,
}

impl NurbsSurface {
    fn domain(&self) -> (f64, f64, f64, f64) {
        (
            self.ku[self.du],
            self.ku[self.ctrl.len()],
            self.kv[self.dv],
            self.kv[self.ctrl[0].len()],
        )
    }
    fn at(&self, u: f64, v: f64) -> V3 {
        let (nu, nv) = (self.ctrl.len(), self.ctrl[0].len());
        let (su, bu) = basis(&self.ku, self.du, nu, u);
        let (sv, bv) = basis(&self.kv, self.dv, nv, v);
        let mut p = [0.0f64; 3];
        let mut ws = 0.0;
        for (a, ba) in bu.iter().enumerate() {
            let i = su - self.du + a;
            for (b, bb) in bv.iter().enumerate() {
                let j = sv - self.dv + b;
                let w = ba * bb * self.w[i][j];
                for d in 0..3 {
                    p[d] += f64::from(self.ctrl[i][j][d]) * w;
                }
                ws += w;
            }
        }
        let ws = if ws.abs() > 1e-300 { ws } else { 1.0 };
        [(p[0] / ws) as f32, (p[1] / ws) as f32, (p[2] / ws) as f32]
    }
    /// The parameters of the surface's point nearest `p`.
    fn invert(&self, p: V3) -> (f64, f64) {
        let (mut u, mut v) = self
            .grid
            .iter()
            .min_by(|a, b| {
                math::length(math::sub(a.2, p)).total_cmp(&math::length(math::sub(b.2, p)))
            })
            .map_or((0.0, 0.0), |g| (g.0, g.1));
        let (u0, u1, v0, v1) = self.domain();
        let (hu, hv) = ((u1 - u0) * 1e-4, (v1 - v0) * 1e-4);
        for _ in 0..12 {
            let s = self.at(u, v);
            let su = math::scale(math::sub(self.at(u + hu, v), s), (1.0 / hu) as f32);
            let sv = math::scale(math::sub(self.at(u, v + hv), s), (1.0 / hv) as f32);
            let d = math::sub(p, s);
            // Gauss–Newton: solve [su sv]ᵀ[su sv] δ = [su sv]ᵀ d.
            let (a, b, c) = (
                math::dot(su, su) as f64,
                math::dot(su, sv) as f64,
                math::dot(sv, sv) as f64,
            );
            let (r1, r2) = (math::dot(su, d) as f64, math::dot(sv, d) as f64);
            let det = a * c - b * b;
            if det.abs() < 1e-24 {
                break;
            }
            u = (u + (c * r1 - b * r2) / det).clamp(u0, u1);
            v = (v + (a * r2 - b * r1) / det).clamp(v0, v1);
        }
        (u, v)
    }
}

fn surface(f: &File, id: u32) -> Option<Surface> {
    let (name, a) = f.get(id)?;
    let frame = || a.get(1).and_then(V::r).and_then(|p| f.frame(p));
    let num = |k: usize| a.get(k).and_then(V::num).map(|v| v as f32);
    Some(match name {
        "PLANE" => Surface::Plane(frame()?),
        "CYLINDRICAL_SURFACE" => Surface::Cylinder(frame()?, num(2)?),
        "CONICAL_SURFACE" => Surface::Cone(frame()?, num(2)?, num(3)?),
        "SPHERICAL_SURFACE" => Surface::Sphere(frame()?, num(2)?),
        "TOROIDAL_SURFACE" => Surface::Torus(frame()?, num(2)?, num(3)?),
        _ => Surface::Nurbs(Box::new(nurbs_surface(f, id)?)),
    })
}

fn nurbs_surface(f: &File, id: u32) -> Option<NurbsSurface> {
    let grid_pts = |l: &V| -> Vec<Vec<V3>> {
        l.list()
            .iter()
            .map(|row| {
                row.list()
                    .iter()
                    .filter_map(|p| p.r().and_then(|r| f.point(r)))
                    .collect()
            })
            .collect()
    };
    let (du, dv, ctrl, ku, kv) = if let Some(b) = f.part(id, "B_SPLINE_SURFACE") {
        let k = f.part(id, "B_SPLINE_SURFACE_WITH_KNOTS")?;
        (
            b.first()?.num()? as usize,
            b.get(1)?.num()? as usize,
            grid_pts(b.get(2)?),
            expand_knots(k.first()?.list(), k.get(2)?.list()),
            expand_knots(k.get(1)?.list(), k.get(3)?.list()),
        )
    } else {
        let a = f.part(id, "B_SPLINE_SURFACE_WITH_KNOTS")?;
        (
            a.get(1)?.num()? as usize,
            a.get(2)?.num()? as usize,
            grid_pts(a.get(3)?),
            expand_knots(a.get(8)?.list(), a.get(10)?.list()),
            expand_knots(a.get(9)?.list(), a.get(11)?.list()),
        )
    };
    let nu = ctrl.len();
    let nv = ctrl.first()?.len();
    if nu <= du
        || nv <= dv
        || ctrl.iter().any(|r| r.len() != nv)
        || ku.len() != nu + du + 1
        || kv.len() != nv + dv + 1
    {
        return None;
    }
    let w = f
        .part(id, "RATIONAL_B_SPLINE_SURFACE")
        .and_then(|r| r.first())
        .map(|l| {
            l.list()
                .iter()
                .map(|row| row.list().iter().map(|v| v.num().unwrap_or(1.0)).collect())
                .collect()
        })
        .unwrap_or_else(|| vec![vec![1.0; nv]; nu]);
    let mut s = NurbsSurface {
        du,
        dv,
        ctrl,
        w,
        ku,
        kv,
        grid: Vec::new(),
    };
    let (u0, u1, v0, v1) = s.domain();
    const G: usize = 24;
    for i in 0..=G {
        for j in 0..=G {
            let (u, v) = (
                u0 + (u1 - u0) * i as f64 / G as f64,
                v0 + (v1 - v0) * j as f64 / G as f64,
            );
            let p = s.at(u, v);
            s.grid.push((u, v, p));
        }
    }
    Some(s)
}

impl Surface {
    /// Parameters, in roughly the surface's own lengths (so triangles come out even).
    fn to_uv(&self, p: V3) -> (f64, f64) {
        match self {
            Surface::Plane(fr) => {
                let l = fr.local(p);
                (f64::from(l[0]), f64::from(l[1]))
            }
            Surface::Cylinder(fr, r) => {
                let l = fr.local(p);
                (f64::from(l[1].atan2(l[0]) * r), f64::from(l[2]))
            }
            Surface::Cone(fr, r, half) => {
                let l = fr.local(p);
                let rad = r + l[2] * half.tan();
                (
                    f64::from(l[1].atan2(l[0]) * rad.abs().max(*r * 0.05)),
                    f64::from(l[2]),
                )
            }
            Surface::Sphere(fr, r) => {
                let l = fr.local(p);
                let lat = (l[2] / r).clamp(-1.0, 1.0).asin();
                (f64::from(l[1].atan2(l[0]) * r), f64::from(lat * r))
            }
            Surface::Torus(fr, big, small) => {
                let l = fr.local(p);
                let u = l[1].atan2(l[0]);
                let rho = (l[0] * l[0] + l[1] * l[1]).sqrt() - big;
                (f64::from(u * big), f64::from(l[2].atan2(rho) * small))
            }
            Surface::Nurbs(n) => n.invert(p),
        }
    }

    /// The scale of u, for unwrapping a periodic parameter (None: not periodic).
    fn period(&self) -> Option<f64> {
        let tau = std::f64::consts::TAU;
        match self {
            Surface::Cylinder(_, r) => Some(tau * f64::from(*r)),
            Surface::Sphere(_, r) => Some(tau * f64::from(*r)),
            Surface::Torus(_, big, _) => Some(tau * f64::from(*big)),
            _ => None,
        }
    }

    /// The surface's normal at (u, v) (either way: the views light both sides); zero
    /// where there's none (a cone's tip).
    fn normal(&self, u: f64, v: f64) -> V3 {
        let (uf, vf) = (u as f32, v as f32);
        match self {
            Surface::Plane(fr) => fr.z,
            Surface::Cylinder(fr, r) => {
                let a = uf / r;
                math::add(math::scale(fr.x, a.cos()), math::scale(fr.y, a.sin()))
            }
            Surface::Cone(fr, r, half) => {
                let rad = r + vf * half.tan();
                let a = uf / rad.abs().max(*r * 0.05);
                let d = math::add(math::scale(fr.x, a.cos()), math::scale(fr.y, a.sin()));
                math::normalize(math::sub(
                    math::scale(d, half.cos()),
                    math::scale(fr.z, half.sin()),
                ))
            }
            Surface::Sphere(fr, r) => {
                math::normalize(math::sub(self.at(u, v), fr.o)).map(|c| c * r.signum())
            }
            Surface::Torus(fr, big, _) => {
                let a = uf / big;
                let c = fr.at(big * a.cos(), big * a.sin(), 0.0);
                math::normalize(math::sub(self.at(u, v), c))
            }
            Surface::Nurbs(n) => {
                let (u0, u1, v0, v1) = n.domain();
                let (hu, hv) = ((u1 - u0) * 1e-4, (v1 - v0) * 1e-4);
                let (ua, ub) = ((u - hu).max(u0), (u + hu).min(u1));
                let (va, vb) = ((v - hv).max(v0), (v + hv).min(v1));
                let su = math::sub(n.at(ub, v), n.at(ua, v));
                let sv = math::sub(n.at(u, vb), n.at(u, va));
                let c = math::cross(su, sv);
                if math::length(c) < 1e-20 {
                    [0.0; 3]
                } else {
                    math::normalize(c)
                }
            }
        }
    }

    fn at(&self, u: f64, v: f64) -> V3 {
        let (u, v) = (u as f32, v as f32);
        match self {
            Surface::Plane(fr) => fr.at(u, v, 0.0),
            Surface::Cylinder(fr, r) => {
                let a = u / r;
                fr.at(r * a.cos(), r * a.sin(), v)
            }
            Surface::Cone(fr, r, half) => {
                // u was scaled by the radius at the point; undo with the same scale.
                let rad = r + v * half.tan();
                let a = u / rad.abs().max(*r * 0.05);
                fr.at(rad * a.cos(), rad * a.sin(), v)
            }
            Surface::Sphere(fr, r) => {
                let (lon, lat) = (u / r, v / r);
                fr.at(
                    r * lat.cos() * lon.cos(),
                    r * lat.cos() * lon.sin(),
                    r * lat.sin(),
                )
            }
            Surface::Torus(fr, big, small) => {
                let (a, b) = (u / big, v / small);
                let rho = big + small * b.cos();
                fr.at(rho * a.cos(), rho * a.sin(), small * b.sin())
            }
            Surface::Nurbs(n) => n.at(f64::from(u), f64::from(v)),
        }
    }
}

// ---- faces ----

/// A face's boundary loops, as 3D polylines (closed: the last point isn't repeated).
fn face_loops(f: &File, bounds: &[V]) -> Vec<Vec<V3>> {
    let mut loops = Vec::new();
    for b in bounds {
        let Some((_, ba)) = b.r().and_then(|r| f.get(r)) else {
            continue;
        };
        let Some(lp) = ba.get(1).and_then(V::r) else {
            continue;
        };
        let orient = ba.get(2).is_none_or(V::truth);
        let Some((kind, la)) = f.get(lp) else {
            continue;
        };
        let mut pts: Vec<V3> = match kind {
            "POLY_LOOP" => la
                .get(1)
                .map_or(&[][..], V::list)
                .iter()
                .filter_map(|p| p.r().and_then(|r| f.point(r)))
                .collect(),
            "EDGE_LOOP" => {
                let mut out: Vec<V3> = Vec::new();
                for oe in la.get(1).map_or(&[][..], V::list) {
                    let Some((_, oa)) = oe.r().and_then(|r| f.get(r)) else {
                        continue;
                    };
                    let Some((_, ea)) = oa.get(3).and_then(V::r).and_then(|r| f.get(r)) else {
                        continue;
                    };
                    let o = oa.get(4).is_none_or(V::truth);
                    let (Some(s), Some(e)) = (
                        ea.get(1).and_then(V::r).and_then(|r| f.point(r)),
                        ea.get(2).and_then(V::r).and_then(|r| f.point(r)),
                    ) else {
                        continue;
                    };
                    let same = ea.get(4).is_none_or(V::truth);
                    let mut seg = match ea.get(3).and_then(V::r) {
                        Some(c) => {
                            if same {
                                sample_curve(f, c, s, e, true)
                            } else {
                                let mut v = sample_curve(f, c, e, s, true);
                                v.reverse();
                                v
                            }
                        }
                        None => vec![s, e],
                    };
                    if !o {
                        seg.reverse();
                    }
                    if !out.is_empty() {
                        seg.remove(0);
                    }
                    out.extend(seg);
                }
                out
            }
            _ => Vec::new(),
        };
        if pts.len() >= 2 && math::length(math::sub(pts[0], pts[pts.len() - 1])) < 1e-9 {
            pts.pop();
        }
        if !orient {
            pts.reverse();
        }
        if pts.len() >= 3 {
            loops.push(pts);
        }
    }
    loops
}

/// Triangles for a face. `tol`: how far a triangle may stray from the surface.
fn triangulate_face(
    surface: &Surface,
    loops: &[Vec<V3>],
    tol: f32,
    out_pos: &mut Vec<V3>,
    out_nrm: &mut Vec<V3>,
    out_idx: &mut Vec<u32>,
) -> bool {
    // To parameters, unwrapping a periodic one so each loop is continuous.
    let period = surface.period();
    let mut uv_loops: Vec<Vec<[f64; 2]>> = Vec::new();
    for lp in loops {
        let mut uv: Vec<[f64; 2]> = Vec::with_capacity(lp.len());
        for p in lp {
            let (mut u, v) = surface.to_uv(*p);
            if let (Some(per), Some(prev)) = (period, uv.last()) {
                while u - prev[0] > per / 2.0 {
                    u -= per;
                }
                while prev[0] - u > per / 2.0 {
                    u += per;
                }
            }
            uv.push([u, v]);
        }
        uv_loops.push(uv);
    }
    // Loops that go all the way round (a band without a seam edge): join them as a strip.
    if let Some(per) = period {
        let around: Vec<usize> = (0..uv_loops.len())
            .filter(|k| {
                let l = &uv_loops[*k];
                (l[l.len() - 1][0] - l[0][0]).abs() > per * 0.6
            })
            .collect();
        if around.len() == 2 && uv_loops.len() == 2 {
            band(
                surface,
                &uv_loops[around[0]],
                &uv_loops[around[1]],
                per,
                out_pos,
                out_nrm,
                out_idx,
            );
            return true;
        }
    }
    let Some(tris) = earcut(&uv_loops) else {
        return false;
    };
    let flat: Vec<[f64; 2]> = uv_loops.into_iter().flatten().collect();
    let (pos, nrm, idx) = refine(surface, flat, tris, tol);
    let base = out_pos.len() as u32;
    out_pos.extend(pos);
    out_nrm.extend(nrm);
    out_idx.extend(idx.iter().map(|i| i + base));
    true
}

/// A strip between two loops that each go once round a periodic surface.
fn band(
    s: &Surface,
    a: &[[f64; 2]],
    b: &[[f64; 2]],
    per: f64,
    pos: &mut Vec<V3>,
    nrm: &mut Vec<V3>,
    idx: &mut Vec<u32>,
) {
    let n = 96;
    let v_at = |l: &[[f64; 2]], u: f64| -> f64 {
        // The loop's v at u (mod the period), from its nearest point.
        let um = u.rem_euclid(per);
        l.iter()
            .min_by(|p, q| {
                ((p[0].rem_euclid(per) - um).abs()).total_cmp(&(q[0].rem_euclid(per) - um).abs())
            })
            .map_or(0.0, |p| p[1])
    };
    let base = pos.len() as u32;
    for k in 0..=n {
        let u = per * k as f64 / n as f64;
        for l in [a, b] {
            let v = v_at(l, u);
            pos.push(s.at(u, v));
            nrm.push(s.normal(u, v));
        }
    }
    for k in 0..n as u32 {
        let (i, j) = (base + 2 * k, base + 2 * k + 2);
        idx.extend([i, j, j + 1, i, j + 1, i + 1]);
    }
}

/// Splits edges whose middle strays from the surface by more than `tol`, until none do
/// (or enough rounds). Shared edges split the same way, so there are no cracks.
fn refine(
    s: &Surface,
    mut uv: Vec<[f64; 2]>,
    mut tris: Vec<[usize; 3]>,
    tol: f32,
) -> (Vec<V3>, Vec<V3>, Vec<u32>) {
    let mut pos: Vec<V3> = uv.iter().map(|p| s.at(p[0], p[1])).collect();
    if !matches!(s, Surface::Plane(_)) {
        for _round in 0..6 {
            let mut mid: HashMap<(usize, usize), usize> = HashMap::new();
            for t in &tris {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let key = (a.min(b), a.max(b));
                    if mid.contains_key(&key) {
                        continue;
                    }
                    let m = [(uv[a][0] + uv[b][0]) / 2.0, (uv[a][1] + uv[b][1]) / 2.0];
                    let pm = s.at(m[0], m[1]);
                    let chord = math::scale(math::add(pos[a], pos[b]), 0.5);
                    if math::length(math::sub(pm, chord)) > tol {
                        uv.push(m);
                        pos.push(pm);
                        mid.insert(key, uv.len() - 1);
                    }
                }
            }
            if mid.is_empty() || tris.len() > 200_000 {
                break;
            }
            let mut next = Vec::with_capacity(tris.len() * 2);
            for t in &tris {
                let m = |a: usize, b: usize| mid.get(&(a.min(b), a.max(b))).copied();
                let (ab, bc, ca) = (m(t[0], t[1]), m(t[1], t[2]), m(t[2], t[0]));
                let [a, b, c] = *t;
                match (ab, bc, ca) {
                    (None, None, None) => next.push(*t),
                    (Some(x), None, None) => next.extend([[a, x, c], [x, b, c]]),
                    (None, Some(x), None) => next.extend([[a, b, x], [a, x, c]]),
                    (None, None, Some(x)) => next.extend([[a, b, x], [x, b, c]]),
                    (Some(x), Some(y), None) => next.extend([[a, x, c], [x, b, y], [x, y, c]]),
                    (None, Some(y), Some(z)) => next.extend([[a, b, z], [b, y, z], [z, y, c]]),
                    (Some(x), None, Some(z)) => next.extend([[a, x, z], [x, b, c], [x, c, z]]),
                    (Some(x), Some(y), Some(z)) => {
                        next.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]])
                    }
                }
            }
            tris = next;
        }
    }
    let idx = tris
        .iter()
        .flat_map(|t| t.iter().map(|k| *k as u32))
        .collect();
    let nrm = uv.iter().map(|p| s.normal(p[0], p[1])).collect();
    (pos, nrm, idx)
}

/// Ear clipping, with each hole bridged to the outer loop. Indices into the loops'
/// points, flattened in order.
fn earcut(loops: &[Vec<[f64; 2]>]) -> Option<Vec<[usize; 3]>> {
    let area = |l: &[usize], p: &[[f64; 2]]| -> f64 {
        let n = l.len();
        (0..n)
            .map(|i| {
                let (a, b) = (p[l[i]], p[l[(i + 1) % n]]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    };
    let pts: Vec<[f64; 2]> = loops.iter().flatten().copied().collect();
    let mut offset = 0;
    let mut rings: Vec<Vec<usize>> = Vec::new();
    for l in loops {
        rings.push((offset..offset + l.len()).collect());
        offset += l.len();
    }
    // The outer loop: the largest.
    let outer = (0..rings.len()).max_by(|a, b| {
        area(&rings[*a], &pts)
            .abs()
            .total_cmp(&area(&rings[*b], &pts).abs())
    })?;
    let mut poly = rings[outer].clone();
    if area(&poly, &pts) < 0.0 {
        poly.reverse();
    }
    // Holes, rightmost first, joined by a bridge to the nearest visible outer point.
    let mut holes: Vec<Vec<usize>> = rings
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != outer)
        .map(|(_, r)| r.clone())
        .collect();
    holes.sort_by(|a, b| {
        let mx = |h: &Vec<usize>| h.iter().map(|i| pts[*i][0]).fold(f64::MIN, f64::max);
        mx(b).total_cmp(&mx(a))
    });
    for mut h in holes {
        if area(&h, &pts) > 0.0 {
            h.reverse();
        }
        let (hi, hp) = h
            .iter()
            .enumerate()
            .max_by(|a, b| pts[*a.1][0].total_cmp(&pts[*b.1][0]))?;
        let hp = pts[*hp];
        // The nearest polygon vertex whose bridge crosses no edge.
        let mut best: Option<(usize, f64)> = None;
        for (k, &vi) in poly.iter().enumerate() {
            let v = pts[vi];
            let d = (v[0] - hp[0]).powi(2) + (v[1] - hp[1]).powi(2);
            if best.is_some_and(|b| b.1 <= d) {
                continue;
            }
            let crosses = (0..poly.len()).any(|e| {
                let (a, b) = (poly[e], poly[(e + 1) % poly.len()]);
                a != vi && b != vi && segments_cross(hp, v, pts[a], pts[b])
            });
            if !crosses {
                best = Some((k, d));
            }
        }
        let (k, _) = best?;
        let mut joined = poly[..=k].to_vec();
        joined.extend(h[hi..].iter().chain(&h[..=hi]));
        joined.push(poly[k]);
        joined.extend(&poly[k + 1..]);
        poly = joined;
    }
    // Clip ears.
    let mut out = Vec::new();
    let mut guard = 0;
    while poly.len() > 3 && guard < 4 * pts.len() + 100 {
        guard += 1;
        let n = poly.len();
        let mut clipped = false;
        for i in 0..n {
            let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
            let cross = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0]);
            if cross <= 1e-18 {
                continue;
            }
            let inside = poly.iter().any(|&q| {
                q != a
                    && q != b
                    && q != c
                    && pts[q] != pa
                    && pts[q] != pb
                    && pts[q] != pc
                    && in_triangle(pts[q], pa, pb, pc)
            });
            if !inside {
                out.push([a, b, c]);
                poly.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Degenerate: drop the flattest vertex and carry on.
            let i = (0..n).min_by(|x, y| {
                let ar = |i: usize| {
                    let (pa, pb, pc) = (
                        pts[poly[(i + n - 1) % n]],
                        pts[poly[i]],
                        pts[poly[(i + 1) % n]],
                    );
                    ((pb[0] - pa[0]) * (pc[1] - pa[1]) - (pb[1] - pa[1]) * (pc[0] - pa[0])).abs()
                };
                ar(*x).total_cmp(&ar(*y))
            })?;
            poly.remove(i);
        }
    }
    if poly.len() == 3 {
        out.push([poly[0], poly[1], poly[2]]);
    }
    Some(out)
}

fn in_triangle(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let s = |p1: [f64; 2], p2: [f64; 2], p3: [f64; 2]| {
        (p1[0] - p3[0]) * (p2[1] - p3[1]) - (p2[0] - p3[0]) * (p1[1] - p3[1])
    };
    let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

fn segments_cross(p1: [f64; 2], p2: [f64; 2], q1: [f64; 2], q2: [f64; 2]) -> bool {
    let o = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let (d1, d2, d3, d4) = (o(q1, q2, p1), o(q1, q2, p2), o(p1, p2, q1), o(p1, p2, q2));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// A flat face: the loops projected on their best plane (Newell's normal).
fn best_plane(loops: &[Vec<V3>]) -> Surface {
    let outer = &loops[0];
    let mut n = [0.0f32; 3];
    let c = math::scale(
        outer.iter().fold([0.0; 3], |a, p| math::add(a, *p)),
        1.0 / outer.len() as f32,
    );
    for i in 0..outer.len() {
        let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let z = math::normalize(n);
    let xr = if z[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let x = math::normalize(math::sub(xr, math::scale(z, math::dot(xr, z))));
    Surface::Plane(Frame {
        o: c,
        x,
        y: math::cross(z, x),
        z,
    })
}

// ---- assemblies ----

fn frame_matrix(f: &Frame) -> math::M4 {
    [
        f.x[0], f.x[1], f.x[2], 0.0, f.y[0], f.y[1], f.y[2], 0.0, f.z[0], f.z[1], f.z[2], 0.0,
        f.o[0], f.o[1], f.o[2], 1.0,
    ]
}

/// The inverse of a rigid frame's matrix.
fn frame_inverse(f: &Frame) -> math::M4 {
    let t = [
        -math::dot(f.x, f.o),
        -math::dot(f.y, f.o),
        -math::dot(f.z, f.o),
    ];
    [
        f.x[0], f.y[0], f.z[0], 0.0, f.x[1], f.y[1], f.z[1], 0.0, f.x[2], f.y[2], f.z[2], 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}

/// Moves `from`'s frame onto `to`'s.
fn placement(f: &File, from: Option<u32>, to: Option<u32>) -> math::M4 {
    let a = from.and_then(|i| f.frame(i));
    let b = to.and_then(|i| f.frame(i));
    let mb = b.as_ref().map_or_else(math::identity, frame_matrix);
    let ia = a.as_ref().map_or_else(math::identity, frame_inverse);
    math::mul(&mb, &ia)
}

fn refs(v: &V, out: &mut Vec<u32>) {
    match v {
        V::Ref(r) => out.push(*r),
        V::List(l) | V::Typed(_, l) => l.iter().for_each(|x| refs(x, out)),
        _ => {}
    }
}

/// Where each face goes: an assembly places its parts (and may use one part several
/// times). Faces not in an assembly aren't in the map (they stay where they are).
fn face_placements(f: &File) -> HashMap<u32, Vec<math::M4>> {
    let mut face_shell: HashMap<u32, u32> = HashMap::new();
    let mut shell_solid: HashMap<u32, u32> = HashMap::new();
    let mut item_rep: HashMap<u32, u32> = HashMap::new();
    // Representations linked without a move are the same part: grouped.
    let mut group: HashMap<u32, u32> = HashMap::new();
    fn find(g: &mut HashMap<u32, u32>, x: u32) -> u32 {
        let mut r = x;
        let mut guard = 0;
        while let Some(&p) = g.get(&r) {
            if p == r || guard > 64 {
                break;
            }
            r = p;
            guard += 1;
        }
        r
    }
    let mut edges: Vec<(u32, u32, math::M4)> = Vec::new();
    let mut ids: Vec<&u32> = f.ents.keys().collect();
    ids.sort();
    for &id in &ids {
        let parts = &f.ents[id];
        for (name, a) in parts {
            match name.as_str() {
                "CLOSED_SHELL" | "OPEN_SHELL" | "CONNECTED_FACE_SET" => {
                    for face in a.get(1).map_or(&[][..], V::list).iter().filter_map(V::r) {
                        face_shell.insert(face, *id);
                    }
                }
                "MANIFOLD_SOLID_BREP"
                | "FACETED_BREP"
                | "BREP_WITH_VOIDS"
                | "SHELL_BASED_SURFACE_MODEL" => {
                    let mut r = Vec::new();
                    a.iter().skip(1).for_each(|v| refs(v, &mut r));
                    for shell in r {
                        shell_solid.insert(shell, *id);
                    }
                }
                n if n.ends_with("REPRESENTATION") && !n.contains("RELATIONSHIP") => {
                    for item in a.get(1).map_or(&[][..], V::list).iter().filter_map(V::r) {
                        item_rep.insert(item, *id);
                    }
                }
                _ => {}
            }
        }
    }
    for &id in &ids {
        let parts = &f.ents[id];
        let part = |n: &str| {
            parts
                .iter()
                .find(|(p, _)| p == n)
                .map(|(_, a)| a.as_slice())
        };
        if let Some(r) = part("REPRESENTATION_RELATIONSHIP")
            .or_else(|| part("SHAPE_REPRESENTATION_RELATIONSHIP").filter(|a| a.len() >= 4))
        {
            let (Some(r1), Some(r2)) = (r.get(2).and_then(V::r), r.get(3).and_then(V::r)) else {
                continue;
            };
            let moved = part("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")
                .and_then(|t| t.first().and_then(V::r))
                .and_then(|t| f.get(t))
                .filter(|(n, _)| *n == "ITEM_DEFINED_TRANSFORMATION");
            match moved {
                // rep_1 (the part) sits in rep_2 (the assembly).
                Some((_, t)) => edges.push((
                    r1,
                    r2,
                    placement(f, t.get(2).and_then(V::r), t.get(3).and_then(V::r)),
                )),
                None => {
                    let (g1, g2) = (find(&mut group, r1), find(&mut group, r2));
                    if g1 != g2 {
                        group.insert(g1, g2);
                    }
                }
            }
        }
        // A mapped item: a representation used inside another, placed.
        if let Some((_, a)) = f.get(*id).filter(|(n, _)| *n == "MAPPED_ITEM") {
            let (Some(map), Some(target)) = (a.get(1).and_then(V::r), a.get(2).and_then(V::r))
            else {
                continue;
            };
            let Some((_, m)) = f.get(map).filter(|(n, _)| *n == "REPRESENTATION_MAP") else {
                continue;
            };
            let (Some(origin), Some(mapped)) = (m.first().and_then(V::r), m.get(1).and_then(V::r))
            else {
                continue;
            };
            if let Some(&owner) = item_rep.get(id) {
                edges.push((mapped, owner, placement(f, Some(origin), Some(target))));
            }
        }
    }
    if edges.is_empty() {
        return HashMap::new();
    }
    let edges: Vec<(u32, u32, math::M4)> = edges
        .into_iter()
        .map(|(c, p, t)| (find(&mut group, c), find(&mut group, p), t))
        .collect();
    let mut parents: HashMap<u32, Vec<(u32, math::M4)>> = HashMap::new();
    for (c, p, t) in &edges {
        parents.entry(*c).or_default().push((*p, *t));
    }
    fn world(
        n: u32,
        parents: &HashMap<u32, Vec<(u32, math::M4)>>,
        memo: &mut HashMap<u32, Vec<math::M4>>,
        depth: usize,
    ) -> Vec<math::M4> {
        if let Some(w) = memo.get(&n) {
            return w.clone();
        }
        let out = match parents.get(&n) {
            Some(ps) if depth < 32 => {
                let mut v = Vec::new();
                for (p, t) in ps {
                    for pw in world(*p, parents, memo, depth + 1) {
                        if v.len() < 10_000 {
                            v.push(math::mul(&pw, t));
                        }
                    }
                }
                v
            }
            _ => vec![math::identity()],
        };
        memo.insert(n, out.clone());
        out
    }
    let mut memo = HashMap::new();
    let mut out = HashMap::new();
    for (face, shell) in &face_shell {
        let holder = shell_solid.get(shell).copied().unwrap_or(*shell);
        let Some(&rep) = item_rep.get(&holder).or_else(|| item_rep.get(shell)) else {
            continue;
        };
        let g = find(&mut group, rep);
        let w = world(g, &parents, &mut memo, 0);
        if !(w.len() == 1 && w[0] == math::identity()) {
            out.insert(*face, w);
        }
    }
    out
}

// ---- the whole file ----

pub fn load(bytes: &[u8]) -> Result<Loaded, LoadError> {
    let f = parse(bytes)?;
    // How closely to follow curved surfaces: by the model's size.
    let mut b = Bounds::EMPTY;
    for (n, a) in f.ents.values().filter_map(|e| e.first()) {
        if n == "CARTESIAN_POINT"
            && let Some(c) = a.get(1)
        {
            let c = c.list();
            if c.len() == 3 {
                b.add([0, 1, 2].map(|k| c[k].num().unwrap_or(0.0) as f32));
            }
        }
    }
    let tol = b.radius() * 0.0015;
    let placed = face_placements(&f);
    // Normals from the surfaces themselves (zero: work them out from the triangles).
    let mut nrm: Vec<V3> = Vec::new();
    let mut pos: Vec<V3> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut flat_fallback = 0;
    let mut failed = 0;
    let mut ids: Vec<&u32> = f.ents.keys().collect();
    ids.sort();
    for id in ids {
        let Some((name, a)) = f.get(*id) else {
            continue;
        };
        match name {
            "ADVANCED_FACE" | "FACE_SURFACE" | "FACE" => {
                let loops = face_loops(&f, a.get(1).map_or(&[][..], V::list));
                if loops.is_empty() {
                    continue;
                }
                let surf = if name == "FACE" {
                    None
                } else {
                    a.get(2).and_then(V::r).and_then(|s| surface(&f, s))
                };
                let s = match surf {
                    Some(s) => s,
                    None => {
                        if name != "FACE" {
                            flat_fallback += 1;
                        }
                        best_plane(&loops)
                    }
                };
                let (mut fp, mut fnr, mut fi) = (Vec::new(), Vec::new(), Vec::new());
                if !triangulate_face(&s, &loops, tol, &mut fp, &mut fnr, &mut fi)
                    && !triangulate_face(
                        &best_plane(&loops),
                        &loops,
                        tol,
                        &mut fp,
                        &mut fnr,
                        &mut fi,
                    )
                {
                    failed += 1;
                }
                // Once for each place the assembly puts this part.
                let once = [math::identity()];
                let at: &[math::M4] = placed.get(id).map_or(&once, Vec::as_slice);
                for m in at {
                    let base = pos.len() as u32;
                    pos.extend(fp.iter().map(|p| {
                        let q = math::transform(m, *p);
                        [q[0], q[1], q[2]]
                    }));
                    nrm.extend(fnr.iter().map(|n| math::rotate(m, *n)));
                    idx.extend(fi.iter().map(|i| i + base));
                }
            }
            "TRIANGULATED_FACE" | "TRIANGULATED_SURFACE_SET" => {
                let coords = a.get(1).and_then(V::r).and_then(|c| f.get(c));
                let Some(("COORDINATES_LIST", ca)) = coords else {
                    continue;
                };
                let list: Vec<V3> = ca
                    .get(2)
                    .map_or(&[][..], V::list)
                    .iter()
                    .map(|p| {
                        let p = p.list();
                        [0, 1, 2].map(|k| p.get(k).and_then(V::num).unwrap_or(0.0) as f32)
                    })
                    .collect();
                let (pn, tr) = if name == "TRIANGULATED_FACE" {
                    (a.get(5), a.get(6))
                } else {
                    (a.get(4), a.get(5))
                };
                let pn: Vec<usize> = pn
                    .map_or(&[][..], V::list)
                    .iter()
                    .filter_map(|v| v.num())
                    .map(|v| v as usize)
                    .collect();
                let base = pos.len() as u32;
                let mut used: HashMap<usize, u32> = HashMap::new();
                for t in tr.map_or(&[][..], V::list) {
                    let t = t.list();
                    if t.len() != 3 {
                        continue;
                    }
                    for k in t {
                        let Some(i) = k.num().map(|v| v as usize) else {
                            continue;
                        };
                        let c = if pn.is_empty() {
                            i
                        } else {
                            pn.get(i.wrapping_sub(1)).copied().unwrap_or(0)
                        };
                        let Some(p) = list.get(c.wrapping_sub(1)) else {
                            continue;
                        };
                        let n = used.len() as u32;
                        let v = *used.entry(c).or_insert_with(|| {
                            pos.push(*p);
                            nrm.push([0.0; 3]);
                            base + n
                        });
                        idx.push(v);
                    }
                }
                idx.truncate(idx.len() / 3 * 3);
            }
            _ => {}
        }
    }
    if idx.is_empty() {
        return Err(LoadError("no faces found in the STEP file".into()));
    }
    let mut notes = Vec::new();
    if flat_fallback > 0 {
        notes.push(format!(
            "{flat_fallback} faces on surfaces that can't be read yet were filled flat"
        ));
    }
    if failed > 0 {
        notes.push(format!("{failed} faces couldn't be triangulated"));
    }
    // Where a surface gave no normal, the triangles' own.
    if nrm.contains(&[0.0; 3]) {
        let computed = super::scene::vertex_normals(&pos, &idx);
        for (n, c) in nrm.iter_mut().zip(computed) {
            if *n == [0.0; 3] {
                *n = c;
            }
        }
    }
    Ok(Loaded {
        items: vec![Item::Mesh(Mesh::with_normals(pos, nrm, idx))],
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n";

    #[test]
    fn a_faceted_tetrahedron() {
        let s = format!(
            "{HEAD}#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=CARTESIAN_POINT('',(1.,0.,0.));\n#3=CARTESIAN_POINT('',(0.,1.,0.));\n#4=CARTESIAN_POINT('',(0.,0.,1.));\n\
             #5=POLY_LOOP('',(#1,#3,#2));#6=FACE_OUTER_BOUND('',#5,.T.);#7=FACE('',(#6));\n\
             #8=POLY_LOOP('',(#1,#2,#4));#9=FACE_OUTER_BOUND('',#8,.T.);#10=FACE('',(#9));\n\
             #11=POLY_LOOP('',(#2,#3,#4));#12=FACE_OUTER_BOUND('',#11,.T.);#13=FACE('',(#12));\n\
             #14=POLY_LOOP('',(#3,#1,#4));#15=FACE_OUTER_BOUND('',#14,.T.);#16=FACE('',(#15));\n\
             /* a comment; with a semicolon */ #17=CLOSED_SHELL('it''s',(#7,#10,#13,#16));\nENDSEC;\nEND-ISO-10303-21;\n"
        );
        let l = load(s.as_bytes()).unwrap();
        assert_eq!(l.items[0].count(), 4);
    }

    #[test]
    fn a_cylinder_with_circles() {
        // A cylinder r 1, z 0..2: its side (two circles, a seam) and two discs.
        let s = format!(
            "{HEAD}#1=CARTESIAN_POINT('',(0.,0.,0.));#2=DIRECTION('',(0.,0.,1.));#3=DIRECTION('',(1.,0.,0.));\n\
             #4=AXIS2_PLACEMENT_3D('',#1,#2,#3);#5=CYLINDRICAL_SURFACE('',#4,1.);\n\
             #6=CARTESIAN_POINT('',(1.,0.,0.));#7=CARTESIAN_POINT('',(1.,0.,2.));#8=VERTEX_POINT('',#6);#9=VERTEX_POINT('',#7);\n\
             #10=CIRCLE('',#4,1.);#11=CARTESIAN_POINT('',(0.,0.,2.));#12=AXIS2_PLACEMENT_3D('',#11,#2,#3);#13=CIRCLE('',#12,1.);\n\
             #14=EDGE_CURVE('',#8,#8,#10,.T.);#15=EDGE_CURVE('',#9,#9,#13,.T.);\n\
             #16=VECTOR('',#2,2.);#17=LINE('',#6,#16);#18=EDGE_CURVE('',#8,#9,#17,.T.);\n\
             #19=ORIENTED_EDGE('',*,*,#14,.T.);#20=ORIENTED_EDGE('',*,*,#18,.T.);#21=ORIENTED_EDGE('',*,*,#15,.F.);#22=ORIENTED_EDGE('',*,*,#18,.F.);\n\
             #23=EDGE_LOOP('',(#19,#20,#21,#22));#24=FACE_OUTER_BOUND('',#23,.T.);#25=ADVANCED_FACE('',(#24),#5,.T.);\n\
             #26=PLANE('',#4);#27=EDGE_LOOP('',(#19));#28=FACE_OUTER_BOUND('',#27,.T.);#29=ADVANCED_FACE('',(#28),#26,.F.);\n\
             #30=PLANE('',#12);#31=ORIENTED_EDGE('',*,*,#15,.T.);#32=EDGE_LOOP('',(#31));#33=FACE_OUTER_BOUND('',#32,.T.);#34=ADVANCED_FACE('',(#33),#30,.T.);\n\
             ENDSEC;\n"
        );
        let l = load(s.as_bytes()).unwrap();
        assert!(l.notes.is_empty(), "{:?}", l.notes);
        let Item::Mesh(m) = &l.items[0] else { panic!() };
        let b = m.bounds();
        assert!(
            (b.max[0] - 1.0).abs() < 1e-3
                && (b.min[1] + 1.0).abs() < 1e-2
                && (b.max[2] - 2.0).abs() < 1e-5,
            "{b:?}"
        );
        // Every point on the side is on the cylinder or a disc.
        assert!(m.positions.iter().all(|p| {
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
            (r - 1.0).abs() < 2e-3 || p[2].abs() < 1e-5 || (p[2] - 2.0).abs() < 1e-5
        }));
        // The discs are about π each, the side 4π: the total area is about 6π.
        let area: f32 = m
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let p = |k: usize| m.positions[t[k] as usize];
                math::length(math::cross(math::sub(p(1), p(0)), math::sub(p(2), p(0)))) / 2.0
            })
            .sum();
        assert!((area - 6.0 * std::f32::consts::PI).abs() < 0.1, "{area}");
    }

    #[test]
    fn a_square_with_a_hole() {
        let lp = |v: &[[f64; 2]]| v.to_vec();
        let t = earcut(&[
            lp(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]),
            lp(&[[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0]]),
        ])
        .unwrap();
        let pts: Vec<[f64; 2]> = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [3.0, 3.0],
            [3.0, 1.0],
        ]
        .to_vec();
        let area: f64 = t
            .iter()
            .map(|t| {
                let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
            })
            .sum();
        assert!((area - 12.0).abs() < 1e-9, "{area}");
    }

    #[test]
    fn a_bspline_curve() {
        // A quadratic Bézier as a B-spline: halfway is (1, 1).
        let c = NurbsCurve {
            deg: 2,
            ctrl: vec![[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [2.0, 0.0, 0.0]],
            w: vec![1.0; 3],
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        };
        let m = c.at(0.5);
        assert!((m[0] - 1.0).abs() < 1e-6 && (m[1] - 1.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod files {
    /// `PEROX_STEP_FILES=a.stp:b.stp cargo test -p perox-ui --release step_files -- --nocapture`
    #[test]
    fn step_files() {
        let Some(list) = std::env::var_os("PEROX_STEP_FILES") else {
            return;
        };
        for p in std::env::split_paths(&list) {
            let t = std::time::Instant::now();
            let bytes = std::fs::read(&p).unwrap();
            match super::load(&bytes) {
                Ok(l) => {
                    let b = l.items[0].bounds();
                    println!(
                        "{}: {} triangles in {:.0} ms, {:?} … {:?}, notes {:?}",
                        p.display(),
                        l.items[0].count(),
                        t.elapsed().as_secs_f64() * 1000.0,
                        b.min,
                        b.max,
                        l.notes
                    );
                }
                Err(e) => println!("{}: {e}", p.display()),
            }
        }
    }
}
