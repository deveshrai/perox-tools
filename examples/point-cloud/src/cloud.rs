//! A point cloud, and what's known about it.

use perox_ui::view3d::{Bounds, V3};

use crate::kdtree::KdTree;

#[derive(Debug, Clone, Default)]
pub struct Cloud {
    pub pos: Vec<V3>,
    /// Empty, or one a point.
    pub col: Vec<[u8; 4]>,
    /// Empty, or one a point (unit length; pointing out of the surface once oriented).
    pub nrm: Vec<V3>,
}

impl Cloud {
    pub fn len(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::of(&self.pos)
    }

    /// The points at `keep`, with their colours and normals.
    pub fn subset(&self, keep: &[usize]) -> Cloud {
        Cloud {
            pos: keep.iter().map(|i| self.pos[*i]).collect(),
            col: if self.col.len() == self.pos.len() {
                keep.iter().map(|i| self.col[*i]).collect()
            } else {
                Vec::new()
            },
            nrm: if self.nrm.len() == self.pos.len() {
                keep.iter().map(|i| self.nrm[*i]).collect()
            } else {
                Vec::new()
            },
        }
    }

    /// The typical distance from a point to its nearest neighbour (the median of a sample).
    pub fn spacing(&self) -> f32 {
        if self.len() < 2 {
            return self.bounds().radius() * 0.01;
        }
        let tree = KdTree::new(&self.pos);
        let step = (self.len() / 2000).max(1);
        let mut d: Vec<f32> = (0..self.len())
            .step_by(step)
            .filter_map(|i| tree.knn(self.pos[i], 2).get(1).map(|n| n.0.sqrt()))
            .filter(|d| *d > 0.0)
            .collect();
        if d.is_empty() {
            return self.bounds().radius() * 0.01;
        }
        d.sort_by(f32::total_cmp);
        d[d.len() / 2]
    }
}

/// Height → colour: deep blue, teal, green, yellow, white.
pub fn height_colour(t: f32) -> [u8; 4] {
    const STOPS: [[f32; 3]; 5] = [
        [37.0, 52.0, 148.0],
        [20.0, 160.0, 170.0],
        [94.0, 201.0, 98.0],
        [240.0, 215.0, 90.0],
        [250.0, 250.0, 240.0],
    ];
    let t = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let i = (t.floor() as usize).min(STOPS.len() - 2);
    let f = t - i as f32;
    let c: [f32; 3] = std::array::from_fn(|k| STOPS[i][k] + (STOPS[i + 1][k] - STOPS[i][k]) * f);
    [c[0] as u8, c[1] as u8, c[2] as u8, 255]
}
