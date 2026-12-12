use super::{mix4, value_noise, PolyMesh, Vec3};

/// Model-space finishes baked into COLOR_0, independent of camera and scene lighting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PaintStyle {
    #[default]
    Classic,
    Painted,
    Ink,
    Antique,
}

/// Average signed bending over the one-ring, then soften the triangulation's imprint.
pub(super) fn bends(mesh: &PolyMesh, normals: &[Vec3], h: f64) -> Vec<f64> {
    let count = mesh.verts.len();
    let mut sums = vec![0.0; count];
    let mut weights = vec![0.0; count];
    for f in &mesh.faces {
        let mut a = *f.verts.last().unwrap();
        for &b in &f.verts {
            let e = mesh.verts[b] - mesh.verts[a];
            let length = e.len();
            if length > h * 0.05 {
                let turn = (normals[b] - normals[a]).dot(e);
                sums[a] += turn;
                sums[b] += turn;
                weights[a] += length;
                weights[b] += length;
            }
            a = b;
        }
    }
    for (sum, w) in sums.iter_mut().zip(weights.iter()) {
        *sum = (*sum / w.max(1e-12)).clamp(-1.0, 1.0);
    }
    weights.fill(0.0);
    let mut result = vec![0.0; count];
    for f in &mesh.faces {
        let mean = f.verts.iter().map(|&i| sums[i]).sum::<f64>() / f.verts.len() as f64;
        for &i in &f.verts {
            result[i] += mean;
            weights[i] += 1.0;
        }
    }
    for i in 0..count {
        result[i] = 0.4 * sums[i] + 0.6 * result[i] / weights[i].max(1.0);
    }
    result
}

fn ramp(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl PaintStyle {
    pub(super) fn shade(
        self,
        base: [f32; 4],
        n: Vec3,
        bend: f64,
        groove: f64,
        shade: f64,
        grain: f64,
    ) -> [f32; 4] {
        let edge = ramp((bend - 0.025) * 3.4);
        let valley = ramp((-bend - 0.01) * 4.0);
        let line = valley.max(groove * 0.8);
        let sky = 0.5 + 0.5 * n.z;
        let lum = 0.2126 * base[0] + 0.7152 * base[1] + 0.0722 * base[2];
        let (saturation, light, wash, dry, shadow, tip) = match self {
            Self::Classic => return base,
            Self::Painted => (
                1.14,
                0.96 + 0.19 * sky,
                0.28 * line + 0.14 * (1.0 - sky) + 0.18 * shade,
                0.31 * edge + 0.08 * sky.powi(3),
                [0.20, 0.23, 0.42],
                [1.0, 0.91, 0.73],
            ),
            Self::Ink => (
                1.28,
                0.86 + 0.22 * ramp((sky - 0.32) * 9.0) + 0.12 * ramp((sky - 0.77) * 10.0),
                0.66 * ramp((line - 0.025) * 1.35) + 0.16 * shade,
                0.34 * ramp((edge - 0.25) * 1.6),
                [0.055, 0.045, 0.13],
                [1.0, 0.98, 0.92],
            ),
            Self::Antique => (
                0.74,
                0.85 + 0.17 * sky + 0.055 * grain,
                0.48 * line + 0.25 * (1.0 - sky) + 0.16 * shade,
                edge * (0.42 + 0.31 * grain),
                [0.33, 0.15, 0.07],
                [1.0, 0.78, 0.48],
            ),
        };
        let mut out = base;
        for j in 0..3 {
            let tint = lum + (base[j] - lum) * saturation;
            let value = tint * light as f32 * (1.0 - wash.min(0.92) as f32 * (1.0 - shadow[j]));
            let highlight = dry as f32 * (0.22 + 0.78 * lum.max(0.0).sqrt());
            out[j] = (value + (tip[j] - value).max(0.0) * highlight).clamp(0.0, 1.0);
        }
        out
    }
}

pub(super) fn apply(
    base: [f32; 4],
    shade: super::SculptShade,
    p: Vec3,
    n: Vec3,
    h: f64,
    bend: f64,
    groove: f64,
    darkness: f64,
) -> [f32; 4] {
    let (size, amount) = shade.grain.unwrap_or((3.5 * h, 0.0));
    // Limit frequencies to what the final grid can resolve after a face-budget retry.
    let q = p / size.max(2.0 * h);
    let fleck = value_noise(q);
    let tint = value_noise(q * 0.37 + Vec3::splat(11.3));
    let mut out = mix4(
        base,
        shade.style.shade(base, n, bend, groove, darkness, fleck),
        shade.strength,
    );
    let shifts = [0.46, 0.06, -0.42];
    for j in 0..3 {
        out[j] = (out[j] * (1.0 + amount * (fleck + shifts[j] * tint)) as f32).clamp(0.0, 1.0);
    }
    out
}
