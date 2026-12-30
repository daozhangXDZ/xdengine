// Build the same small directional-albedo table for native and Wasm. No runtime sampling.
use std::{env, f64::consts::TAU, fs, path::PathBuf};

const SIZE: usize = 49;
const SAMPLES: u32 = 2048;

fn integrate(alpha: f64, v: f64, samples: &[(f64, f64, f64)]) -> (f64, f64) {
    let vx = (1. - v * v).sqrt();
    let len = (alpha * alpha * vx * vx + v * v).sqrt();
    let (sx, sz) = (alpha * vx / len, v / len);
    let mut energy = 0.;
    let mut bias = 0.;
    for &(u, cos, sin) in samples {
        // Dupuy & Benyoub 2023. Uniform spherical cap in stretched space,
        // then unstretch the halfway vector (visible GGX normals).
        let z = 1. - u * (1. + sz);
        let radius = (1. - z * z).sqrt();
        let x = alpha * (sx + radius * cos);
        let y = alpha * radius * sin;
        let h = sz + z;
        let inv = 1. / (x * x + y * y + h * h).sqrt();
        let vh = (vx * x + v * h) * inv;
        let l = 2. * vh * h * inv - v;
        if l > 0. {
            // Correlated Smith G2(v,l) / G1(v). The visible-normal PDF
            // already includes masking from the view direction.
            let weight =
                (v + len) * l / (l * len + v * (l * l + alpha * alpha * (1. - l * l)).sqrt());
            energy += weight;
            bias += weight * (1. - vh).powi(5);
        }
    }
    (energy / SAMPLES as f64, bias / SAMPLES as f64)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let samples: Vec<_> = (0..SAMPLES)
        .map(|i| {
            let (s, c) = (TAU * f64::from(i.reverse_bits()) / 4294967296.).sin_cos();
            ((f64::from(i) + 0.5) / f64::from(SAMPLES), c, s)
        })
        .collect();
    let mut data = Vec::new();
    let n = (SIZE - 1) as f64;
    for j in 0..SIZE {
        let rough = (j as f64 / n).max(0.06);
        let mut row = [[0.; 2]; SIZE];
        for (i, pair) in row.iter_mut().enumerate() {
            let v = (i as f64 / n).powi(2).max(0.001);
            let (e, b) = integrate(rough * rough, v, &samples);
            *pair = [e, b];
        }
        // Integrate the actual piecewise-linear table with mu=x^2.
        let mut average = 0.;
        for (i, p) in row.windows(2).enumerate() {
            let a = i as f64 / n;
            let b = (i + 1) as f64 / n;
            let mid = (a + b) * 0.5;
            average += 4. / (6. * n)
                * (a.powi(3) * p[0][0]
                    + 2. * mid.powi(3) * (p[0][0] + p[1][0])
                    + b.powi(3) * p[1][0]);
        }
        for [e, b] in row {
            for x in [e, b, average, 0.] {
                data.extend_from_slice(&(x as f32).to_le_bytes());
            }
        }
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ggx.bin"),
        data,
    )
    .unwrap();
}
