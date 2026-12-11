//! Signed-distance sculpting: smooth-blended organic primitives meshed by interpolated Surface Nets.

use crate::math::Vec3;
use crate::mesh::PolyMesh;
use smallvec::smallvec;

/// One SDF primitive. Rotations are XYZ Euler degrees about the primitive's own center.
#[derive(Clone, Debug)]
pub enum SdfShape {
    Ball {
        c: Vec3,
        r: f64,
    },
    /// Round cone between two centers; equal radii is a capsule.
    Capsule {
        a: Vec3,
        b: Vec3,
        ra: f64,
        rb: f64,
    },
    Ellipsoid {
        c: Vec3,
        r: Vec3,
        rot: Vec3,
    },
    RoundBox {
        c: Vec3,
        half: Vec3,
        round: f64,
        rot: Vec3,
    },
    /// Ring in the local XY plane.
    Torus {
        c: Vec3,
        major: f64,
        minor: f64,
        rot: Vec3,
    },
}

#[derive(Clone, Debug)]
pub struct SdfItem {
    pub shape: SdfShape,
    pub subtract: bool,
    /// Blend radius with everything before it; 0 is a hard union/cut. For paint shapes: edge softness.
    pub k: f64,
    /// Display-sRGB RGBA painted into vertex colors; `None` keeps whatever color is underneath.
    pub color: Option<[f32; 4]>,
    /// Paint-only: colors vertices inside the shape without changing geometry.
    pub paint: bool,
}

struct Prepared {
    item: SdfItem,
    inv_rot: Option<[[f64; 3]; 3]>,
    lo: Vec3,
    hi: Vec3,
}

fn transpose(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

fn rot_of(rot: Vec3) -> Option<[[f64; 3]; 3]> {
    if rot.x == 0.0 && rot.y == 0.0 && rot.z == 0.0 {
        None
    } else {
        Some(transpose(Vec3::euler_xyz_deg_matrix(rot.x, rot.y, rot.z)))
    }
}

fn shape_bounds(s: &SdfShape) -> (Vec3, Vec3) {
    match *s {
        SdfShape::Ball { c, r } => (c - Vec3::splat(r), c + Vec3::splat(r)),
        SdfShape::Capsule { a, b, ra, rb } => (
            (a - Vec3::splat(ra)).min(b - Vec3::splat(rb)),
            (a + Vec3::splat(ra)).max(b + Vec3::splat(rb)),
        ),
        SdfShape::Ellipsoid { c, r, .. } => {
            let m = r.x.max(r.y).max(r.z);
            (c - Vec3::splat(m), c + Vec3::splat(m))
        }
        SdfShape::RoundBox { c, half, .. } => {
            let m = half.len();
            (c - Vec3::splat(m), c + Vec3::splat(m))
        }
        SdfShape::Torus {
            c, major, minor, ..
        } => {
            let m = major + minor;
            (c - Vec3::splat(m), c + Vec3::splat(m))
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

fn shape_dist(pr: &Prepared, p: Vec3) -> f64 {
    let local = |c: Vec3| -> Vec3 {
        let d = p - c;
        match &pr.inv_rot {
            Some(m) => d.mul_mat3(m),
            None => d,
        }
    };
    match pr.item.shape {
        SdfShape::Ball { c, r } => (p - c).len() - r,
        SdfShape::Capsule { a, b, ra, rb } => round_cone(p, a, b, ra, rb),
        SdfShape::Ellipsoid { c, r, .. } => {
            let q = local(c);
            let k0 = Vec3::new(q.x / r.x, q.y / r.y, q.z / r.z).len();
            let k1 = Vec3::new(q.x / (r.x * r.x), q.y / (r.y * r.y), q.z / (r.z * r.z)).len();
            if k1 < 1e-12 {
                -r.x.min(r.y).min(r.z)
            } else {
                k0 * (k0 - 1.0) / k1
            }
        }
        SdfShape::RoundBox { c, half, round, .. } => {
            let q = local(c);
            let rd = round.min(half.x).min(half.y).min(half.z).max(0.0);
            let d = Vec3::new(
                q.x.abs() - half.x + rd,
                q.y.abs() - half.y + rd,
                q.z.abs() - half.z + rd,
            );
            let outside = Vec3::new(d.x.max(0.0), d.y.max(0.0), d.z.max(0.0)).len();
            outside + d.x.max(d.y).max(d.z).min(0.0) - rd
        }
        SdfShape::Torus {
            c, major, minor, ..
        } => {
            let q = local(c);
            let t = (q.x * q.x + q.y * q.y).sqrt() - major;
            (t * t + q.z * q.z).sqrt() - minor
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
        SdfShape::Capsule { ra, rb, .. } => {
            pos(ra.max(rb), "capsule radius")?;
            if ra < 0.0 || rb < 0.0 {
                return Err("sculpt: capsule radii must be >= 0".into());
            }
            Ok(())
        }
        SdfShape::Ellipsoid { r, .. } => {
            pos(r.x, "ellipsoid rx")?;
            pos(r.y, "ellipsoid ry")?;
            pos(r.z, "ellipsoid rz")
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
    }
}

/// Mesh a sequence of smooth-blended SDF primitives. `cell` <= 0 picks ~1/96 of the largest extent.
pub fn sculpt_mesh(
    items: &[SdfItem],
    cell: f64,
    smooth_passes: usize,
    op_id: u32,
) -> Result<PolyMesh, String> {
    if items.is_empty() {
        return Err("sculpt: no shapes".into());
    }
    match items.iter().find(|i| !i.paint) {
        None => return Err("sculpt: needs at least one shape that adds material".into()),
        Some(first) if first.subtract => {
            return Err("sculpt: the first shape must add material, not cut".into())
        }
        _ => {}
    }
    let mut prepared = Vec::with_capacity(items.len());
    let mut lo = Vec3::splat(f64::INFINITY);
    let mut hi = Vec3::splat(f64::NEG_INFINITY);
    for it in items {
        validate(&it.shape)?;
        let rot = match it.shape {
            SdfShape::Ellipsoid { rot, .. }
            | SdfShape::RoundBox { rot, .. }
            | SdfShape::Torus { rot, .. } => rot,
            _ => Vec3::ZERO,
        };
        let (a, b) = shape_bounds(&it.shape);
        let pad = Vec3::splat(it.k.max(0.0) * 1.5);
        if !it.subtract && !it.paint {
            lo = lo.min(a);
            hi = hi.max(b);
        }
        prepared.push(Prepared {
            item: it.clone(),
            inv_rot: rot_of(rot),
            lo: a - pad,
            hi: b + pad,
        });
    }
    let kmax = items.iter().map(|i| i.k.max(0.0)).fold(0.0, f64::max);
    lo = lo - Vec3::splat(kmax * 0.5);
    hi = hi + Vec3::splat(kmax * 0.5);
    let size = hi - lo;
    let max_axis = size.x.max(size.y).max(size.z);
    if !max_axis.is_finite() || max_axis <= 0.0 {
        return Err("sculpt: shapes have no extent".into());
    }
    let mut h = if cell.is_finite() && cell > 0.0 {
        cell
    } else {
        max_axis / 96.0
    };
    const MAX_CELLS_AXIS: f64 = 220.0;
    const MAX_CELLS_TOTAL: f64 = 7.0e6;
    if max_axis / h > MAX_CELLS_AXIS {
        h = max_axis / MAX_CELLS_AXIS;
    }
    let vol_cells = (size.x / h + 5.0) * (size.y / h + 5.0) * (size.z / h + 5.0);
    if vol_cells > MAX_CELLS_TOTAL {
        h *= (vol_cells / MAX_CELLS_TOTAL).cbrt();
    }
    let origin = lo - Vec3::splat(2.0 * h);
    let nx = (size.x / h).ceil() as usize + 5;
    let ny = (size.y / h).ceil() as usize + 5;
    let nz = (size.z / h).ceil() as usize + 5;
    let idx3 = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    let far = (max_axis * 4.0) as f32;
    let mut field = vec![far; nx * ny * nz];

    for pr in prepared.iter().filter(|p| !p.item.paint) {
        let to_i = |v: f64, o: f64, n: usize| -> usize {
            (((v - o) / h).floor().max(0.0) as usize).min(n - 1)
        };
        let to_hi = |v: f64, o: f64, n: usize| -> usize {
            (((v - o) / h).ceil().max(0.0) as usize).min(n - 1)
        };
        let (x0, x1) = (to_i(pr.lo.x, origin.x, nx), to_hi(pr.hi.x, origin.x, nx));
        let (y0, y1) = (to_i(pr.lo.y, origin.y, ny), to_hi(pr.hi.y, origin.y, ny));
        let (z0, z1) = (to_i(pr.lo.z, origin.z, nz), to_hi(pr.hi.z, origin.z, nz));
        let k = pr.item.k.max(0.0);
        for z in z0..=z1 {
            let pz = origin.z + z as f64 * h;
            for y in y0..=y1 {
                let py = origin.y + y as f64 * h;
                for x in x0..=x1 {
                    let p = Vec3::new(origin.x + x as f64 * h, py, pz);
                    let d = shape_dist(pr, p);
                    let i = idx3(x, y, z);
                    let f = field[i] as f64;
                    field[i] = if pr.item.subtract {
                        -smin(-f, d, k)
                    } else {
                        smin(f, d, k)
                    } as f32;
                }
            }
        }
    }

    // Exact zeros would make crossings ambiguous.
    for v in field.iter_mut() {
        if *v == 0.0 {
            *v = 1e-7;
        }
    }
    resolve_ambiguous_faces(&mut field, nx, ny, nz);
    for x in 0..nx {
        for y in 0..ny {
            for z in [0, nz - 1] {
                field[idx3(x, y, z)] = field[idx3(x, y, z)].max(1e-6);
            }
        }
    }

    let mut out = PolyMesh::new();
    let mut cell_vert = vec![u32::MAX; nx * ny * nz];
    const EDGES: [(usize, usize); 12] = [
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
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let mut vals = [0.0f32; 8];
                let mut mask = 0u8;
                for (c, val) in vals.iter_mut().enumerate() {
                    let v = field[idx3(x + (c & 1), y + ((c >> 1) & 1), z + ((c >> 2) & 1))];
                    *val = v;
                    if v < 0.0 {
                        mask |= 1 << c;
                    }
                }
                if mask == 0 || mask == 255 {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                let mut cnt = 0.0;
                for &(a, b) in &EDGES {
                    if ((mask >> a) & 1) != ((mask >> b) & 1) {
                        let (fa, fb) = (vals[a] as f64, vals[b] as f64);
                        let t = (fa / (fa - fb)).clamp(0.0, 1.0);
                        let ca =
                            Vec3::new((a & 1) as f64, ((a >> 1) & 1) as f64, ((a >> 2) & 1) as f64);
                        let cb =
                            Vec3::new((b & 1) as f64, ((b >> 1) & 1) as f64, ((b >> 2) & 1) as f64);
                        sum += ca + (cb - ca) * t;
                        cnt += 1.0;
                    }
                }
                let local = sum / cnt;
                let p = origin
                    + Vec3::new(x as f64 + local.x, y as f64 + local.y, z as f64 + local.z) * h;
                cell_vert[idx3(x, y, z)] = out.add_vert(p) as u32;
            }
        }
    }

    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let s0 = field[idx3(x, y, z)] < 0.0;
                let mut quad = |cells: [usize; 4], flip: bool| {
                    let v: [u32; 4] = [
                        cell_vert[cells[0]],
                        cell_vert[cells[1]],
                        cell_vert[cells[2]],
                        cell_vert[cells[3]],
                    ];
                    if v.iter().any(|&i| i == u32::MAX) {
                        return;
                    }
                    let q = if flip {
                        smallvec![v[0] as usize, v[3] as usize, v[2] as usize, v[1] as usize]
                    } else {
                        smallvec![v[0] as usize, v[1] as usize, v[2] as usize, v[3] as usize]
                    };
                    out.add_face(q, op_id, Some("sculpt"));
                };
                if s0 != (field[idx3(x + 1, y, z)] < 0.0) {
                    quad(
                        [
                            idx3(x, y - 1, z - 1),
                            idx3(x, y, z - 1),
                            idx3(x, y, z),
                            idx3(x, y - 1, z),
                        ],
                        !s0,
                    );
                }
                if s0 != (field[idx3(x, y + 1, z)] < 0.0) {
                    quad(
                        [
                            idx3(x - 1, y, z - 1),
                            idx3(x - 1, y, z),
                            idx3(x, y, z),
                            idx3(x, y, z - 1),
                        ],
                        !s0,
                    );
                }
                if s0 != (field[idx3(x, y, z + 1)] < 0.0) {
                    quad(
                        [
                            idx3(x - 1, y - 1, z),
                            idx3(x, y - 1, z),
                            idx3(x, y, z),
                            idx3(x - 1, y, z),
                        ],
                        !s0,
                    );
                }
            }
        }
    }
    if out.faces.is_empty() {
        return Err(
            "sculpt: produced an empty surface (all shapes cut away, or cell too large)".into(),
        );
    }
    taubin(&mut out, smooth_passes);
    if prepared.iter().any(|p| p.item.color.is_some()) {
        paint_vertices(&mut out, &prepared, h);
    }
    out.ensure_outward_winding();
    out.smooth_angle_deg = Some(180.0);
    Ok(out)
}

fn mix4(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0) as f32;
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Replays the blend per vertex so colors follow whichever shape owns the surface, softened over `k`.
fn paint_vertices(out: &mut PolyMesh, prepared: &[Prepared], h: f64) {
    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    let mut vcol = vec![WHITE; out.verts.len()];
    for (vi, &p) in out.verts.iter().enumerate() {
        let mut f = f64::INFINITY;
        let mut col = WHITE;
        for pr in prepared {
            let d = shape_dist(pr, p);
            let it = &pr.item;
            let k = it.k.max(h * 0.5);
            if it.paint {
                if let Some(c) = it.color {
                    let w = (0.5 - 0.5 * d / k).clamp(0.0, 1.0);
                    let w = w * w * (3.0 - 2.0 * w);
                    col = mix4(col, c, w);
                }
                continue;
            }
            let own = it.color.unwrap_or(WHITE);
            if it.subtract {
                let w = (0.5 + 0.5 * (-d - f) / k).clamp(0.0, 1.0);
                if let Some(c) = it.color {
                    col = mix4(col, c, w);
                }
                f = -smin(-f, d, it.k.max(0.0));
            } else if f.is_infinite() {
                col = own;
                f = d;
            } else {
                let w = (0.5 + 0.5 * (f - d) / k).clamp(0.0, 1.0);
                col = mix4(col, own, w);
                f = smin(f, d, it.k.max(0.0));
            }
        }
        vcol[vi] = col;
    }
    for face in out.faces.iter_mut() {
        face.colors = face.verts.iter().map(|&v| vcol[v]).collect();
    }
}

/// Break checkerboard grid faces, which would give a dual edge four quads (non-manifold).
fn resolve_ambiguous_faces(field: &mut [f32], nx: usize, ny: usize, nz: usize) {
    let idx3 = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
    for _pass in 0..4 {
        let mut changed = false;
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let faces = [
                        [
                            idx3(x, y, z),
                            idx3(x + 1, y, z),
                            idx3(x + 1, y + 1, z),
                            idx3(x, y + 1, z),
                        ],
                        [
                            idx3(x, y, z),
                            idx3(x + 1, y, z),
                            idx3(x + 1, y, z + 1),
                            idx3(x, y, z + 1),
                        ],
                        [
                            idx3(x, y, z),
                            idx3(x, y + 1, z),
                            idx3(x, y + 1, z + 1),
                            idx3(x, y, z + 1),
                        ],
                    ];
                    for f in faces {
                        let s = [
                            field[f[0]] < 0.0,
                            field[f[1]] < 0.0,
                            field[f[2]] < 0.0,
                            field[f[3]] < 0.0,
                        ];
                        if s[0] == s[2] && s[1] == s[3] && s[0] != s[1] {
                            let weakest = *f
                                .iter()
                                .min_by(|&&a, &&b| field[a].abs().total_cmp(&field[b].abs()))
                                .unwrap_or(&f[0]);
                            field[weakest] = if field[weakest] < 0.0 { 1e-6 } else { -1e-6 };
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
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

    #[test]
    fn blended_balls_are_watertight() {
        let items = vec![
            SdfItem {
                shape: SdfShape::Ball {
                    c: Vec3::ZERO,
                    r: 1.0,
                },
                subtract: false,
                k: 0.0,
                color: None,
                paint: false,
            },
            SdfItem {
                shape: SdfShape::Ball {
                    c: Vec3::new(1.4, 0.0, 0.0),
                    r: 0.8,
                },
                subtract: false,
                k: 0.5,
                color: None,
                paint: false,
            },
            SdfItem {
                shape: SdfShape::Capsule {
                    a: Vec3::new(0.0, 0.0, 0.5),
                    b: Vec3::new(0.0, 0.0, 2.0),
                    ra: 0.4,
                    rb: 0.1,
                },
                subtract: false,
                k: 0.3,
                color: Some([1.0, 0.0, 0.0, 1.0]),
                paint: false,
            },
            SdfItem {
                shape: SdfShape::Ball {
                    c: Vec3::new(-0.9, 0.0, 0.0),
                    r: 0.4,
                },
                subtract: true,
                k: 0.2,
                color: None,
                paint: false,
            },
        ];
        let m = sculpt_mesh(&items, 0.0, 1, 1).expect("sculpt");
        let inv = MeshInvariants::compute(&m);
        assert!(inv.watertight, "not watertight: {inv:?}");
        assert!(m.signed_volume() > 4.0);
    }
}
