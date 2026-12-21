//! Cleaning, normals, and meshes from points.
//!
//! - Thinning: one point per cube of a set size (the average of those in it).
//! - Outliers: points whose mean distance to their k nearest neighbours is more than
//!   `sd` standard deviations above the cloud's.
//! - Normals: the direction of least spread of each point's neighbours (PCA), turned to
//!   agree with their neighbours' along a spanning tree (Hoppe et al. 1992).
//! - Closed surfaces: a signed distance to the points' tangent planes sampled on a grid
//!   near the points, and its zero surface extracted with surface nets; small pieces
//!   (noise) dropped.
//! - Terrain: the mean height of the points over each cell of a grid, small holes filled.
//! - Smoothing: Taubin's λ|μ (smooths without shrinking).

use std::collections::{BinaryHeap, HashMap};

use perox_ui::background::Progress;
use perox_ui::view3d::{Mesh, V3, math};

use crate::cloud::{Cloud, height_colour};
use crate::kdtree::{KdTree, par_map};

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// ---- cleaning ----

/// One point per cube `size` across (their average; the first one's colour).
pub fn thin(c: &Cloud, size: f32) -> Cloud {
    if size <= 0.0 || c.is_empty() {
        return c.clone();
    }
    let key = |p: V3| {
        [
            (p[0] / size).floor() as i64,
            (p[1] / size).floor() as i64,
            (p[2] / size).floor() as i64,
        ]
    };
    let mut cells: HashMap<[i64; 3], (V3, u32, usize)> = HashMap::new();
    let mut order = Vec::new();
    for (i, p) in c.pos.iter().enumerate() {
        let e = cells.entry(key(*p)).or_insert_with(|| {
            order.push(key(*p));
            ([0.0; 3], 0, i)
        });
        e.0 = [e.0[0] + p[0], e.0[1] + p[1], e.0[2] + p[2]];
        e.1 += 1;
    }
    let mut out = Cloud::default();
    let coloured = c.col.len() == c.len();
    for k in order {
        let (s, n, first) = cells[&k];
        out.pos
            .push([s[0] / n as f32, s[1] / n as f32, s[2] / n as f32]);
        if coloured {
            out.col.push(c.col[first]);
        }
    }
    out
}

/// Drops points far from their neighbours. Returns the rest and how many went.
pub fn drop_outliers(c: &Cloud, k: usize, sd: f32) -> (Cloud, usize) {
    if c.len() <= k + 1 {
        return (c.clone(), 0);
    }
    let tree = KdTree::new(&c.pos);
    let mean: Vec<f32> = par_map(c.len(), |i| {
        let n = tree.knn(c.pos[i], k + 1);
        n.iter().skip(1).map(|d| d.0.sqrt()).sum::<f32>() / k as f32
    });
    let m = mean.iter().sum::<f32>() / mean.len() as f32;
    let var = mean.iter().map(|v| (v - m).powi(2)).sum::<f32>() / mean.len() as f32;
    let limit = m + sd * var.sqrt();
    let keep: Vec<usize> = (0..c.len()).filter(|i| mean[*i] <= limit).collect();
    let gone = c.len() - keep.len();
    (c.subset(&keep), gone)
}

// ---- normals ----

/// The unit eigenvector of the smallest eigenvalue of a symmetric 3 × 3 matrix (Jacobi).
fn least_axis(mut a: [[f64; 3]; 3]) -> V3 {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        // The largest off-diagonal element.
        let (p, q, big) = [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .map(|(i, j)| (i, j, a[i][j].abs()))
            .fold((0, 1, 0.0), |m, e| if e.2 > m.2 { e } else { m });
        if big < 1e-15 {
            break;
        }
        let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
        let t = if theta == 0.0 { 1.0 } else { t };
        let (c, s) = (1.0 / (t * t + 1.0).sqrt(), t / (t * t + 1.0).sqrt());
        let (app, aqq, apq) = (a[p][p], a[q][q], a[p][q]);
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let (arp, arq) = (a[r][p], a[r][q]);
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
            let (vrp, vrq) = (v[r][p], v[r][q]);
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }
    let k = (0..3)
        .min_by(|x, y| a[*x][*x].total_cmp(&a[*y][*y]))
        .unwrap_or(2);
    math::normalize([v[0][k] as f32, v[1][k] as f32, v[2][k] as f32])
}

/// Normals for every point, from its `k` neighbours, turned consistently: out of a
/// closed shape, up for terrain.
pub fn normals(c: &mut Cloud, k: usize, p: &Progress) {
    let tree = KdTree::new(&c.pos);
    let neigh: Vec<Vec<u32>> = par_map(c.len(), |i| {
        tree.knn(c.pos[i], k).into_iter().map(|n| n.1).collect()
    });
    p.report(0.15, "Estimating normals");
    let mut nrm: Vec<V3> = par_map(c.len(), |i| {
        let ns = &neigh[i];
        let mean = ns.iter().fold([0.0f64; 3], |a, j| {
            let q = c.pos[*j as usize];
            [
                a[0] + f64::from(q[0]),
                a[1] + f64::from(q[1]),
                a[2] + f64::from(q[2]),
            ]
        });
        let n = ns.len().max(1) as f64;
        let mean = [mean[0] / n, mean[1] / n, mean[2] / n];
        let mut cov = [[0.0f64; 3]; 3];
        for j in ns {
            let q = c.pos[*j as usize];
            let d = [
                f64::from(q[0]) - mean[0],
                f64::from(q[1]) - mean[1],
                f64::from(q[2]) - mean[2],
            ];
            for (r, row) in cov.iter_mut().enumerate() {
                for (s, cell) in row.iter_mut().enumerate() {
                    *cell += d[r] * d[s];
                }
            }
        }
        least_axis(cov)
    });
    p.report(0.3, "Turning the normals the same way");
    // Prim's tree over the neighbour graph, cheapest where normals agree; each normal
    // turned to agree with the one it was reached from.
    let mut seen = vec![false; c.len()];
    let centre = c.bounds().center();
    // Seeds, highest first (each one starts a new piece of the cloud).
    let mut by_height: Vec<usize> = (0..c.len()).collect();
    by_height.sort_by(|a, b| c.pos[*b][2].total_cmp(&c.pos[*a][2]));
    for seed in by_height {
        if seen[seed] {
            continue;
        }
        // Its normal pointing up (or outwards).
        let out = sub(c.pos[seed], centre);
        let want = if dot(nrm[seed], [0.0, 0.0, 1.0]).abs() > 0.3 {
            [0.0, 0.0, 1.0]
        } else {
            out
        };
        if dot(nrm[seed], want) < 0.0 {
            nrm[seed] = math::scale(nrm[seed], -1.0);
        }
        let mut heap = BinaryHeap::new();
        heap.push((std::cmp::Reverse(0u32), seed as u32, seed as u32));
        while let Some((_, i, from)) = heap.pop() {
            let i = i as usize;
            if seen[i] {
                continue;
            }
            seen[i] = true;
            if i as u32 != from && dot(nrm[i], nrm[from as usize]) < 0.0 {
                nrm[i] = math::scale(nrm[i], -1.0);
            }
            for j in &neigh[i] {
                let j = *j as usize;
                if !seen[j] {
                    let w = 1.0 - dot(nrm[i], nrm[j]).abs();
                    heap.push((std::cmp::Reverse((w * 1e6) as u32), j as u32, i as u32));
                }
            }
        }
    }
    c.nrm = nrm;
}

// ---- meshes ----

/// Colours for mesh vertices: the nearest point's, or by height.
fn colour_mesh(m: &mut Mesh, c: &Cloud) {
    if c.col.len() == c.len() {
        let tree = KdTree::new(&c.pos);
        m.colors = par_map(m.positions.len(), |i| {
            c.col[tree.knn(m.positions[i], 1)[0].1 as usize]
        });
    } else {
        let b = c.bounds();
        let h = (b.max[2] - b.min[2]).max(1e-9);
        m.colors = m
            .positions
            .iter()
            .map(|p| height_colour((p[2] - b.min[2]) / h))
            .collect();
    }
}

/// A closed skin over the points (which need normals): `res` cells along the longest
/// side.
pub fn surface(c: &Cloud, res: usize, p: &Progress) -> Mesh {
    let b = c.bounds();
    let size = (0..3)
        .map(|k| b.max[k] - b.min[k])
        .fold(0.0, f32::max)
        .max(1e-9);
    let cell = size / res as f32;
    let o = [
        b.min[0] - 3.0 * cell,
        b.min[1] - 3.0 * cell,
        b.min[2] - 3.0 * cell,
    ];
    let dims: [i64; 3] = std::array::from_fn(|k| ((b.max[k] - b.min[k]) / cell).ceil() as i64 + 7);
    let key = |i: i64, j: i64, k: i64| ((i * dims[1] + j) * dims[2] + k) as u64;
    let at = |i: i64, j: i64, k: i64| {
        [
            o[0] + i as f32 * cell,
            o[1] + j as f32 * cell,
            o[2] + k as f32 * cell,
        ]
    };
    // The grid points near the data.
    p.report(0.4, "Finding the grid near the points");
    let mut near: Vec<u64> = Vec::new();
    {
        let mut mark = std::collections::HashSet::new();
        for q in &c.pos {
            let g = [
                ((q[0] - o[0]) / cell).round() as i64,
                ((q[1] - o[1]) / cell).round() as i64,
                ((q[2] - o[2]) / cell).round() as i64,
            ];
            for di in -3..=3 {
                for dj in -3..=3 {
                    for dk in -3..=3 {
                        let (i, j, k) = (g[0] + di, g[1] + dj, g[2] + dk);
                        if (0..dims[0]).contains(&i)
                            && (0..dims[1]).contains(&j)
                            && (0..dims[2]).contains(&k)
                            && mark.insert(key(i, j, k))
                        {
                            near.push(key(i, j, k));
                        }
                    }
                }
            }
        }
    }
    // The signed distance there: to the nearest points' tangent planes, weighted.
    p.report(0.5, "Measuring the distance to the surface");
    let tree = KdTree::new(&c.pos);
    let unkey = |key: u64| {
        let k = key as i64 % dims[2];
        let j = (key as i64 / dims[2]) % dims[1];
        let i = key as i64 / (dims[1] * dims[2]);
        (i, j, k)
    };
    let limit = (3.5 * cell).powi(2);
    let values: Vec<f32> = par_map(near.len(), |n| {
        let (i, j, k) = unkey(near[n]);
        let g = at(i, j, k);
        let ns = tree.knn(g, 8);
        if ns.is_empty() || ns[0].0 > limit {
            return f32::NAN;
        }
        let (mut s, mut w) = (0.0, 0.0);
        for (d2, id) in ns {
            let wt = (-d2 / (cell * cell)).exp() + 1e-6;
            s += wt * dot(sub(g, c.pos[id as usize]), c.nrm[id as usize]);
            w += wt;
        }
        s / w
    });
    let raw: HashMap<u64, f32> = near
        .into_iter()
        .zip(values)
        .filter(|(_, v)| v.is_finite())
        .collect();
    // One pass of averaging with the six neighbours: noise in the distances would make
    // little bubbles and doubled sheets.
    let sdf: HashMap<u64, f32> = raw
        .iter()
        .map(|(k, v)| {
            let (i, j, kk) = unkey(*k);
            let (mut s, mut n) = (*v * 2.0, 2.0);
            for (a, b, c) in [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ] {
                if let Some(w) = raw.get(&key(i + a, j + b, kk + c)) {
                    s += w;
                    n += 1.0;
                }
            }
            (*k, s / n)
        })
        .collect();
    let val = |i: i64, j: i64, k: i64| sdf.get(&key(i, j, k)).copied();
    p.report(0.75, "Extracting the surface");
    // Surface nets: a vertex in each cell the surface crosses…
    let mut cell_vertex: HashMap<u64, u32> = HashMap::new();
    let mut pos: Vec<V3> = Vec::new();
    let corners: [(i64, i64, i64); 8] = [
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (0, 1, 1),
        (1, 1, 1),
    ];
    let edges: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let mut cells: Vec<(i64, i64, i64)> = sdf.keys().map(|k| unkey(*k)).collect();
    cells.sort_unstable();
    for &(i, j, k) in &cells {
        let v: Option<Vec<f32>> = corners
            .iter()
            .map(|(a, b, c)| val(i + a, j + b, k + c))
            .collect();
        let Some(v) = v else { continue };
        if v.iter().all(|x| *x < 0.0) || v.iter().all(|x| *x >= 0.0) {
            continue;
        }
        let (mut s, mut n) = ([0.0f32; 3], 0);
        for (a, b) in edges {
            if (v[a] < 0.0) != (v[b] < 0.0) {
                let t = v[a] / (v[a] - v[b]);
                let (pa, pb) = (corners[a], corners[b]);
                let pt: V3 = [
                    pa.0 as f32 + t * (pb.0 - pa.0) as f32,
                    pa.1 as f32 + t * (pb.1 - pa.1) as f32,
                    pa.2 as f32 + t * (pb.2 - pa.2) as f32,
                ];
                s = [s[0] + pt[0], s[1] + pt[1], s[2] + pt[2]];
                n += 1;
            }
        }
        let g = at(i, j, k);
        pos.push([
            g[0] + s[0] / n as f32 * cell,
            g[1] + s[1] / n as f32 * cell,
            g[2] + s[2] / n as f32 * cell,
        ]);
        cell_vertex.insert(key(i, j, k), (pos.len() - 1) as u32);
    }
    // …and a quad across each grid edge the surface crosses, joining its four cells.
    let mut idx: Vec<u32> = Vec::new();
    let cv = |i: i64, j: i64, k: i64| cell_vertex.get(&key(i, j, k)).copied();
    for &(i, j, k) in &cells {
        let Some(v0) = val(i, j, k) else { continue };
        for axis in 0..3 {
            let (a, b, c2) = match axis {
                0 => ((1, 0, 0), (0, 1, 0), (0, 0, 1)),
                1 => ((0, 1, 0), (0, 0, 1), (1, 0, 0)),
                _ => ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
            };
            let Some(v1) = val(i + a.0, j + a.1, k + a.2) else {
                continue;
            };
            if (v0 < 0.0) == (v1 < 0.0) {
                continue;
            }
            let quad = [
                cv(i - b.0 - c2.0, j - b.1 - c2.1, k - b.2 - c2.2),
                cv(i - c2.0, j - c2.1, k - c2.2),
                cv(i, j, k),
                cv(i - b.0, j - b.1, k - b.2),
            ];
            let (Some(q0), Some(q1), Some(q2), Some(q3)) = (quad[0], quad[1], quad[2], quad[3])
            else {
                continue;
            };
            if v0 < 0.0 {
                idx.extend([q0, q1, q2, q0, q2, q3]);
            } else {
                idx.extend([q0, q2, q1, q0, q3, q2]);
            }
        }
    }
    let (mut pos, mut idx) = largest_pieces(pos, idx);
    // Where two sheets touch along an edge (more than two triangles on it), take those
    // triangles out; then close the small holes left, and any the scan had.
    for _ in 0..6 {
        let mut count: HashMap<(u32, u32), u32> = HashMap::new();
        for t in idx.as_chunks::<3>().0 {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *count.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let bad = |a: u32, b: u32| count[&(a.min(b), a.max(b))] > 2;
        let before = idx.len();
        idx = idx
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| !(bad(t[0], t[1]) || bad(t[1], t[2]) || bad(t[2], t[0])))
            .flatten()
            .copied()
            .collect();
        fill_holes(&mut pos, &mut idx, 200);
        if idx.len() == before {
            break;
        }
    }
    let mut m = Mesh::with_normals(pos, Vec::new(), idx);
    colour_mesh(&mut m, c);
    m
}

/// Closes holes of up to `max` edges: each loop of edges used by one triangle gets a fan
/// of triangles round its middle.
fn fill_holes(pos: &mut Vec<V3>, idx: &mut Vec<u32>, max: usize) {
    let mut directed: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    for t in idx.as_chunks::<3>().0 {
        directed.extend([(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
    }
    // Boundary edges, from each vertex: ones whose reverse no triangle has.
    // (In the triangles' order, so the result is always the same.)
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for t in idx.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if !directed.contains(&(b, a)) {
                next.entry(a).or_default().push(b);
            }
        }
    }
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let fan = |lp: &[u32], pos: &mut Vec<V3>, idx: &mut Vec<u32>| {
        if lp.len() < 3 {
            return;
        }
        let c = lp.iter().fold([0.0f32; 3], |s, i| {
            let p = pos[*i as usize];
            [s[0] + p[0], s[1] + p[1], s[2] + p[2]]
        });
        let n = lp.len() as f32;
        pos.push([c[0] / n, c[1] / n, c[2] / n]);
        let mid = (pos.len() - 1) as u32;
        for k in 0..lp.len() {
            // Against the boundary's direction, as the missing triangles would have it.
            idx.extend([lp[(k + 1) % lp.len()], lp[k], mid]);
        }
    };
    for start in starts {
        let mut lp = vec![start];
        let mut at = start;
        while let Some(b) = next.get_mut(&at).and_then(Vec::pop) {
            if lp.len() > max {
                break;
            }
            match lp.iter().position(|v| *v == b) {
                // Back to a vertex already on the loop: that part is a simple loop. (A
                // figure-of-eight hole comes apart into simple ones.)
                Some(p) => {
                    let part = lp.split_off(p);
                    fan(&part, pos, idx);
                    if lp.is_empty() {
                        break;
                    }
                    lp.push(b);
                }
                None => lp.push(b),
            }
            at = b;
        }
    }
}

/// Keeps the pieces of a mesh with at least 2% of its triangles (drops specks of noise).
fn largest_pieces(pos: Vec<V3>, idx: Vec<u32>) -> (Vec<V3>, Vec<u32>) {
    let mut parent: Vec<u32> = (0..pos.len() as u32).collect();
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for t in idx.as_chunks::<3>().0 {
        let a = find(&mut parent, t[0]);
        for v in &t[1..] {
            let b = find(&mut parent, *v);
            if a != b {
                parent[b as usize] = a;
            }
        }
    }
    let roots: Vec<u32> = idx
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| find(&mut parent, t[0]))
        .collect();
    let mut count: HashMap<u32, usize> = HashMap::new();
    for r in &roots {
        *count.entry(*r).or_default() += 1;
    }
    let total = roots.len();
    let keep: Vec<u32> = idx
        .as_chunks::<3>()
        .0
        .iter()
        .zip(&roots)
        .filter(|(_, r)| count[r] * 50 >= total)
        .flat_map(|(t, _)| t.iter().copied())
        .collect();
    // Only the vertices still used.
    let mut remap = vec![u32::MAX; pos.len()];
    let mut out = Vec::new();
    let idx = keep
        .iter()
        .map(|i| {
            if remap[*i as usize] == u32::MAX {
                remap[*i as usize] = out.len() as u32;
                out.push(pos[*i as usize]);
            }
            remap[*i as usize]
        })
        .collect();
    (out, idx)
}

/// A sheet over the ground: the mean height of the points in each of `res` cells along
/// the longer side; holes up to a few cells filled from around them.
pub fn terrain(c: &Cloud, res: usize) -> Mesh {
    let b = c.bounds();
    let size = (b.max[0] - b.min[0]).max(b.max[1] - b.min[1]).max(1e-9);
    let cell = size / res as f32;
    let nx = ((b.max[0] - b.min[0]) / cell).ceil() as usize + 1;
    let ny = ((b.max[1] - b.min[1]) / cell).ceil() as usize + 1;
    let mut cells: Vec<Vec<f32>> = vec![Vec::new(); nx * ny];
    for p in &c.pos {
        let i = (((p[0] - b.min[0]) / cell) as usize).min(nx - 1);
        let j = (((p[1] - b.min[1]) / cell) as usize).min(ny - 1);
        cells[j * nx + i].push(p[2]);
    }
    // The median height in each cell (stray points don't pull it about), and only in
    // cells with a fair share of points (a lone stray isn't ground).
    let mut counts: Vec<usize> = cells.iter().map(Vec::len).filter(|n| *n > 0).collect();
    counts.sort_unstable();
    let enough = counts.get(counts.len() / 2).map_or(1, |m| (m / 4).max(2));
    let mut z: Vec<f32> = cells
        .iter_mut()
        .map(|v| {
            if v.len() < enough {
                return f32::NAN;
            }
            let m = v.len() / 2;
            *v.select_nth_unstable_by(m, f32::total_cmp).1
        })
        .collect();
    for _ in 0..3 {
        let prev = z.clone();
        for j in 0..ny {
            for i in 0..nx {
                if prev[j * nx + i].is_finite() {
                    continue;
                }
                let around: Vec<f32> = [
                    (-1i64, 0i64),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                ]
                .iter()
                .filter_map(|(di, dj)| {
                    let (a, b) = (i as i64 + di, j as i64 + dj);
                    ((0..nx as i64).contains(&a) && (0..ny as i64).contains(&b))
                        .then(|| prev[b as usize * nx + a as usize])
                })
                .filter(|v| v.is_finite())
                .collect();
                if around.len() >= 3 {
                    z[j * nx + i] = around.iter().sum::<f32>() / around.len() as f32;
                }
            }
        }
    }
    let mut m = Mesh::surface(
        [b.min[0], b.min[1]],
        [
            b.min[0] + (nx - 1) as f32 * cell,
            b.min[1] + (ny - 1) as f32 * cell,
        ],
        nx - 1,
        ny - 1,
        |x, y| {
            let i = (((x - b.min[0]) / cell).round() as usize).min(nx - 1);
            let j = (((y - b.min[1]) / cell).round() as usize).min(ny - 1);
            z[j * nx + i]
        },
    );
    // Drop the vertices of cells with no data (they're NaN and in no triangle).
    let (pos, idx) = largest_pieces(
        std::mem::take(&mut m.positions),
        std::mem::take(&mut m.indices),
    );
    let mut m = Mesh::with_normals(pos, Vec::new(), idx);
    colour_mesh(&mut m, c);
    m
}

/// Taubin smoothing, then normals from the triangles.
pub fn smooth(m: &mut Mesh, passes: usize) {
    let n = m.positions.len();
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for t in m.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if !adj[a as usize].contains(&b) {
                adj[a as usize].push(b);
                adj[b as usize].push(a);
            }
        }
    }
    for _ in 0..passes {
        for f in [0.5f32, -0.53] {
            let prev = m.positions.clone();
            for (i, a) in adj.iter().enumerate() {
                if a.is_empty() {
                    continue;
                }
                let mean = a.iter().fold([0.0f32; 3], |s, j| {
                    let q = prev[*j as usize];
                    [s[0] + q[0], s[1] + q[1], s[2] + q[2]]
                });
                let k = a.len() as f32;
                let d = [
                    mean[0] / k - prev[i][0],
                    mean[1] / k - prev[i][1],
                    mean[2] / k - prev[i][2],
                ];
                m.positions[i] = [
                    prev[i][0] + f * d[0],
                    prev[i][1] + f * d[1],
                    prev[i][2] + f * d[2],
                ];
            }
        }
    }
    m.normals = perox_ui::view3d::vertex_normals(&m.positions, &m.indices);
}

/// Whether every edge is shared by exactly two triangles.
pub fn watertight(m: &Mesh) -> bool {
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in m.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|n| *n == 2)
}

/// Surface area, and the volume inside (meaningful when watertight).
pub fn area_volume(m: &Mesh) -> (f64, f64) {
    let (mut a, mut v) = (0.0f64, 0.0f64);
    for t in m.indices.as_chunks::<3>().0 {
        let p = |k: usize| m.positions[t[k] as usize];
        let c = math::cross(sub(p(1), p(0)), sub(p(2), p(0)));
        a += f64::from(math::length(c)) / 2.0;
        v += f64::from(dot(p(0), math::cross(p(1), p(2)))) / 6.0;
    }
    (a, v.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere(n: usize) -> Cloud {
        let pos = (0..n)
            .map(|i| {
                let a = (i as f32 * 0.618_034).fract() * std::f32::consts::TAU;
                let z = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                let r = (1.0 - z * z).sqrt();
                [r * a.cos(), r * a.sin(), z]
            })
            .collect();
        Cloud {
            pos,
            ..Default::default()
        }
    }

    fn quiet() -> Progress {
        Progress::silent()
    }

    #[test]
    fn a_sphere_becomes_a_closed_mesh() {
        let mut c = sphere(6000);
        normals(&mut c, 12, &quiet());
        // Pointing out.
        assert!(c.pos.iter().zip(&c.nrm).all(|(p, n)| dot(*p, *n) > 0.8));
        let mut m = surface(&c, 40, &quiet());
        smooth(&mut m, 2);
        assert!(watertight(&m), "{} triangles", m.indices.len() / 3);
        let (a, v) = area_volume(&m);
        assert!((a - 4.0 * std::f64::consts::PI).abs() < 0.6, "{a}");
        assert!((v - 4.0 / 3.0 * std::f64::consts::PI).abs() < 0.4, "{v}");
    }

    #[test]
    fn cleaning() {
        let mut c = sphere(3000);
        c.pos.push([9.0, 9.0, 9.0]);
        let (clean, gone) = drop_outliers(&c, 8, 2.0);
        assert!(gone >= 1 && !clean.pos.contains(&[9.0, 9.0, 9.0]));
        let thin = thin(&c, 0.3);
        assert!(thin.len() < c.len() / 5);
        let flat = Cloud {
            pos: (0..1600)
                .map(|i| [(i % 40) as f32 * 0.5, (i / 40) as f32 * 0.5, 0.0])
                .collect(),
            ..Default::default()
        };
        let t = terrain(&flat, 19);
        assert!(t.indices.len() >= 17 * 17 * 6, "{}", t.indices.len());
        assert!(t.positions.iter().all(|p| p[2].abs() < 1e-6));
    }
}

#[cfg(test)]
mod diagnose {
    use super::*;

    #[test]
    fn sample_edges() {
        if std::env::var_os("PC_DIAG").is_none() {
            return;
        }
        for s in [0usize, 2, 3] {
            let c0 = crate::samples::make(s);
            let (mut c, _) = drop_outliers(&c0, 16, 2.0);
            normals(&mut c, 12, &Progress::silent());
            let m = surface(&c, 128, &Progress::silent());
            let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
            for t in m.indices.as_chunks::<3>().0 {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            let open = edges.values().filter(|n| **n == 1).count();
            let many = edges.values().filter(|n| **n > 2).count();
            let degenerate = m
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| t[0] == t[1] || t[1] == t[2] || t[0] == t[2])
                .count();
            println!(
                "sample {s}: {} tris, open {open}, over-shared {many}, degenerate {degenerate}",
                m.indices.len() / 3
            );
        }
    }
}
