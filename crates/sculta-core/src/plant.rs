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
    pub detail: bool,
}

impl PlantSpec {
    pub fn new(base: Vec3, height: f64, kind: PlantKind) -> Self {
        Self { base, height, kind, leaf: None, leaf2: None, flower: None, flower2: None, count: 0, spread: 1.0, seed: 1, detail: false }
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
        let pat = if spec.detail && veins {
            Pattern::Ribs { size: len * 0.16, depth: t * 0.22 }
        } else if veins {
            Pattern::Veins { size: len * 0.22, depth: t * 0.08 }
        } else {
            Pattern::None
        };
        // Blade faces up and out of its own axis, so upright leaves still show their face.
        let ax = (b - a).normalized();
        let side = ax.cross(Vec3::Z);
        let up = if side.len() < 1e-6 { Vec3::X } else { side.normalized().cross(ax) };
        let up = if up.z < 0.0 { -up } else { up };
        let mut it = item(SdfShape::Leaf { a, b, w, t, bend, cup, up }, t * 0.6, c, c2, pat);
        it.dir = Some(b - a);
        out.push(it);
    };
    match spec.kind {
        PlantKind::Broadleaf => {
            let c = spec.leaf.unwrap_or([0.36, 0.56, 0.2, 1.0]);
            let c2 = spec.leaf2.or(Some([0.68, 0.84, 0.4, 1.0]));
            let n = if spec.count > 0 { spec.count } else { 7 } as usize;
            for i in 0..n {
                let ang = i as f64 / n as f64 * std::f64::consts::TAU + r(i as u64, 1) * 0.5;
                let (ca, sa) = (ang.cos(), ang.sin());
                let inner = i % 2 == 1;
                let reach = h * sp * if inner { 0.48 } else { 0.73 };
                let lift = if inner { 0.71 } else { 0.4 };
                // Petiole arches up, then the blade spreads outward and droops.
                let p0 = o + Vec3::new(ca, sa, 0.0) * (h * 0.05);
                let p1 = o + Vec3::new(ca * reach * 0.12, sa * reach * 0.12, h * lift * 0.48);
                out.push(item(SdfShape::Capsule { a: p0, b: p1, ra: h * 0.035, rb: h * 0.025 }, h * 0.04, c, None, Pattern::None));
                // Inner leaves stand up, outer ones arch out with their tips lifted.
                let tip = o + Vec3::new(ca * reach, sa * reach, h * if inner { 1.0 } else { lift * 1.49 });
                leaf(&mut out, p1, tip, reach * if inner { 0.82 } else { 0.65 }, h * 0.03, 0.34, 0.3, c, c2, true);
            }
        }
        PlantKind::Fern => {
            let c = spec.leaf.unwrap_or([0.34, 0.56, 0.18, 1.0]);
            let c2 = spec.leaf2.or(Some([0.66, 0.84, 0.36, 1.0]));
            let n = if spec.count > 0 { spec.count } else { 8 } as usize;
            for i in 0..n {
                let ang = i as f64 / n as f64 * std::f64::consts::TAU + r(i as u64, 2) * 0.6;
                let (ca, sa) = (ang.cos(), ang.sin());
                let outward = Vec3::new(ca, sa, 0.0);
                let reach = h * sp * (0.57 + 0.34 * r(i as u64, 3));
                let rise = h * (0.84 + 0.33 * r(i as u64, 4));
                // Frond rachis: a quadratic arc that rises then arches over.
                let pt = |t: f64| o + outward * (reach * t) + Vec3::Z * (rise * (1.55 * t - (0.5 + 0.35 * (i % 2) as f64) * t * t));
                const SEG: usize = 8;
                for s in 0..SEG {
                    let (t0, t1) = (s as f64 / SEG as f64, (s + 1) as f64 / SEG as f64);
                    let rr = h * 0.022 * (1.0 - 0.7 * t0);
                    out.push(item(SdfShape::Capsule { a: pt(t0), b: pt(t1), ra: rr, rb: rr * 0.85 }, h * 0.01, c, None, Pattern::None));
                }
                let side = Vec3::new(-sa, ca, 0.0);
                let pinnae = 10;
                for pi in 0..pinnae {
                    let t = 0.19 + 0.8 * pi as f64 / pinnae as f64;
                    let at = pt(t);
                    let tang = (pt((t + 0.02).min(1.0)) - pt((t - 0.02).max(0.0))).normalized();
                    let plen = h * 0.29 * (1.0 - t).powf(0.6) * (0.35 + 0.65 * (t * 3.0).min(1.0));
                    for s in [1.0f64, -1.0] {
                        let dir = (side * s + tang * 0.55 + Vec3::Z * 0.15).normalized();
                        leaf(&mut out, at, at + dir * plen, plen * 0.34, h * 0.012, 0.10, 0.1, c, c2, false);
                    }
                }
            }
        }
        PlantKind::Lavender => {
            let c = spec.leaf.unwrap_or([0.44, 0.6, 0.32, 1.0]);
            let fc = spec.flower.unwrap_or([0.56, 0.36, 0.72, 1.0]);
            let fc2 = spec.flower2.unwrap_or([0.84, 0.64, 0.92, 1.0]);
            // Narrow upright leaves at the base.
            for i in 0..12u64 {
                let ang = i as f64 * 2.39996;
                let out_v = Vec3::new(ang.cos(), ang.sin(), 0.0);
                let len = h * (0.33 + 0.13 * r(i, 5));
                let tip = o + out_v * (len * 0.88 * sp) + Vec3::Z * (len * (0.5 + 0.34 * (i % 2) as f64));
                leaf(&mut out, o + out_v * (h * 0.02), tip, h * 0.14, h * 0.014, 0.22, 0.2, c, spec.leaf2.or(Some([0.66, 0.79, 0.32, 1.0])), false);
            }
            let n = if spec.count > 0 { spec.count } else { 5 } as usize;
            for i in 0..n {
                let ang = (i.saturating_sub(1) as f64 * std::f64::consts::TAU / (n - 1).max(1) as f64) + 0.4 * r(i as u64, 6);
                let lean = if i == 0 { 0.02 } else { 0.27 + 0.12 * r(i as u64, 7) };
                let dir = (Vec3::new(ang.cos() * lean * sp, ang.sin() * lean * sp, 1.0)).normalized();
                let sh = h * if i == 0 { 1.0 } else { 0.63 + 0.2 * r(i as u64, 8) };
                let top = o + dir * sh;
                out.push(item(SdfShape::Capsule { a: o, b: top, ra: h * 0.014, rb: h * 0.007 }, h * 0.01, c, None, Pattern::None));
                // Flower spike: whorls of buds, darker at the base.
                // Whorls crowd toward the tip and leave gaps of bare stem lower down.
                let whorls = 9;
                for wi in 0..whorls {
                    let t = wi as f64 / (whorls - 1) as f64;
                    let at = top - dir * (sh * 0.42 * (1.0 - t).powf(1.4));
                    let br = sh * 0.033 * (1.0 - 0.62 * t);
                    let fcol = [fc[0] + (fc2[0] - fc[0]) * t as f32, fc[1] + (fc2[1] - fc[1]) * t as f32, fc[2] + (fc2[2] - fc[2]) * t as f32, 1.0];
                    for bi in 0..4 {
                        let a2 = bi as f64 * std::f64::consts::FRAC_PI_2 + wi as f64 * 0.7;
                        let at = if spec.detail { at + dir * (br * (r(wi as u64, bi + 20) - 0.5)) } else { at };
                        let off = Vec3::new(a2.cos(), a2.sin(), 0.0) * (br * 1.01);
                        let mut bud = item(SdfShape::Ball { c: at + off, r: br }, br * 0.14, fcol, None, Pattern::None);
                        if spec.detail {
                            bud.dir = Some(dir);
                            bud.color2 = Some(fc2);
                        }
                        out.push(bud);
                    }
                }
            }
        }
        PlantKind::Hydrangea => {
            let c = spec.leaf.unwrap_or([0.28, 0.5, 0.2, 1.0]);
            let c2 = spec.leaf2.or(Some([0.55, 0.75, 0.34, 1.0]));
            let fc = spec.flower.unwrap_or([0.38, 0.48, 0.86, 1.0]);
            let fc2 = spec.flower2.unwrap_or([0.7, 0.76, 0.98, 1.0]);
            for i in 0..8u64 {
                let ang = i as f64 * 0.785 + r(i, 9) * 0.3;
                let (ca, sa) = (ang.cos(), ang.sin());
                let a = o + Vec3::new(ca, sa, 0.0) * (h * 0.1) + Vec3::Z * (h * 0.15);
                let b = o + Vec3::new(ca, sa, 0.0) * (h * 0.6 * sp) + Vec3::Z * (h * if i % 2 == 0 { 0.3 } else { 0.5 });
                leaf(&mut out, a, b, h * 0.32, h * 0.03, 0.15, 0.25, c, c2, true);
            }
            out.push(item(SdfShape::Ellipsoid { c: o + Vec3::Z * (h * 0.32), r: Vec3::new(h * 0.32 * sp, h * 0.32 * sp, h * 0.29), rot: Vec3::ZERO }, h * 0.08, c, None, Pattern::Leaves { size: h * 0.12, depth: h * 0.04 }));
            let n = if spec.count > 0 { spec.count } else { 5 } as usize;
            for i in 0..n {
                let ang = i.saturating_sub(1) as f64 * std::f64::consts::TAU / (n - 1).max(1) as f64 + 0.38;
                let rr = h * 0.175 * (0.85 + 0.3 * r(i as u64, 10));
                let cc = if i == 0 {
                    o + Vec3::Z * (h * 0.84)
                } else {
                    o + Vec3::new(ang.cos() * h * 0.38 * sp, ang.sin() * h * 0.38 * sp, h * (0.54 + 0.11 * r(i as u64, 11)))
                };
                out.push(item(SdfShape::Capsule { a: o, b: cc, ra: h * 0.03, rb: h * 0.022 }, h * 0.02, c, None, Pattern::None));
                // A leaf cups each head from below.
                let outv = Vec3::new(ang.cos(), ang.sin(), 0.0);
                leaf(&mut out, cc - Vec3::Z * (rr * 0.7), cc + outv * (rr * 1.6) - Vec3::Z * (rr * 0.5), rr * 1.45, h * 0.025, 0.28, 0.25, c, c2, true);
                let flowers = if spec.detail {
                    Pattern::Florets { size: rr * 0.49, depth: rr * 0.15 }
                } else {
                    Pattern::Scales { size: rr * 0.32, depth: rr * 0.12 }
                };
                let mut it = item(SdfShape::Ball { c: cc, r: rr }, h * 0.05, fc, Some(fc2), flowers);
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
