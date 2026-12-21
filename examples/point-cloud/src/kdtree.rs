//! A k-d tree over 3D points, for nearest neighbours.

use perox_ui::view3d::V3;

pub struct KdTree {
    /// Points in tree order, each with its index in the input.
    pts: Vec<(V3, u32)>,
    /// The split axis of each node (the middle of each range).
    axis: Vec<u8>,
}

fn d2(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

impl KdTree {
    pub fn new(points: &[V3]) -> KdTree {
        let mut pts: Vec<(V3, u32)> = points
            .iter()
            .enumerate()
            .map(|(i, p)| (*p, i as u32))
            .collect();
        let mut axis = vec![0u8; pts.len()];
        build(&mut pts, &mut axis, 0);
        KdTree { pts, axis }
    }

    /// The `k` nearest points to `q`: (squared distance, index), nearest first.
    pub fn knn(&self, q: V3, k: usize) -> Vec<(f32, u32)> {
        let mut best: Vec<(f32, u32)> = Vec::with_capacity(k + 1);
        if k > 0 {
            self.search(0, self.pts.len(), q, k, &mut best);
        }
        best
    }

    fn search(&self, lo: usize, hi: usize, q: V3, k: usize, best: &mut Vec<(f32, u32)>) {
        if lo >= hi {
            return;
        }
        let m = (lo + hi) / 2;
        let (p, id) = self.pts[m];
        let d = d2(q, p);
        if best.len() < k || d < best[best.len() - 1].0 {
            // Kept sorted; k is small.
            let at = best.partition_point(|b| b.0 <= d);
            best.insert(at, (d, id));
            best.truncate(k);
        }
        let ax = self.axis[m] as usize;
        let diff = q[ax] - p[ax];
        let (near, far) = if diff < 0.0 {
            ((lo, m), (m + 1, hi))
        } else {
            ((m + 1, hi), (lo, m))
        };
        self.search(near.0, near.1, q, k, best);
        if best.len() < k || diff * diff < best[best.len() - 1].0 {
            self.search(far.0, far.1, q, k, best);
        }
    }
}

fn build(pts: &mut [(V3, u32)], axis: &mut [u8], depth: usize) {
    if pts.len() <= 1 || depth > 64 {
        return;
    }
    // Split along the widest side.
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for (p, _) in pts.iter() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let ax = (0..3)
        .max_by(|a, b| (hi[*a] - lo[*a]).total_cmp(&(hi[*b] - lo[*b])))
        .unwrap_or(0);
    let m = pts.len() / 2;
    pts.select_nth_unstable_by(m, |a, b| a.0[ax].total_cmp(&b.0[ax]));
    axis[m] = ax as u8;
    let (left, right) = pts.split_at_mut(m);
    let (al, ar) = axis.split_at_mut(m);
    build(left, al, depth + 1);
    build(&mut right[1..], &mut ar[1..], depth + 1);
}

/// `f` for each index, on every core.
pub fn par_map<U: Send>(n: usize, f: impl Fn(usize) -> U + Sync) -> Vec<U> {
    let threads = std::thread::available_parallelism()
        .map_or(4, |t| t.get())
        .clamp(1, 16);
    if n < 4096 || threads == 1 {
        return (0..n).map(f).collect();
    }
    let chunk = n.div_ceil(threads);
    let f = &f;
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (t * chunk..((t + 1) * chunk).min(n))
                        .map(f)
                        .collect::<Vec<U>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().unwrap_or_default())
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_nearest() {
        let mut s = 7u32;
        let mut r = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s % 10_000) as f32 / 1000.0
        };
        let pts: Vec<V3> = (0..2000).map(|_| [r(), r(), r()]).collect();
        let t = KdTree::new(&pts);
        for q in [[5.0, 5.0, 5.0], [0.0, 0.0, 0.0], [9.9, 1.0, 3.0]] {
            let got = t.knn(q, 5);
            let mut all: Vec<(f32, u32)> = pts
                .iter()
                .enumerate()
                .map(|(i, p)| (d2(q, *p), i as u32))
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(
                got.iter().map(|g| g.1).collect::<Vec<_>>(),
                all[..5].iter().map(|a| a.1).collect::<Vec<_>>()
            );
        }
        assert_eq!(par_map(10_000, |i| i * 2)[9_999], 19_998);
    }
}
