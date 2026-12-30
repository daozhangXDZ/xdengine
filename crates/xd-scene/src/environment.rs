//! A deterministic deep-water height field, in SI units. The CPU and WGSL
//! consume the same dispersion coefficients, independent of display cadence.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    #[schemars(range(min = 0., max = 86400.))]
    pub time_s: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub cloud_cover: f32,
    #[schemars(range(min = 0., max = 0.5))]
    pub fog_per_m: f32,
    #[schemars(range(min=-1000.,max=1000.))]
    pub sea_level_m: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub wave_strength: f32,
    pub absorption_per_m: Point,
    pub water: bool,
    /// Zero skips volume integration.
    #[schemars(range(max = 32))]
    pub cloud_steps: u32,
}

impl Environment {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=86400.).contains(&self.time_s)
            || !(0.0..=1.).contains(&self.cloud_cover)
            || !(0.0..=0.5).contains(&self.fog_per_m)
            || self.sea_level_m.abs() > 1000.
            || !self.sea_level_m.is_finite()
            || !(0.0..=1.).contains(&self.wave_strength)
            || self
                .absorption_per_m
                .iter()
                .any(|v| !(0.0..=100.).contains(v))
            || self.cloud_steps > 32
        {
            return Err("/render/environment: invalid time, medium or wave parameters".into());
        }
        Ok(())
    }

    /// kx, kz, amplitude, phase. Keep phase small even for long recordings.
    pub fn waves(&self) -> [[f32; 4]; 6] {
        use std::f64::consts::TAU;
        [
            (8.6, 0.21, 0.127),
            (4.2, 0.84, 0.057),
            (2.35, -0.31, 0.036),
            (1.22, 0.58, 0.018),
            (0.58, -0.65, 0.007),
            (0.27, 0.4, 0.003),
        ]
        .map(|(length, angle, amplitude): (f64, f64, f32)| {
            let k = TAU / length;
            let phase =
                (angle * 7. - (9.80665 * k).sqrt() * f64::from(self.time_s)).rem_euclid(TAU);
            [
                (angle.cos() * k) as f32,
                (angle.sin() * k) as f32,
                amplitude * self.wave_strength,
                phase as f32,
            ]
        })
    }
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        self.water.then(|| {
            self.waves()
                .iter()
                .fold(self.sea_level_m, |h, [kx, kz, a, t]| {
                    h + a * (x * kx + z * kz + t).sin()
                })
        })
    }
}
