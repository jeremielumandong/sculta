//! Proportioned human figures for `sculpt`: anatomy, face, hands, poses (angles or hand targets
//! solved by two-bone IK), hair, beards and layered garments, expanded into ordinary SDF items.

use crate::math::Vec3;
use crate::sdf::{MotifKind, Pattern, SdfItem, SdfShape};

pub type Rgba = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HairStyle {
    Short,
    Long,
    Bun,
    Bald,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sleeves {
    Long,
    Bell,
    Short,
    None,
}

/// Limb pose: (forward, outward, bend) degrees, or a world-space target for the hand/foot.
#[derive(Clone, Copy, Debug)]
pub enum Limb {
    Angles(f64, f64, f64),
    Target(Vec3),
}

#[derive(Clone, Debug)]
pub struct FigureSpec {
    /// Ground point between the feet (or the chin point for a head-only build).
    pub base: Vec3,
    pub height: f64,
    pub heads: f64,
    pub build: f64,
    pub fem: f64,
    /// Degrees about +Z; 0 faces -Y.
    pub facing: f64,
    pub k: f64,
    pub skin: Rgba,
    pub eyes: Rgba,
    pub lips: Option<Rgba>,
    pub hair: Option<Rgba>,
    pub hair_style: HairStyle,
    pub beard: Option<Rgba>,
    pub beard_len: f64,
    /// Beard width multiplier; above 1 adds side lobes (wizards, dwarves).
    pub beard_w: f64,
    pub top: Option<Rgba>,
    pub sleeves: Sleeves,
    pub bottom: Option<Rgba>,
    pub boots: Option<Rgba>,
    pub gloves: Option<Rgba>,
    pub belt: Option<Rgba>,
    pub skirt: Option<Rgba>,
    pub robe: Option<Rgba>,
    pub robe_open: f64,
    pub cloak: Option<Rgba>,
    pub cloak_open: f64,
    pub hood: bool,
    pub mantle: Option<Rgba>,
    pub trim: Option<Rgba>,
    pub hem: f64,
    pub arms: [Limb; 2],
    pub grips: [f64; 2],
    pub legs: [Limb; 2],
    pub head_turn: f64,
    pub head_tilt: f64,
    pub hand_scale: f64,
    pub head_only: bool,
    /// Build the head here; off lets a separate finer-celled `head` part supply it.
    pub draw_head: bool,
    pub bracers: Option<Rgba>,
    /// Embroidered rune bands inside every trim.
    pub runes: bool,
    pub detail: bool,
    /// Hood size multiplier (1 = small hood on the back, 1.5+ = big draped cowl).
    pub hood_size: f64,
    /// Crossed chest straps (bandolier) with round medallions in the trim color.
    pub straps: Option<Rgba>,
    /// Ornaments painted above the robe and cloak hems.
    pub motif: Option<MotifKind>,
}

impl FigureSpec {
    pub fn new(base: Vec3, height: f64) -> Self {
        Self {
            base,
            height,
            heads: 6.5,
            build: 1.0,
            fem: 0.0,
            facing: 0.0,
            k: -1.0,
            skin: [0.86, 0.66, 0.54, 1.0],
            eyes: [0.25, 0.32, 0.4, 1.0],
            lips: None,
            hair: None,
            hair_style: HairStyle::Short,
            beard: None,
            beard_len: 0.45,
            beard_w: 1.0,
            top: None,
            sleeves: Sleeves::Long,
            bottom: None,
            boots: None,
            gloves: None,
            belt: None,
            skirt: None,
            robe: None,
            robe_open: 0.0,
            cloak: None,
            cloak_open: 32.0,
            hood: false,
            mantle: None,
            trim: None,
            hem: -1.0,
            arms: [Limb::Angles(6.0, 10.0, 18.0), Limb::Angles(6.0, 10.0, 18.0)],
            grips: [-1.0, -1.0],
            legs: [Limb::Angles(0.0, 3.0, 0.0), Limb::Angles(0.0, 3.0, 0.0)],
            head_turn: 0.0,
            head_tilt: 0.0,
            hand_scale: 1.3,
            head_only: false,
            draw_head: true,
            bracers: None,
            runes: false,
            detail: false,
            hood_size: 1.0,
            straps: None,
            motif: None,
        }
    }
}

/// Generated items plus named landmarks (world space) for attaching props.
pub struct FigureOut {
    pub items: Vec<SdfItem>,
    pub marks: Vec<(&'static str, Vec3)>,
}

struct Gen {
    items: Vec<SdfItem>,
    base: Vec3,
    face: f64,
}

impl Gen {
    fn w(&self, p: Vec3) -> Vec3 {
        p.rotate_z(self.face) + self.base
    }
    fn push(&mut self, shape: SdfShape, k: f64, c: Option<Rgba>) -> &mut SdfItem {
        let mut it = SdfItem::new(shape);
        it.k = k;
        it.color = c;
        self.items.push(it);
        self.items.last_mut().unwrap()
    }
    fn ball(&mut self, c: Vec3, r: f64, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let c = self.w(c);
        self.push(SdfShape::Ball { c, r }, k, col)
    }
    fn cap(&mut self, a: Vec3, b: Vec3, ra: f64, rb: f64, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let (a, b) = (self.w(a), self.w(b));
        self.push(SdfShape::Capsule { a, b, ra, rb }, k, col)
    }
    fn cone(&mut self, a: Vec3, b: Vec3, ra: f64, rb: f64, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let (a, b) = (self.w(a), self.w(b));
        self.push(SdfShape::Cone { a, b, ra, rb }, k, col)
    }
    fn ell(&mut self, c: Vec3, r: Vec3, rot: Vec3, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let c = self.w(c);
        let rot = Vec3::new(rot.x, rot.y, rot.z + self.face.to_degrees());
        self.push(SdfShape::Ellipsoid { c, r, rot }, k, col)
    }
    fn torus(&mut self, c: Vec3, major: f64, minor: f64, rot: Vec3, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let c = self.w(c);
        let rot = Vec3::new(rot.x, rot.y, rot.z + self.face.to_degrees());
        self.push(SdfShape::Torus { c, major, minor, rot }, k, col)
    }
}

fn rgb(r: f32, g: f32, b: f32) -> Rgba {
    [r, g, b, 1.0]
}

fn shade(c: Rgba, f: f32) -> Rgba {
    [c[0] * f, c[1] * f, c[2] * f, c[3]]
}

/// Two-bone IK: elbow/knee and the reachable end point for a root, target, bone lengths and pole direction.
fn two_bone(s: Vec3, t: Vec3, l1: f64, l2: f64, pole: Vec3) -> (Vec3, Vec3) {
    let d = t - s;
    let dl = d.len().max(1e-9);
    let dn = d / dl;
    let dist = dl.clamp((l1 - l2).abs() + 1e-6, (l1 + l2) * 0.999);
    let a = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let mut perp = pole - dn * pole.dot(dn);
    if perp.len() < 1e-6 {
        perp = Vec3::Y - dn * Vec3::Y.dot(dn);
    }
    (s + dn * a + perp.normalized() * h, s + dn * dist)
}

fn perp_toward(v: Vec3, want: Vec3, fallback: Vec3) -> Vec3 {
    let p = want - v * want.dot(v);
    if p.len() > 1e-6 {
        p.normalized()
    } else {
        (fallback - v * fallback.dot(v)).normalized()
    }
}

/// Expand a figure (or a lone head) into SDF items in script order.
pub fn build_figure(spec: &FigureSpec) -> Result<FigureOut, String> {
    if !(spec.height.is_finite() && spec.height > 0.0) {
        return Err("figure: height must be > 0".into());
    }
    let heads = spec.heads.clamp(2.5, 9.0);
    let wb = spec.build.clamp(0.6, 1.8);
    let fem = spec.fem.clamp(0.0, 1.0);
    let u = if spec.head_only { spec.height } else { spec.height / heads };
    let bh = if spec.head_only { 0.0 } else { spec.height - u };
    let kb = if spec.k >= 0.0 { spec.k } else { (bh.max(u * 3.0)) * 0.03 };
    // Embroidery needs a wider band to stay legible at typical cell sizes.
    let tw = if spec.runes { 1.7 } else { 1.0 };
    let mut g = Gen { items: Vec::new(), base: spec.base, face: spec.facing.to_radians() };
    let mut marks: Vec<(&'static str, Vec3)> = Vec::new();
    let skin = spec.skin;
    let hair = spec.hair;
    let cloth_folds = |size: f64, depth: f64| Pattern::Folds { size, depth };

    if !spec.head_only {
        let b = bh;
        let top = spec.top.unwrap_or(skin);
        let bottom = spec.bottom.or(spec.skirt).or(spec.robe).unwrap_or(top);
        let skirt_r = (0.118 + 0.026 * fem) * wb.sqrt() * b;
        let sw = (0.118 - 0.012 * fem) * wb.sqrt() * b;
        let hip_x = (0.058 + 0.014 * fem) * wb.sqrt() * b;
        let hip_z = 0.555 * b;
        let sh_z = 0.925 * b;
        let neck_r = 0.17 * u;

        // Legs, feet and boots.
        let (thigh, shin) = (0.265 * b, 0.248 * b);
        for (i, s) in [(0usize, 1.0f64), (1, -1.0)] {
            let hip = Vec3::new(s * hip_x, 0.0, hip_z);
            let (knee, ankle) = match spec.legs[i] {
                Limb::Angles(fwd, out, bend) => {
                    let d0 = Vec3::new(s * out.to_radians().sin(), 0.0, -out.to_radians().cos()).rotate_x(-fwd.to_radians());
                    let knee = hip + d0 * thigh;
                    let back = perp_toward(d0, Vec3::Y, -Vec3::Z);
                    let (sb, cb) = bend.to_radians().sin_cos();
                    (knee, knee + (d0 * cb + back * sb) * shin)
                }
                Limb::Target(t) => {
                    let tl = (t - spec.base).rotate_z(-g.face);
                    two_bone(hip, tl, thigh, shin, Vec3::new(0.0, -1.0, 0.0))
                }
            };
            let thick = wb.powf(0.6);
            g.cap(hip, knee, 0.062 * thick * b, 0.04 * b, kb * 0.8, Some(bottom));
            g.cap(knee, ankle, 0.043 * b, 0.026 * b, kb * 0.4, Some(bottom));
            let calf = knee + (ankle - knee) * 0.3 + Vec3::new(0.0, 0.012 * b, 0.0);
            g.ell(calf, Vec3::new(0.034, 0.036, 0.075) * b * thick, Vec3::ZERO, kb * 0.5, Some(bottom));
            let toe_dir = Vec3::new(s * 0.12, -1.0, 0.0).normalized();
            let foot_c = Vec3::new(ankle.x, ankle.y, 0.0) + toe_dir * 0.045 * b + Vec3::new(0.0, 0.0, 0.022 * b + ankle.z - 0.045 * b);
            let foot_col = spec.boots.unwrap_or(skin);
            g.ball(Vec3::new(ankle.x, ankle.y + 0.012 * b, ankle.z - 0.018 * b), 0.027 * b, kb * 0.4, Some(foot_col));
            g.cap(foot_c - toe_dir * 0.035 * b, foot_c + toe_dir * 0.07 * b, 0.03 * b, 0.024 * b, kb * 0.5, Some(foot_col));
            if let Some(bc) = spec.boots {
                let top_z = 0.21 * b;
                let tt = ((top_z - ankle.z) / (knee.z - ankle.z).max(1e-9)).clamp(0.0, 1.0);
                let btop = ankle + (knee - ankle) * tt;
                g.cap(ankle, btop, 0.042 * b, 0.054 * b, kb * 0.3, Some(bc));
                // Chunky toe and a turned-down cuff.
                g.cap(foot_c - toe_dir * 0.03 * b, foot_c + toe_dir * 0.075 * b, 0.038 * b, 0.032 * b, kb * 0.4, Some(bc));
                let sole = foot_c + toe_dir * (0.012 * b) - Vec3::Z * (0.029 * b);
                g.push(SdfShape::RoundBox { c: g.w(sole), half: Vec3::new(0.041, 0.092, 0.011) * b, round: 0.009 * b, rot: Vec3::new(0.0, 0.0, spec.facing + s * 6.8) }, kb * 0.08, Some(shade(bc, 0.62)));
                g.cap(btop - (btop - ankle).normalized() * 0.03 * b, btop, 0.064 * b, 0.06 * b, kb * 0.15, Some(shade(bc, 1.12)));
                for f in [0.3, 0.62] {
                    let c0 = ankle + (btop - ankle) * f;
                    let d = (btop - ankle).normalized() * 0.006 * b;
                    let r = 0.034 * b + (0.05 - 0.034) * b * f + 0.005 * b;
                    g.cap(c0 - d, c0 + d, r, r, 0.0, Some(shade(bc, 0.7)));
                    g.ball(c0 + Vec3::new(s * r * 0.75, -r * 0.65, 0.0), 0.009 * b, 0.0, Some(spec.trim.unwrap_or(rgb(0.75, 0.6, 0.3))));
                }
            }
            marks.push(if s > 0.0 { ("l_foot", g.w(Vec3::new(ankle.x, ankle.y, 0.0))) } else { ("r_foot", g.w(Vec3::new(ankle.x, ankle.y, 0.0))) });
        }

        // Pelvis, torso, shoulders.
        g.ell(Vec3::new(0.0, 0.0, 0.585 * b), Vec3::new(0.092 + 0.024 * fem, 0.07, 0.075) * b * wb.sqrt(), Vec3::ZERO, kb, Some(bottom));
        for s in [1.0, -1.0] {
            g.ball(Vec3::new(s * 0.04 * b, 0.035 * b, 0.56 * b), (0.048 + 0.01 * fem) * b, kb, Some(bottom));
        }
        g.ell(Vec3::new(0.0, 0.0, 0.7 * b), Vec3::new(0.086 - 0.012 * fem, 0.064, 0.08) * b * wb.sqrt(), Vec3::ZERO, kb, Some(top));
        g.ell(Vec3::new(0.0, -0.004 * b, 0.825 * b), Vec3::new(0.112 - 0.01 * fem, 0.078, 0.105) * b * wb.sqrt(), Vec3::ZERO, kb, Some(top));
        if fem > 0.0 {
            for s in [1.0, -1.0] {
                g.ball(Vec3::new(s * 0.046 * b, -0.058 * b, 0.8 * b), 0.036 * b * fem.sqrt(), kb * 0.8, Some(top));
            }
        } else {
            for s in [1.0, -1.0] {
                g.ell(Vec3::new(s * 0.05 * b, -0.052 * b, 0.845 * b), Vec3::new(0.052, 0.03, 0.04) * b * wb.sqrt(), Vec3::ZERO, kb * 0.8, Some(top));
            }
        }
        for s in [1.0, -1.0] {
            g.cap(Vec3::new(s * 0.03 * b, 0.012 * b, 0.948 * b), Vec3::new(s * (sw - 0.012 * b), 0.006 * b, sh_z + 0.002 * b), 0.03 * b, 0.038 * b, kb, Some(top));
            g.ball(Vec3::new(s * (sw + 0.006 * b), 0.0, sh_z - 0.008 * b), 0.042 * b * wb.sqrt(), kb * 0.8, Some(top));
        }
        // Neck.
        g.cap(Vec3::new(0.0, 0.012 * b, 0.93 * b), Vec3::new(0.0, 0.03 * u, b + 0.2 * u), neck_r * 1.12, neck_r, kb * 0.6, Some(skin));

        // Arms and hands.
        let (upper, fore) = (0.205 * b, 0.172 * b);
        let hand_len = 0.108 * b * spec.hand_scale;
        let arm_r = wb.sqrt();
        let mut joints: Vec<(Vec3, Vec3)> = Vec::new();
        for (i, s) in [(0usize, 1.0f64), (1, -1.0)] {
            let sh = Vec3::new(s * sw, 0.004 * b, sh_z);
            let pole = Vec3::new(s * 0.45, 0.8, -0.35);
            let has_target = matches!(spec.arms[i], Limb::Target(_));
            let grip = if spec.grips[i] >= 0.0 { spec.grips[i] } else if has_target { 0.85 } else { 0.25 };
            let (elbow, wrist, fdir, nrm) = match spec.arms[i] {
                Limb::Angles(fwd, out, bend) => {
                    let d0 = Vec3::new(s * out.to_radians().sin(), 0.0, -out.to_radians().cos()).rotate_x(-fwd.to_radians());
                    let elbow = sh + d0 * upper;
                    let fw = perp_toward(d0, -Vec3::Y, Vec3::Z);
                    let (sb, cb) = bend.to_radians().sin_cos();
                    let fd = (d0 * cb + fw * sb).normalized();
                    let wrist = elbow + fd * fore;
                    (elbow, wrist, fd, perp_toward(fd, Vec3::new(-s, 0.0, 0.0), Vec3::Y))
                }
                Limb::Target(t) => {
                    let tl = (t - spec.base).rotate_z(-g.face);
                    // Iterate: the hand's palm offset depends on the forearm direction.
                    let mut fd = (tl - sh).normalized();
                    let mut res = (sh, sh, fd, Vec3::X);
                    for _ in 0..4 {
                        let n = perp_toward(fd, Vec3::new(-s, 0.0, 0.0), Vec3::Z);
                        let wt = tl - fd * (0.42 * hand_len) - n * (0.16 * hand_len);
                        let (e, w) = two_bone(sh, wt, upper, fore, pole);
                        fd = (w - e).normalized();
                        res = (e, w, fd, perp_toward(fd, Vec3::new(-s, 0.0, 0.0), Vec3::Z));
                    }
                    res
                }
            };
            let sleeve = if matches!(spec.sleeves, Sleeves::Long | Sleeves::Bell) { top } else { skin };
            let upper_col = if matches!(spec.sleeves, Sleeves::None) { skin } else { top };
            g.cap(sh, elbow, 0.04 * arm_r * b, 0.031 * arm_r * b, kb * 0.6, Some(upper_col));
            g.ell((sh + elbow) * 0.5 + Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.038, 0.04, 0.06) * b * arm_r, Vec3::ZERO, kb * 0.5, Some(upper_col));
            g.cap(elbow, wrist, 0.033 * arm_r * b, 0.022 * arm_r * b, kb * 0.4, Some(sleeve));
            joints.push((sh, elbow));
            if let Some(bc) = spec.bracers {
                let (p0, p1) = (elbow + (wrist - elbow) * 0.45, wrist - fdir * 0.004 * b);
                g.cap(p0, p1, 0.034 * arm_r * b, 0.028 * arm_r * b, kb * 0.15, Some(bc));
                for f in [0.25, 0.7] {
                    let c0 = p0 + (p1 - p0) * f;
                    let r = (0.034 - 0.006 * f) * arm_r * b + 0.004 * b;
                    g.cap(c0 - fdir * 0.005 * b, c0 + fdir * 0.005 * b, r, r, 0.0, Some(shade(bc, 0.65)));
                }
            }
            if spec.sleeves == Sleeves::Bell {
                let cuff = if spec.bracers.is_some() { elbow + (wrist - elbow) * 0.55 } else { wrist + fdir * 0.02 * b };
                let at = elbow + (wrist - elbow) * 0.08;
                let it = g.cone(at, cuff, 0.04 * b, 0.075 * b, kb * 0.3, Some(top));
                it.shell = 0.012 * b;
                it.pattern = cloth_folds(0.035 * b, 0.006 * b);
                it.trim = spec.trim.map(|c| (0.012 * b * tw, c));
                it.motif = spec.motif.map(|m| (m, 0.043 * b, 0.08 * b, spec.trim.unwrap_or(rgb(0.85, 0.64, 0.3))));
            }
            let hand_col = spec.gloves.unwrap_or(skin);
            hand(&mut g, wrist, fdir, nrm, s, hand_len, grip, hand_col);
            let palm = wrist + fdir * (0.42 * hand_len) + nrm * (0.16 * hand_len);
            marks.push(if s > 0.0 { ("l_hand", g.w(palm)) } else { ("r_hand", g.w(palm)) });
        }

        // Garments, outermost last.
        let hem = if spec.hem >= 0.0 { spec.hem * b } else { 0.05 * b };
        if let Some(c) = spec.skirt {
            let it = g.cone(Vec3::new(0.0, 0.0, 0.68 * b), Vec3::new(0.0, 0.01 * b, hem + 0.01 * b), skirt_r * 0.85, skirt_r + 0.03 * b, kb * 0.6, Some(c));
            it.pattern = cloth_folds(0.08 * b, 0.006 * b);
            it.trim = spec.trim.map(|t| (0.018 * b * tw, t));
        }
        if let Some(c) = spec.robe {
            let it = g.cone(Vec3::new(0.0, 0.0, 0.72 * b), Vec3::new(0.0, 0.015 * b, hem), skirt_r * 0.9, skirt_r + 0.06 * b, kb * 0.4, Some(c));
            it.shell = 0.018 * b;
            it.open = spec.robe_open;
            it.pattern = cloth_folds(0.09 * b, 0.009 * b);
            it.trim = spec.trim.map(|t| (0.02 * b * tw, t));
            it.motif = spec.motif.map(|m| (m, 0.064 * b, 0.145 * b, spec.trim.unwrap_or(rgb(0.85, 0.64, 0.3))));
        }
        if let Some(c) = spec.belt {
            // Worn over a robe, the belt must clear the robe's waist.
            let (mut rx, mut ry) = ((0.1 * wb.sqrt() + 0.004) * b, 0.08 * wb.sqrt() * b);
            if spec.robe.is_some() {
                rx = rx.max(skirt_r * 0.93 + 0.012 * b);
                ry = ry.max(skirt_r * 0.78 + 0.012 * b);
            }
            g.ell(Vec3::new(0.0, 0.0, 0.665 * b), Vec3::new(rx, ry, 0.026 * b), Vec3::ZERO, kb * 0.1, Some(c));
            let gold = spec.trim.unwrap_or(rgb(0.8, 0.65, 0.3));
            let bc = Vec3::new(0.0, -ry - 0.004 * b, 0.665 * b);
            g.push(SdfShape::RoundBox { c: g.w(bc), half: Vec3::new(0.03, 0.008, 0.026) * b, round: 0.005 * b, rot: Vec3::new(0.0, 0.0, spec.facing) }, kb * 0.05, Some(gold));
            g.push(SdfShape::RoundBox { c: g.w(bc - Vec3::new(0.0, 0.006 * b, 0.0)), half: Vec3::new(0.016, 0.006, 0.013) * b, round: 0.002 * b, rot: Vec3::new(0.0, 0.0, spec.facing) }, 0.002 * b, Some(c)).paint = true;
            marks.push(("belt_l", g.w(Vec3::new(rx * 0.75, -ry * 0.6, 0.64 * b))));
            marks.push(("belt_r", g.w(Vec3::new(-rx * 0.75, -ry * 0.6, 0.64 * b))));
        }
        if let Some(c) = spec.cloak {
            let chem = hem + if spec.detail { -0.028 } else { 0.01 } * b;
            let rs = sw + 0.095 * b * wb.sqrt();
            let it = g.cone(Vec3::new(0.0, 0.025 * b, 1.0 * b), Vec3::new(0.0, 0.03 * b, 0.955 * b), neck_r + 0.045 * b, rs, kb * 0.3, Some(c));
            it.shell = 0.02 * b;
            it.open = spec.cloak_open * 0.45;
            it.pattern = cloth_folds(0.06 * b, 0.006 * b);
            let it = g.cone(Vec3::new(0.0, 0.03 * b, 0.96 * b), Vec3::new(0.0, 0.07 * b, chem), rs + 0.005 * b, rs + 0.12 * b, kb * 1.5, Some(c));
            it.shell = 0.02 * b;
            it.open = spec.cloak_open;
            if spec.detail {
                it.scallop = Some((10, 0.048 * b));
            }
            it.pattern = cloth_folds(0.11 * b, 0.012 * b);
            it.trim = spec.trim.map(|t| (0.022 * b * tw, t));
            it.motif = spec.motif.map(|m| (m, 0.085 * b, 0.19 * b, spec.trim.unwrap_or(rgb(0.85, 0.64, 0.3))));
            // Cloth draped over the upper arms so they stay inside the cloak.
            for &(sh, elbow) in &joints {
                let it = g.cap(sh + Vec3::new(0.0, 0.006 * b, 0.012 * b), elbow + (elbow - sh) * 0.12, 0.064 * arm_r * b, 0.058 * arm_r * b, kb * 1.4, Some(c));
                it.pattern = cloth_folds(0.04 * b, 0.008 * b);
            }
        }
        if let Some(c) = spec.mantle {
            let it = g.cone(Vec3::new(0.0, 0.02 * b, b + 0.03 * u), Vec3::new(0.0, 0.025 * b, 0.82 * b), neck_r + 0.035 * b, sw + 0.08 * b * wb.sqrt(), kb * 0.3, Some(c));
            it.shell = 0.02 * b;
            it.open = if spec.straps.is_some() { 34.0 } else { 0.0 };
            it.pattern = cloth_folds(0.08 * b, 0.007 * b);
            it.trim = spec.trim.map(|t| (0.02 * b * tw, t));
            // Pointed back panel hanging from the mantle.
            let edge = spec.trim.unwrap_or(shade(c, 0.7));
            let (l, r, tip) = (Vec3::new(0.1 * b, 0.075 * b, 0.86 * b), Vec3::new(-0.1 * b, 0.075 * b, 0.86 * b), Vec3::new(0.0, 0.1 * b, 0.6 * b));
            let it = g.push(SdfShape::Tri { a: g.w(l), b: g.w(r), c: g.w(tip), t: 0.02 * b, billow: -0.012 * b }, kb * 0.4, Some(edge));
            it.dir = Some(-Vec3::Z);
            let inset = |p: Vec3| p + (Vec3::new(0.0, 0.088 * b, 0.77 * b) - p) * 0.16;
            let it = g.push(SdfShape::Tri { a: g.w(inset(l)), b: g.w(inset(r)), c: g.w(inset(tip)), t: 0.06 * b, billow: -0.012 * b }, 0.002 * b, Some(c));
            it.paint = true;
        }
        // The hood lies over the cloak and mantle: a soft cowl around the neck and a pointed drape down the back.
        if let (true, Some(c)) = (spec.hood, spec.cloak.or(spec.mantle)) {
            let hs = spec.hood_size.clamp(0.6, 2.5);
            let back_r = if spec.cloak.is_some() { sw + 0.095 * b * wb.sqrt() } else { sw + 0.08 * b * wb.sqrt() };
            let it = g.torus(Vec3::new(0.0, 0.02 * b, 0.965 * b), neck_r + 0.05 * b, 0.026 * hs.sqrt() * b, Vec3::new(-10.0, 0.0, 0.0), kb * 0.6, Some(c));
            it.pattern = cloth_folds(0.03 * b, 0.006 * b);
            it.dir = Some(Vec3::Z);
            // Follow the cloak's back surface (its cone runs from 0.96b to the hem, drifting back as it falls).
            let chem = hem + if spec.detail { -0.028 } else { 0.01 } * b;
            let back_at = |z: f64| -> f64 {
                if spec.cloak.is_some() {
                    let f = ((0.96 * b - z) / (0.96 * b - chem)).clamp(0.0, 1.0);
                    0.03 * b + 0.04 * b * f + back_r + 0.005 * b + 0.115 * b * f
                } else {
                    0.02 * b + back_r * (1.0 - ((z - 0.79 * b) / (0.21 * b)).clamp(0.0, 1.0) * 0.6)
                }
            };
            let top = Vec3::new(0.0, neck_r + 0.06 * b, 0.99 * b);
            let mid_z = 0.88 * b;
            let tip_z = (0.98 - 0.2 * hs) * b;
            let mid = Vec3::new(0.0, back_at(mid_z) + 0.035 * b, mid_z);
            let tip = Vec3::new(0.0, back_at(tip_z) + 0.02 * b, tip_z);
            let base_w = 0.2 * hs.sqrt() * b;
            let it = g.cap(top, mid, base_w * 0.5, base_w * 0.42, kb * 0.8, Some(c));
            it.pattern = cloth_folds(0.045 * b, 0.008 * b);
            it.dir = Some(-Vec3::Z);
            let it = g.cone(mid, tip, base_w * 0.42, 0.012 * b, kb * 0.8, Some(c));
            it.pattern = cloth_folds(0.045 * b, 0.008 * b);
            it.dir = Some(-Vec3::Z);
            // Nested folds curve around the shoulders and meet at the hood point.
            if spec.cloak.is_some() {
                for row in 0..3 {
                    let f = row as f64 * 0.5;
                    let z = mid_z + (tip_z - mid_z) * (0.14 + 0.74 * f);
                    let radius = (0.035 - 0.009 * f) * b;
                    let center = Vec3::new(0.0, back_at(z) + base_w * (0.35 - 0.24 * f), z);
                    for s in [-1.0, 1.0] {
                        let high = z + (0.97 * b - z) * 0.72;
                        let side = Vec3::new(s * base_w * 0.65, back_at(high) - 0.04 * b, high);
                        let join = (center + side) * 0.5 + Vec3::new(0.0, 0.015 * b, -0.012 * b);
                        g.cap(center, join, radius, radius, kb * 0.45, Some(c));
                        g.cap(join, side, radius, radius * 0.72, kb * 0.45, Some(c));
                    }
                }
            }
            // Shadowed opening of the hood under its top fold.
            let it = g.ell(top + Vec3::new(0.0, 0.035 * b, -0.02 * b), Vec3::new(base_w * 0.32, 0.02 * b, base_w * 0.22), Vec3::ZERO, 0.01 * b, Some(shade(c, 0.45)));
            it.paint = true;
            marks.push(("hood_tip", g.w(tip)));
        }
        if let Some(sc) = spec.straps {
            let gold = spec.trim.unwrap_or(rgb(0.85, 0.64, 0.3));
            let fy = |z: f64| -(0.084 + 0.012 * ((z / b - 0.66) / 0.24).clamp(0.0, 1.0)) * b * wb.sqrt();
            for s in [1.0f64, -1.0] {
                let pts = [Vec3::new(s * 0.085 * b, 0.0, 0.965 * b), Vec3::new(s * 0.07 * b, fy(0.9 * b), 0.9 * b), Vec3::new(0.0, fy(0.79 * b) - 0.004 * b, 0.79 * b), Vec3::new(-s * 0.075 * b, fy(0.69 * b), 0.69 * b)];
                for w in pts.windows(2) {
                    let r = if spec.detail { 0.015 * b } else { 0.011 * b };
                    g.cap(w[0], w[1], r, r, kb * 0.05, Some(sc));
                    if spec.detail {
                        let edge = Vec3::new(s * 0.007, -0.013, 0.0) * b;
                        for j in 0..5 {
                            let a = w[0] + (w[1] - w[0]) * ((j as f64 + 0.2) / 5.0) + edge;
                            let end = a + (w[1] - w[0]) * 0.1;
                            g.cap(a, end, b * 0.0038, b * 0.0038, b * 0.0015, Some(gold)).paint = true;
                        }
                    }
                }
                let m = Vec3::new(s * 0.055 * b, fy(0.845 * b) - 0.012 * b, 0.845 * b);
                g.torus(m, 0.016 * b, 0.0045 * b, Vec3::new(90.0, 0.0, 0.0), kb * 0.05, Some(gold));
                g.ball(m, 0.011 * b, kb * 0.05, Some(shade(gold, 0.8)));
            }
        }
        marks.push(("chest", g.w(Vec3::new(0.0, -0.08 * b, 0.82 * b))));
        marks.push(("waist", g.w(Vec3::new(0.0, -0.085 * b, 0.665 * b))));
        marks.push(("back", g.w(Vec3::new(0.0, 0.09 * b, 0.82 * b))));
    }

    // Head: features in head units, chin at the origin, facing -Y.
    marks.push(("chin", g.w(Vec3::new(0.0, 0.0, bh))));
    if !spec.draw_head {
        if spec.runes {
            for it in g.items.iter_mut() {
                it.trim_runes = it.trim.is_some();
            }
        }
        return Ok(FigureOut { items: g.items, marks });
    }
    let pivot = Vec3::new(0.0, 0.05 * u, bh);
    let (tilt, turn) = (spec.head_tilt, spec.head_turn);
    let hp = |q: Vec3| -> Vec3 { (q * u - Vec3::new(0.0, 0.05 * u, 0.0)).rotate_x(-tilt.to_radians()).rotate_z(turn.to_radians()) + pivot };
    let hrot = Vec3::new(-tilt, 0.0, turn);
    let hk = u * 0.06;
    g.ell(hp(Vec3::new(0.0, 0.06, 0.6)), Vec3::new(0.34, 0.41, 0.4) * u, hrot, kb.min(u * 0.15), Some(skin));
    g.ell(hp(Vec3::new(0.0, -0.13, 0.36)), Vec3::new(0.28, 0.25, 0.32) * u, hrot, hk * 2.0, Some(skin));
    g.cap(hp(Vec3::new(0.0, -0.2, 0.3)), hp(Vec3::new(0.0, -0.27, 0.075)), 0.19 * u, 0.1 * u, hk * 1.6, Some(skin));
    for s in [1.0, -1.0] {
        g.ball(hp(Vec3::new(s * 0.2, -0.03, 0.2)), 0.1 * u, hk * 2.0, Some(skin));
        g.ball(hp(Vec3::new(s * 0.19, -0.24, 0.42)), 0.08 * u, hk * 1.3, Some(skin));
    }
    g.cap(hp(Vec3::new(-0.19, -0.335, 0.555)), hp(Vec3::new(0.19, -0.335, 0.555)), 0.05 * u, 0.05 * u, hk, Some(skin));
    let white = rgb(0.84, 0.8, 0.74);
    for s in [1.0, -1.0] {
        let it = g.ball(hp(Vec3::new(s * 0.14, -0.39, 0.49)), 0.07 * u, hk * 0.6, None);
        it.subtract = true;
        g.ball(hp(Vec3::new(s * 0.14, -0.315, 0.488)), 0.06 * u, 0.0, Some(white));
        let it = g.ball(hp(Vec3::new(s * 0.14, -0.375, 0.486)), 0.034 * u, u * 0.005, Some(spec.eyes));
        it.paint = true;
        let it = g.ball(hp(Vec3::new(s * 0.14, -0.385, 0.486)), 0.016 * u, u * 0.003, Some(rgb(0.05, 0.04, 0.04)));
        it.paint = true;
        if spec.detail {
            g.ball(hp(Vec3::new(s * 0.14 - 0.012, -0.373, 0.499)), 0.011 * u, 0.002 * u, Some(rgb(1.0, 0.98, 0.88))).paint = true;
            let flush = [skin[0], skin[1] * 0.79, skin[2] * 0.76, skin[3]];
            g.ell(hp(Vec3::new(s * 0.2, -0.315, 0.39)), Vec3::new(0.092, 0.06, 0.04) * u, hrot, 0.066 * u, Some(flush)).paint = true;
        }
        g.cap(hp(Vec3::new(s * 0.075, -0.375, 0.528)), hp(Vec3::new(s * 0.205, -0.35, 0.522)), 0.024 * u, 0.02 * u, hk * 0.4, Some(skin));
        let it = g.cap(hp(Vec3::new(s * 0.08, -0.4, 0.51)), hp(Vec3::new(s * 0.2, -0.375, 0.505)), 0.014 * u, 0.012 * u, u * 0.006, Some(rgb(0.16, 0.1, 0.08)));
        it.paint = true;
        g.ell(hp(Vec3::new(s * 0.335, 0.02, 0.45)), Vec3::new(0.045, 0.09, 0.15) * u, Vec3::new(-tilt, 0.0, turn + s * 15.0), hk * 0.5, Some(skin));
        let brow = hair.map(|h| shade(h, 0.85)).unwrap_or(shade(skin, 0.6));
        g.cap(hp(Vec3::new(s * 0.06, -0.385, 0.585)), hp(Vec3::new(s * 0.215, -0.355, 0.575)), 0.026 * u, 0.018 * u, hk * 0.3, Some(brow));
    }
    g.cap(hp(Vec3::new(0.0, -0.385, 0.5)), hp(Vec3::new(0.0, -0.465, 0.335)), 0.035 * u, 0.048 * u, hk * 0.6, Some(skin));
    g.ball(hp(Vec3::new(0.0, -0.455, 0.325)), 0.052 * u, hk * 0.6, Some(skin));
    for s in [1.0, -1.0] {
        g.ball(hp(Vec3::new(s * 0.05, -0.415, 0.31)), 0.036 * u, hk * 0.5, Some(skin));
    }
    if spec.detail {
        for s in [-1.0, 1.0] {
            g.ball(hp(Vec3::new(s * 0.042, -0.448, 0.298)), 0.015 * u, 0.003 * u, Some(shade(skin, 0.42))).subtract = true;
        }
    }
    let lips = spec.lips.unwrap_or([skin[0] * 0.9, skin[1] * 0.68, skin[2] * 0.66, 1.0]);
    g.cap(hp(Vec3::new(-0.08, -0.395, 0.235)), hp(Vec3::new(0.08, -0.395, 0.235)), 0.024 * u, 0.024 * u, hk * 0.5, Some(lips));
    g.cap(hp(Vec3::new(-0.06, -0.385, 0.192)), hp(Vec3::new(0.06, -0.385, 0.192)), 0.027 * u, 0.027 * u, hk * 0.5, Some(lips));
    let it = g.cap(hp(Vec3::new(-0.09, -0.435, 0.213)), hp(Vec3::new(0.09, -0.435, 0.213)), 0.011 * u, 0.011 * u, u * 0.01, None);
    it.subtract = true;
    if let Some(hc) = hair {
        if spec.hair_style != HairStyle::Bald {
            let it = g.ell(hp(Vec3::new(0.0, 0.1, 0.67)), Vec3::new(0.38, 0.43, 0.42) * u, hrot, hk * 0.8, Some(hc));
            it.pattern = Pattern::Noise { size: 0.12 * u, depth: 0.02 * u };
            for s in [1.0, -1.0] {
                g.cap(hp(Vec3::new(s * 0.3, -0.02, 0.62)), hp(Vec3::new(s * 0.31, 0.04, 0.42)), 0.07 * u, 0.06 * u, hk, Some(hc));
            }
        }
        match spec.hair_style {
            HairStyle::Long => {
                let it = g.ell(hp(Vec3::new(0.0, 0.2, 0.22)), Vec3::new(0.37, 0.24, 0.56) * u, hrot, hk * 1.5, Some(hc));
                it.pattern = Pattern::Folds { size: 0.07 * u, depth: 0.02 * u };
                it.dir = Some(-Vec3::Z);
                for s in [1.0, -1.0] {
                    let it = g.cap(hp(Vec3::new(s * 0.31, -0.02, 0.52)), hp(Vec3::new(s * 0.3, 0.06, -0.2)), 0.085 * u, 0.065 * u, hk, Some(hc));
                    it.pattern = Pattern::Folds { size: 0.05 * u, depth: 0.018 * u };
                }
            }
            HairStyle::Bun => {
                g.ball(hp(Vec3::new(0.0, 0.3, 0.9)), 0.17 * u, hk, Some(hc));
            }
            _ => {}
        }
    }
    if let Some(bc) = spec.beard {
        let len = spec.beard_len.max(0.05);
        for s in [1.0, -1.0] {
            g.ball(hp(Vec3::new(s * 0.19, -0.13, 0.24)), 0.11 * u, hk, Some(bc));
        }
        let bw = spec.beard_w.clamp(0.6, 2.5);
        let it = g.cap(hp(Vec3::new(0.0, -0.17, 0.2)), hp(Vec3::new(0.0, -0.36 - 0.07 * len, 0.2 - len)), 0.2 * u * bw.sqrt(), 0.068 * u * bw.sqrt(), hk * 1.5, Some(bc));
        it.pattern = Pattern::Folds { size: 0.095 * u, depth: 0.018 * u };
        if bw > 1.05 {
            // Full beards flare into side lobes from the cheeks.
            for s in [1.0, -1.0] {
                let it = g.cap(hp(Vec3::new(s * 0.2, -0.12, 0.26)), hp(Vec3::new(s * 0.1 * bw, -0.24, 0.2 - 0.64 * len)), 0.14 * u * bw.sqrt(), 0.05 * u, hk * 1.2, Some(bc));
                it.pattern = Pattern::Folds { size: 0.095 * u, depth: 0.018 * u };
            }
        }
        if spec.detail {
            let width = bw.sqrt();
            for i in -2i32..=2 {
                let x = i as f64 * 0.081 * width;
                let f = i.abs() as f64 * 0.5;
                let length = len * (1.0 - f * 0.32);
                let root = hp(Vec3::new(x, -0.36 + 0.07 * f, 0.18));
                let mid = hp(Vec3::new(x * 0.96, -0.45 + 0.055 * f, 0.18 - length * 0.46));
                let tip = hp(Vec3::new(x * 0.56, -0.47 + 0.05 * f, 0.16 - length));
                let tint = shade(bc, 0.86 + 0.045 * (i % 2) as f32);
                for (a, b, ra, rb) in [(root, mid, 0.073, 0.069), (mid, tip, 0.069, 0.016)] {
                    let lock = g.cap(a, b, ra * u, rb * u, 0.026 * u, Some(tint));
                    lock.color2 = Some(bc);
                    lock.pattern = Pattern::Fur { size: 0.085 * u, depth: 0.009 * u };
                }
            }
        }
        for s in [1.0, -1.0] {
            g.cap(hp(Vec3::new(s * 0.02, -0.45, 0.275)), hp(Vec3::new(s * 0.16 * bw.sqrt(), -0.4, 0.16)), 0.045 * u * bw.sqrt(), 0.026 * u, hk * 0.4, Some(bc));
        }
    }
    marks.push(("head_top", g.w(hp(Vec3::new(0.0, 0.06, 1.0)))));
    if spec.runes {
        for it in g.items.iter_mut() {
            it.trim_runes = it.trim.is_some();
        }
    }
    marks.push(("head", g.w(hp(Vec3::new(0.0, 0.0, 0.55)))));
    marks.push(("face", g.w(hp(Vec3::new(0.0, -0.45, 0.45)))));
    Ok(FigureOut { items: g.items, marks })
}

/// Palm from three blended capsules, curled fingers and an opposed thumb. `n` is the palm normal.
#[allow(clippy::too_many_arguments)]
fn hand(g: &mut Gen, wrist: Vec3, f: Vec3, n: Vec3, side: f64, len: f64, grip: f64, col: Rgba) {
    let grip = grip.clamp(0.0, 1.0);
    let thumb_dir = (f.cross(n) * -side).normalized();
    let k = len * 0.06;
    for o in [-0.13, 0.0, 0.13] {
        let a = wrist + f * (0.08 * len) + thumb_dir * (o * len * 0.8);
        let b = wrist + f * (0.44 * len) + thumb_dir * (o * len);
        g.cap(a, b, 0.085 * len, 0.08 * len, k, Some(col));
    }
    g.ball(wrist + f * (0.2 * len) + thumb_dir * (0.13 * len) + n * (0.04 * len), 0.1 * len, k, Some(col));
    let fingers = [(0.15, 0.42), (0.05, 0.46), (-0.05, 0.43), (-0.15, 0.35)];
    let curls = [80.0, 95.0, 70.0];
    for (idx, (off, fl)) in fingers.iter().enumerate() {
        let spread = (idx as f64 - 1.5) * -0.08 * (1.0 - grip);
        let mut p = wrist + f * (0.5 * len) + thumb_dir * (off * len);
        let mut ang: f64 = 0.0;
        let segs = [0.45, 0.3, 0.25];
        let mut r = 0.062 * len;
        for (j, sl) in segs.iter().enumerate() {
            ang += (12.0 + (curls[j] - 12.0) * grip).to_radians();
            let base_dir = (f + thumb_dir * spread).normalized();
            let d = base_dir * ang.cos() + n * ang.sin();
            let q = p + d * (fl * sl * len);
            g.cap(p, q, r, r * 0.88, if j == 0 { k * 0.5 } else { 0.0 }, Some(col));
            p = q;
            r *= 0.88;
        }
    }
    let t0 = wrist + f * (0.14 * len) + thumb_dir * (0.2 * len) + n * (0.05 * len);
    let open_dir = (f * 0.55 + thumb_dir * 0.65 + n * 0.35).normalized();
    let grip_dir = (f * 0.75 + n * 0.55 - thumb_dir * 0.2).normalized();
    let td = (open_dir * (1.0 - grip) + grip_dir * grip).normalized();
    let t1 = t0 + td * (0.24 * len);
    let td2 = (td * 0.8 + n * 0.2 * grip - thumb_dir * 0.2 * grip).normalized();
    g.cap(t0, t1, 0.07 * len, 0.06 * len, k * 0.6, Some(col));
    g.cap(t1, t1 + td2 * (0.2 * len), 0.06 * len, 0.05 * len, 0.0, Some(col));
}
