//! Signed-distance sculpting: smooth-blended organic primitives with surface patterns and painted
//! vertex colors, sampled on a sparse narrow-band grid and meshed by interpolated Surface Nets.

use crate::math::Vec3;
use crate::mesh::PolyMesh;
use smallvec::smallvec;

mod finish;
pub use finish::PaintStyle;

/// One SDF primitive. Rotations are XYZ Euler degrees about the primitive's own center.
#[derive(Clone, Debug)]
pub enum SdfShape {
    Ball { c: Vec3, r: f64 },
    /// Round cone between two centers; equal radii is a capsule.
    Capsule { a: Vec3, b: Vec3, ra: f64, rb: f64 },
    /// Sharp-edged capped cone; `rb = 0` gives a true point (teeth, claws, spikes).
    Cone { a: Vec3, b: Vec3, ra: f64, rb: f64 },
    Ellipsoid { c: Vec3, r: Vec3, rot: Vec3 },
    RoundBox { c: Vec3, half: Vec3, round: f64, rot: Vec3 },
    /// Round-headed opening or frame centered on its bounds, extruded along local Y.
    Arch { c: Vec3, half: Vec3, frame: f64, rot: Vec3 },
    /// Ring in the local XY plane.
    Torus { c: Vec3, major: f64, minor: f64, rot: Vec3 },
    /// Thin slab over a triangle (wing membranes, fins, leaves); `billow` bulges its middle along the normal.
    Tri { a: Vec3, b: Vec3, c: Vec3, t: f64, billow: f64 },
    /// Leaf blade from base `a` to tip `b`: pointed oval of max width `w`, thickness `t`, the tip
    /// drooping by `bend` (fraction of length) and the sides cupping up by `cup` (fraction of width); `up` is the face normal hint.
    Leaf { a: Vec3, b: Vec3, w: f64, t: f64, bend: f64, cup: f64, up: Vec3 },
    /// Faceted crystal: bipyramid of `facets` sides, girdle radius `r`, total height `h` along local Z (top 60%).
    Gem { c: Vec3, r: f64, h: f64, facets: u32, rot: Vec3 },
}

/// Hem ornaments painted just above a cap/cone trim band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotifKind {
    /// Four-point stars.
    Star,
    /// Pointed gold arches rising from the trim.
    Spikes,
    /// Outlined lozenges linked by a curved line along the hem.
    Crest,
}

/// Leaf frame: base, unit axis, side, face normal and length.
fn leaf_frame(a: Vec3, b: Vec3, up: Vec3) -> (Vec3, Vec3, Vec3, f64) {
    let ax = b - a;
    let len = ax.len().max(1e-9);
    let u = ax / len;
    let mut side = u.cross(up);
    if side.len() < 1e-6 {
        side = u.cross(Vec3::X);
    }
    let side = side.normalized();
    (u, side, side.cross(u), len)
}

/// Half-width of a leaf at parameter t in 0..1 (pointed at both ends, widest near 40%).
fn leaf_half(t: f64, w: f64) -> f64 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    w * 0.5 * 2.4 * t.sqrt() * (1.0 - t).powf(0.8)
}

/// Procedural surface relief, evaluated in the shape's local frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    None,
    /// Domed plates separated by grooves (Voronoi cells of `size`).
    Scales { size: f64, depth: f64 },
    /// Split, undulating grain stretched along the trunk or plank.
    Bark { size: f64, depth: f64 },
    /// Short tapered locks swept along the hair direction.
    Fur { size: f64, depth: f64 },
    /// Mirrored veins branching away from a leaf's center line.
    Ribs { size: f64, depth: f64 },
    /// Small four-lobed blooms covering a flower head.
    Florets { size: f64, depth: f64 },
    /// Running-bond blocks of height `size` with mortar grooves.
    Bricks { size: f64, depth: f64 },
    /// Fractal value noise: bark, skin wrinkles, rough stone.
    Noise { size: f64, depth: f64 },
    /// Overlapping roof-tile scales in staggered rows; each rises toward its free edge along the shape direction.
    Plates { size: f64, depth: f64 },
    /// Raised dark vein network, stretched along the shape direction (wing membranes, leaves).
    Veins { size: f64, depth: f64 },
    /// Cloth drapery: ridges running along the shape direction that deepen toward its far end (robes, cloaks, hair strands).
    Folds { size: f64, depth: f64 },
    /// Overlapping pointed leaves scattered over the surface (foliage clumps, hedges, bushes).
    Leaves { size: f64, depth: f64 },
    /// Irregular rounded masonry blocks laid in rough courses (stone walls, towers, wells).
    Stones { size: f64, depth: f64 },
    /// Wooden boards running along the shape direction with grooves and grain (doors, floors, barrels).
    Planks { size: f64, depth: f64 },
    /// Overlapping roof tiles in staggered rows climbing along `dir`; round shapes wrap the rows around the axis.
    Shingles { size: f64, depth: f64 },
}

impl Pattern {
    fn depth(&self) -> f64 {
        match *self {
            Pattern::None => 0.0,
            Pattern::Scales { depth, .. }
            | Pattern::Bricks { depth, .. }
            | Pattern::Noise { depth, .. }
            | Pattern::Bark { depth, .. }
            | Pattern::Ribs { depth, .. }
            | Pattern::Florets { depth, .. }
            | Pattern::Fur { depth, .. }
            | Pattern::Plates { depth, .. }
            | Pattern::Veins { depth, .. }
            | Pattern::Leaves { depth, .. }
            | Pattern::Stones { depth, .. }
            | Pattern::Planks { depth, .. }
            | Pattern::Shingles { depth, .. }
            | Pattern::Folds { depth, .. } => {
                depth.abs()
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct SdfItem {
    pub shape: SdfShape,
    pub subtract: bool,
    /// Blend radius with everything before it; 0 is a hard union/cut. For paint shapes: edge softness.
    pub k: f64,
    /// Display-sRGB RGBA painted into vertex colors; `None` keeps whatever color is underneath.
    pub color: Option<[f32; 4]>,
    /// Second color: the shape paints a gradient from `color` (start/center) to `color2` (end/rim).
    pub color2: Option<[f32; 4]>,
    /// Paint-only: colors vertices inside the shape without changing geometry.
    pub paint: bool,
    pub pattern: Pattern,
    /// Pattern direction (world space); `None` uses the shape axis for caps/cones/chains, else +Y (toward the tail).
    pub dir: Option<Vec3>,
    /// Hollow skin of this thickness inside the surface; caps and cones become open-ended tubes (garments, sleeves).
    pub shell: f64,
    /// Caps/cones: removes a front (-Y) wedge of this half-angle in degrees (open cloaks and robes).
    pub open: f64,
    /// Caps/cones: band of (width, color) painted along the far end and the open edges (hems, gold trim).
    pub trim: Option<(f64, [f32; 4])>,
    /// Trim is an embroidered band: edge lines plus a row of glyphs instead of a solid color.
    pub trim_runes: bool,
    /// Number of scallops and cut depth at the open end of a shell.
    pub scallop: Option<(u32, f64)>,
    /// Caps/cones: ornaments (kind, size, spacing, color) painted above the hem trim.
    pub motif: Option<(MotifKind, f64, f64, [f32; 4])>,
}

impl SdfItem {
    pub fn new(shape: SdfShape) -> Self {
        Self {
            shape,
            subtract: false,
            k: 0.0,
            color: None,
            color2: None,
            paint: false,
            pattern: Pattern::None,
            dir: None,
            shell: 0.0,
            open: 0.0,
            trim: None,
            trim_runes: false,
            scallop: None,
            motif: None,
        }
    }
}

/// Whole-model shading baked into vertex colors after meshing.
#[derive(Clone, Copy, Debug)]
pub struct SculptShade {
    pub style: PaintStyle,
    /// Blend from the classic color to the chosen finish.
    pub strength: f64,
    /// Fine color variation (size, amount), independent of geometry.
    pub grain: Option<(f64, f64)>,
    /// Darken crevices and grooves (0..1).
    pub cavity: f64,
    /// Lighten convex ridges and plate tops (0..1).
    pub ridge: f64,
    /// Fractal color variation: (feature size, amount 0..1).
    pub mottle: Option<(f64, f64)>,
    /// Coarsen the cell until the mesh has at most this many triangles (0 = no limit).
    pub max_faces: usize,
}

impl Default for SculptShade {
    fn default() -> Self {
        Self { style: PaintStyle::Classic, strength: 1.0, grain: None, cavity: 0.0, ridge: 0.0, mottle: None, max_faces: 0 }
    }
}

struct Prepared {
    item: SdfItem,
    /// Pattern direction in the shape's local frame (unit).
    pdir: Vec3,
    /// Shape is a limb around `pdir` (caps, cones): patterns wrap by angle.
    radial: bool,
    /// Caps/cones: start, unit axis, length, radii, and the front/side directions for `open`.
    axis: Option<Axis>,
    leaf: Option<(Vec3, Vec3, Vec3, f64)>,
    inv_rot: Option<[[f64; 3]; 3]>,
    origin: Vec3,
    lo: Vec3,
    hi: Vec3,
}

#[derive(Clone, Copy)]
struct Axis {
    a: Vec3,
    u: Vec3,
    len: f64,
    ra: f64,
    rb: f64,
    front: Vec3,
    side: Vec3,
}

fn transpose(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}

fn shape_bounds(s: &SdfShape) -> (Vec3, Vec3) {
    match *s {
        SdfShape::Ball { c, r } => (c - Vec3::splat(r), c + Vec3::splat(r)),
        SdfShape::Capsule { a, b, ra, rb } | SdfShape::Cone { a, b, ra, rb } => (
            (a - Vec3::splat(ra)).min(b - Vec3::splat(rb)),
            (a + Vec3::splat(ra)).max(b + Vec3::splat(rb)),
        ),
        SdfShape::Ellipsoid { c, r, .. } => {
            let m = r.x.max(r.y).max(r.z);
            (c - Vec3::splat(m), c + Vec3::splat(m))
        }
        SdfShape::Arch { c, half, .. } | SdfShape::RoundBox { c, half, .. } => {
            let m = half.len();
            (c - Vec3::splat(m), c + Vec3::splat(m))
        }
        SdfShape::Torus { c, major, minor, .. } => {
            let m = major + minor;
            (c - Vec3::splat(m), c + Vec3::splat(m))
        }
        SdfShape::Tri { a, b, c, t, billow } => {
            let m = Vec3::splat(t * 0.5 + billow.abs());
            (a.min(b).min(c) - m, a.max(b).max(c) + m)
        }
        SdfShape::Leaf { a, b, w, t, bend, cup, .. } => {
            let len = (b - a).len();
            let m = Vec3::splat(w * 0.6 + t + bend.abs() * len + cup.abs() * w);
            (a.min(b) - m, a.max(b) + m)
        }
        SdfShape::Gem { c, r, h, .. } => {
            let m = Vec3::splat(r.max(h * 0.6) * 1.15);
            (c - m, c + m)
        }
    }
}

fn round_cone(p: Vec3, a: Vec3, b: Vec3, r1: f64, r2: f64) -> f64 {
    let ba = b - a;
    let l2 = ba.dot(ba);
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    if l2 < 1e-18 || a2 <= 1e-18 {
        return ((p - a).len() - r1).min((p - b).len() - r2);
    }
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let w = pa * l2 - ba * y;
    let x2 = w.dot(w);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - r2;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - r1;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - r1
}

fn capped_cone(p: Vec3, a: Vec3, b: Vec3, ra: f64, rb: f64) -> f64 {
    let rba = rb - ra;
    let baba = (b - a).dot(b - a);
    if baba < 1e-18 {
        return (p - a).len() - ra.max(rb);
    }
    let papa = (p - a).dot(p - a);
    let paba = (p - a).dot(b - a) / baba;
    let x = (papa - paba * paba * baba).max(0.0).sqrt();
    let cax = (x - if paba < 0.5 { ra } else { rb }).max(0.0);
    let cay = (paba - 0.5).abs() - 0.5;
    let k = rba * rba + baba;
    let f = ((rba * (x - ra) + paba * baba) / k).clamp(0.0, 1.0);
    let cbx = x - ra - f * rba;
    let cby = paba - f;
    let s = if cbx < 0.0 && cay < 0.0 { -1.0 } else { 1.0 };
    s * (cax * cax + cay * cay * baba).min(cbx * cbx + cby * cby * baba).sqrt()
}

fn seg_dist2(e: Vec3, pe: Vec3) -> f64 {
    let t = (e.dot(pe) / e.dot(e).max(1e-18)).clamp(0.0, 1.0);
    (e * t - pe).len_sq()
}

fn tri_dist(p: Vec3, a: Vec3, b: Vec3, c: Vec3, billow: f64) -> f64 {
    let (ba, cb, ac) = (b - a, c - b, a - c);
    let nor = ba.cross(ac);
    let nl = nor.len();
    if nl < 1e-12 {
        return seg_dist2(ba, p - a).min(seg_dist2(cb, p - b)).min(seg_dist2(ac, p - c)).sqrt();
    }
    let n = nor / nl;
    let mut q = p;
    if billow != 0.0 {
        // Bulge peaks at the centroid and fades to zero along the edges (27uvw).
        let pp = p - n * (p - a).dot(n);
        let u = (c - b).cross(pp - b).dot(n) / nl;
        let v = (a - c).cross(pp - c).dot(n) / nl;
        let w = 1.0 - u - v;
        let bump = 27.0 * u.max(0.0) * v.max(0.0) * w.max(0.0);
        q = p - n * (billow * bump);
    }
    let (pa, pb, pc) = (q - a, q - b, q - c);
    let inside = ba.cross(nor).dot(pa).signum() + cb.cross(nor).dot(pb).signum() + ac.cross(nor).dot(pc).signum();
    let d2 = if inside < 2.0 {
        seg_dist2(ba, pa).min(seg_dist2(cb, pb)).min(seg_dist2(ac, pc))
    } else {
        let d = nor.dot(pa);
        d * d / nor.dot(nor)
    };
    d2.sqrt()
}

fn hash01(x: i64, y: i64, z: i64, salt: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D);
    h ^= h >> 31;
    h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn value_noise(p: Vec3) -> f64 {
    let (fx, fy, fz) = (p.x.floor(), p.y.floor(), p.z.floor());
    let (ix, iy, iz) = (fx as i64, fy as i64, fz as i64);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (ux, uy, uz) = (s(p.x - fx), s(p.y - fy), s(p.z - fz));
    let n = |dx: i64, dy: i64, dz: i64| hash01(ix + dx, iy + dy, iz + dz, 7);
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let x00 = lerp(n(0, 0, 0), n(1, 0, 0), ux);
    let x10 = lerp(n(0, 1, 0), n(1, 1, 0), ux);
    let x01 = lerp(n(0, 0, 1), n(1, 0, 1), ux);
    let x11 = lerp(n(0, 1, 1), n(1, 1, 1), ux);
    lerp(lerp(x00, x10, uy), lerp(x01, x11, uy), uz) * 2.0 - 1.0
}

/// Fractal noise in roughly [-1, 1].
fn fbm(p: Vec3) -> f64 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut q = p;
    for _ in 0..3 {
        sum += value_noise(q) * amp;
        q = q * 2.03 + Vec3::splat(17.1);
        amp *= 0.5;
    }
    sum / 0.875
}

/// Distance (in cell units) from `s` to the nearest Voronoi cell border, and squared distance to its own site.
fn voronoi_edge(s: Vec3) -> (f64, f64) {
    let (edge, dist, _) = voronoi_cell(s);
    (edge, dist)
}

fn voronoi_cell(s: Vec3) -> (f64, f64, Vec3) {
    let (cx, cy, cz) = (s.x.floor() as i64, s.y.floor() as i64, s.z.floor() as i64);
    let mut f1 = f64::INFINITY;
    let mut c1 = Vec3::ZERO;
    let mut feats = [Vec3::ZERO; 27];
    let mut n = 0;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (gx, gy, gz) = (cx + dx, cy + dy, cz + dz);
                let f = Vec3::new(
                    gx as f64 + 0.15 + 0.7 * hash01(gx, gy, gz, 1),
                    gy as f64 + 0.15 + 0.7 * hash01(gx, gy, gz, 2),
                    gz as f64 + 0.15 + 0.7 * hash01(gx, gy, gz, 3),
                );
                feats[n] = f;
                n += 1;
                let d = (s - f).len_sq();
                if d < f1 {
                    f1 = d;
                    c1 = f;
                }
            }
        }
    }
    let mut edge = f64::INFINITY;
    for &f in &feats[..n] {
        let dir = f - c1;
        let l = dir.len();
        if l > 1e-9 {
            edge = edge.min(((c1 + f) * 0.5 - s).dot(dir / l));
        }
    }
    (edge, f1, c1)
}

/// Frame around `d` whose second axis points as close to +Z (up) as possible.
fn frame_up(d: Vec3) -> (Vec3, Vec3) {
    let up = if d.z.abs() < 0.95 { Vec3::Z } else { Vec3::Y };
    let e2 = (up - d * up.dot(d)).normalized();
    (e2.cross(d).normalized(), e2)
}

/// Orthonormal frame (d, e1, e2) around a unit direction.
fn frame(d: Vec3) -> (Vec3, Vec3) {
    let helper = if d.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let e1 = d.cross(helper).normalized();
    (e1, d.cross(e1))
}

/// Relief offset (positive raises the surface) and groove amount 0..1 for coloring.
fn pattern_eval(pat: Pattern, q: Vec3, dir: Vec3, radial: bool, axis: Option<Axis>, seam_front: bool) -> (f64, f64) {
    match pat {
        Pattern::Folds { size, depth } => {
            let span = axis.map_or(0.0, |a| a.len);
            let s = size.max(1e-6);
            let u = q.dot(dir);
            let (e1, e2) = frame_up(dir);
            let (x, y) = (q.dot(e1), q.dot(e2));
            let across = if radial {
                // Vertical garments hide the phase seam at the back (or in the front opening); limbs put it underneath.
                let ang = if dir.z.abs() >= 0.95 && !seam_front { x.atan2(-y) } else { x.atan2(y) };
                ang * (x * x + y * y).sqrt()
            } else {
                x
            };
            let wob = 0.35 * value_noise(Vec3::new(across / s * 0.5, u / (s * 3.0), 3.7));
            let c = 0.5 + 0.5 * ((across / s + wob) * std::f64::consts::TAU).cos();
            let ramp = if span > 0.0 { (0.3 + 0.7 * u / span).clamp(0.3, 1.0) } else { 1.0 };
            let prof = c.powf(0.6);
            (depth * ramp * (prof - 1.0), (1.0 - prof) * ramp)
        }
        Pattern::Ribs { size, depth } => {
            let s = size.max(1e-6);
            let y = q.y.abs() / s;
            let branch = q.x / s - 0.56 * y - 0.13 * y * y;
            let rib = (1.0 - (branch - branch.round()).abs() * 6.0).max(0.0);
            let mid = (1.0 - y * 6.0).max(0.0);
            let relief = mid.max(0.68 * rib);
            (depth * relief, 0.14 * (1.0 - relief))
        }
        Pattern::Florets { size, depth } => {
            let q = q / size.max(1e-6);
            let (edge, _, site) = voronoi_cell(q);
            let (x, y) = frame(site.normalized());
            let delta = q - site;
            let (a, b) = (delta.dot(x), delta.dot(y));
            let r2 = a * a + b * b;
            let split = 4.0 * a * a * b * b / (r2 * r2 + 0.0001);
            let bud = (1.0 - 42.0 * r2).max(0.0);
            let petal = (edge * 5.0).clamp(0.0, 1.0) * (1.0 - 0.52 * split) * (1.0 - 0.44 * bud);
            (depth * (petal - 0.57), (1.0 - petal) * 0.75)
        }
        Pattern::Bark { size, depth } | Pattern::Fur { size, depth } => {
            let fur = matches!(pat, Pattern::Fur { .. });
            let q = q / size.max(1e-6);
            let v = q.dot(dir);
            // A 3D field keeps grain continuous around the back of a branch.
            let cross = q - dir * v;
            let flow = cross + dir * (v * if fur { 0.33 } else { 0.082 });
            let wave = value_noise(flow * 0.58);
            let grain = value_noise(flow * 1.85 + Vec3::new(wave, -wave, 0.37 * wave));
            let fine = value_noise(flow * 3.5 + Vec3::splat(0.55 * grain + wave));
            if fur {
                let tuft = 0.68 * grain + 0.32 * fine;
                (depth * tuft, (0.145 - 0.30 * tuft).clamp(0.0, 1.0))
            } else {
                let split = (1.0 - 3.6 * (grain + 0.07 * fine).abs()).max(0.0);
                let ridge = 0.30 * grain + 0.09 * fine + 0.27 * wave;
                (depth * (ridge - 0.73 * split), (0.86 * split + 0.25 * (0.5 - ridge)).clamp(0.0, 1.0))
            }
        }
        Pattern::Plates { size, depth } => {
            let s = size.max(1e-6);
            let (e1, e2) = frame_up(dir);
            let u = q.dot(dir) / s;
            let row = u.floor();
            // Staggered rows: odd rows shift half a scale sideways.
            let off = if (row as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let (x, y) = (q.dot(e1), q.dot(e2));
            let r2 = if radial {
                // Around a limb: columns by arc length, so scales wrap evenly; the seam sits underneath.
                let rho = (x * x + y * y).sqrt();
                let v = x.atan2(y) * rho / s + off;
                let dv = v - v.round();
                dv * dv * 3.0
            } else {
                let (v, w) = (x / s + off, y / s + off);
                let (dv, dw) = (v - v.round(), w - w.round());
                (dv * dv + dw * dw) * 2.0
            };
            // Rounded tongues: the free edge curves back toward the column center.
            let tf = ((u - row) + 0.45 * r2.min(1.0)).rem_euclid(1.0);
            // Ramp up toward the free edge, then a short slope down under the next scale.
            let rise = if tf < 0.86 { (tf / 0.86).powf(0.8) } else { (1.0 - tf) / 0.14 };
            let side = ((r2.sqrt() - 0.85) / 0.2).clamp(0.0, 1.0);
            let under = 1.0 - (tf / 0.2).clamp(0.0, 1.0);
            let h = depth * (rise * (1.0 - 0.2 * r2.min(1.0)) - 1.0 - 0.35 * side);
            (h, (under * 0.85).max(side * 0.5))
        }
        Pattern::Veins { size, depth } => {
            let (e1, e2) = frame(dir);
            let s = size.max(1e-6);
            // Cells stretched 3x along the direction give veins that flow outward.
            let st = Vec3::new(q.dot(dir) / (s * 3.0), q.dot(e1) / s, q.dot(e2) / s);
            let (edge, _) = voronoi_edge(st);
            let vein = 1.0 - (edge / 0.05).clamp(0.0, 1.0);
            let vein = vein * vein * (3.0 - 2.0 * vein);
            (depth * vein, vein)
        }
        Pattern::None => (0.0, 0.0),
        Pattern::Leaves { size, depth } => {
            let sq = q / size.max(1e-6);
            // Only the 2x2x2 cells nearest the sample can hold a leaf that reaches it.
            let lo = |v: f64| (v - 0.5).floor() as i64;
            let (cx, cy, cz) = (lo(sq.x), lo(sq.y), lo(sq.z));
            let mut best = -1.0f64;
            for dz in 0..=1 {
                for dy in 0..=1 {
                    for dx in 0..=1 {
                        let (ix, iy, iz) = (cx + dx, cy + dy, cz + dz);
                        let site = Vec3::new(ix as f64 + hash01(ix, iy, iz, 1), iy as f64 + hash01(ix, iy, iz, 2), iz as f64 + hash01(ix, iy, iz, 3));
                        // Leaves hang mostly downward-outward with a random twist.
                        let ax = Vec3::new(hash01(ix, iy, iz, 4) - 0.5, hash01(ix, iy, iz, 5) - 0.5, -0.6 - 0.4 * hash01(ix, iy, iz, 6)).normalized();
                        let v = sq - site;
                        let along = v.dot(ax);
                        let lateral = v - ax * along;
                        let t = along / 0.7;
                        if t.abs() >= 1.0 {
                            continue;
                        }
                        let u = 1.0 - t * t;
                        let lim2 = 0.38 * 0.38 * u * u.sqrt();
                        if lateral.dot(lateral) < lim2 {
                            let across = lateral.len();
                            let lim = lim2.sqrt();
                            let hgt = (1.0 - across / lim) * (0.6 + 0.4 * hash01(ix, iy, iz, 7)) - 0.15 * (t + 1.0);
                            best = best.max(hgt);
                        }
                    }
                }
            }
            let hgt = best.clamp(-1.0, 1.0);
            (depth * (hgt - 0.6), ((0.35 - hgt) * 1.4).clamp(0.0, 1.0))
        }
        Pattern::Stones { size, depth } => {
            // Stretch horizontally so cells form wide blocks in courses.
            let s = size.max(1e-6);
            let (edge, _) = voronoi_edge(Vec3::new(q.x / (s * 1.5), q.y / (s * 1.5), q.z / s));
            let block = (edge / 0.13).clamp(0.0, 1.0);
            let block = block * block * (3.0 - 2.0 * block);
            let chip = fbm(q / (s * 0.45)) * 0.25;
            (depth * (block * (0.85 + chip) - 1.0), 1.0 - block)
        }
        Pattern::Shingles { size, depth } => {
            let s = size.max(1e-6);
            let u = q.dot(dir);
            let (e1, e2) = frame_up(dir);
            let (x, y) = (q.dot(e1), q.dot(e2));
            let w = s * 1.3;
            let wrap = axis.filter(|ax| ax.u.dot(dir).abs() > 0.99);
            let rowf = u / s;
            let row = rowf.floor();
            // Each row's tiles have rounded bottoms (corners sit higher) and lie over the row below.
            let in_row = |r: f64| -> Option<(f64, f64, f64)> {
                let off = if (r as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 };
                // A fixed integer tile count per course closes the seam and keeps the joints straight.
                let a = if let Some(ax) = wrap {
                    let t = ((r + 0.5) * s * ax.u.dot(dir) / ax.len).clamp(0.0, 1.0);
                    let radius = ax.ra + t * (ax.rb - ax.ra);
                    let turns = x.atan2(y).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
                    turns * (std::f64::consts::TAU * radius / w).round().max(3.0)
                } else {
                    x / w
                } + off;
                let fa = a - a.floor();
                let f = rowf - r - 0.14 * (2.0 * fa - 1.0).powi(2);
                if f >= 0.0 { Some((f, fa, a.floor())) } else { None }
            };
            let (f, fa, tile) = in_row(row).or_else(|| in_row(row - 1.0)).unwrap_or((0.5, 0.5, 0.0));
            let gap = 1.0 - (fa.min(1.0 - fa) / 0.085).clamp(0.0, 1.0);
            let jitter = (hash01(tile as i64, row as i64, 0, 41) - 0.5) * 0.25;
            let lip = (1.0 - f / 0.12).clamp(0.0, 1.0);
            let relief = depth * (0.46 - 0.8 * f.min(1.2) + 0.12 * lip + jitter * 0.4 - 0.63 * gap);
            let shadow = ((f - 0.85) / 0.35).clamp(0.0, 1.0);
            (relief, (shadow * 0.9 + gap * 0.7).min(1.0))
        }
        Pattern::Planks { size, depth } => {
            let s = size.max(1e-6);
            let (e1, _) = frame_up(dir);
            let across = q.dot(e1) / s;
            let u = q.dot(dir);
            let f = across.rem_euclid(1.0);
            let board = across.floor();
            let groove = 1.0 - ((f.min(1.0 - f)) / 0.07).clamp(0.0, 1.0);
            let grain = value_noise(Vec3::new(across * 6.0, u / (s * 4.0), board * 3.1)) * 0.25;
            let warp = hash01(board as i64, 0, 0, 21) * 0.2;
            (depth * (grain + warp - groove * 1.4), (groove * 0.9 + grain.abs() * 0.6).min(1.0))
        }
        Pattern::Scales { size, depth } => {
            let (edge, f1) = voronoi_edge(q / size.max(1e-6));
            let plate = (edge / 0.22).clamp(0.0, 1.0);
            let plate = plate * plate * (3.0 - 2.0 * plate);
            let dome = 1.0 - 0.35 * f1.min(1.0);
            (depth * (plate * dome - 1.0), 1.0 - plate)
        }
        Pattern::Bricks { size, depth } => {
            let hb = size.max(1e-6);
            let wb = hb * 2.0;
            let row = (q.z / hb).floor();
            let off = if (row as i64).rem_euclid(2) == 1 { 0.5 * wb } else { 0.0 };
            let fz = (q.z / hb).rem_euclid(1.0);
            let fx = ((q.x + off) / wb).rem_euclid(1.0);
            let fy = ((q.y + off) / wb).rem_euclid(1.0);
            let g = (fz.min(1.0 - fz) * hb).min(fx.min(1.0 - fx) * wb).min(fy.min(1.0 - fy) * wb);
            let mortar = 1.0 - (g / (0.12 * hb)).clamp(0.0, 1.0);
            let chip = fbm(q / (hb * 0.6)) * 0.35;
            (depth * (chip - mortar), mortar)
        }
        Pattern::Noise { size, depth } => {
            let n = fbm(q / size.max(1e-6));
            (depth * n, (0.5 - 0.5 * n).clamp(0.0, 1.0) * 0.6)
        }
    }
}

impl Prepared {
    fn local(&self, p: Vec3) -> Vec3 {
        let d = p - self.origin;
        match &self.inv_rot {
            Some(m) => d.mul_mat3(m),
            None => d,
        }
    }

    fn contains(&self, p: Vec3) -> bool {
        p.x >= self.lo.x && p.y >= self.lo.y && p.z >= self.lo.z && p.x <= self.hi.x && p.y <= self.hi.y && p.z <= self.hi.z
    }

    /// Distance after `shell` and `open`, before surface relief.
    fn base_dist(&self, p: Vec3) -> f64 {
        self.shaped(p, self.raw_dist(p))
    }

    /// Use the same hem contour for clipping, piping and painted ornaments.
    fn hem(&self, ax: Axis, r: Vec3) -> f64 {
        let flat = ax.len - r.dot(ax.u);
        let Some((count, depth)) = self.item.scallop else { return flat };
        let angle = r.dot(ax.side).atan2(r.dot(ax.front));
        flat - depth.min(ax.len * 0.9) * (0.5 + 0.5 * (angle * count as f64).cos())
    }

    fn shaped(&self, p: Vec3, d: f64) -> f64 {
        let mut d = d;
        let t = self.item.shell;
        if t > 0.0 {
            d = (d + t * 0.5).abs() - t * 0.5;
            if let Some(ax) = self.axis {
                let u = (p - ax.a).dot(ax.u);
                d = d.max(-u).max(-self.hem(ax, p - ax.a));
            }
        }
        if self.item.open > 0.0 {
            if let Some(w) = self.wedge(p) {
                d = d.max(-w);
            }
        }
        d
    }

    /// Signed distance to the removed front wedge (negative inside it).
    fn wedge(&self, p: Vec3) -> Option<f64> {
        let ax = self.axis?;
        let r = p - ax.a;
        let (px, py) = (r.dot(ax.side).abs(), r.dot(ax.front));
        let (s, c) = self.item.open.clamp(0.0, 179.0).to_radians().sin_cos();
        let t = (px * s + py * c).max(0.0);
        let m = ((px - s * t).powi(2) + (py - c * t).powi(2)).sqrt();
        Some(if c * px - s * py < 0.0 { -m } else { m })
    }

    fn raw_dist(&self, p: Vec3) -> f64 {
        if self.item.shell > 0.0 {
            if let Some(ax) = self.axis {
                // Lateral surface only; the slab clip in `shaped` leaves both ends open.
                let r = p - ax.a;
                let u = r.dot(ax.u);
                let rho = (r - ax.u * u).len();
                let slope = (ax.rb - ax.ra) / ax.len.max(1e-12);
                return (rho - (ax.ra + slope * u)) / (1.0 + slope * slope).sqrt();
            }
        }
        match self.item.shape {
            SdfShape::Ball { c, r } => (p - c).len() - r,
            SdfShape::Capsule { a, b, ra, rb } => round_cone(p, a, b, ra, rb),
            SdfShape::Cone { a, b, ra, rb } => capped_cone(p, a, b, ra, rb),
            SdfShape::Ellipsoid { r, .. } => {
                let q = self.local(p);
                let k0 = Vec3::new(q.x / r.x, q.y / r.y, q.z / r.z).len();
                let k1 = Vec3::new(q.x / (r.x * r.x), q.y / (r.y * r.y), q.z / (r.z * r.z)).len();
                if k1 < 1e-12 {
                    -r.x.min(r.y).min(r.z)
                } else {
                    k0 * (k0 - 1.0) / k1
                }
            }
            SdfShape::Arch { half, frame, .. } => {
                let q = self.local(p);
                let head = (q.z - half.z + half.x).max(0.0);
                let rim = (q.x * q.x + head * head).sqrt() - half.x;
                let mut face = rim.max(-half.z - q.z);
                if frame > 0.0 {
                    face = face.max(-rim - frame);
                }
                let depth = q.y.abs() - half.y;
                (face.max(0.0).powi(2) + depth.max(0.0).powi(2)).sqrt() + face.max(depth).min(0.0)
            }
            SdfShape::RoundBox { half, round, .. } => {
                let q = self.local(p);
                let rd = round.min(half.x).min(half.y).min(half.z).max(0.0);
                let d = Vec3::new(q.x.abs() - half.x + rd, q.y.abs() - half.y + rd, q.z.abs() - half.z + rd);
                let outside = Vec3::new(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).len();
                outside + d.x.max(d.y).max(d.z).min(0.0) - rd
            }
            SdfShape::Torus { major, minor, .. } => {
                let q = self.local(p);
                let t = (q.x * q.x + q.y * q.y).sqrt() - major;
                (t * t + q.z * q.z).sqrt() - minor
            }
            SdfShape::Tri { a, b, c, t, billow } => tri_dist(p, a, b, c, billow) - t * 0.5,
            SdfShape::Leaf { a, w, t, bend, cup, .. } => {
                let (u, side, nrm, len) = self.leaf.unwrap();
                let r = p - a;
                let (x, y) = (r.dot(u), r.dot(side));
                let tt = (x / len).clamp(0.0, 1.0);
                let mid = -bend * len * tt * tt + cup * w * (y / (w * 0.5)).powi(2) * 0.5;
                let z = r.dot(nrm) - mid;
                let half = leaf_half(tt, w);
                let thick = t * 0.5 * (1.0 - 0.3 * tt) + t * 0.2 * (1.0 - (y.abs() / (w * 0.08)).min(1.0));
                let dl = y.abs() - half;
                let dx = (-x).max(x - len);
                let dz = z.abs() - thick;
                let o = Vec3::new(dl.max(0.0), dx.max(0.0), dz.max(0.0)).len();
                // Bent, tapering frame is not an exact distance; scale keeps it conservative.
                (o + dl.max(dx).max(dz).min(0.0)) * 0.7
            }
            SdfShape::Gem { r, h, facets, .. } => {
                let q = self.local(p);
                let n = facets.max(3) as f64;
                let sector = std::f64::consts::TAU / n;
                let phi = q.y.atan2(q.x);
                let th = ((phi / sector).floor() + 0.5) * sector;
                let rho = q.x * th.cos() + q.y * th.sin();
                let (ht, hb) = (h * 0.6, h * 0.4);
                let hz = if q.z >= 0.0 { ht } else { hb };
                (rho * hz + q.z.abs() * r - r * hz) / (hz * hz + r * r).sqrt()
            }
        }
    }

    /// Distance including surface relief; relief only applies near the surface so far values stay sane.
    fn dist(&self, p: Vec3) -> f64 {
        let d = self.raw_dist(p);
        let depth = self.item.pattern.depth();
        if depth == 0.0 || d.abs() > depth * 3.0 + self.item.shell {
            return self.shaped(p, d);
        }
        self.shaped(p, d - self.relief(p).0)
    }

    fn relief(&self, p: Vec3) -> (f64, f64) {
        let mut q = self.local(p);
        if let (Pattern::Ribs { .. }, Some((u, side, _, _))) = (self.item.pattern, self.leaf) {
            q = Vec3::new(q.dot(u), q.dot(side), 0.0);
        }
        pattern_eval(self.item.pattern, q, self.pdir, self.radial, self.axis, self.item.open > 0.0)
    }

    /// Gradient parameter 0..1 for two-color paint.
    fn grad_t(&self, p: Vec3) -> f64 {
        match self.item.shape {
            SdfShape::Capsule { a, b, .. } | SdfShape::Cone { a, b, .. } => {
                let ab = b - a;
                ((p - a).dot(ab) / ab.dot(ab).max(1e-18)).clamp(0.0, 1.0)
            }
            // With a direction, round shapes shade bottom-to-top along it (lit canopy tops, pale bellies).
            SdfShape::Ball { c, r } if self.item.dir.is_some() => (0.5 + 0.5 * (p - c).dot(self.pdir) / r.max(1e-9)).clamp(0.0, 1.0),
            SdfShape::Ellipsoid { r, .. } if self.item.dir.is_some() => {
                let d = self.pdir;
                let ext = (d.x * r.x).hypot(d.y * r.y).hypot(d.z * r.z).max(1e-9);
                (0.5 + 0.5 * self.local(p).dot(d) / ext).clamp(0.0, 1.0)
            }
            SdfShape::Gem { h, .. } => (0.4 + self.local(p).z / h).clamp(0.0, 1.0),
            SdfShape::Ball { c, r } => ((p - c).len() / r.max(1e-9)).clamp(0.0, 1.0),
            SdfShape::Ellipsoid { r, .. } => {
                let q = self.local(p);
                Vec3::new(q.x / r.x, q.y / r.y, q.z / r.z).len().clamp(0.0, 1.0)
            }
            SdfShape::Leaf { a, b, .. } => {
                let ab = b - a;
                ((p - a).dot(ab) / ab.dot(ab).max(1e-18)).clamp(0.0, 1.0)
            }
            SdfShape::Tri { a, b, c, .. } => {
                // From the first corner (the wing root) toward the far edge.
                let far = (b - a).len().max((c - a).len()).max(1e-9);
                ((p - a).len() / far).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }
}

#[inline]
fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn validate(s: &SdfShape) -> Result<(), String> {
    let pos = |v: f64, what: &str| -> Result<(), String> {
        if v.is_finite() && v > 0.0 {
            Ok(())
        } else {
            Err(format!("sculpt: {what} must be > 0 (got {v})"))
        }
    };
    match *s {
        SdfShape::Ball { r, .. } => pos(r, "ball radius"),
        SdfShape::Capsule { ra, rb, .. } | SdfShape::Cone { ra, rb, .. } => {
            pos(ra.max(rb), "radius")?;
            if ra < 0.0 || rb < 0.0 {
                return Err("sculpt: radii must be >= 0".into());
            }
            Ok(())
        }
        SdfShape::Ellipsoid { r, .. } => {
            pos(r.x, "ellipsoid rx")?;
            pos(r.y, "ellipsoid ry")?;
            pos(r.z, "ellipsoid rz")
        }
        SdfShape::Arch { half, frame, .. } => {
            pos(half.x, "arch width")?;
            pos(half.y, "arch depth")?;
            pos(half.z, "arch height")?;
            if half.z * 2.0 < half.x || !(0.0..half.x).contains(&frame) {
                return Err("sculpt: arch height must be at least half its width and frame in [0, width/2)".into());
            }
            Ok(())
        }
        SdfShape::RoundBox { half, .. } => {
            pos(half.x, "box sx")?;
            pos(half.y, "box sy")?;
            pos(half.z, "box sz")
        }
        SdfShape::Torus { major, minor, .. } => {
            pos(major, "torus major radius")?;
            pos(minor, "torus minor radius")
        }
        SdfShape::Tri { t, .. } => pos(t, "tri thickness"),
        SdfShape::Leaf { w, t, .. } => {
            pos(w, "leaf width")?;
            pos(t, "leaf thickness")
        }
        SdfShape::Gem { r, h, .. } => {
            pos(r, "gem radius")?;
            pos(h, "gem height")
        }
    }
}

fn prepare(items: &[SdfItem]) -> Result<Vec<Prepared>, String> {
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        validate(&it.shape)?;
        let (rot, origin) = match it.shape {
            SdfShape::Ellipsoid { c, rot, .. }
            | SdfShape::Arch { c, rot, .. }
            | SdfShape::RoundBox { c, rot, .. }
            | SdfShape::Torus { c, rot, .. }
            | SdfShape::Gem { c, rot, .. } => (rot, c),
            SdfShape::Ball { c, .. } => (Vec3::ZERO, c),
            SdfShape::Capsule { a, .. } | SdfShape::Cone { a, .. } | SdfShape::Tri { a, .. } | SdfShape::Leaf { a, .. } => {
                (Vec3::ZERO, a)
            }
        };
        let inv_rot = if rot.x == 0.0 && rot.y == 0.0 && rot.z == 0.0 {
            None
        } else {
            Some(transpose(Vec3::euler_xyz_deg_matrix(rot.x, rot.y, rot.z)))
        };
        let (a, b) = shape_bounds(&it.shape);
        let pad = Vec3::splat(it.k.max(0.0) * 1.5 + it.pattern.depth() * 1.5);
        let axis = match it.shape {
            SdfShape::Capsule { a, b, .. } | SdfShape::Cone { a, b, .. } => Some(b - a),
            SdfShape::Tri { a, b, c, .. } => Some((b + c) * 0.5 - a),
            SdfShape::Leaf { a, b, .. } => Some(b - a),
            _ => None,
        };
        let world_dir = it.dir.or(axis).filter(|d| d.len() > 1e-9).unwrap_or(Vec3::Y).normalized();
        let pdir = match &inv_rot {
            Some(m) => world_dir.mul_mat3(m),
            None => world_dir,
        };
        let radial = matches!(it.shape, SdfShape::Capsule { .. } | SdfShape::Cone { .. }) && it.dir.is_none();
        let axis = match it.shape {
            SdfShape::Capsule { a, b, ra, rb } | SdfShape::Cone { a, b, ra, rb } if (b - a).len() > 1e-9 => {
                let u = (b - a).normalized();
                let f0 = -Vec3::Y - u * (-Vec3::Y).dot(u);
                let front = if f0.len() > 1e-6 { f0.normalized() } else { (Vec3::Z - u * Vec3::Z.dot(u)).normalized() };
                Some(Axis { a, u, len: (b - a).len(), ra, rb, front, side: u.cross(front) })
            }
            _ => None,
        };
        let leaf = match it.shape {
            SdfShape::Leaf { a, b, up, .. } => Some(leaf_frame(a, b, up)),
            _ => None,
        };
        out.push(Prepared { item: it.clone(), pdir, radial, axis, leaf, inv_rot, origin, lo: a - pad, hi: b + pad });
    }
    Ok(out)
}

/// Field value at `p` from the listed items, replayed in order.
fn field_at(prep: &[Prepared], list: &[u32], p: Vec3, far: f64) -> f64 {
    let mut f = far;
    for &i in list {
        let pr = &prep[i as usize];
        if pr.item.paint || !pr.contains(p) {
            continue;
        }
        let d = pr.dist(p);
        let k = pr.item.k.max(0.0);
        f = if pr.item.subtract { -smin(-f, d, k) } else { smin(f, d, k) };
    }
    f
}

const B: usize = 8;
const B3: usize = B * B * B;
/// Max active narrow-band blocks (each holds 8^3 samples); the cell grows until the model fits.
const MAX_BLOCKS: usize = 150_000;

struct Grid {
    h: f64,
    origin: Vec3,
    /// Block counts per axis.
    nb: [usize; 3],
    /// Block -> active index, or `u32::MAX`.
    slot: Vec<u32>,
    /// Coarse field at block centers (gives inactive blocks their sign).
    coarse: Vec<f32>,
    blocks: Vec<[usize; 3]>,
    /// Samples owned by each active block (B^3, lower corner of each cell).
    samples: Vec<Vec<f32>>,
    /// Items that can affect each active block, in script order.
    lists: Vec<Vec<u32>>,
}

impl Grid {
    fn bidx(&self, b: [usize; 3]) -> usize {
        (b[2] * self.nb[1] + b[1]) * self.nb[0] + b[0]
    }

    fn slot_of(&self, g: [usize; 3]) -> Option<(usize, usize)> {
        let b = [g[0] / B, g[1] / B, g[2] / B];
        if b[0] >= self.nb[0] || b[1] >= self.nb[1] || b[2] >= self.nb[2] {
            return None;
        }
        let bi = self.bidx(b);
        Some((bi, ((g[2] % B) * B + (g[1] % B)) * B + (g[0] % B)))
    }

    fn sample(&self, g: [usize; 3]) -> f32 {
        let far = self.h as f32 * 4.0;
        match self.slot_of(g) {
            None => far,
            Some((bi, li)) => match self.slot[bi] {
                u32::MAX => {
                    if self.coarse[bi] < 0.0 {
                        -far
                    } else {
                        far
                    }
                }
                s => self.samples[s as usize][li],
            },
        }
    }

    fn pos(&self, g: [usize; 3]) -> Vec3 {
        self.origin + Vec3::new(g[0] as f64, g[1] as f64, g[2] as f64) * self.h
    }

    fn list_at(&self, p: Vec3) -> Option<&Vec<u32>> {
        let g = (p - self.origin) / (self.h * B as f64);
        if g.x < 0.0 || g.y < 0.0 || g.z < 0.0 {
            return None;
        }
        let b = [g.x as usize, g.y as usize, g.z as usize];
        if b[0] >= self.nb[0] || b[1] >= self.nb[1] || b[2] >= self.nb[2] {
            return None;
        }
        let s = self.slot[self.bidx(b)];
        (s != u32::MAX).then(|| &self.lists[s as usize])
    }
}

fn build_grid(prep: &[Prepared], h: f64, lo: Vec3, hi: Vec3) -> Option<Grid> {
    let size = hi - lo;
    let origin = lo - Vec3::splat(2.0 * h);
    let ncell = |s: f64| (s / h).ceil() as usize + 5;
    let nb = [ncell(size.x).div_ceil(B), ncell(size.y).div_ceil(B), ncell(size.z).div_ceil(B)];
    let total = nb[0] * nb[1] * nb[2];
    if total > 40_000_000 {
        return None;
    }
    let bsize = h * B as f64;
    let half_diag = 0.5 * bsize * 3f64.sqrt();
    // Item lists reach past the block so shading probes along the normal stay covered.
    let reach = 12.0 * h;
    let far = (size.len() * 4.0) as f32;
    let max_depth = prep.iter().map(|p| p.item.pattern.depth()).fold(0.0, f64::max);
    let max_billow = prep
        .iter()
        .map(|p| match p.item.shape {
            SdfShape::Tri { billow, .. } => billow.abs(),
            SdfShape::Leaf { bend, cup, b, a, w, .. } => bend.abs() * (b - a).len() + cup.abs() * w,
            _ => 0.0,
        })
        .fold(0.0, f64::max);

    // Coarse pass at block centers, each item touching only blocks near its bounds.
    let mut coarse = vec![far; total];
    let brange = |lo_v: f64, hi_v: f64, o: f64, n: usize| -> (usize, usize) {
        let a = (((lo_v - o) / bsize).floor().max(0.0) as usize).min(n - 1);
        let b = (((hi_v - o) / bsize).floor().max(0.0) as usize).min(n - 1);
        (a, b)
    };
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    for (ii, pr) in prep.iter().enumerate() {
        let grow = half_diag + reach;
        let (x0, x1) = brange(pr.lo.x - grow, pr.hi.x + grow, origin.x, nb[0]);
        let (y0, y1) = brange(pr.lo.y - grow, pr.hi.y + grow, origin.y, nb[1]);
        let (z0, z1) = brange(pr.lo.z - grow, pr.hi.z + grow, origin.z, nb[2]);
        let k = pr.item.k.max(0.0);
        for bz in z0..=z1 {
            for by in y0..=y1 {
                for bx in x0..=x1 {
                    let bi = (bz * nb[1] + by) * nb[0] + bx;
                    pairs.push((bi as u32, ii as u32));
                    if pr.item.paint {
                        continue;
                    }
                    let p = origin + Vec3::new(bx as f64 + 0.5, by as f64 + 0.5, bz as f64 + 0.5) * bsize;
                    let d = pr.base_dist(p);
                    let f = coarse[bi] as f64;
                    coarse[bi] = if pr.item.subtract { -smin(-f, d, k) } else { smin(f, d, k) } as f32;
                }
            }
        }
    }
    pairs.sort_unstable();
    let band = half_diag * 1.15 + max_depth * 2.0 + max_billow + 2.0 * h;
    let mut grid = Grid {
        h,
        origin,
        nb,
        slot: vec![u32::MAX; total],
        coarse,
        blocks: Vec::new(),
        samples: Vec::new(),
        lists: Vec::new(),
    };
    let list_of = |bi: usize| -> Vec<u32> {
        let start = pairs.partition_point(|e| (e.0 as usize) < bi);
        pairs[start..].iter().take_while(|e| e.0 as usize == bi).map(|e| e.1).collect()
    };
    let mut queue: Vec<[usize; 3]> = Vec::new();
    for bz in 0..nb[2] {
        for by in 0..nb[1] {
            for bx in 0..nb[0] {
                if (grid.coarse[(bz * nb[1] + by) * nb[0] + bx] as f64).abs() < band {
                    queue.push([bx, by, bz]);
                }
            }
        }
    }
    // Activate and sample, then pull in any inactive neighbor whose sign disagrees with our border.
    while !queue.is_empty() {
        let mut fresh: Vec<usize> = Vec::new();
        for b in std::mem::take(&mut queue) {
            let bi = grid.bidx(b);
            if grid.slot[bi] != u32::MAX {
                continue;
            }
            if grid.blocks.len() >= MAX_BLOCKS {
                return None;
            }
            grid.slot[bi] = grid.blocks.len() as u32;
            let list = list_of(bi);
            // The shading list has a wide halo. Cull it once per scanline before evaluating the field.
            let mut row = Vec::with_capacity(list.len());
            let first = grid.pos([b[0] * B, b[1] * B, b[2] * B]);
            let last = grid.pos([b[0] * B + B - 1, b[1] * B, b[2] * B]);
            let mut s = vec![0f32; B3];
            for lz in 0..B {
                for ly in 0..B {
                    let start = grid.pos([b[0] * B, b[1] * B + ly, b[2] * B + lz]);
                    row.clear();
                    for &ii in &list {
                        let pr = &prep[ii as usize];
                        if !pr.item.paint && first.x <= pr.hi.x && last.x >= pr.lo.x
                            && start.y >= pr.lo.y && start.y <= pr.hi.y
                            && start.z >= pr.lo.z && start.z <= pr.hi.z {
                            row.push(ii);
                        }
                    }
                    for lx in 0..B {
                        let p = grid.pos([b[0] * B + lx, b[1] * B + ly, b[2] * B + lz]);
                        let mut v = field_at(prep, &row, p, far as f64) as f32;
                        if v == 0.0 {
                            v = 1e-7;
                        }
                        s[(lz * B + ly) * B + lx] = v;
                    }
                }
            }
            grid.blocks.push(b);
            grid.samples.push(s);
            grid.lists.push(list);
            fresh.push(grid.blocks.len() - 1);
        }
        for ai in fresh {
            let b = grid.blocks[ai];
            for dz in -1i64..=1 {
                for dy in -1i64..=1 {
                    for dx in -1i64..=1 {
                        if dx == 0 && dy == 0 && dz == 0 {
                            continue;
                        }
                        let nbk = [b[0] as i64 + dx, b[1] as i64 + dy, b[2] as i64 + dz];
                        if (0..3).any(|i| nbk[i] < 0 || nbk[i] >= nb[i] as i64) {
                            continue;
                        }
                        let nbu = [nbk[0] as usize, nbk[1] as usize, nbk[2] as usize];
                        let nbi = grid.bidx(nbu);
                        if grid.slot[nbi] != u32::MAX {
                            continue;
                        }
                        let nsign = grid.coarse[nbi] < 0.0;
                        let range = |d: i64| if d < 0 { 0..1 } else if d > 0 { B - 1..B } else { 0..B };
                        let s = &grid.samples[ai];
                        let disagree = range(dz).any(|lz| {
                            range(dy).any(|ly| range(dx).any(|lx| (s[(lz * B + ly) * B + lx] < 0.0) != nsign))
                        });
                        if disagree {
                            queue.push(nbu);
                        }
                    }
                }
            }
        }
    }
    Some(grid)
}

/// Mesh a sequence of smooth-blended SDF primitives. `cell` <= 0 picks ~1/160 of the largest extent.
pub fn sculpt_mesh(
    items: &[SdfItem],
    cell: f64,
    smooth_passes: usize,
    shade: SculptShade,
    op_id: u32,
) -> Result<PolyMesh, String> {
    match items.iter().find(|i| !i.paint) {
        None => return Err("sculpt: needs at least one shape that adds material".into()),
        Some(first) if first.subtract => return Err("sculpt: the first shape must add material, not cut".into()),
        _ => {}
    }
    let mut prep = prepare(items)?;
    let mut lo = Vec3::splat(f64::INFINITY);
    let mut hi = Vec3::splat(f64::NEG_INFINITY);
    for p in prep.iter().filter(|p| !p.item.subtract && !p.item.paint) {
        lo = lo.min(p.lo);
        hi = hi.max(p.hi);
    }
    let max_axis = (hi - lo).x.max((hi - lo).y).max((hi - lo).z);
    if !max_axis.is_finite() || max_axis <= 0.0 {
        return Err("sculpt: shapes have no extent".into());
    }
    let mut h = if cell.is_finite() && cell > 0.0 { cell } else { max_axis / 160.0 };
    h = h.max(max_axis / 3000.0);
    // Rare grid-aligned configurations still pinch; a slightly different cell size avoids them.
    let mut last = None;
    for jitter in [1.0, 0.987, 1.011, 0.973, 1.029, 1.0, 1.0, 1.0] {
        let grid = loop {
            // Membranes thinner than ~2 cells would be missed by the grid and come out perforated.
            for (pr, it) in prep.iter_mut().zip(items) {
                if it.shell > 0.0 {
                    pr.item.shell = it.shell.max(2.2 * h * jitter);
                }
                if let (SdfShape::Leaf { t, .. }, SdfShape::Leaf { t: t0, .. }) = (&mut pr.item.shape, &it.shape) {
                    *t = t0.max(3.2 * h * jitter);
                }
                if let (SdfShape::Tri { t, .. }, SdfShape::Tri { t: t0, .. }) = (&mut pr.item.shape, &it.shape) {
                    *t = t0.max(2.2 * h * jitter);
                }
                if matches!(it.shape, SdfShape::Tri { .. } | SdfShape::Leaf { .. }) {
                    let (a, b) = shape_bounds(&pr.item.shape);
                    let pad = Vec3::splat(pr.item.k.max(0.0) * 1.5 + pr.item.pattern.depth() * 1.5);
                    pr.lo = a - pad;
                    pr.hi = b + pad;
                }
            }
            if let Some(g) = build_grid(&prep, h * jitter, lo, hi) {
                break g;
            }
            h *= 1.25;
            if max_axis / h < 16.0 {
                return Err("sculpt: model too large to mesh".into());
            }
        };
        let m = mesh_grid(grid, &prep, smooth_passes, shade, op_id)?;
        if shade.max_faces > 0 && m.faces.len() > shade.max_faces {
            // Faces scale with 1/h^2; overshoot slightly so one retry usually fits.
            h *= (m.faces.len() as f64 / shade.max_faces as f64).sqrt() * 1.04;
            continue;
        }
        let inv = crate::invariants::MeshInvariants::compute(&m);
        if inv.watertight && inv.consistent_winding && inv.non_manifold_edges == 0 && inv.non_manifold_verts == 0 {
            return Ok(m);
        }
        last = Some(m);
    }
    last.ok_or_else(|| "sculpt: meshing failed".into())
}

fn mesh_grid(
    grid: Grid,
    prep: &[Prepared],
    smooth_passes: usize,
    shade: SculptShade,
    op_id: u32,
) -> Result<PolyMesh, String> {
    // Marching tetrahedra on the Kuhn split: neighboring cubes share tet faces, so the
    // piecewise-linear level set is always a closed 2-manifold (no ambiguous cases).
    const TETS: [[usize; 4]; 6] =
        [[0, 1, 3, 7], [0, 1, 5, 7], [0, 2, 3, 7], [0, 2, 6, 7], [0, 4, 5, 7], [0, 4, 6, 7]];
    let nx = (grid.nb[0] * B + 1) as u64;
    let ny = (grid.nb[1] * B + 1) as u64;
    let mut out = PolyMesh::new();
    let mut edge_vert: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
    let corner = |g: [usize; 3], c: usize| [g[0] + (c & 1), g[1] + ((c >> 1) & 1), g[2] + ((c >> 2) & 1)];
    let mut vert_on = |out: &mut PolyMesh, a: [usize; 3], fa: f32, b: [usize; 3], fb: f32| -> usize {
        // Edges in the Kuhn split always run from the componentwise-smaller corner.
        let (lo, hi, flo, fhi) = if a <= b { (a, b, fa, fb) } else { (b, a, fb, fa) };
        let dir = (hi[0] - lo[0]) | ((hi[1] - lo[1]) << 1) | ((hi[2] - lo[2]) << 2);
        let key = ((lo[2] as u64 * ny + lo[1] as u64) * nx + lo[0] as u64) * 8 + dir as u64;
        if let Some(&v) = edge_vert.get(&key) {
            return v as usize;
        }
        // Separate nearly coincident crossings at grid corners without welding unrelated edges.
        let t = (flo as f64 / (flo as f64 - fhi as f64)).clamp(0.002, 0.998);
        let p = grid.pos(lo) + (grid.pos(hi) - grid.pos(lo)) * t;
        let v = out.add_vert(p);
        edge_vert.insert(key, v as u32);
        v
    };
    for &b in grid.blocks.iter() {
        for lz in 0..B {
            for ly in 0..B {
                for lx in 0..B {
                    let g = [b[0] * B + lx, b[1] * B + ly, b[2] * B + lz];
                    let vals: [f32; 8] = core::array::from_fn(|c| grid.sample(corner(g, c)));
                    let inside = vals.iter().filter(|v| **v < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    for tet in TETS {
                        let ins: Vec<usize> = tet.iter().copied().filter(|&c| vals[c] < 0.0).collect();
                        let outs: Vec<usize> = tet.iter().copied().filter(|&c| vals[c] >= 0.0).collect();
                        if ins.is_empty() || outs.is_empty() {
                            continue;
                        }
                        let mut cross = |i: usize, o: usize| vert_on(&mut out, corner(g, i), vals[i], corner(g, o), vals[o]);
                        let polys: Vec<Vec<usize>> = match (ins.len(), outs.len()) {
                            (1, 3) => vec![vec![cross(ins[0], outs[0]), cross(ins[0], outs[1]), cross(ins[0], outs[2])]],
                            (3, 1) => vec![vec![cross(ins[0], outs[0]), cross(ins[1], outs[0]), cross(ins[2], outs[0])]],
                            _ => {
                                let (a, b2, c, d) = (
                                    cross(ins[0], outs[0]),
                                    cross(ins[0], outs[1]),
                                    cross(ins[1], outs[1]),
                                    cross(ins[1], outs[0]),
                                );
                                vec![vec![a, b2, c], vec![a, c, d]]
                            }
                        };
                        let cin = ins.iter().fold(Vec3::ZERO, |acc, &c| acc + grid.pos(corner(g, c))) / ins.len() as f64;
                        let cout = outs.iter().fold(Vec3::ZERO, |acc, &c| acc + grid.pos(corner(g, c))) / outs.len() as f64;
                        for mut t in polys {
                            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                                continue;
                            }
                            let (p0, p1, p2) = (out.verts[t[0]], out.verts[t[1]], out.verts[t[2]]);
                            if (p1 - p0).cross(p2 - p0).dot(cout - cin) < 0.0 {
                                t.swap(1, 2);
                            }
                            out.add_face(smallvec![t[0], t[1], t[2]], op_id, Some("sculpt"));
                        }
                    }
                }
            }
        }
    }
    if out.faces.is_empty() {
        return Err("sculpt: produced an empty surface (all shapes cut away, or cell too large)".into());
    }
    taubin(&mut out, smooth_passes);
    out.ensure_outward_winding();
    let wants_color = prep.iter().any(|p| p.item.color.is_some())
        || shade.cavity > 0.0
        || shade.ridge > 0.0
        || shade.mottle.is_some()
        || shade.grain.is_some()
        || shade.style != PaintStyle::Classic;
    if wants_color && (shade.max_faces == 0 || out.faces.len() <= shade.max_faces) {
        paint_vertices(&mut out, &grid, prep, shade);
    }
    out.smooth_angle_deg = Some(180.0);
    Ok(out)
}

fn mix4(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0) as f32;
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// Embroidered band: a line at the edge, a line at the inner border, and procedural glyphs between.
fn rune_band(along: f64, t: f64, w: f64, h: f64) -> bool {
    // Too few cells for glyphs: a bar-dot stitch, then a double border, then solid trim.
    if w * 0.42 < h * 7.0 {
        if w < h * 5.0 {
            return true;
        }
        if !(0.3..0.7).contains(&t) {
            return t < 0.22 || t > 0.78;
        }
        if w < h * 8.0 {
            return false;
        }
        let x = (along / (w * 0.45).max(h * 4.0)).rem_euclid(1.0);
        return x < 0.28 || ((0.55..0.8).contains(&x) && (0.42..0.58).contains(&t));
    }
    if t < 0.17 || (0.76..0.9).contains(&t) {
        return true;
    }
    if !(0.26..0.68).contains(&t) {
        return false;
    }
    let cell = w * 0.5;
    let cx = (along / cell).floor();
    let (x, y) = ((along / cell) - cx, (t - 0.26) / 0.42);
    // Each glyph picks a few strokes between points of a 3x3 grid.
    const STROKES: [((f64, f64), (f64, f64)); 10] = [
        ((0.5, 0.0), (0.5, 1.0)),
        ((0.15, 0.5), (0.85, 0.5)),
        ((0.15, 0.0), (0.85, 1.0)),
        ((0.15, 1.0), (0.85, 0.0)),
        ((0.15, 0.0), (0.15, 1.0)),
        ((0.85, 0.0), (0.85, 1.0)),
        ((0.15, 1.0), (0.85, 1.0)),
        ((0.15, 0.0), (0.85, 0.0)),
        ((0.5, 1.0), (0.85, 0.5)),
        ((0.15, 0.5), (0.5, 0.0)),
    ];
    let mut hit = false;
    for k in 0..3u64 {
        let pick = (hash01(cx as i64, k as i64, 11, 5) * STROKES.len() as f64) as usize % STROKES.len();
        let ((x0, y0), (x1, y1)) = STROKES[pick];
        let (ex, ey) = (x1 - x0, y1 - y0);
        let tt = (((x - x0) * ex + (y - y0) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        let (dx, dy) = (x - x0 - ex * tt, y - y0 - ey * tt);
        hit |= dx * dx + dy * dy < 0.13 * 0.13;
    }
    // A gap between glyphs keeps them readable.
    hit && (0.08..0.92).contains(&x)
}

fn item_color(pr: &Prepared, p: Vec3, h: f64) -> Option<[f32; 4]> {
    let c = pr.item.color?;
    let base_col = || -> [f32; 4] {
        match pr.item.color2 {
        Some(c2) => mix4(c, c2, pr.grad_t(p)),
        None => c,
    }
    };
    if let (Some((w, tc)), Some(ax)) = (pr.item.trim, pr.axis) {
        let r = p - ax.a;
        let u = r.dot(ax.u);
        let hem = pr.hem(ax, r);
        let mut edge = hem;
        if pr.item.open > 0.0 {
            if let Some(wd) = pr.wedge(p) {
                edge = edge.min(wd.abs());
            }
        }
        if !pr.item.trim_runes && edge < w + h * 0.5 {
            let cov = ((w - edge) / h.max(1e-9) + 0.5).clamp(0.0, 1.0);
            return Some(mix4(base_col(), tc, cov));
        }
        if edge < w {
            // Arc length around the axis along a hem, or distance along the axis on an open edge.
            let along = if hem <= edge + 1e-9 {
                let (x, y) = (r.dot(ax.side), r.dot(ax.front));
                x.atan2(y) * (x * x + y * y).sqrt()
            } else {
                u
            };
            return Some(if rune_band(along, edge / w, w, h) { tc } else { mix4(c, [0.0, 0.0, 0.0, c[3]], 0.18) });
        }
    }
    if let (Some((kind, size, spacing, mc)), Some(ax)) = (pr.item.motif, pr.axis) {
        let r = p - ax.a;
        let base0 = pr.hem(ax, r) - pr.item.trim.map_or(0.0, |t| t.0);
        if base0 > -size * 0.2 - h && base0 < size * 2.6 + h {
            let (x, y) = (r.dot(ax.side), r.dot(ax.front));
            // Lock repeats to the hem circumference so folds cannot split the back ornament.
            let circumference = std::f64::consts::TAU * ax.rb;
            let repeats = (circumference / spacing.max(size)).round().max(1.0);
            let sp = (circumference / repeats).max(1e-9);
            let along0 = x.atan2(y) * ax.rb + if repeats % 2.0 == 0.0 { sp * 0.5 } else { 0.0 };
            let inside = |along: f64, base: f64| -> bool {
                let lx = ((along / sp).rem_euclid(1.0) - 0.5) * sp / size;
                let star = |cy: f64, s: f64| {
                    let (qx, qy) = ((lx / s).abs(), ((base / size - cy) / s).abs());
                    qx.sqrt() + qy.sqrt() < 1.0
                };
                let arch = |hh: f64| {
                    let ax_ = lx.abs() * 2.0;
                    let b0 = base / size;
                    b0 < hh * (1.0 - ax_).max(0.0).powf(1.8) || b0 < 0.15
                };
                match kind {
                    MotifKind::Star => star(1.0, 0.55),
                    MotifKind::Spikes => arch(1.4),
                    MotifKind::Crest => {
                        let x = lx.abs();
                        let y = base / size;
                        let diamond = x * 3.6 + (y - 0.47).abs() * 1.78;
                        let vine = 0.09 + 0.38 * (1.0 - x * 2.0).max(0.0).powi(2);
                        (diamond - 0.81).abs() < 0.19 || (y - vine).abs() < 0.066 || star(0.48, 0.13)
                    }
                }
            };
            // Coverage over a few sub-cell offsets antialiases the painted edge.
            let o = h * 0.35;
            let cov = [(-o, -o), (o, -o), (-o, o), (o, o)].iter().filter(|(da, db)| inside(along0 + da, base0 + db)).count() as f64 / 4.0;
            if cov > 0.0 {
                return Some(mix4(base_col(), mc, cov));
            }
        }
    }
    let mut col = base_col();
    if let (Pattern::Ribs { size, .. }, Some((u, side, _, _))) = (pr.item.pattern, pr.leaf) {
        let q = pr.local(p);
        let y = q.dot(side).abs() / size;
        let branch = q.dot(u) / size - 0.56 * y - 0.13 * y * y;
        let coverage = (h / size).max(0.07);
        let rib = (1.0 - (branch - branch.round()).abs() / coverage).max(0.0);
        let mid = (1.0 - y / (coverage * 1.45)).max(0.0);
        let vein = [0.96, 0.94, 0.69 + 0.3 * col[2], col[3]];
        col = mix4(col, vein, (0.22 * rib).max(0.46 * mid));
    }
    Some(col)
}

/// Replays the blend per vertex so colors follow whichever shape owns the surface, then bakes shading.
fn paint_vertices(out: &mut PolyMesh, grid: &Grid, prep: &[Prepared], shade: SculptShade) {
    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    let h = grid.h;
    let nv = out.verts.len();
    // Area-weighted vertex normals and one-ring centroids (outward winding is already fixed).
    let mut normals = vec![Vec3::ZERO; nv];
    let mut ring = vec![Vec3::ZERO; nv];
    let mut ring_n = vec![0.0f64; nv];
    for f in &out.faces {
        let k = f.verts.len();
        let mut n = Vec3::ZERO;
        for i in 0..k {
            n += out.verts[f.verts[i]].cross(out.verts[f.verts[(i + 1) % k]]);
        }
        for i in 0..k {
            let v = f.verts[i];
            normals[v] += n;
            ring[v] += out.verts[f.verts[(i + 1) % k]] + out.verts[f.verts[(i + k - 1) % k]];
            ring_n[v] += 2.0;
        }
    }
    for normal in &mut normals {
        *normal = normal.normalized();
    }
    let styled = shade.style != PaintStyle::Classic && shade.strength > 0.0;
    let bends = styled.then(|| finish::bends(out, &normals, h));
    let mut vcol = vec![WHITE; nv];
    for vi in 0..nv {
        let p = out.verts[vi];
        let Some(list) = grid.list_at(p) else { continue };
        let mut f = f64::INFINITY;
        let mut col = WHITE;
        let mut groove = 0.0f64;
        for &ii in list {
            let pr = &prep[ii as usize];
            if !pr.contains(p) {
                continue;
            }
            let it = &pr.item;
            // Thin shells keep their own color instead of picking up whatever lies just beneath.
            let k = if it.shell > 0.0 { it.k.min(it.shell * 0.5) } else { it.k }.max(h * 0.5);
            if it.paint {
                if let Some(c) = item_color(pr, p, h) {
                    let w = (0.5 - 0.5 * pr.base_dist(p) / k).clamp(0.0, 1.0);
                    col = mix4(col, c, w * w * (3.0 - 2.0 * w));
                }
                continue;
            }
            let raw = pr.raw_dist(p);
            let depth = it.pattern.depth();
            let (offset, g) = if depth > 0.0 && raw.abs() <= depth * 3.0 + it.shell {
                pr.relief(p)
            } else {
                (0.0, 0.0)
            };
            let d = pr.shaped(p, raw - offset);
            if it.subtract {
                let w = (0.5 + 0.5 * (-d - f) / k).clamp(0.0, 1.0);
                if let Some(c) = item_color(pr, p, h) {
                    col = mix4(col, c, w);
                }
                groove *= 1.0 - w;
                f = -smin(-f, d, it.k.max(0.0));
            } else if f.is_infinite() {
                col = item_color(pr, p, h).unwrap_or(WHITE);
                groove = g;
                f = d;
            } else {
                let w = (0.5 + 0.5 * (f - d) / k).clamp(0.0, 1.0);
                col = mix4(col, item_color(pr, p, h).unwrap_or(WHITE), w);
                groove += (g - groove) * w;
                f = smin(f, d, it.k.max(0.0));
            }
        }
        let n = normals[vi];
        let mut light = 1.0 - 0.5 * groove * shade.cavity.max(0.4);
        if shade.cavity > 0.0 && n.is_finite() {
            // Distance-field occlusion: how much material crowds the vertex along its normal.
            let (mut occ, mut wsum) = (0.0, 0.0);
            for i in 1..=6 {
                let delta = h * 1.6f64.powi(i);
                let fd = field_at(prep, list, p + n * delta, 1e9);
                let w = 1.0 / i as f64;
                occ += w * ((delta - fd) / delta).clamp(0.0, 1.0);
                wsum += w;
            }
            light *= (1.0 - shade.cavity * (occ / wsum) * 1.6).max(0.15);
        }
        if shade.ridge > 0.0 && ring_n[vi] > 0.0 && n.is_finite() {
            let lap = ring[vi] / ring_n[vi] - p;
            let lift = (shade.ridge * (-lap.dot(n) / (h * 0.35)).clamp(0.0, 1.0) * 0.6) as f32;
            for c in col.iter_mut().take(3) {
                *c += (1.0 - *c) * lift;
            }
        }
        if let Some((size, amt)) = shade.mottle {
            light *= 1.0 + amt * fbm(p / size.max(1e-6));
        }
        let l = light.clamp(0.0, 1.5) as f32;
        vcol[vi] = [(col[0] * l).min(1.0), (col[1] * l).min(1.0), (col[2] * l).min(1.0), col[3]];
        if (styled || shade.grain.is_some()) && n.is_finite() {
            let bend = bends.as_ref().map_or(0.0, |v| v[vi]);
            vcol[vi] = finish::apply(vcol[vi], shade, p, n, h, bend, groove, (1.0 - light).max(0.0));
        }
    }
    for face in out.faces.iter_mut() {
        face.colors = face.verts.iter().map(|&v| vcol[v]).collect();
    }
}

fn taubin(out: &mut PolyMesh, passes: usize) {
    if passes == 0 {
        return;
    }
    let nv = out.verts.len();
    let mut nbrs: Vec<Vec<usize>> = vec![Vec::with_capacity(6); nv];
    for f in &out.faces {
        let k = f.verts.len();
        for i in 0..k {
            let (a, b) = (f.verts[i], f.verts[(i + 1) % k]);
            if !nbrs[a].contains(&b) {
                nbrs[a].push(b);
            }
            if !nbrs[b].contains(&a) {
                nbrs[b].push(a);
            }
        }
    }
    let mut prev = vec![Vec3::ZERO; nv];
    for _ in 0..passes {
        for &factor in &[0.33f64, -0.34] {
            prev.copy_from_slice(&out.verts);
            for vi in 0..nv {
                let nb = &nbrs[vi];
                if nb.is_empty() {
                    continue;
                }
                let mut avg = Vec3::ZERO;
                for &ni in nb {
                    avg += prev[ni];
                }
                avg = avg / nb.len() as f64;
                out.verts[vi] = prev[vi] + (avg - prev[vi]) * factor;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invariants::MeshInvariants;

    fn item(shape: SdfShape, k: f64) -> SdfItem {
        SdfItem { k, ..SdfItem::new(shape) }
    }

    fn check(m: &PolyMesh) {
        let inv = MeshInvariants::compute(m);
        assert!(inv.watertight && inv.non_manifold_edges == 0 && inv.non_manifold_verts == 0, "{inv:?}");
    }

    #[test]
    fn scalloped_shell_and_trim_share_the_same_edge() {
        let mut it = item(SdfShape::Cone { a: Vec3::ZERO, b: Vec3::Z * 6.0, ra: 2.0, rb: 2.0 }, 0.0);
        let gold = [0.9, 0.7, 0.3, 1.0];
        it.shell = 0.4;
        it.color = Some([0.2, 0.2, 0.3, 1.0]);
        it.trim = Some((0.2, gold));
        it.scallop = Some((2, 1.0));
        let prep = prepare(&[it]).unwrap();
        let pr = &prep[0];
        let low = Vec3::new(0.0, -1.8, 4.9);
        let high = Vec3::new(1.8, 0.0, 5.9);
        for p in [low, high] {
            assert!(pr.dist(p) < 0.0 && pr.dist(p + Vec3::Z * 0.2) > 0.0);
            assert_eq!(item_color(pr, p, 0.04), Some(gold));
        }
    }

    #[test]
    fn directed_gradient_uses_rotated_extent() {
        let shape = SdfShape::Ellipsoid { c: Vec3::ZERO, r: Vec3::new(3.0, 1.0, 1.0), rot: Vec3::new(0.0, 90.0, 0.0) };
        let prep = prepare(&[SdfItem { dir: Some(Vec3::Z), ..item(shape, 0.0) }]).unwrap();
        assert!((prep[0].grad_t(Vec3::Z * 1.5) - 0.75).abs() < 1e-9);
        assert!((prep[0].grad_t(-Vec3::Z * 1.5) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn arch_frame_has_open_center_and_round_crown() {
        let shape = SdfShape::Arch { c: Vec3::ZERO, half: Vec3::new(2.0, 0.5, 3.0), frame: 0.4, rot: Vec3::ZERO };
        let prep = prepare(&[item(shape, 0.0)]).unwrap();
        assert!(prep[0].dist(Vec3::ZERO) > 0.0);
        assert!(prep[0].dist(Vec3::X * 1.8) < 0.0);
        assert!(prep[0].dist(Vec3::Z * 2.8) < 0.0);
        assert!(prep[0].dist(Vec3::new(1.8, 0.0, 2.8)) > 0.0);
    }

    #[test]
    fn grid_aligned_surfaces_avoid_corner_slivers() {
        // The broad-phase radius is exactly 3, so all six planes coincide with grid samples.
        let block = SdfShape::RoundBox { c: Vec3::ZERO, half: Vec3::new(1.0, 2.0, 2.0), round: 0.0, rot: Vec3::ZERO };
        let mesh = sculpt_mesh(&[item(block, 0.0)], 0.125, 0, SculptShade::default(), 1).unwrap();
        let inv = MeshInvariants::compute(&mesh);
        assert!(inv.watertight);
        assert_eq!(inv.degenerate_faces, 0);
        assert!(mesh.verts.iter().all(|p| {
            let distance = (p.x.abs() - 1.0).max(p.y.abs() - 2.0).max(p.z.abs() - 2.0);
            distance.abs() <= 0.000251
        }));
    }

    #[test]
    fn blended_balls_are_watertight() {
        let mut cut = item(SdfShape::Ball { c: Vec3::new(-0.9, 0.0, 0.0), r: 0.4 }, 0.2);
        cut.subtract = true;
        let items = vec![
            item(SdfShape::Ball { c: Vec3::ZERO, r: 1.0 }, 0.0),
            item(SdfShape::Ball { c: Vec3::new(1.4, 0.0, 0.0), r: 0.8 }, 0.5),
            SdfItem {
                color: Some([1.0, 0.0, 0.0, 1.0]),
                ..item(
                    SdfShape::Capsule { a: Vec3::new(0.0, 0.0, 0.5), b: Vec3::new(0.0, 0.0, 2.0), ra: 0.4, rb: 0.1 },
                    0.3,
                )
            },
            cut,
        ];
        let m = sculpt_mesh(&items, 0.0, 1, SculptShade::default(), 1).expect("sculpt");
        check(&m);
        assert!(m.signed_volume() > 4.0);
    }

    #[test]
    fn patterns_cones_and_membranes_are_watertight() {
        let items = vec![
            SdfItem {
                pattern: Pattern::Scales { size: 0.15, depth: 0.03 },
                ..item(SdfShape::Ellipsoid { c: Vec3::ZERO, r: Vec3::new(1.0, 0.7, 0.6), rot: Vec3::new(0.0, 0.0, 20.0) }, 0.0)
            },
            item(SdfShape::Cone { a: Vec3::new(0.0, 0.0, 0.4), b: Vec3::new(0.2, 0.0, 1.4), ra: 0.2, rb: 0.0 }, 0.05),
            item(
                SdfShape::Tri {
                    a: Vec3::new(0.0, 0.3, 0.3),
                    b: Vec3::new(1.5, 1.2, 0.8),
                    c: Vec3::new(-0.5, 1.6, 0.6),
                    t: 0.05,
                    billow: 0.15,
                },
                0.1,
            ),
            SdfItem {
                pattern: Pattern::Plates { size: 0.12, depth: 0.025 },
                ..item(SdfShape::Capsule { a: Vec3::new(0.8, 0.0, 0.0), b: Vec3::new(1.8, 0.2, 0.3), ra: 0.3, rb: 0.15 }, 0.1)
            },
            SdfItem {
                pattern: Pattern::Veins { size: 0.2, depth: 0.02 },
                ..item(
                    SdfShape::Tri { a: Vec3::new(0.0, -0.3, 0.3), b: Vec3::new(-1.5, -1.2, 0.8), c: Vec3::new(0.5, -1.6, 0.6), t: 0.05, billow: 0.1 },
                    0.1,
                )
            },
            SdfItem {
                pattern: Pattern::Bricks { size: 0.12, depth: 0.02 },
                ..item(
                    SdfShape::RoundBox { c: Vec3::new(0.0, 0.0, -0.8), half: Vec3::new(0.8, 0.4, 0.2), round: 0.02, rot: Vec3::ZERO },
                    0.0,
                )
            },
        ];
        let shade = SculptShade { cavity: 0.5, ridge: 0.3, mottle: Some((0.3, 0.1)), max_faces: 60_000, ..SculptShade::default() };
        let m = sculpt_mesh(&items, 0.012, 1, shade, 1).expect("sculpt");
        check(&m);
        assert!(m.faces.iter().all(|f| f.colors.len() == f.verts.len()));
    }

    #[test]
    fn dressed_figure_is_watertight() {
        use crate::figure::{build_figure, FigureSpec, Limb};
        let mut spec = FigureSpec::new(Vec3::ZERO, 30.0);
        spec.hair = Some([0.4, 0.3, 0.2, 1.0]);
        spec.beard = Some([0.6, 0.6, 0.6, 1.0]);
        spec.top = Some([0.8, 0.8, 0.7, 1.0]);
        spec.sleeves = crate::figure::Sleeves::Bell;
        spec.robe = Some([0.4, 0.3, 0.5, 1.0]);
        spec.robe_open = 20.0;
        spec.cloak = Some([0.3, 0.2, 0.4, 1.0]);
        spec.trim = Some([0.9, 0.7, 0.3, 1.0]);
        spec.arms[1] = Limb::Target(Vec3::new(-6.0, -4.0, 18.0));
        let fig = build_figure(&spec).expect("figure");
        assert!(fig.marks.iter().any(|(n, _)| *n == "r_hand"));
        let shade = SculptShade { cavity: 0.5, ridge: 0.3, mottle: None, max_faces: 80_000, ..SculptShade::default() };
        let m = sculpt_mesh(&fig.items, 0.2, 0, shade, 1).expect("sculpt");
        check(&m);
        let bb = m.aabb();
        assert!((bb.max.z - 30.0).abs() < 1.5, "height {:?}", bb);
    }

    #[test]
    fn beasts_plants_leaves_and_gems_are_watertight() {
        let mut items = crate::beast::build_beast(&crate::beast::BeastSpec {
            antlers: Some([0.8, 0.7, 0.6, 1.0]),
            ruff: Some([0.9, 0.8, 0.7, 1.0]),
            ..crate::beast::BeastSpec::new(Vec3::ZERO, 10.0)
        })
        .expect("beast")
        .items;
        for (i, kind) in [crate::plant::PlantKind::Fern, crate::plant::PlantKind::Lavender, crate::plant::PlantKind::Hydrangea].into_iter().enumerate() {
            items.extend(crate::plant::build_plant(&crate::plant::PlantSpec::new(Vec3::new(12.0 + 8.0 * i as f64, 0.0, 0.0), 5.0, kind)).expect("plant"));
        }
        items.push(item(SdfShape::Gem { c: Vec3::new(-8.0, 0.0, 3.0), r: 1.0, h: 3.0, facets: 6, rot: Vec3::ZERO }, 0.0));
        items.push(SdfItem {
            pattern: Pattern::Stones { size: 0.8, depth: 0.15 },
            ..item(SdfShape::RoundBox { c: Vec3::new(-8.0, 6.0, 2.0), half: Vec3::new(2.0, 1.0, 2.0), round: 0.2, rot: Vec3::ZERO }, 0.0)
        });
        items.push(SdfItem {
            pattern: Pattern::Leaves { size: 0.6, depth: 0.2 },
            ..item(SdfShape::Ball { c: Vec3::new(-8.0, -6.0, 2.0), r: 2.0 }, 0.0)
        });
        let m = sculpt_mesh(&items, 0.08, 0, SculptShade::default(), 1).expect("sculpt");
        check(&m);
    }
}
