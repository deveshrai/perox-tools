//! Reading and writing 3D files: STL (binary and text), OBJ, PLY (text and binary), XYZ
//! point lists (`.xyz`, `.txt`, `.csv`, `.pts`) and STEP (see `step.rs`).

use std::path::Path;

use super::math::V3;
use super::scene::{Item, Lines, Mesh, Points, Rgba};

#[derive(Debug, Clone, PartialEq)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

fn err<T>(m: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError(m.into()))
}

/// What a file held: usually one item; OBJ files can have both faces and lines. `notes`
/// says what was skipped, if anything.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub items: Vec<Item>,
    pub notes: Vec<String>,
}

/// Reads a file, by its extension.
pub fn load(path: &Path) -> Result<Loaded, LoadError> {
    let bytes = std::fs::read(path).map_err(|e| LoadError(format!("{}: {e}", path.display())))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    load_bytes(&bytes, &ext)
}

/// Reads a file's bytes; `ext` is its kind (`stl`, `obj`, `ply`, `xyz`, `step`, …).
pub fn load_bytes(bytes: &[u8], ext: &str) -> Result<Loaded, LoadError> {
    let one = |i: Item| Loaded {
        items: vec![i],
        notes: Vec::new(),
    };
    match ext {
        "stl" => Ok(one(stl(bytes)?.into())),
        "obj" => obj(bytes),
        "ply" => Ok(one(ply(bytes)?)),
        "xyz" | "txt" | "csv" | "pts" | "asc" => Ok(one(xyz(bytes)?.into())),
        "step" | "stp" => super::step::load(bytes),
        other => err(format!(
            "can't read .{other} files (STL, OBJ, PLY, XYZ and STEP can be read)"
        )),
    }
}

// ---- STL ----

pub fn stl(bytes: &[u8]) -> Result<Mesh, LoadError> {
    // Binary: an 80-byte header, a count, 50 bytes a triangle. Some binary files start
    // "solid" too, so the size decides.
    if bytes.len() >= 84 {
        let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        if 84 + n * 50 == bytes.len() {
            let mut pos = Vec::with_capacity(n * 3);
            for t in 0..n {
                let o = 84 + t * 50 + 12;
                for k in 0..3 {
                    let f = |i: usize| {
                        let b = o + k * 12 + i * 4;
                        f32::from_le_bytes([bytes[b], bytes[b + 1], bytes[b + 2], bytes[b + 3]])
                    };
                    pos.push([f(0), f(1), f(2)]);
                }
            }
            return Ok(Mesh::from_triangles(pos));
        }
    }
    let text = String::from_utf8_lossy(bytes);
    if !text.trim_start().starts_with("solid") {
        return err("not an STL file");
    }
    let mut pos = Vec::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        if w.next() == Some("vertex") {
            let v: Vec<f32> = w.filter_map(|s| s.parse().ok()).collect();
            if v.len() == 3 {
                pos.push([v[0], v[1], v[2]]);
            }
        }
    }
    pos.truncate(pos.len() / 3 * 3);
    if pos.is_empty() {
        return err("the STL file has no triangles");
    }
    Ok(Mesh::from_triangles(pos))
}

/// Binary STL.
pub fn write_stl(m: &Mesh) -> Vec<u8> {
    let tris = m.indices.len() / 3;
    let mut out = Vec::with_capacity(84 + tris * 50);
    let mut header = b"PeroxIDE".to_vec();
    header.resize(80, b' ');
    out.extend(header);
    out.extend((tris as u32).to_le_bytes());
    for t in m.indices.as_chunks::<3>().0 {
        let p = |k: usize| m.positions[t[k] as usize];
        let n = super::math::normalize(super::math::cross(
            super::math::sub(p(1), p(0)),
            super::math::sub(p(2), p(0)),
        ));
        for v in [n, p(0), p(1), p(2)] {
            for x in v {
                out.extend(x.to_le_bytes());
            }
        }
        out.extend([0, 0]);
    }
    out
}

// ---- OBJ ----

pub fn obj(bytes: &[u8]) -> Result<Loaded, LoadError> {
    let text = String::from_utf8_lossy(bytes);
    let mut v: Vec<V3> = Vec::new();
    let mut vc: Vec<Rgba> = Vec::new();
    let mut vn: Vec<V3> = Vec::new();
    // Corners: (position, normal) indices.
    let mut corners: Vec<(usize, Option<usize>)> = Vec::new();
    let mut lines: Vec<V3> = Vec::new();
    let resolve = |s: &str, n: usize| -> Option<usize> {
        let i: i64 = s.parse().ok()?;
        let k = if i < 0 { n as i64 + i } else { i - 1 };
        (0..n as i64).contains(&k).then_some(k as usize)
    };
    for line in text.lines() {
        let mut w = line.split_whitespace();
        match w.next() {
            Some("v") => {
                let f: Vec<f32> = w.filter_map(|s| s.parse().ok()).collect();
                if f.len() >= 3 {
                    v.push([f[0], f[1], f[2]]);
                    if f.len() >= 6 {
                        let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
                        vc.push([c(f[3]), c(f[4]), c(f[5]), 255]);
                    }
                }
            }
            Some("vn") => {
                let f: Vec<f32> = w.filter_map(|s| s.parse().ok()).collect();
                if f.len() >= 3 {
                    vn.push([f[0], f[1], f[2]]);
                }
            }
            Some("f") => {
                let face: Vec<(usize, Option<usize>)> = w
                    .filter_map(|c| {
                        let mut parts = c.split('/');
                        let p = resolve(parts.next()?, v.len())?;
                        let n = parts.nth(1).and_then(|s| resolve(s, vn.len()));
                        Some((p, n))
                    })
                    .collect();
                // A fan.
                for k in 1..face.len().saturating_sub(1) {
                    corners.extend([face[0], face[k], face[k + 1]]);
                }
            }
            Some("l") => {
                let ids: Vec<usize> = w
                    .filter_map(|c| resolve(c.split('/').next()?, v.len()))
                    .collect();
                for p in ids.windows(2) {
                    lines.extend([v[p[0]], v[p[1]]]);
                }
            }
            _ => {}
        }
    }
    let mut items = Vec::new();
    let colored = vc.len() == v.len() && !vc.is_empty();
    if !corners.is_empty() {
        let mesh = if corners.iter().all(|c| c.1.is_some()) {
            let positions = corners.iter().map(|c| v[c.0]).collect();
            let normals = corners
                .iter()
                .map(|c| super::math::normalize(vn[c.1.unwrap_or(0)]))
                .collect();
            let mut m = Mesh::with_normals(positions, normals, (0..corners.len() as u32).collect());
            if colored {
                m.colors = corners.iter().map(|c| vc[c.0]).collect();
            }
            m
        } else {
            let idx: Vec<u32> = corners.iter().map(|c| c.0 as u32).collect();
            let mut m = Mesh::new(v.clone(), idx);
            if colored {
                // Smoothing may have split vertices: colour by the nearest original.
                let lookup = nearest_color(&v, &vc);
                m.colors = m.positions.iter().map(|p| lookup(*p)).collect();
            }
            m
        };
        items.push(Item::Mesh(mesh));
    }
    if !lines.is_empty() {
        items.push(Item::Lines(Lines::new(lines)));
    }
    if items.is_empty() && !v.is_empty() {
        let mut p = Points::new(v);
        if colored {
            p.colors = vc;
        }
        items.push(Item::Points(p));
    }
    if items.is_empty() {
        return err("the OBJ file has nothing to show");
    }
    Ok(Loaded {
        items,
        notes: Vec::new(),
    })
}

fn nearest_color(v: &[V3], c: &[Rgba]) -> impl Fn(V3) -> Rgba + use<> {
    let map: std::collections::HashMap<[u32; 3], Rgba> = v
        .iter()
        .zip(c)
        .map(|(p, c)| ([p[0].to_bits(), p[1].to_bits(), p[2].to_bits()], *c))
        .collect();
    move |p| {
        map.get(&[p[0].to_bits(), p[1].to_bits(), p[2].to_bits()])
            .copied()
            .unwrap_or(super::scene::DEFAULT_MESH)
    }
}

/// OBJ text: vertices and faces (and vertex colours, if any).
pub fn write_obj(m: &Mesh) -> String {
    let mut s = String::from("# PeroxIDE\n");
    for (i, p) in m.positions.iter().enumerate() {
        match m.colors.get(i) {
            Some(c) => s.push_str(&format!(
                "v {} {} {} {:.4} {:.4} {:.4}\n",
                p[0],
                p[1],
                p[2],
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0
            )),
            None => s.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2])),
        }
    }
    for n in &m.normals {
        s.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n[0], n[1], n[2]));
    }
    let with_n = m.normals.len() == m.positions.len();
    for t in m.indices.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] + 1, t[1] + 1, t[2] + 1);
        if with_n {
            s.push_str(&format!("f {a}//{a} {b}//{b} {c}//{c}\n"));
        } else {
            s.push_str(&format!("f {a} {b} {c}\n"));
        }
    }
    s
}

// ---- PLY ----

#[derive(Debug, Clone, Copy, PartialEq)]
enum Ty {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Ty {
    fn parse(s: &str) -> Option<Ty> {
        Some(match s {
            "char" | "int8" => Ty::I8,
            "uchar" | "uint8" => Ty::U8,
            "short" | "int16" => Ty::I16,
            "ushort" | "uint16" => Ty::U16,
            "int" | "int32" => Ty::I32,
            "uint" | "uint32" => Ty::U32,
            "float" | "float32" => Ty::F32,
            "double" | "float64" => Ty::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Ty::I8 | Ty::U8 => 1,
            Ty::I16 | Ty::U16 => 2,
            Ty::I32 | Ty::U32 | Ty::F32 => 4,
            Ty::F64 => 8,
        }
    }
}

#[derive(Debug, Clone)]
struct Prop {
    name: String,
    ty: Ty,
    /// A list: the count's type.
    list: Option<Ty>,
}

#[derive(Debug, Clone)]
struct Element {
    name: String,
    count: usize,
    props: Vec<Prop>,
}

/// Reads values one by one, from text or binary.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    format: u8, // 0 text, 1 little-endian, 2 big-endian
}

impl Reader<'_> {
    fn text_token(&mut self) -> Option<&str> {
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
        let start = self.at;
        while self.at < self.bytes.len() && !self.bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()
            .filter(|s| !s.is_empty())
    }

    fn value(&mut self, ty: Ty) -> Option<f64> {
        if self.format == 0 {
            return self.text_token()?.parse().ok();
        }
        let n = ty.size();
        let b = self.bytes.get(self.at..self.at + n)?;
        self.at += n;
        let mut a = [0u8; 8];
        a[..n].copy_from_slice(b);
        if self.format == 2 {
            a[..n].reverse();
        }
        Some(match ty {
            Ty::I8 => f64::from(a[0] as i8),
            Ty::U8 => f64::from(a[0]),
            Ty::I16 => f64::from(i16::from_le_bytes([a[0], a[1]])),
            Ty::U16 => f64::from(u16::from_le_bytes([a[0], a[1]])),
            Ty::I32 => f64::from(i32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Ty::U32 => f64::from(u32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Ty::F32 => f64::from(f32::from_le_bytes([a[0], a[1], a[2], a[3]])),
            Ty::F64 => f64::from_le_bytes(a),
        })
    }
}

/// A PLY file: a mesh if it has faces, else points. Colours and normals are kept.
pub fn ply(bytes: &[u8]) -> Result<Item, LoadError> {
    let end = find(bytes, b"end_header").ok_or(LoadError("not a PLY file".into()))?;
    let header = String::from_utf8_lossy(&bytes[..end]);
    if !header.starts_with("ply") {
        return err("not a PLY file");
    }
    let mut body = end + "end_header".len();
    // The line ends after end_header.
    while body < bytes.len() && bytes[body] != b'\n' {
        body += 1;
    }
    body += 1;
    let mut format = 0;
    let mut elements: Vec<Element> = Vec::new();
    for line in header.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            ["format", "ascii", ..] => format = 0,
            ["format", "binary_little_endian", ..] => format = 1,
            ["format", "binary_big_endian", ..] => format = 2,
            ["element", name, count] => elements.push(Element {
                name: (*name).to_owned(),
                count: count.parse().unwrap_or(0),
                props: Vec::new(),
            }),
            ["property", "list", ct, ty, name] => {
                if let (Some(e), Some(ct), Some(ty)) =
                    (elements.last_mut(), Ty::parse(ct), Ty::parse(ty))
                {
                    e.props.push(Prop {
                        name: (*name).to_owned(),
                        ty,
                        list: Some(ct),
                    });
                }
            }
            ["property", ty, name] => {
                if let (Some(e), Some(ty)) = (elements.last_mut(), Ty::parse(ty)) {
                    e.props.push(Prop {
                        name: (*name).to_owned(),
                        ty,
                        list: None,
                    });
                }
            }
            _ => {}
        }
    }
    let mut r = Reader {
        bytes,
        at: body,
        format,
    };
    let mut pos: Vec<V3> = Vec::new();
    let mut nrm: Vec<V3> = Vec::new();
    let mut col: Vec<Rgba> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for e in &elements {
        let find = |n: &[&str]| e.props.iter().position(|p| n.contains(&p.name.as_str()));
        let (x, y, z) = (find(&["x"]), find(&["y"]), find(&["z"]));
        let (nx, ny, nz) = (find(&["nx"]), find(&["ny"]), find(&["nz"]));
        let (cr, cg, cb) = (
            find(&["red", "r", "diffuse_red"]),
            find(&["green", "g", "diffuse_green"]),
            find(&["blue", "b", "diffuse_blue"]),
        );
        let faces = find(&["vertex_indices", "vertex_index"]);
        let mut vals = vec![0f64; e.props.len()];
        for _ in 0..e.count {
            let mut face: Vec<u32> = Vec::new();
            for (k, p) in e.props.iter().enumerate() {
                if let Some(ct) = p.list {
                    let n = r
                        .value(ct)
                        .ok_or(LoadError("the PLY file ends early".into()))?
                        as usize;
                    for _ in 0..n {
                        let v = r
                            .value(p.ty)
                            .ok_or(LoadError("the PLY file ends early".into()))?;
                        if Some(k) == faces {
                            face.push(v as u32);
                        }
                    }
                } else {
                    vals[k] = r
                        .value(p.ty)
                        .ok_or(LoadError("the PLY file ends early".into()))?;
                }
            }
            if e.name == "vertex" {
                if let (Some(x), Some(y), Some(z)) = (x, y, z) {
                    pos.push([vals[x] as f32, vals[y] as f32, vals[z] as f32]);
                }
                if let (Some(a), Some(b), Some(c)) = (nx, ny, nz) {
                    nrm.push([vals[a] as f32, vals[b] as f32, vals[c] as f32]);
                }
                if let (Some(a), Some(b), Some(c)) = (cr, cg, cb) {
                    let float = e.props[a].ty == Ty::F32 || e.props[a].ty == Ty::F64;
                    let ch = |v: f64| {
                        if float {
                            (v.clamp(0.0, 1.0) * 255.0).round() as u8
                        } else {
                            v.clamp(0.0, 255.0) as u8
                        }
                    };
                    col.push([ch(vals[a]), ch(vals[b]), ch(vals[c]), 255]);
                }
            } else if e.name == "face" {
                for k in 1..face.len().saturating_sub(1) {
                    idx.extend([face[0], face[k], face[k + 1]]);
                }
            }
        }
    }
    if pos.is_empty() {
        return err("the PLY file has no vertices");
    }
    let n = pos.len() as u32;
    idx.truncate(idx.len() / 3 * 3);
    if idx.iter().any(|i| *i >= n) {
        return err("the PLY file's faces point past its vertices");
    }
    if idx.is_empty() {
        let mut p = Points::new(pos);
        if col.len() == p.positions.len() {
            p.colors = col;
        }
        return Ok(Item::Points(p));
    }
    let mut m = if nrm.len() == pos.len() {
        Mesh::with_normals(
            pos,
            nrm.into_iter().map(super::math::normalize).collect(),
            idx,
        )
    } else {
        let colours = (col.len() == pos.len()).then(|| nearest_color(&pos, &col));
        let mut m = Mesh::new(pos, idx);
        if let Some(c) = colours {
            m.colors = m.positions.iter().map(|p| c(*p)).collect();
        }
        m
    };
    if m.colors.is_empty() && col.len() == m.positions.len() {
        m.colors = col;
    }
    Ok(Item::Mesh(m))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len())
        .take(1 << 16)
        .position(|w| w == needle)
}

/// Binary PLY: points (with colours) or a mesh.
pub fn write_ply(item: &Item) -> Vec<u8> {
    let (pos, colors, idx): (&[V3], &[Rgba], &[u32]) = match item {
        Item::Mesh(m) => (&m.positions, &m.colors, &m.indices),
        Item::Points(p) => (&p.positions, &p.colors, &[]),
        Item::Lines(l) => (&l.positions, &l.colors, &[]),
    };
    let colored = colors.len() == pos.len() && !pos.is_empty();
    let mut h = format!(
        "ply\nformat binary_little_endian 1.0\ncomment PeroxIDE\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\n",
        pos.len()
    );
    if colored {
        h.push_str("property uchar red\nproperty uchar green\nproperty uchar blue\n");
    }
    if !idx.is_empty() {
        h.push_str(&format!(
            "element face {}\nproperty list uchar int vertex_indices\n",
            idx.len() / 3
        ));
    }
    h.push_str("end_header\n");
    let mut out = h.into_bytes();
    for (i, p) in pos.iter().enumerate() {
        for x in p {
            out.extend(x.to_le_bytes());
        }
        if colored {
            out.extend(&colors[i][..3]);
        }
    }
    for t in idx.as_chunks::<3>().0 {
        out.push(3);
        for i in t {
            out.extend((*i as i32).to_le_bytes());
        }
    }
    out
}

// ---- XYZ ----

/// Points, a line each: x y z, then optionally r g b (0–255 or 0–1). Spaces, commas,
/// semicolons or tabs between; lines that don't start with numbers are skipped.
pub fn xyz(bytes: &[u8]) -> Result<Points, LoadError> {
    let text = String::from_utf8_lossy(bytes);
    let mut pos = Vec::new();
    let mut col: Vec<[f32; 3]> = Vec::new();
    let mut with_colour = true;
    for line in text.lines() {
        let f: Vec<f32> = line
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|s| !s.is_empty())
            .map_while(|s| s.parse().ok())
            .collect();
        if f.len() < 3 {
            continue;
        }
        pos.push([f[0], f[1], f[2]]);
        // x y z r g b, or x y z intensity r g b (as in .pts).
        let c = match f.len() {
            6 => Some([f[3], f[4], f[5]]),
            n if n >= 7 => Some([f[n - 3], f[n - 2], f[n - 1]]),
            _ => None,
        };
        match c {
            Some(c) if with_colour => col.push(c),
            _ => with_colour = false,
        }
    }
    if pos.is_empty() {
        return err("no points found (each line: x y z, optionally r g b)");
    }
    let mut p = Points::new(pos);
    if with_colour && col.len() == p.positions.len() {
        let unit = col.iter().all(|c| c.iter().all(|v| *v <= 1.0));
        let ch = |v: f32| {
            if unit {
                (v * 255.0).round() as u8
            } else {
                v.clamp(0.0, 255.0) as u8
            }
        };
        p.colors = col
            .iter()
            .map(|c| [ch(c[0]), ch(c[1]), ch(c[2]), 255])
            .collect();
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip() {
        let cube = Mesh::cube(2.0);
        let back = stl(&write_stl(&cube)).unwrap();
        assert_eq!(back.indices.len(), 36);
        assert_eq!(back.bounds().max, [1.0; 3]);
        let text = "solid t\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid\n";
        assert_eq!(stl(text.as_bytes()).unwrap().indices.len(), 3);
        let o = obj(write_obj(&cube).as_bytes()).unwrap();
        assert!(matches!(&o.items[0], Item::Mesh(m) if m.indices.len() == 36));
        let quad = obj(b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\nl 1 3\n").unwrap();
        assert_eq!(quad.items.len(), 2);
        let pts = Item::Points(
            Points::new(vec![[0.0; 3], [1.0, 2.0, 3.0]])
                .rgba(vec![[255, 0, 0, 255], [0, 255, 0, 255]]),
        );
        let p = ply(&write_ply(&pts)).unwrap();
        assert!(
            matches!(&p, Item::Points(p) if p.positions[1] == [1.0, 2.0, 3.0] && p.colors[0] == [255, 0, 0, 255])
        );
        let m = ply(&write_ply(&Item::Mesh(cube))).unwrap();
        assert_eq!(m.count(), 12);
        let a = ply(b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n").unwrap();
        assert_eq!(a.count(), 1);
        let x = xyz(b"# scan\nx,y,z,r,g,b\n0,0,0,255,0,0\n1,1,1,0,255,0\n").unwrap();
        assert_eq!(x.positions.len(), 2);
        assert_eq!(x.colors[1], [0, 255, 0, 255]);
        assert!(load_bytes(b"", "dwg").is_err());
    }
}
