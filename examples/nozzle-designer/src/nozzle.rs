//! The nozzle: ideal-rocket performance (isentropic flow of a calorically perfect gas,
//! frozen at the chamber's composition) and the contour, a Rao 80% bell or a 15° cone, with
//! the usual throat arcs (1.5 Rt upstream, 0.382 Rt downstream).

use std::f64::consts::PI;

pub const G0: f64 = 9.806_65;

/// A propellant combination, by its combustion gas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Propellant {
    pub name: &'static str,
    pub gamma: f64,
    /// Chamber temperature, K.
    pub tc: f64,
    /// Molecular mass, g/mol.
    pub molar: f64,
}

pub const PROPELLANTS: &[Propellant] = &[
    Propellant {
        name: "LOX / RP-1",
        gamma: 1.22,
        tc: 3670.0,
        molar: 22.2,
    },
    Propellant {
        name: "LOX / LH2",
        gamma: 1.20,
        tc: 3400.0,
        molar: 13.4,
    },
    Propellant {
        name: "LOX / Methane",
        gamma: 1.21,
        tc: 3550.0,
        molar: 20.0,
    },
    Propellant {
        name: "N2O / HTPB",
        gamma: 1.25,
        tc: 3200.0,
        molar: 26.0,
    },
    Propellant {
        name: "H2O2 (90%)",
        gamma: 1.26,
        tc: 1020.0,
        molar: 22.1,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub name: &'static str,
    /// Allowable stress at working temperature, MPa.
    pub strength: f64,
    /// kg/m³.
    pub density: f64,
    /// Its colour in the 3D view.
    pub rgb: [f32; 3],
}

pub const MATERIALS: &[Material] = &[
    Material {
        name: "Copper alloy (GRCop-42)",
        strength: 180.0,
        density: 8800.0,
        rgb: [0.85, 0.52, 0.36],
    },
    Material {
        name: "Inconel 718",
        strength: 900.0,
        density: 8190.0,
        rgb: [0.70, 0.72, 0.74],
    },
    Material {
        name: "Stainless steel 316",
        strength: 200.0,
        density: 8000.0,
        rgb: [0.78, 0.80, 0.82],
    },
    Material {
        name: "Titanium Ti-6Al-4V",
        strength: 600.0,
        density: 4430.0,
        rgb: [0.66, 0.66, 0.70],
    },
    Material {
        name: "Niobium C-103",
        strength: 250.0,
        density: 8850.0,
        rgb: [0.60, 0.62, 0.68],
    },
    Material {
        name: "Aluminium 6061-T6",
        strength: 150.0,
        density: 2700.0,
        rgb: [0.82, 0.84, 0.88],
    },
];

/// What the designer chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    pub propellant: usize,
    /// Chamber pressure, bar.
    pub pc: f64,
    pub contraction: f64,
    /// Characteristic length, m.
    pub lstar: f64,
    /// Thrust at the design altitude, kN (when sized by thrust).
    pub thrust: Option<f64>,
    /// Throat diameter, mm (when sized by the throat).
    pub throat: Option<f64>,
    /// Design altitude, km.
    pub altitude: f64,
    /// The expansion ratio, or None for the best at the altitude.
    pub eps: Option<f64>,
    pub bell: bool,
    pub material: usize,
    pub safety: f64,
}

/// Standard atmosphere pressure, Pa.
pub fn ambient(km: f64) -> f64 {
    let h = km.max(0.0);
    if h <= 11.0 {
        101_325.0 * (1.0 - 0.0065 * h * 1000.0 / 288.15).powf(5.255_88)
    } else if h <= 20.0 {
        22_632.1 * (-(h - 11.0) * 1000.0 / 6341.62).exp()
    } else {
        5474.89 * (-(h - 20.0) * 1000.0 / 7000.0).exp()
    }
}

/// Area ratio A/A* at Mach `m`.
pub fn area_ratio(m: f64, g: f64) -> f64 {
    let k = (g + 1.0) / (2.0 * (g - 1.0));
    (1.0 / m) * ((2.0 / (g + 1.0)) * (1.0 + (g - 1.0) / 2.0 * m * m)).powf(k)
}

/// The Mach number at area ratio `ar` (≥ 1), sub- or supersonic, by bisection.
pub fn mach(ar: f64, g: f64, supersonic: bool) -> f64 {
    if ar <= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi) = if supersonic { (1.0, 60.0) } else { (1e-6, 1.0) };
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let a = area_ratio(mid, g);
        // Supersonic: the ratio grows with Mach; subsonic: it shrinks.
        if (a < ar) == supersonic {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

pub fn pressure_ratio(m: f64, g: f64) -> f64 {
    (1.0 + (g - 1.0) / 2.0 * m * m).powf(-g / (g - 1.0))
}

pub fn temperature_ratio(m: f64, g: f64) -> f64 {
    1.0 / (1.0 + (g - 1.0) / 2.0 * m * m)
}

/// The Mach number at pressure ratio p/pc.
pub fn mach_at_pressure(pr: f64, g: f64) -> f64 {
    ((pr.powf(-(g - 1.0) / g) - 1.0) * 2.0 / (g - 1.0))
        .max(0.0)
        .sqrt()
}

/// Thrust coefficient for pe/pc, pa/pc and ε.
pub fn cf(g: f64, pe_pc: f64, pa_pc: f64, eps: f64) -> f64 {
    let a = 2.0 * g * g / (g - 1.0)
        * (2.0 / (g + 1.0)).powf((g + 1.0) / (g - 1.0))
        * (1.0 - pe_pc.powf((g - 1.0) / g));
    a.sqrt() + (pe_pc - pa_pc) * eps
}

/// Rao's 80% bell: the wall's angle after the throat (θn) and at the exit (θe), degrees,
/// read off his charts by ε.
pub fn rao_angles(eps: f64) -> (f64, f64) {
    const T: [(f64, f64, f64); 7] = [
        (4.0, 21.5, 14.0),
        (10.0, 26.5, 10.0),
        (20.0, 29.0, 8.5),
        (30.0, 30.5, 7.5),
        (40.0, 31.5, 7.0),
        (50.0, 32.5, 6.5),
        (100.0, 35.0, 5.5),
    ];
    let e = eps.clamp(4.0, 100.0).ln();
    for w in T.windows(2) {
        let (a, b) = (w[0], w[1]);
        if e <= b.0.ln() {
            let t = (e - a.0.ln()) / (b.0.ln() - a.0.ln());
            return (a.1 + t * (b.1 - a.1), a.2 + t * (b.2 - a.2));
        }
    }
    (35.0, 5.5)
}

/// The design.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub p: Propellant,
    pub material: Material,
    pub g: f64,
    pub eps: f64,
    pub eps_capped: bool,
    pub me: f64,
    pub pe: f64,
    pub pa: f64,
    pub pc: f64,
    pub te: f64,
    pub cstar: f64,
    pub cf: f64,
    pub cf_sl: f64,
    pub cf_vac: f64,
    pub thrust: f64,
    pub mdot: f64,
    pub ve: f64,
    /// Radii and lengths, m.
    pub rt: f64,
    pub re: f64,
    pub rc: f64,
    pub x_throat: f64,
    pub length: f64,
    /// The wall's inner contour, (x, r) in metres, chamber to exit.
    pub contour: Vec<(f64, f64)>,
    pub wall: f64,
    pub stress: f64,
    pub mass: f64,
}

pub fn design(i: &Inputs) -> Design {
    let p = PROPELLANTS[i.propellant.min(PROPELLANTS.len() - 1)];
    let material = MATERIALS[i.material.min(MATERIALS.len() - 1)];
    let g = p.gamma;
    let r = 8314.462 / p.molar;
    let pc = i.pc * 1e5;
    let pa = ambient(i.altitude);
    let gamma_fn = g.sqrt() * (2.0 / (g + 1.0)).powf((g + 1.0) / (2.0 * (g - 1.0)));
    let cstar = (r * p.tc).sqrt() / gamma_fn;
    // Expansion: as chosen, or so that the exit pressure is the ambient one.
    let (eps, capped) = match i.eps {
        Some(e) => (e.max(1.1), false),
        None => {
            let me = mach_at_pressure((pa / pc).max(1e-9), g);
            let e = area_ratio(me.max(1.01), g);
            if e > 300.0 { (300.0, true) } else { (e, false) }
        }
    };
    let me = mach(eps, g, true);
    let pe = pc * pressure_ratio(me, g);
    let cf_design = cf(g, pe / pc, pa / pc, eps);
    let cf_sl = cf(g, pe / pc, 101_325.0 / pc, eps);
    let cf_vac = cf(g, pe / pc, 0.0, eps);
    let at = match (i.thrust, i.throat) {
        (Some(f), _) => f * 1000.0 / (cf_design.max(0.05) * pc),
        (None, Some(d)) => PI * (d / 2000.0).powi(2),
        _ => 0.001,
    };
    let rt = (at / PI).sqrt();
    let re = rt * eps.sqrt();
    let rc = rt * i.contraction.max(1.2).sqrt();
    let contour = contour(rt, rc, re, eps, i.lstar, i.bell);
    let x_throat = contour
        .iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0.0, |p| p.0);
    let length = contour.last().map_or(0.0, |p| p.0);
    // Wall: thin-walled hoop stress at the chamber, with the safety factor; at least 1 mm.
    let strength = material.strength * 1e6;
    let wall = (i.safety * pc * rc / strength).max(0.001);
    let stress = pc * rc / wall / 1e6;
    let area: f64 = contour
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            PI * (a.1 + b.1) * ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
        })
        .sum();
    let mass = area * wall * material.density;
    Design {
        p,
        material,
        g,
        eps,
        eps_capped: capped,
        me,
        pe,
        pa,
        pc,
        te: p.tc * temperature_ratio(me, g),
        cstar,
        cf: cf_design,
        cf_sl,
        cf_vac,
        thrust: cf_design * pc * at,
        mdot: pc * at / cstar,
        ve: (2.0 * g / (g - 1.0) * r * p.tc * (1.0 - (pe / pc).powf((g - 1.0) / g))).sqrt(),
        rt,
        re,
        rc,
        x_throat,
        length,
        contour,
        wall,
        stress,
        mass,
    }
}

impl Design {
    pub fn isp(&self, cf: f64) -> f64 {
        cf * self.cstar / G0
    }

    /// Thrust at ambient pressure `pa`.
    pub fn thrust_at(&self, cf: f64) -> f64 {
        cf * self.pc * std::f64::consts::PI * self.rt * self.rt
    }

    /// Whether the flow would separate at sea level (Summerfield: pe < 0.4 pa).
    pub fn separates_at_sea_level(&self) -> bool {
        self.pe < 0.4 * 101_325.0
    }

    /// The flow along the contour: (x, Mach, p/pc, T/Tc).
    pub fn flow(&self) -> Vec<(f64, f64, f64, f64)> {
        self.contour
            .iter()
            .map(|(x, r)| {
                let ar = (r / self.rt).powi(2);
                let m = mach(ar, self.g, *x > self.x_throat);
                (
                    *x,
                    m,
                    pressure_ratio(m, self.g),
                    temperature_ratio(m, self.g),
                )
            })
            .collect()
    }
}

/// The inner wall, chamber to exit: (x, r), metres.
fn contour(rt: f64, rc: f64, re: f64, eps: f64, lstar: f64, bell: bool) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    let conv = 30f64.to_radians();
    // The converging section: a fillet off the chamber wall (radius rc/2), a 30° cone,
    // and an arc of 1.5 Rt into the throat. Worked out backwards from the throat at x = 0.
    let r1 = 1.5 * rt;
    let (ax, ar) = (-r1 * conv.sin(), rt + r1 * (1.0 - conv.cos()));
    let rf = 0.5 * rc;
    let fillet_drop = rf * (1.0 - conv.cos());
    let cone_top = rc - fillet_drop;
    let cone_len = (cone_top - ar).max(0.0) / conv.tan();
    let (fx_end, cyl_end) = (ax - cone_len, ax - cone_len - rf * conv.sin());
    // The chamber: its volume is L* times the throat's area.
    let v_conv = PI / 3.0 * cone_len * (cone_top * cone_top + cone_top * ar + ar * ar);
    let v_ch = lstar * PI * rt * rt;
    let cyl_len = ((v_ch - v_conv) / (PI * rc * rc)).max(rc * 0.5);
    let x0 = cyl_end - cyl_len;
    pts.push((x0, rc));
    pts.push((cyl_end, rc));
    for k in 1..=8 {
        let a = conv * k as f64 / 8.0;
        pts.push((cyl_end + rf * a.sin(), rc - rf * (1.0 - a.cos())));
    }
    let _ = fx_end;
    pts.push((ax, ar));
    for k in 1..=12 {
        let a = conv * (1.0 - k as f64 / 12.0);
        pts.push((-r1 * a.sin(), rt + r1 * (1.0 - a.cos())));
    }
    // The diverging section: an arc of 0.382 Rt to θn, then the bell (a quadratic Bézier
    // to θe at the exit) or a 15° cone.
    let r2 = 0.382 * rt;
    let (tn, te) = if bell {
        let (n, e) = rao_angles(eps);
        (n.to_radians(), e.to_radians())
    } else {
        (15f64.to_radians(), 15f64.to_radians())
    };
    for k in 1..=10 {
        let a = tn * k as f64 / 10.0;
        pts.push((r2 * a.sin(), rt + r2 * (1.0 - a.cos())));
    }
    let (nx, ny) = (r2 * tn.sin(), rt + r2 * (1.0 - tn.cos()));
    let cone_length =
        (re - rt + r2 * (1.0 / 15f64.to_radians().cos() - 1.0)) / 15f64.to_radians().tan();
    if bell {
        let ex = 0.8 * cone_length;
        // The control point: where the two tangents meet.
        let (m1, m2) = (tn.tan(), te.tan());
        let qx = (re - ny + m1 * nx - m2 * ex) / (m1 - m2);
        let qy = ny + m1 * (qx - nx);
        for k in 1..=60 {
            let t = k as f64 / 60.0;
            let u = 1.0 - t;
            pts.push((
                u * u * nx + 2.0 * u * t * qx + t * t * ex,
                u * u * ny + 2.0 * u * t * qy + t * t * re,
            ));
        }
    } else {
        let ex = nx + (re - ny) / tn.tan();
        for k in 1..=20 {
            let t = k as f64 / 20.0;
            pts.push((nx + t * (ex - nx), ny + t * (re - ny)));
        }
    }
    // From the chamber's start.
    pts.iter().map(|(x, r)| (x - x0, *r)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textbook_values() {
        // γ 1.2: ε 10 is Mach 3.278 and p/pc 0.0125 (worked by hand), and back again.
        let m = mach(10.0, 1.2, true);
        assert!((m - 3.278).abs() < 0.002, "{m}");
        assert!((area_ratio(m, 1.2) - 10.0).abs() < 1e-6);
        assert!((pressure_ratio(m, 1.2) - 0.0125).abs() < 0.0002);
        assert!((area_ratio(1.0, 1.4) - 1.0).abs() < 1e-12);
        assert!(mach(2.0, 1.4, false) < 1.0);
        // Sea-level atmosphere, and the 11 km tropopause.
        assert!((ambient(0.0) - 101_325.0).abs() < 1.0);
        assert!((ambient(11.0) - 22_632.0).abs() < 60.0);
        let d = design(&Inputs {
            propellant: 0,
            pc: 70.0,
            contraction: 4.0,
            lstar: 1.1,
            thrust: Some(100.0),
            throat: None,
            altitude: 0.0,
            eps: None,
            bell: true,
            material: 1,
            safety: 2.0,
        });
        // Optimum at sea level: the exit pressure is the ambient one.
        assert!((d.pe - 101_325.0).abs() < 500.0, "{}", d.pe);
        assert!((d.thrust - 100_000.0).abs() < 1.0);
        // LOX/RP-1 at 70 bar: c* about 1,800 m/s, sea-level Isp about 270-290 s.
        assert!((1700.0..1900.0).contains(&d.cstar), "{}", d.cstar);
        let isp = d.isp(d.cf);
        assert!((260.0..300.0).contains(&isp), "{isp}");
        // The contour starts at the chamber, narrows to the throat and opens to the exit.
        let rmin = d.contour.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        assert!((rmin - d.rt).abs() < d.rt * 0.01);
        assert!((d.contour.last().unwrap().1 - d.re).abs() < d.re * 0.01);
        assert!(d.contour.windows(2).all(|w| w[1].0 >= w[0].0 - 1e-9));
        assert!(!d.separates_at_sea_level());
        let flow = d.flow();
        assert!(flow.first().unwrap().1 < 0.3 && (flow.last().unwrap().1 - d.me).abs() < 0.05);
    }

    #[test]
    fn upper_stages_cones_and_throats() {
        let base = Inputs {
            propellant: 1,
            pc: 100.0,
            contraction: 3.0,
            lstar: 0.9,
            thrust: None,
            throat: Some(100.0),
            altitude: 30.0,
            eps: None,
            bell: false,
            material: 4,
            safety: 1.5,
        };
        let d = design(&base);
        // Sized by the throat: exactly that throat.
        assert!((d.rt * 2000.0 - 100.0).abs() < 1e-6);
        // Best expansion at 30 km is large, and separates at sea level.
        assert!(d.eps > 40.0 && d.separates_at_sea_level(), "{}", d.eps);
        assert!(d.isp(d.cf_vac) > d.isp(d.cf_sl));
        // LOX/LH2 in vacuum: Isp well over 400 s.
        assert!(d.isp(d.cf_vac) > 420.0, "{}", d.isp(d.cf_vac));
        // In vacuum the best ratio is unbounded: held at 300.
        let v = design(&Inputs {
            altitude: 80.0,
            ..base
        });
        assert!(v.eps_capped && (v.eps - 300.0).abs() < 1e-9);
        // A cone is longer than a bell for the same ratio.
        let e = Some(20.0);
        let cone = design(&Inputs { eps: e, ..base });
        let bell = design(&Inputs {
            eps: e,
            bell: true,
            ..base
        });
        assert!(cone.length > bell.length);
        assert!((cone.contour.last().unwrap().1 - bell.contour.last().unwrap().1).abs() < 1e-9);
    }
}
