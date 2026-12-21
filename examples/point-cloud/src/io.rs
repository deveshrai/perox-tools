//! Point cloud files: PLY, XYZ / TXT / CSV / PTS and OBJ (through perox_ui's readers),
//! PCD (text and binary) and LAS (uncompressed; LAZ isn't read).

use std::path::Path;

use perox_ui::view3d::Item;

use crate::cloud::Cloud;

pub fn load(path: &Path) -> Result<Cloud, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pcd" => pcd(&bytes),
        "las" => las(&bytes),
        "laz" => Err("LAZ files are compressed: save it as LAS (uncompressed) first".into()),
        _ => {
            let l = perox_ui::view3d::load_bytes(&bytes, &ext).map_err(|e| e.to_string())?;
            let mut c = Cloud::default();
            for item in l.items {
                match item {
                    Item::Points(p) => {
                        let coloured = p.colors.len() == p.positions.len();
                        c.pos.extend(p.positions);
                        if coloured {
                            c.col.extend(p.colors);
                        }
                    }
                    // A mesh's corners are points too.
                    Item::Mesh(m) => c.pos.extend(m.positions),
                    Item::Lines(_) => {}
                }
            }
            if c.col.len() != c.pos.len() {
                c.col.clear();
            }
            if c.is_empty() {
                return Err("no points in the file".into());
            }
            Ok(c)
        }
    }
}

/// PCD: a text header (FIELDS, SIZE, TYPE, COUNT, POINTS, DATA), then text or binary rows.
pub fn pcd(bytes: &[u8]) -> Result<Cloud, String> {
    let mut fields: Vec<String> = Vec::new();
    let mut size: Vec<usize> = Vec::new();
    let mut ty: Vec<char> = Vec::new();
    let mut count: Vec<usize> = Vec::new();
    let mut points = 0usize;
    let mut data = String::new();
    let mut at = 0;
    while at < bytes.len() {
        let end = bytes[at..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |e| at + e);
        let line = String::from_utf8_lossy(&bytes[at..end]).trim().to_owned();
        at = end + 1;
        let mut w = line.split_whitespace();
        match w.next() {
            Some("FIELDS") => fields = w.map(str::to_owned).collect(),
            Some("SIZE") => size = w.filter_map(|s| s.parse().ok()).collect(),
            Some("TYPE") => ty = w.filter_map(|s| s.chars().next()).collect(),
            Some("COUNT") => count = w.filter_map(|s| s.parse().ok()).collect(),
            Some("POINTS") => points = w.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            Some("DATA") => {
                data = w.next().unwrap_or("").to_owned();
                break;
            }
            _ => {}
        }
    }
    if count.len() != fields.len() {
        count = vec![1; fields.len()];
    }
    let find = |n: &str| fields.iter().position(|f| f == n);
    let (Some(x), Some(y), Some(z)) = (find("x"), find("y"), find("z")) else {
        return Err("the PCD file has no x y z".into());
    };
    let rgb = find("rgb").or_else(|| find("rgba"));
    let colour = |bits: u32| [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8, 255];
    let mut c = Cloud::default();
    match data.as_str() {
        "ascii" => {
            let text = String::from_utf8_lossy(&bytes[at.min(bytes.len())..]);
            for line in text.lines() {
                let v: Vec<&str> = line.split_whitespace().collect();
                if v.len() < fields.len() {
                    continue;
                }
                let f = |k: usize| v[k].parse::<f32>().unwrap_or(f32::NAN);
                let p = [f(x), f(y), f(z)];
                if p.iter().all(|v| v.is_finite()) {
                    c.pos.push(p);
                    if let Some(k) = rgb {
                        // Packed in a float (TYPE F) or written as an integer.
                        let bits = if ty.get(k) == Some(&'F') {
                            v[k].parse::<f32>().map_or(0, f32::to_bits)
                        } else {
                            v[k].parse::<u32>().unwrap_or(0)
                        };
                        c.col.push(colour(bits));
                    }
                }
            }
        }
        "binary" => {
            if size.len() != fields.len() || ty.len() != fields.len() {
                return Err("the PCD header is incomplete".into());
            }
            let offs: Vec<usize> = (0..fields.len())
                .scan(0, |o, k| {
                    let here = *o;
                    *o += size[k] * count[k];
                    Some(here)
                })
                .collect();
            let row: usize = (0..fields.len()).map(|k| size[k] * count[k]).sum();
            let read = |r: &[u8], k: usize| -> f32 {
                let o = offs[k];
                match (ty[k], size[k]) {
                    ('F', 4) => f32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]),
                    ('F', 8) => f64::from_le_bytes(std::array::from_fn(|i| r[o + i])) as f32,
                    ('I', 4) => i32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]) as f32,
                    ('U', 4) => u32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]) as f32,
                    ('I', 2) => f32::from(i16::from_le_bytes([r[o], r[o + 1]])),
                    ('U', 2) => f32::from(u16::from_le_bytes([r[o], r[o + 1]])),
                    _ => f32::NAN,
                }
            };
            for r in bytes[at.min(bytes.len())..]
                .chunks_exact(row.max(1))
                .take(points.max(1) * 4)
            {
                let p = [read(r, x), read(r, y), read(r, z)];
                if p.iter().all(|v| v.is_finite()) {
                    c.pos.push(p);
                    if let Some(k) = rgb {
                        let o = offs[k];
                        c.col.push(colour(u32::from_le_bytes([
                            r[o],
                            r[o + 1],
                            r[o + 2],
                            r[o + 3],
                        ])));
                    }
                }
            }
        }
        other => {
            return Err(format!(
                "PCD data `{other}` isn't read (ascii and binary are)"
            ));
        }
    }
    if c.is_empty() {
        return Err("no points in the PCD file".into());
    }
    Ok(c)
}

/// LAS 1.0–1.4, point formats 0–10 (colours from formats 2, 3, 5, 7, 8, 10), shifted so
/// the cloud starts near the origin (survey coordinates are large numbers).
pub fn las(b: &[u8]) -> Result<Cloud, String> {
    if b.len() < 227 || &b[0..4] != b"LASF" {
        return Err("not a LAS file".into());
    }
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let f64_at = |o: usize| f64::from_le_bytes(std::array::from_fn(|i| b[o + i]));
    let minor = b[25];
    let offset = u32_at(96) as usize;
    let format = b[104] & 0x3f;
    if b[104] & 0x80 != 0 {
        return Err("this LAS file's points are compressed (LAZ)".into());
    }
    let len = u16_at(105) as usize;
    let mut n = u32_at(107) as u64;
    if minor >= 4 && b.len() >= 255 {
        n = n.max(u64::from_le_bytes(std::array::from_fn(|i| b[247 + i])));
    }
    let scale = [f64_at(131), f64_at(139), f64_at(147)];
    let off = [f64_at(155), f64_at(163), f64_at(171)];
    let min = [f64_at(187), f64_at(203), f64_at(219)];
    let colour_at = match format {
        2 => Some(20),
        3 | 5 => Some(28),
        7 | 8 | 10 => Some(30),
        _ => None,
    };
    let mut c = Cloud::default();
    let mut raw: Vec<[u16; 3]> = Vec::new();
    for k in 0..n as usize {
        let o = offset + k * len;
        if o + len > b.len() || len < 12 {
            break;
        }
        let i32_at = |o: usize| f64::from(i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
        c.pos.push(std::array::from_fn(|d| {
            ((i32_at(o + 4 * d) * scale[d] + off[d]) - min[d]) as f32
        }));
        if let Some(co) = colour_at.filter(|co| co + 6 <= len) {
            raw.push([u16_at(o + co), u16_at(o + co + 2), u16_at(o + co + 4)]);
        }
    }
    // Colours are 16-bit in most files (8-bit values scaled up), plain 8-bit in some.
    let wide = raw.iter().flatten().any(|v| *v > 255);
    c.col = raw
        .into_iter()
        .map(|[r, g, bl]| {
            if wide {
                [(r >> 8) as u8, (g >> 8) as u8, (bl >> 8) as u8, 255]
            } else {
                [r as u8, g as u8, bl as u8, 255]
            }
        })
        .collect();
    if c.is_empty() {
        return Err("no points in the LAS file".into());
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcd_text_and_binary() {
        let t = b"# .PCD v0.7\nFIELDS x y z rgb\nSIZE 4 4 4 4\nTYPE F F F U\nCOUNT 1 1 1 1\nWIDTH 2\nHEIGHT 1\nPOINTS 2\nDATA ascii\n0 0 0 16711680\n1 2 3 65280\n";
        let c = pcd(t).unwrap();
        assert_eq!(c.pos[1], [1.0, 2.0, 3.0]);
        assert_eq!(c.col[0], [255, 0, 0, 255]);
        let mut b =
            b"FIELDS x y z\nSIZE 4 4 4\nTYPE F F F\nCOUNT 1 1 1\nPOINTS 1\nDATA binary\n".to_vec();
        for v in [1.5f32, 2.5, 3.5] {
            b.extend(v.to_le_bytes());
        }
        assert_eq!(pcd(&b).unwrap().pos, vec![[1.5, 2.5, 3.5]]);
    }

    #[test]
    fn las_format_2() {
        let mut h = vec![0u8; 227];
        h[0..4].copy_from_slice(b"LASF");
        h[24] = 1;
        h[25] = 2;
        h[96..100].copy_from_slice(&227u32.to_le_bytes());
        h[104] = 2;
        h[105..107].copy_from_slice(&26u16.to_le_bytes());
        h[107..111].copy_from_slice(&1u32.to_le_bytes());
        for (k, s) in [131, 139, 147].iter().enumerate() {
            h[*s..s + 8].copy_from_slice(&0.01f64.to_le_bytes());
            let _ = k;
        }
        let mut p = vec![0u8; 26];
        p[0..4].copy_from_slice(&100i32.to_le_bytes());
        p[4..8].copy_from_slice(&200i32.to_le_bytes());
        p[8..12].copy_from_slice(&300i32.to_le_bytes());
        p[20..22].copy_from_slice(&(255u16 * 256).to_le_bytes());
        h.extend(p);
        let c = las(&h).unwrap();
        assert_eq!(c.pos, vec![[1.0, 2.0, 3.0]]);
        assert_eq!(c.col[0], [255, 0, 0, 255]);
    }
}
