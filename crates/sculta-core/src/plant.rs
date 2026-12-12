//! Plant generator for `sculpt`: lavender, broadleaf (hosta), fern, hydrangea and grass tufts,
//! built from leaf blades, stems and flower clusters. Base point on the ground, +Z up.

use crate::figure::Rgba;
use crate::math::Vec3;
use crate::sdf::{Pattern, SdfItem, SdfShape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlantKind {
    Lavender,
    Broadleaf,
    Fern,
    Hydrangea,
    Grass,
}

#[derive(Clone, Debug)]
pub struct PlantSpec {
    pub base: Vec3,
    pub height: f64,
    pub kind: PlantKind,
    pub leaf: Option<Rgba>,
    pub leaf2: Option<Rgba>,
    pub flower: Option<Rgba>,
    pub flower2: Option<Rgba>,
    /// Leaf, frond or stem count (0 = kind default).
    pub count: u32,
    pub spread: f64,
    pub seed: u64,
}

impl PlantSpec {
    pub fn new(base: Vec3, height: f64, kind: PlantKind) -> Self {
        Self { base, height, kind, leaf: None, leaf2: None, flower: None, flower2: None, count: 0, spread: 1.0, seed: 1 }
    }
}

fn rnd(seed: u64, a: u64, b: u64) -> f64 {
    let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn item(shape: SdfShape, k: f64, c: Rgba, c2: Option<Rgba>, pattern: Pattern) -> SdfItem {
    let mut it = SdfItem::new(shape);
    it.k = k;
    it.color = Some(c);
    it.color2 = c2;
    it.pattern = pattern;
    it
}

/// Expand a plant into shapes.
pub fn build_plant(spec: &PlantSpec) -> Result<Vec<SdfItem>, String> {
    if !(spec.height > 0.0) {
        return Err("plant height must be > 0".into());
    }
    let h = spec.height;
    let o = spec.base;
    let sp = spec.spread.clamp(0.3, 3.0);
    let r = |a: u64, b: u64| rnd(spec.seed, a, b);
    let mut out = Vec::new();
    let leaf = |out: &mut Vec<SdfItem>, a: Vec3, b: Vec3, w: f64, t: f64, bend: f64, cup: f64, c: Rgba, c2: Option<Rgba>, veins: bool| {
        let len = (b - a).len();
        let pat = if veins { Pattern::Veins { size: len * 0.18, depth: t * 0.25 } } else { Pattern::None };
        let mut it = item(SdfShape::Leaf { a, b, w, t, bend, cup, up: Vec3::Z }, t * 0.6, c, c2, pat);
        it.dir = Some(b - a);
        out.push(it);
    };
    match spec.kind {
        PlantKind::Broadleaf => {
            let c = spec.leaf.unwrap_or([0.24, 0.45, 0.16, 1.0]);
            let c2 = spec.leaf2.or(Some([0.5, 0.72, 0.3, 1.0]));
            let n = if spec.count > 0 { spec.count } else { 7 } as usize;
            for i in 0..n {
                let ang = i as f64 / n as f64 * std::f64::consts::TAU + r(i as u64, 1) * 0.5;
                let (ca, sa) = (ang.cos(), ang.sin());
                let inner = i % 2 == 1;
                let reach = h * sp * if inner { 0.75 } else { 1.05 };
                let lift = if inner { 0.75 } else { 0.45 };
                // Petiole arches up, then the blade spreads outward and droops.
                let p0 = o + Vec3::new(ca, sa, 0.0) * (h * 0.05);
                let p1 = o + Vec3::new(ca * reach * 0.3, sa * reach * 0.3, h * lift);
                out.push(item(SdfShape::Capsule { a: p0, b: p1, ra: h * 0.035, rb: h * 0.025 }, h * 0.04, c, None, Pattern::None));
                let tip = o + Vec3::new(ca * reach, sa * reach, h * lift * 0.55);
                leaf(&mut out, p1, tip, reach * 0.62, h * 0.03, 0.18, 0.3, c, c2, true);
            }
        }
        PlantKind::Fern => {
            let c = spec.leaf.unwrap_or([0.22, 0.45, 0.15, 1.0]);
            let c2 = spec.leaf2.or(Some([0.45, 0.68, 0.25, 1.0]));
            let n = if spec.count > 0 { spec.count } else { 8 } as usize;
            for i in 0..n {
                let ang = i as f64 / n as f64 * std::f64::consts::TAU + r(i as u64, 2) * 0.6;
                let (ca, sa) = (ang.cos(), ang.sin());
                let outward = Vec3::new(ca, sa, 0.0);
                let reach = h * sp * (0.85 + 0.3 * r(i as u64, 3));
                let rise = h * (0.75 + 0.3 * r(i as u64, 4));
                // Frond rachis: a quadratic arc that rises then arches over.
                let pt = |t: f64| o + outward * (reach * t) + Vec3::Z * (rise * (2.0 * t - 1.3 * t * t));
                const SEG: usize = 8;
                for s in 0..SEG {
                    let (t0, t1) = (s as f64 / SEG as f64, (s + 1) as f64 / SEG as f64);
                    let rr = h * 0.022 * (1.0 - 0.7 * t0);
                    out.push(item(SdfShape::Capsule { a: pt(t0), b: pt(t1), ra: rr, rb: rr * 0.85 }, h * 0.01, c, None, Pattern::None));
                }
                let side = Vec3::new(-sa, ca, 0.0);
                let pinnae = 14;
                for pi in 0..pinnae {
                    let t = 0.12 + 0.86 * pi as f64 / pinnae as f64;
                    let at = pt(t);
                    let tang = (pt((t + 0.02).min(1.0)) - pt((t - 0.02).max(0.0))).normalized();
                    let plen = h * 0.32 * (1.0 - t).powf(0.6) * (0.35 + 0.65 * (t * 3.0).min(1.0));
                    for s in [1.0f64, -1.0] {
                        let dir = (side * s + tang * 0.45).normalized();
                        leaf(&mut out, at, at + dir * plen, plen * 0.32, h * 0.012, 0.25, 0.1, c, c2, false);
                    }
                }
            }
        }
        PlantKind::Lavender => {
            let c = spec.leaf.unwrap_or([0.42, 0.52, 0.38, 1.0]);
            let fc = spec.flower.unwrap_or([0.45, 0.32, 0.68, 1.0]);
            let fc2 = spec.flower2.unwrap_or([0.68, 0.55, 0.88, 1.0]);
            // Narrow upright leaves at the base.
            for i in 0..12u64 {
                let ang = i as f64 * 2.39996;
                let out_v = Vec3::new(ang.cos(), ang.sin(), 0.0);
                let len = h * (0.28 + 0.12 * r(i, 5));
                let tip = o + out_v * (len * 0.65 * sp) + Vec3::Z * (len * 0.75);
                leaf(&mut out, o + out_v * (h * 0.02), tip, h * 0.05, h * 0.012, 0.15, 0.2, c, None, false);
            }
            let n = if spec.count > 0 { spec.count } else { 5 } as usize;
            for i in 0..n {
                let ang = i as f64 * 2.39996 + r(i as u64, 6);
                let lean = 0.12 + 0.18 * r(i as u64, 7);
                let dir = (Vec3::new(ang.cos() * lean * sp, ang.sin() * lean * sp, 1.0)).normalized();
                let sh = h * (0.8 + 0.2 * r(i as u64, 8));
                let top = o + dir * sh;
                out.push(item(SdfShape::Capsule { a: o, b: top - dir * (sh * 0.35), ra: h * 0.014, rb: h * 0.011 }, h * 0.01, c, None, Pattern::None));
                // Flower spike: whorls of buds, darker at the base.
                let whorls = 9;
                for wi in 0..whorls {
                    let t = wi as f64 / (whorls - 1) as f64;
                    let at = top - dir * (sh * 0.38 * (1.0 - t));
                    let br = h * 0.035 * (1.0 - 0.45 * t);
                    let fcol = [fc[0] + (fc2[0] - fc[0]) * t as f32, fc[1] + (fc2[1] - fc[1]) * t as f32, fc[2] + (fc2[2] - fc[2]) * t as f32, 1.0];
                    for bi in 0..4 {
                        let a2 = bi as f64 * std::f64::consts::FRAC_PI_2 + wi as f64 * 0.7;
                        let off = Vec3::new(a2.cos(), a2.sin(), 0.0) * (br * 0.7);
                        out.push(item(SdfShape::Ball { c: at + off, r: br }, br * 0.4, fcol, None, Pattern::None));
                    }
                }
            }
        }
        PlantKind::Hydrangea => {
            let c = spec.leaf.unwrap_or([0.2, 0.42, 0.16, 1.0]);
            let c2 = spec.leaf2.or(Some([0.38, 0.6, 0.24, 1.0]));
            let fc = spec.flower.unwrap_or([0.36, 0.42, 0.82, 1.0]);
            let fc2 = spec.flower2.unwrap_or([0.62, 0.55, 0.92, 1.0]);
            for i in 0..8u64 {
                let ang = i as f64 * 0.785 + r(i, 9) * 0.3;
                let (ca, sa) = (ang.cos(), ang.sin());
                let a = o + Vec3::new(ca, sa, 0.0) * (h * 0.1) + Vec3::Z * (h * 0.15);
                let b = o + Vec3::new(ca, sa, 0.0) * (h * 0.62 * sp) + Vec3::Z * (h * 0.22);
                leaf(&mut out, a, b, h * 0.32, h * 0.03, 0.15, 0.25, c, c2, true);
            }
            out.push(item(SdfShape::Ellipsoid { c: o + Vec3::Z * (h * 0.25), r: Vec3::new(h * 0.3, h * 0.3, h * 0.2) * sp, rot: Vec3::ZERO }, h * 0.08, c, None, Pattern::Leaves { size: h * 0.12, depth: h * 0.04 }));
            let n = if spec.count > 0 { spec.count } else { 4 } as usize;
            for i in 0..n {
                let ang = i as f64 / n as f64 * std::f64::consts::TAU + 0.4;
                let rr = h * 0.22 * (0.85 + 0.3 * r(i as u64, 10));
                let cc = o + Vec3::new(ang.cos() * h * 0.28 * sp, ang.sin() * h * 0.28 * sp, h * 0.62 + h * 0.1 * r(i as u64, 11));
                let mut it = item(SdfShape::Ball { c: cc, r: rr }, h * 0.05, fc2, Some(fc), Pattern::Scales { size: rr * 0.32, depth: rr * 0.12 });
                it.dir = Some(Vec3::Z);
                out.push(it);
            }
        }
        PlantKind::Grass => {
            let c = spec.leaf.unwrap_or([0.3, 0.5, 0.18, 1.0]);
            let c2 = spec.leaf2.or(Some([0.55, 0.72, 0.3, 1.0]));
            let n = if spec.count > 0 { spec.count } else { 14 } as usize;
            for i in 0..n {
                let ang = i as f64 * 2.39996;
                let out_v = Vec3::new(ang.cos(), ang.sin(), 0.0);
                let len = h * (0.7 + 0.3 * r(i as u64, 12));
                let tip = o + out_v * (len * 0.35 * sp) + Vec3::Z * len;
                leaf(&mut out, o + out_v * (h * 0.03), tip, h * 0.07, h * 0.015, 0.3, 0.15, c, c2, false);
            }
        }
    }
    Ok(out)
}
