//! Integrate the sky first. Sampling a point from a bright source instead can
//! change its energy by orders of magnitude depending on the visibility budget.
use super::*;
use std::borrow::Cow;

pub(super) struct Ray {
    pub dir: Vec3,
    pub basis: [f32; 18],
    pub sky: [Vec3; 18],
    pub bounce: [(Vec3, Vec3); 6],
}

// P4 addition theorem in a real Cartesian basis. The cosine convolution of
// degree three vanishes; the next nonzero Legendre factor is -3/8.
pub(super) fn fourth(w: Vec3) -> [f32; 9] {
    let [x, y, z] = w.to_array();
    let (a, b, c) = (x * x, y * y, z * z);
    [
        (35. * c * c - 30. * c + 3.) / 8.,
        x * z * (7. * c - 3.),
        y * z * (7. * c - 3.),
        (a - b) * (7. * c - 1.),
        2. * x * y * (7. * c - 1.),
        z * x * (a - 3. * b),
        z * y * (3. * a - b),
        a * a - 6. * a * b + b * b,
        4. * x * y * (a - b),
    ]
}

pub(super) fn basis(w: Vec3, count: usize) -> [f32; 18] {
    let mut result = [0.; 18];
    result[..9].copy_from_slice(&ibl::cosine_basis(w));
    if count == 18 {
        let factors = [
            1., 0.625, 0.625, 0.3125, 0.3125, 4.375, 4.375, 0.546875, 0.546875,
        ];
        for ((v, k), f) in result[9..].iter_mut().zip(fourth(w)).zip(factors) {
            *v = k * f * (-0.375);
        }
    }
    result
}

fn radical(mut k: u32, base: u32) -> f32 {
    let mut v = 0.;
    let mut step = 1.;
    while k > 0 {
        step /= base as f32;
        v += step * (k % base) as f32;
        k /= base;
    }
    v
}

fn uniform(n: u32, count: usize, rgb: Vec3) -> Vec<Ray> {
    (0..n)
        .map(|k| {
            let y = 1. - 2. * (k as f32 + 0.5) / n as f32;
            let r = (1. - y * y).sqrt();
            let (sin, cos) = (k as f32 * 2.399_963_1).sin_cos();
            let dir = Vec3::new(r * cos, y, r * sin);
            let q = radical(k + 1, 2);
            let (s, c) = (TAU * radical(k + 1, 3)).sin_cos();
            let t = Vec3::new(q.sqrt() * c, q.sqrt() * s, (1. - q).sqrt());
            let bounce = std::array::from_fn(|i| {
                let mut d = match i / 2 {
                    0 => Vec3::new(t.z, t.x, t.y),
                    1 => Vec3::new(t.y, t.z, t.x),
                    _ => t,
                };
                if i % 2 == 1 {
                    d[i / 2] *= -1.;
                }
                (d, rgb)
            });
            let basis = basis(dir, count);
            Ray {
                dir,
                basis,
                sky: basis.map(|k| rgb * k),
                bounce,
            }
        })
        .collect()
}

pub(super) fn rays(grid: &ProbeGrid, cfg: &Ibl, model: &Model) -> Vec<Ray> {
    let count = grid.order.terms();
    let n = grid.samples as usize;
    let (width, pixels) = match cfg.source {
        Radiance::Constant { rgb } => return uniform(grid.samples, count, rgb.into()),
        Radiance::Hdr { .. } => {
            let image = model.panorama.as_ref().expect("validated sky");
            (image.width(), Cow::Borrowed(image.pixels()))
        }
        Radiance::Lobe { .. } => (512, Cow::Owned(ibl::analytic(&cfg.source))),
    };
    let rows = 1usize << ((n.ilog2() - 1) / 2);
    let columns = n / rows;
    let rotation = cfg.rotation_deg.to_radians();
    let (s, c) = rotation.sin_cos();
    // Anchor the sectors in world space. Columns are a multiple of four, so
    // flux on opposite sides of a box face never shares a visibility ray.
    let world_columns: Vec<_> = (0..width)
        .map(|x| {
            let u = (x as f32 + 0.5) / width as f32 + rotation / TAU;
            ((u.rem_euclid(1.) * columns as f32) as usize).min(columns - 1)
        })
        .collect();
    let mut result: Vec<_> = (0..n)
        .map(|k| {
            let y = 1. - 2. * ((k / columns) as f32 + 0.5) / rows as f32;
            let az = TAU * ((k % columns) as f32 + 0.5) / columns as f32 - PI;
            let r = (1. - y * y).sqrt();
            let dir = Vec3::new(r * az.sin(), y, r * az.cos());
            Ray {
                dir,
                basis: basis(dir, count),
                sky: [Vec3::ZERO; 18],
                bounce: [(dir, Vec3::ZERO); 6],
            }
        })
        .collect();
    let mut flux = vec![[Vec3::ZERO; 6]; n];
    let mut centroid = vec![Vec3::ZERO; n];
    let mut idx = 0;
    ibl::directions(width, |v, w| {
        let d = Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
        let col = world_columns[idx % width as usize];
        let row = (((1. - d.y) * 0.5 * rows as f32) as usize).min(rows - 1);
        let bin = row * columns + col;
        let light = Vec3::from(pixels[idx]) * w;
        idx += 1;
        centroid[bin] += d * light.element_sum();
        // SH projection uses the actual texel direction, not its sector centre.
        let kernels = basis(d, count);
        for (a, k) in result[bin].sky[..count].iter_mut().zip(kernels) {
            *a += light * k * n as f32;
        }
        for axis in 0..3 {
            let face = 2 * axis + usize::from(d[axis] < 0.);
            flux[bin][face] += light * (4. * d[axis].abs());
        }
    });
    for (ray, sum) in result.iter_mut().zip(centroid) {
        if let Some(d) = sum.try_normalize() {
            ray.dir = d;
        }
    }
    // Importance sample the integrated cosine flux facing each of the six
    // possible box normals. The permutation decorrelates it from the primary bin.
    if grid.bounce {
        for face in 0..6 {
            let mut total = 0f64;
            let cdf: Vec<_> = flux
                .iter()
                .map(|f| {
                    total += f64::from(f[face].element_sum());
                    total
                })
                .collect();
            if total <= 0. {
                continue;
            }
            for k in 0..n {
                let stratum = (k * 40503 + face * 997) % n;
                let u = (stratum as f64 + 0.5) * total / n as f64;
                let j = cdf.partition_point(|&v| v <= u);
                let color = flux[j][face];
                let weight = total as f32 / color.element_sum();
                result[k].bounce[face] = (result[j].dir, color * weight);
            }
        }
    }
    result
}
