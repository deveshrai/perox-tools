//! Small vector and matrix helpers (column-major 4 × 4 matrices, as OpenGL takes them).

pub type V3 = [f32; 3];
pub type M4 = [f32; 16];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

pub fn normalize(a: V3) -> V3 {
    let l = length(a);
    if l > 1e-20 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 0.0, 1.0]
    }
}

pub fn identity() -> M4 {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for row in 0..4 {
            r[c * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[c * 4 + k]).sum();
        }
    }
    r
}

/// `m` × (p, 1).
pub fn transform(m: &M4, p: V3) -> [f32; 4] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
        m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15],
    ]
}

/// The rotation part of `m` applied to a direction.
pub fn rotate(m: &M4, d: V3) -> V3 {
    [
        m[0] * d[0] + m[4] * d[1] + m[8] * d[2],
        m[1] * d[0] + m[5] * d[1] + m[9] * d[2],
        m[2] * d[0] + m[6] * d[1] + m[10] * d[2],
    ]
}

pub fn look_at(eye: V3, target: V3, up: V3) -> M4 {
    let f = normalize(sub(target, eye));
    let s = normalize(cross(f, up));
    let u = cross(s, f);
    [
        s[0],
        u[0],
        -f[0],
        0.0,
        s[1],
        u[1],
        -f[1],
        0.0,
        s[2],
        u[2],
        -f[2],
        0.0,
        -dot(s, eye),
        -dot(u, eye),
        dot(f, eye),
        1.0,
    ]
}

/// `fovy` in radians.
pub fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> M4 {
    let t = 1.0 / (fovy / 2.0).tan();
    let mut m = [0.0; 16];
    m[0] = t / aspect;
    m[5] = t;
    m[10] = (far + near) / (near - far);
    m[11] = -1.0;
    m[14] = 2.0 * far * near / (near - far);
    m
}

/// A box around some points: (min, max); empty is min > max.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: V3,
    pub max: V3,
}

impl Default for Bounds {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Bounds {
    pub const EMPTY: Bounds = Bounds {
        min: [f32::MAX; 3],
        max: [f32::MIN; 3],
    };

    pub fn of(points: &[V3]) -> Bounds {
        let mut b = Bounds::EMPTY;
        for p in points {
            b.add(*p);
        }
        b
    }

    pub fn add(&mut self, p: V3) {
        if !(p[0].is_finite() && p[1].is_finite() && p[2].is_finite()) {
            return;
        }
        for k in 0..3 {
            self.min[k] = self.min[k].min(p[k]);
            self.max[k] = self.max[k].max(p[k]);
        }
    }

    pub fn union(&self, o: &Bounds) -> Bounds {
        if o.is_empty() {
            return *self;
        }
        let mut b = *self;
        b.add(o.min);
        b.add(o.max);
        b
    }

    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }

    pub fn center(&self) -> V3 {
        if self.is_empty() {
            return [0.0; 3];
        }
        scale(add(self.min, self.max), 0.5)
    }

    /// Half the diagonal; at least a little.
    pub fn radius(&self) -> f32 {
        if self.is_empty() {
            return 1.0;
        }
        (length(sub(self.max, self.min)) / 2.0).max(1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_looks_at_its_target() {
        let v = look_at([0.0, -10.0, 0.0], [0.0; 3], [0.0, 0.0, 1.0]);
        let p = transform(&v, [0.0; 3]);
        assert!((p[2] + 10.0).abs() < 1e-5 && p[0].abs() < 1e-5);
        let pr = perspective(1.0, 1.0, 1.0, 100.0);
        let c = transform(&mul(&pr, &v), [0.0; 3]);
        assert!((c[2] / c[3]).abs() < 1.0);
        assert_eq!(mul(&identity(), &v), v);
        let b = Bounds::of(&[[0.0; 3], [2.0, 2.0, 2.0]]);
        assert_eq!(b.center(), [1.0; 3]);
    }
}
