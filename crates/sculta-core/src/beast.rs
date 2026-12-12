//! Quadruped generator for `sculpt`: proportioned deer / horse / dog bodies with jointed legs,
//! a head with muzzle, ears and eyes, tail, chest ruff, belly paint and procedural antlers.
//! Model space: ground point under the body center, +Z up, the animal faces -Y.

use crate::figure::Rgba;
use crate::math::Vec3;
use crate::sdf::{Pattern, SdfItem, SdfShape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Species {
    Deer,
    Horse,
    Dog,
}

#[derive(Clone, Debug)]
pub struct BeastSpec {
    pub base: Vec3,
    /// Withers (shoulder) height.
    pub height: f64,
    pub species: Species,
    pub facing: f64,
    pub build: f64,
    pub coat: Rgba,
    pub belly: Option<Rgba>,
    pub ruff: Option<Rgba>,
    pub hooves: Rgba,
    pub nose: Rgba,
    pub eyes: Rgba,
    pub antlers: Option<Rgba>,
    /// Antler length relative to the default rack.
    pub antler_size: f64,
    /// Number of tines per antler.
    pub tines: u32,
    pub mane: Option<Rgba>,
    pub tail: f64,
    pub head_turn: f64,
    pub neck_lift: f64,
    /// Walk phase stride in degrees (0 = standing square).
    pub stride: f64,
    pub fur: bool,
    pub detail: bool,
    pub k: f64,
}

impl BeastSpec {
    pub fn new(base: Vec3, height: f64) -> Self {
        Self {
            base,
            height,
            species: Species::Deer,
            facing: 0.0,
            build: 1.0,
            coat: [0.55, 0.36, 0.22, 1.0],
            belly: None,
            ruff: None,
            hooves: [0.18, 0.13, 0.1, 1.0],
            nose: [0.12, 0.09, 0.08, 1.0],
            eyes: [0.06, 0.05, 0.05, 1.0],
            antlers: None,
            antler_size: 1.0,
            tines: 4,
            mane: None,
            tail: 1.0,
            head_turn: 0.0,
            neck_lift: 0.0,
            stride: 0.0,
            fur: true,
            detail: false,
            k: -1.0,
        }
    }
}

pub struct BeastOut {
    pub items: Vec<SdfItem>,
    pub marks: Vec<(&'static str, Vec3)>,
}

struct G {
    items: Vec<SdfItem>,
    base: Vec3,
    face: f64,
}

impl G {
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
    fn leaf(&mut self, a: Vec3, b: Vec3, w: f64, t: f64, cup: f64, up: Vec3, k: f64, col: Option<Rgba>) -> &mut SdfItem {
        let (a, b) = (self.w(a), self.w(b));
        let up = up.rotate_z(self.face);
        self.push(SdfShape::Leaf { a, b, w, t, bend: 0.0, cup, up }, k, col)
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0]
}

/// Species proportions, all in withers heights.
struct Prop {
    body_len: f64,
    body_r: f64,
    neck_up: f64,
    neck_len: f64,
    head_len: f64,
    muzzle_r: f64,
    leg_r: f64,
    ear_len: f64,
    tail_len: f64,
    hooves: bool,
}

fn props(s: Species) -> Prop {
    match s {
        Species::Deer => Prop { body_len: 0.74, body_r: 0.245, neck_up: 66.0, neck_len: 0.40, head_len: 0.34, muzzle_r: 0.064, leg_r: 0.042, ear_len: 0.17, tail_len: 0.22, hooves: true },
        Species::Horse => Prop { body_len: 0.95, body_r: 0.23, neck_up: 50.0, neck_len: 0.5, head_len: 0.4, muzzle_r: 0.06, leg_r: 0.045, ear_len: 0.09, tail_len: 0.55, hooves: true },
        Species::Dog => Prop { body_len: 0.85, body_r: 0.2, neck_up: 40.0, neck_len: 0.3, head_len: 0.3, muzzle_r: 0.06, leg_r: 0.05, ear_len: 0.12, tail_len: 0.4, hooves: false },
    }
}

/// Build a quadruped as smooth-blended shapes plus landmark points.
pub fn build_beast(spec: &BeastSpec) -> Result<BeastOut, String> {
    if !(spec.height > 0.0) {
        return Err("beast height must be > 0".into());
    }
    let h = spec.height;
    let p = props(spec.species);
    let wb = spec.build.clamp(0.6, 1.8);
    let kb = if spec.k >= 0.0 { spec.k } else { h * 0.04 };
    let coat = spec.coat;
    let belly = spec.belly.unwrap_or(mix(coat, [0.92, 0.86, 0.74, 1.0], 0.55));
    let fur = |size: f64| {
        if !spec.fur {
            Pattern::None
        } else if spec.detail {
            Pattern::Fur { size: size * h * 0.77, depth: size * 0.022 * h }
        } else {
            Pattern::Noise { size: size * h, depth: size * 0.05 * h }
        }
    };
    let mut g = G { items: Vec::new(), base: spec.base, face: spec.facing.to_radians() };
    let mut marks: Vec<(&'static str, Vec3)> = Vec::new();

    let half = p.body_len * 0.5 * h;
    let br = p.body_r * h * wb.sqrt();
    let body_z = h - br * 0.75;
    // Torso: chest, barrel and hindquarters.
    let it = g.ell(Vec3::new(0.0, -half * 0.55, body_z - 0.02 * h), Vec3::new(br * 0.88, br * 1.05, br * 1.12), Vec3::ZERO, kb, Some(coat));
    it.pattern = fur(0.06);
    if spec.detail {
        it.dir = Some(Vec3::new(0.0, 0.65, -1.0).rotate_z(spec.facing.to_radians()));
        it.color2 = Some(mix(coat, belly, 0.29));
    }
    let it = g.ell(Vec3::new(0.0, 0.0, body_z), Vec3::new(br * 0.92, half * 0.8, br * 0.95), Vec3::ZERO, kb, Some(coat));
    it.pattern = fur(0.06);
    if spec.detail {
        it.dir = Some(Vec3::new(0.0, 0.65, -1.0).rotate_z(spec.facing.to_radians()));
        it.color2 = Some(mix(coat, belly, 0.29));
    }
    let it = g.ell(Vec3::new(0.0, half * 0.6, body_z + 0.01 * h), Vec3::new(br * 0.92, br * 1.05, br * 1.02), Vec3::ZERO, kb, Some(coat));
    it.pattern = fur(0.06);
    if spec.detail {
        it.dir = Some(Vec3::new(0.0, 0.65, -1.0).rotate_z(spec.facing.to_radians()));
        it.color2 = Some(mix(coat, belly, 0.29));
    }
    // Pale belly and rump patch.
    g.ell(Vec3::new(0.0, 0.0, body_z - br * 0.85), Vec3::new(br * 0.75, half * 0.75, br * 0.35), Vec3::ZERO, br * 0.25, Some(belly)).paint = true;
    g.ell(Vec3::new(0.0, half * 0.95, body_z - 0.02 * h), Vec3::new(br * 0.5, br * 0.35, br * 0.55), Vec3::ZERO, br * 0.2, Some(belly)).paint = true;

    if spec.detail {
        g.ell(Vec3::new(0.0, -half * 0.07, body_z - br), Vec3::new(br * 0.87, half * 0.94, br * 0.32), Vec3::ZERO, br * 0.1, Some(belly)).paint = true;
    }

    // Legs: (x, shoulder y, hind?) with jointed segments; stride swings them in opposite pairs.
    let leg_len = body_z - br * 0.6;
    let lr = p.leg_r * h * wb.sqrt();
    for (lx, front) in [(1.0f64, true), (-1.0, true), (1.0, false), (-1.0, false)] {
        let x = lx * br * 0.55;
        let swing = spec.stride.to_radians() * if front == (lx > 0.0) { 1.0 } else { -1.0 } * 0.5;
        let y0 = if front { -half * 0.62 } else { half * 0.62 };
        let top = Vec3::new(x, y0, body_z - br * 0.2);
        let foot_y = y0 + leg_len * swing.sin();
        let foot = Vec3::new(x * 0.95, foot_y, 0.03 * h);
        let (j1, j2) = if front {
            // Elbow, knee (carpus) and fetlock stack nearly vertically.
            (top + Vec3::new(0.0, 0.02 * h, -leg_len * 0.38), Vec3::new(x * 0.95, foot_y - 0.01 * h, 0.3 * h))
        } else {
            // Stifle forward, hock backward: the hind leg's zigzag.
            (top + Vec3::new(0.0, -0.08 * h, -leg_len * 0.35), Vec3::new(x * 0.95, foot_y + 0.09 * h, 0.33 * h))
        };
        let fet = Vec3::new(foot.x, foot.y - 0.01 * h, 0.09 * h);
        let upper_r = if front { lr * 2.2 } else { lr * 2.8 };
        let it = g.cap(top, j1, upper_r, lr * 1.3, kb * 0.8, Some(coat));
        it.pattern = fur(0.05);
        g.cap(j1, j2, lr * 1.25, lr * 0.95, kb * 0.3, Some(coat));
        g.ball(j2, lr * 1.05, kb * 0.2, Some(coat));
        g.cap(j2, fet, lr * 0.85, lr * 0.8, kb * 0.2, Some(mix(coat, belly, 0.2)));
        // Pale sock above the hoof.
        g.cap(fet + Vec3::new(0.0, 0.0, 0.05 * h), fet, lr * 0.95, lr * 1.0, lr * 0.3, Some(belly)).paint = true;
        if p.hooves {
            g.ball(fet, lr * 0.95, kb * 0.1, Some(mix(coat, spec.hooves, 0.4)));
            let it = g.cone(fet + Vec3::new(0.0, -0.005 * h, -0.01 * h), Vec3::new(foot.x, foot.y - 0.025 * h, 0.0), lr * 0.9, lr * 1.15, kb * 0.05, Some(spec.hooves));
            it.k = lr * 0.2;
            let _ = it;
        } else {
            let it = g.ell(Vec3::new(foot.x, foot.y - 0.03 * h, lr * 0.9), Vec3::new(lr * 1.25, lr * 1.6, lr * 0.9), Vec3::ZERO, kb * 0.2, Some(coat));
            it.pattern = fur(0.03);
        }
        let name = match (front, lx > 0.0) {
            (true, true) => "lf_foot",
            (true, false) => "rf_foot",
            (false, true) => "lh_foot",
            (false, false) => "rh_foot",
        };
        marks.push((name, g.w(Vec3::new(foot.x, foot.y, 0.0))));
    }

    // Neck rises from the chest toward the head.
    let up = (p.neck_up + spec.neck_lift).to_radians();
    let n0 = Vec3::new(0.0, -half * 0.75, body_z + br * 0.25);
    let ndir = Vec3::new(0.0, -up.cos(), up.sin());
    let nl = p.neck_len * h;
    let n1 = n0 + ndir * (nl * 0.55);
    let n2 = n0 + ndir * nl;
    let it = g.cap(n0, n1, br * 0.66, br * 0.5, kb * 1.2, Some(coat));
    it.pattern = fur(0.05);
    let it = g.cap(n1, n2, br * 0.45, br * 0.36, kb * 0.8, Some(coat));
    it.pattern = fur(0.05);
    if let Some(rc) = spec.ruff {
        // Shaggy throat and chest ruff: soft base plus overlapping pointed tufts hanging down.
        let it = g.ell(n0 + ndir * (nl * 0.35) + Vec3::new(0.0, -br * 0.3, -br * 0.15), Vec3::new(br * 0.5, br * 0.42, nl * 0.4), Vec3::new(-(90.0 - p.neck_up), 0.0, 0.0), kb * 1.5, Some(rc));
        it.pattern = fur(0.04);
        let it = g.ell(Vec3::new(0.0, -half * 0.95, body_z - br * 0.1), Vec3::new(br * 0.6, br * 0.35, br * 0.65), Vec3::ZERO, kb * 1.5, Some(rc));
        it.pattern = fur(0.04);
        // Cream bib painted under the tufts so blended colours stay pale.
        let fwd0 = Vec3::new(0.0, -up.sin(), -up.cos());
        g.cap(n0 + fwd0 * (br * 0.4), n2 + fwd0 * (br * 0.3), br * 0.45, br * 0.3, br * 0.2, Some(rc)).paint = true;
        g.ell(Vec3::new(0.0, -half * 0.75, body_z - br * 0.1), Vec3::new(br * 0.85, br * 0.6, br * 0.8), Vec3::ZERO, br * 0.2, Some(rc)).paint = true;
        // Tufts sit on the throat and chest surface (front of the neck axis), blended in, tips hanging down.
        let tl = br * 0.57;
        let fwd = Vec3::new(0.0, -up.sin(), -up.cos());
        for row in 0..5 {
            let f = row as f64 / 4.0;
            let (c, rad) = if row < 3 {
                (n0 + ndir * (nl * (0.75 - 0.3 * row as f64)), br * (0.62 + 0.15 * f))
            } else {
                (Vec3::new(0.0, -half * 0.55, body_z - br * (-0.24 + 1.35 * (f - 0.5))), br * 0.95)
            };
            let n = 3 + row.min(2);
            for i in 0..n {
                let a = (i as f64 / (n - 1) as f64 - 0.5) * if row < 3 { 1.9 } else { 2.05 };
                let nrm = (fwd * a.cos() + Vec3::new(a.sin(), 0.0, 0.0)).normalized();
                let nrm = if row < 3 { nrm } else { Vec3::new(a.sin(), -a.cos(), 0.0) };
                let at = c + nrm * (rad * if row < 3 { 0.72 } else { 0.9 });
                let tip = at + nrm * (tl * 0.42) + Vec3::new(0.0, 0.0, -tl * (0.63 + 0.59 * a.cos()));
                let col = mix(rc, [1.0, 0.98, 0.93, 1.0], if (i + row) % 2 == 0 { 0.15 } else { 0.4 });
                if spec.detail {
                    // Taper the bib to a V and stagger the locks where the throat turns into the chest.
                    let shift = Vec3::Z * (tl * (a.abs() * 0.37 + 0.13 * ((i + row) % 2) as f64));
                    let lock = g.leaf(at - nrm * (0.16 * tl), tip + shift, tl * 0.98, tl * 0.39, 0.045, nrm, kb * 0.82, Some(rc));
                    lock.color2 = Some(col);
                    lock.pattern = fur(0.043);
                } else {
                    g.leaf(at, tip, tl * 0.89, tl * 0.31, 0.07, nrm, kb * 0.4, Some(col));
                }
            }
        }
    }
    if let Some(mc) = spec.mane {
        let it = g.cap(n0 + Vec3::new(0.0, br * 0.3, br * 0.45), n2 + Vec3::new(0.0, br * 0.3, br * 0.2), br * 0.16, br * 0.12, kb * 0.4, Some(mc));
        it.pattern = Pattern::Folds { size: 0.03 * h, depth: 0.01 * h };
    }

    // Head: skull at the neck top, muzzle forward and down.
    let turn = spec.head_turn.to_radians();
    let hl = p.head_len * h;
    let hp = |q: Vec3| -> Vec3 { q.rotate_z(turn) + n2 };
    let skull_r = hl * 0.38;
    let skull = hp(Vec3::new(0.0, -hl * 0.12, skull_r * 0.55));
    let it = g.ell(skull, Vec3::new(skull_r * 0.95, skull_r * 1.1, skull_r), Vec3::ZERO, kb * 0.6, Some(coat));
    it.pattern = fur(0.03);
    let snout = hp(Vec3::new(0.0, -hl * 0.78, -hl * 0.06));
    let mr = p.muzzle_r * h;
    g.cap(skull + Vec3::new(0.0, -skull_r * 0.3, -skull_r * 0.1).rotate_z(turn), snout, skull_r * 0.72, mr, kb * 0.5, Some(coat));
    g.ball(snout + Vec3::new(0.0, -mr * 0.7, mr * 0.32).rotate_z(turn), mr * 0.56, kb * 0.15, Some(spec.nose));
    // Pale muzzle band and chin.
    g.cap(snout + Vec3::new(0.0, hl * 0.08, -mr * 0.5).rotate_z(turn), snout + Vec3::new(0.0, 0.0, -mr * 0.6).rotate_z(turn), mr * 1.12, mr * 1.1, mr * 0.18, Some(belly)).paint = true;
    for s in [1.0f64, -1.0] {
        let e = hp(Vec3::new(s * skull_r * 0.78, -hl * 0.28, skull_r * 0.7));
        g.ball(e, skull_r * 0.29, kb * 0.13, Some(mix(coat, belly, 0.75))).paint = true;
        g.ball(e, skull_r * 0.2, kb * 0.05, Some(spec.eyes));
        g.ball(e + Vec3::new(s * skull_r * 0.12, -skull_r * 0.13, skull_r * 0.085).rotate_z(turn), skull_r * 0.06, 0.0, Some([0.95, 0.95, 0.95, 1.0])).paint = true;
        if spec.detail {
            let brow = e + Vec3::new(s * 0.01, -0.04, 0.23).rotate_z(turn) * skull_r;
            let end = e + Vec3::new(s * 0.12, 0.19, 0.18).rotate_z(turn) * skull_r;
            g.cap(brow, end, skull_r * 0.084, skull_r * 0.055, kb * 0.13, Some(mix(coat, belly, 0.42)));
            let nostril = snout + Vec3::new(s * 0.31, -1.11, 0.4).rotate_z(turn) * mr;
            g.ball(nostril, mr * 0.145, mr * 0.055, Some([0.035, 0.018, 0.012, 1.0])).subtract = true;
            let mouth = snout + Vec3::new(s * 0.29, -0.89, -0.23).rotate_z(turn) * mr;
            let corner = snout + Vec3::new(s * 0.94, 0.44, -0.16).rotate_z(turn) * mr;
            g.cap(mouth, corner, mr * 0.09, mr * 0.06, mr * 0.04, Some(spec.nose)).paint = true;
        }
        // Ears sweep out and back from the top of the skull.
        let ea = hp(Vec3::new(s * skull_r * 0.6, -hl * 0.02, skull_r * 1.25));
        let eb = ea + Vec3::new(s * p.ear_len * h * 0.92, p.ear_len * h * 0.12, p.ear_len * h * 0.3).rotate_z(turn);
        let it = g.leaf(ea, eb, p.ear_len * h * 0.58, skull_r * 0.14, 0.45, Vec3::new(0.0, -1.0, 0.2), kb * 0.3, Some(coat));
        it.color2 = Some(mix(coat, belly, 0.6));
        if spec.detail {
            let inner = mix(coat, [0.44, 0.18, 0.13, 1.0], 0.6);
            let off = Vec3::new(0.0, -0.08, 0.0).rotate_z(turn) * skull_r;
            g.leaf(ea + (eb - ea) * 0.15 + off, ea + (eb - ea) * 0.89 + off,
                p.ear_len * h * 0.36, skull_r * 0.2, 0.25, Vec3::new(0.0, -1.0, 0.2).rotate_z(turn), kb * 0.08, Some(inner)).paint = true;
        }
    }
    marks.push(("head", g.w(skull)));
    marks.push(("nose", g.w(snout)));

    if let Some(ac) = spec.antlers {
        // A rising beam sweeps back far enough to separate the tines in profile.
        let al = 0.5 * h * spec.antler_size;
        let ar = 0.035 * h * spec.antler_size.sqrt();
        for s in [1.0f64, -1.0] {
            let root = hp(Vec3::new(s * skull_r * 0.45, -hl * 0.05, skull_r * 1.45));
            let pts: Vec<Vec3> = (0..=6)
                .map(|i| {
                    let t = i as f64 / 6.0;
                    let out = s * al * (1.12 * t - 0.38 * t * t * t);
                    let back = al * (0.5 * t + 0.18 * t * t);
                    root + Vec3::new(out, back, al * (0.42 * t + 0.46 * t * t * t)).rotate_z(turn)
                })
                .collect();
            g.ball(pts[0], ar * 1.35, kb * 0.2, Some(mix(ac, [0.35, 0.28, 0.2, 1.0], 0.5)));
            for (i, w) in pts.windows(2).enumerate() {
                let (r0, r1) = (ar * (1.0 - 0.11 * i as f64), ar * (1.0 - 0.11 * (i + 1) as f64));
                g.cap(w[0], w[1], r0, r1.max(ar * 0.25), if i == 0 { kb * 0.2 } else { ar * 0.3 }, Some(ac));
            }
            if spec.detail {
                let axis = (pts[1] - root).normalized();
                let burr = mix(ac, coat, 0.34);
                for t in [0.45, 0.92] {
                    let p = root + axis * (ar * t);
                    g.cone(p, p + axis * (ar * 0.27), ar * 1.4, ar * 1.31, ar * 0.12, Some(burr));
                }
            }
            let n = spec.tines.clamp(1, 7) as usize;
            for ti in 0..n {
                let t = 0.14 + 0.83 * ti as f64 / n as f64;
                let fi = t * 6.0;
                let (i0, f) = (fi.floor() as usize, fi.fract());
                let at = pts[i0.min(5)] + (pts[(i0 + 1).min(6)] - pts[i0.min(5)]) * f;
                let len = al * (0.38 - 0.14 * (t - 0.5).abs()) * if ti == 0 { 0.8 } else { 1.0 };
                // Brow tine points forward; upper tines rise forward-up and splay inward/outward alternately.
                let dir = match ti {
                    0 => Vec3::new(s * 0.08, -1.0, 0.76),
                    i if i % 2 == 1 => Vec3::new(-s * 0.25, -0.48, 1.0),
                    _ => Vec3::new(s * 0.72, -0.14, 0.9),
                };
                let dir = dir.rotate_z(turn).normalized();
                let mid = at + dir * (len * 0.55) + Vec3::new(0.0, -len * 0.06, -len * 0.04).rotate_z(turn);
                let tip = at + dir * len + Vec3::new(0.0, len * 0.12, len * 0.15).rotate_z(turn);
                let tr = ar * (0.8 - 0.25 * t);
                g.cap(at, mid, tr, tr * 0.7, ar * 0.25, Some(ac));
                g.cap(mid, tip, tr * 0.7, tr * 0.25, 0.0, Some(mix(ac, [0.95, 0.92, 0.85, 1.0], 0.4)));
            }
            marks.push((if s > 0.0 { "l_antler" } else { "r_antler" }, g.w(pts[6])));
        }
    }

    // Tail: deer have a short flag with a pale underside; horses a long fall of hair.
    if spec.tail > 0.0 {
        let tl = p.tail_len * h * spec.tail;
        let t0 = Vec3::new(0.0, half * 0.6 + br * 0.8, body_z + br * 0.45);
        let t1 = t0 + Vec3::new(0.0, tl * 0.36, tl * if spec.species == Species::Deer { -0.08 } else { -0.3 });
        let t2 = t1 + Vec3::new(0.0, tl * 0.2, -tl * 0.95);
        let tc = match spec.species { Species::Horse => spec.mane.unwrap_or(coat), Species::Deer => belly, Species::Dog => coat };
        let it = g.cap(t0, t1, br * 0.24, br * 0.22, kb * 0.5, Some(tc));
        it.pattern = Pattern::Folds { size: 0.02 * h, depth: 0.006 * h };
        let it = g.cap(t1, t2, br * 0.22, br * if spec.species == Species::Horse { 0.18 } else { 0.08 }, kb * 0.3, Some(tc));
        it.pattern = Pattern::Folds { size: 0.02 * h, depth: 0.006 * h };
        if spec.species == Species::Deer {
            g.cap(t0 + Vec3::new(0.0, 0.01 * h, -0.02 * h), t2, br * 0.18, br * 0.1, br * 0.1, Some(belly)).paint = true;
        }
        marks.push(("tail", g.w(t2)));
    }
    marks.push(("withers", g.w(Vec3::new(0.0, -half * 0.55, body_z + br))));
    marks.push(("back", g.w(Vec3::new(0.0, 0.0, body_z + br * 0.95))));
    Ok(BeastOut { items: g.items, marks })
}
