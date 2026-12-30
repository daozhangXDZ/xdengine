use super::*;
use xd_scene::Finish;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Layer {
    base: [f32; 4],
    coat: [f32; 4],
    film: [f32; 4],
    velvet: [f32; 4],
    cloth: [f32; 4],
    varnish: [f32; 4],
    optics: [f32; 4],
    axes: [f32; 4],
    sheet: [f32; 4],
    kernel: [[f32; 4]; 7],
}

impl Layer {
    fn encode(f: &Finish) -> Self {
        let (s, c) = f.rotation.sin_cos();
        let f0 = ((f.ior - 1.) / (f.ior + 1.)).powi(2);
        // Rank-one separable fit. Redistribute Burley's radial probability
        // over symmetric 1D bins, with denser taps near the specular core.
        let mut kernel = [[0.; 4]; 7];
        let support = 8. * f.diffusion_mm.into_iter().fold(0., f32::max);
        let pos = |j: usize| (j as f32 / 6.).powi(2);
        for (j, tap) in kernel.iter_mut().enumerate() {
            tap[3] = pos(j);
            let lo = if j == 0 {
                0.
            } else {
                0.5 * (pos(j - 1) + pos(j))
            };
            let hi = if j == 6 {
                1.
            } else {
                0.5 * (pos(j + 1) + pos(j))
            };
            for (w, d) in tap.iter_mut().zip(f.diffusion_mm) {
                let cdf = |x: f32| {
                    let t = -x * support / d;
                    1. - 0.25 * t.exp() - 0.75 * (t / 3.).exp()
                };
                *w = (cdf(hi) - cdf(lo)) / cdf(1.) * if j == 0 { 1. } else { 0.5 };
            }
        }
        let v = f.varnish.clone().unwrap_or_default();
        let (ts, tc) = v.rotation.sin_cos();
        let (bs, bc) = v.base_rotation.sin_cos();
        let mut row = Self {
            varnish: [
                u8::from(f.varnish.is_some()) as f32,
                u8::from(v.texture.is_some()) as f32,
                v.map_strength,
                f.diffuse_roughness,
            ],
            optics: Vec3::from(v.absorption_per_mm)
                .extend(v.thickness_um * 0.001)
                .into(),
            axes: [
                tc * v.normal_scale,
                ts * v.normal_scale,
                bc * v.base_scale,
                bs * v.base_scale,
            ],
            base: [f0, f.anisotropy, c, s],
            coat: [f.coat, f.coat_roughness, f.flakes, f.flake_density],
            film: [f.iridescence, f.film_ior, f.film_nm, f.mirror],
            velvet: Vec3::from(f.sheen).extend(f.sheen_roughness).into(),
            cloth: [f.weave, f.threads, f.subsurface, support * 0.001],
            sheet: f.thin_transmission.as_ref().map_or([0.; 4], |t| {
                (Vec3::from(t.extinction_per_mm) * t.thickness_mm)
                    .extend(t.weight)
                    .into()
            }),
            kernel,
        };
        // Negative sheet weights identify mutually exclusive surface variants.
        // They cannot bind varnish. Keep axes.zw for the base normal texture.
        if let Some(skin) = &f.skin {
            // Jacques (1998). Absorption in inverse centimetres, sampled at
            // three representative wavelengths. Store one-way optical depth.
            let tau = [610_f32, 550., 460.].map(|nm| {
                let pigment = 6.6e11 * nm.powf(-3.33);
                let baseline = 0.244 + 85.3 * (-(nm - 154.) / 66.2).exp();
                (baseline + skin.melanin * (pigment - baseline)) * skin.epidermis_mm * 0.1
            });
            row.sheet = Vec3::from(tau).extend(-1.).into();
            row.optics = [skin.weight, f.ior, skin.oil, 0.];
            row.axes[0] = skin.oil_roughness;
        }
        if let Some(hair) = &f.hair {
            let beta = hair.radial_roughness;
            let scale = (std::f32::consts::PI / 8.).sqrt()
                * (0.265 * beta + 1.194 * beta * beta + 5.372 * beta.powi(22));
            let tau = Vec3::from(hair.absorption_per_mm) * (hair.diameter_um * 0.001);
            row.sheet = tau.extend(-2.).into();
            row.optics = [hair.weight, f.ior, scale, 0.];
            row.axes[0] = hair.tilt_degrees.to_radians();
            // A hair binding never participates in the subsurface passes.
            row.kernel[0] = Vec3::from(hair.r_tt_trt).extend(0.).into();
        }
        if let Some(eye) = &f.cornea {
            row.sheet = [eye.pupil_mm * 0.5, eye.iris_depth_mm, 0., -3.];
            row.optics = [eye.weight, f.ior, 0., 0.];
        }
        row
    }
}

pub(super) struct Layers {
    pub table: w::Buffer,
    pub active: bool,
    pub plane: Option<f32>,
    pub sss: bool,
    pub specialized_surface: bool,
}

impl Layers {
    pub fn new(device: &w::Device, file: &SceneFile) -> Self {
        let active = file.render.finishes && !file.finishes.is_empty();
        let mut entries = vec![Layer::encode(&Finish::default())];
        if active {
            entries.extend(file.finishes.iter().map(Layer::encode));
        }
        let plane = file.geometry.blocks.iter().find_map(|b| {
            let id = b.material.finish?;
            (active && file.finishes[id].mirror > 0.).then_some(b.center[1] + b.half_size[1])
        });
        let table = device.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Material finishes"),
            contents: cast_slice(&entries),
            usage: w::BufferUsages::STORAGE | w::BufferUsages::COPY_DST,
        });
        Self {
            table,
            active,
            plane,
            sss: active && file.finishes.iter().any(|f| f.subsurface > 0.),
            specialized_surface: active && file.finishes.iter().any(Finish::specialized_surface),
        }
    }
    pub fn update(&self, queue: &w::Queue, index: usize, f: &Finish) {
        if self.active {
            queue.write_buffer(
                &self.table,
                ((index + 1) * size_of::<Layer>()) as u64,
                bytes_of(&Layer::encode(f)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_surfaces_reuse_the_sheet_and_varnish_slots() {
        assert_eq!(size_of::<Layer>(), 256);
        assert_eq!(std::mem::offset_of!(Layer, optics), 96);
        assert_eq!(std::mem::offset_of!(Layer, axes), 112);
        assert_eq!(std::mem::offset_of!(Layer, kernel), 144);
        let row = Layer::encode(&Finish {
            hair: Some(xd_scene::Hair {
                weight: 0.5,
                diameter_um: 125.,
                tilt_degrees: 2.,
                absorption_per_mm: [1., 2., 3.],
                radial_roughness: 0.35,
                r_tt_trt: [0.1, 0.2, 0.3],
            }),
            ..Default::default()
        });
        assert_eq!(row.sheet, [0.125, 0.25, 0.375, -2.]);
        assert_eq!(row.kernel[0], [0.1, 0.2, 0.3, 0.]);
        assert_eq!(row.optics[0], 0.5);
        assert_eq!(row.optics[3], 0.);
        let row = Layer::encode(&Finish {
            skin: Some(xd_scene::Skin {
                weight: 0.75,
                melanin: 0.1,
                epidermis_mm: 0.06,
                oil: 0.25,
                oil_roughness: 0.2,
            }),
            ..Default::default()
        });
        assert!(row.sheet[0] < row.sheet[1] && row.sheet[1] < row.sheet[2]);
        assert_eq!(row.sheet[3], -1.);
        assert_eq!(row.axes, [0.2, 0., 1., 0.]);
        let row = Layer::encode(&Finish {
            cornea: Some(xd_scene::Cornea {
                weight: 1.,
                pupil_mm: 4.,
                iris_depth_mm: 3.6,
            }),
            ..Default::default()
        });
        assert_eq!(row.sheet, [2., 3.6, 0., -3.]);
    }
    #[test]
    fn sheet_encodes_optical_depth_separately_from_weight() {
        assert_eq!(size_of::<Layer>(), 256);
        assert_eq!(std::mem::offset_of!(Layer, sheet), 128);
        assert_eq!(Layer::encode(&Finish::default()).sheet, [0.; 4]);
        let f = Finish {
            thin_transmission: Some(xd_scene::ThinTransmission {
                weight: 0.75,
                thickness_mm: 0.5,
                extinction_per_mm: [0., 1., 4.],
            }),
            ..Default::default()
        };
        assert_eq!(Layer::encode(&f).sheet, [0., 0.5, 2., 0.75]);
    }

    #[test]
    fn diffusion_preserves_constant_light() {
        for diffusion_mm in [[0.001, 0.05, 1000.], [8., 3., 1.]] {
            let m = Layer::encode(&Finish {
                diffusion_mm,
                ..Default::default()
            });
            for ch in 0..3 {
                let sum = m.kernel[0][ch] + 2. * m.kernel[1..].iter().map(|w| w[ch]).sum::<f32>();
                assert!((sum - 1.).abs() < 1e-5);
                assert!(m.kernel.iter().all(|w| w[ch] >= 0.));
            }
            assert!((m.base[0] - 0.04).abs() < 1e-6);
        }
    }
}
