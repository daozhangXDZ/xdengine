//! Lat-long incident radiance, SH projection and one-time GPU cubemap filtering.
use super::*;
use std::{borrow::Cow, f32::consts::PI};
use xd_scene::{Ibl, IblQuality, Point, ProbeOrder, Radiance};

type HarmonicRows = [[f32; 4]; 9 + 3 * 32];

const FILTER: &str = include_str!("../ibl_filter.wgsl");
const LIGHTING: &str = include_str!("../ibl.wgsl");
const CONTRIBUTION: &str = r#"
    if mode==0u || environment_channel(mode) {
        // Standard uses the LUT for indirect light only. Preserve its direct-light BRDF.
        if !integrated_ggx {energy=reflectance(f0,nv,nl,rough);}
        let weight=frame.weather.z*frame.extra.w/frame.ocean.w;
        let distant=cosine_mean(to_environment(n));
        let mean=distant*weight;
        // PROBE_MEAN
        let lod=rough*frame.ocean.x;
        let filtered=textureSampleLevel(specular_map,radiance_sampler,to_environment(ray),lod).rgb;
        let nearby=near_field(i.world,n,ray,u32(abs(i.params.z)),rough,filtered);
        // Broad lobes see blockers outside the centre ray. Sharp hits already contain the bounce.
        let spec_vis=mix(1.,nearby.visibility,smoothstep(.08,.48,rough));
        let indirect_spec=nearby.reflected*spec_vis*weight*energy.single+mean*nearby.visibility*energy.multiple;
        let indirect_diff=(1.-metal)*base*local_mean*nearby.visibility*max(vec3f(0.),1.-energy.single-energy.multiple);
        if mode==irradiance_mode {return opaque(min(vec3f(65000.),PI*local_mean));}
        if mode==ibl_diffuse_mode {return opaque(min(vec3f(65000.),indirect_diff));}
        if mode==ibl_specular_mode {return opaque(min(vec3f(65000.),indirect_spec));}
        diffuse+=indirect_diff;
        spec+=indirect_spec;
    }"#;

pub(super) fn shader(
    source: Cow<'static, str>,
    active: bool,
    probes: Option<ProbeOrder>,
) -> Cow<'static, str> {
    if !active {
        return source;
    }
    let source = source
        .replace("const use_ibl=false;", "const use_ibl=true;")
        .replace("// IBL_DEFINITIONS", LIGHTING)
        .replace("// IBL_CONTRIBUTION", CONTRIBUTION);
    if let Some(order) = probes {
        let sample =
            "let local_mean=probe_sample(i.world,n,distant,u32(abs(i.params.z))).mean*weight;";
        let mut module = source.replace("// PROBE_MEAN", sample).replace(
            "// PROBE_WEIGHT",
            "if mode==20u {return opaque(probe_sample(i.world,n,vec3f(0.),u32(abs(i.params.z))).weights);}",
        );
        module.push_str(include_str!("../probes.wgsl"));
        if order == ProbeOrder::Sh18 {
            module.push_str(include_str!("../probes_l4.wgsl"));
            module = module
                .replace("// SH4_MEMBER", "fourth:array<vec4f,9>,")
                .replace(
                    "// SH4_CONTRIBUTION",
                    "light+=w*evaluate_fourth(n,probes[id].fourth);",
                );
        }
        module.into()
    } else {
        source
            .replace("// PROBE_MEAN", "let local_mean=mean;")
            .into()
    }
}

pub(super) struct Maps {
    pub specular: w::TextureView,
    pub cosine: w::TextureView,
    pub sampler: w::Sampler,
    pub sh: w::Buffer,
    pub levels: u32,
    pub peak: f32,
    pub bytes: u64,
    pub report: Value,
}

// Parameterization shared with the compute shader. Pixel centres avoid duplicate meridians.
pub(super) fn directions(width: u32, mut visit: impl FnMut(Vec3, f32)) {
    let step = 2. * PI / width as f32;
    let az: Vec<_> = (0..width)
        .map(|x| ((x as f32 + 0.5) * step - PI).sin_cos())
        .collect();
    for row in 0..width / 2 {
        let (r, y) = ((row as f32 + 0.5) * step).sin_cos();
        // Exact fraction of the sphere covered by a lat-long texel.
        let weight = r * (step * 0.5).sin() / width as f32;
        for &(s, c) in &az {
            visit(Vec3::new(s * r, y, c * r), weight);
        }
    }
}

pub(super) fn analytic(source: &Radiance) -> Vec<Point> {
    let mut pixels = Vec::with_capacity(512 * 256);
    match source {
        Radiance::Constant { rgb } => pixels.resize(512 * 256, *rgb),
        Radiance::Lobe {
            rgb,
            direction,
            power,
        } => {
            let axis = Vec3::from(*direction).normalize();
            directions(512, |w, _| {
                pixels
                    .push((Vec3::from(*rgb) * axis.dot(w).clamp(0., 1.).powi(*power as i32)).into())
            });
        }
        Radiance::Hdr { .. } => unreachable!(),
    }
    pixels
}

pub(super) fn cosine_basis(w: Vec3) -> [f32; 9] {
    let [x, y, z] = w.to_array();
    [
        1.,
        2. * x,
        2. * y,
        2. * z,
        3.75 * x * y,
        3.75 * y * z,
        3.75 * z * x,
        0.9375 * (x * x - y * y),
        0.3125 * (3. * z * z - 1.),
    ]
}

// Degree 0..2 expansion of max(n·w,0)/pi: 1 + 2t + 5/8(3t²-1) under dΩ/4π.
// The stored rows already include the convolution, so WGSL evaluates E/pi directly.
fn project(width: u32, pixels: &[Point]) -> [[f32; 4]; 9] {
    let mut coeff = [[0_f64; 3]; 9];
    let mut colors = pixels.iter();
    directions(width, |w, weight| {
        let rgb = colors.next().unwrap();
        for (c, k) in coeff.iter_mut().zip(cosine_basis(w)) {
            let factor = f64::from(weight * k);
            for (a, &v) in c.iter_mut().zip(rgb) {
                *a += factor * f64::from(v);
            }
        }
    });
    coeff.map(|[x, y, z]| [x as f32, y as f32, z as f32, 0.])
}

// Mip footprints span unequal solid angles, especially at the poles.
fn reduce(data: &[Point], width: usize) -> Vec<Point> {
    let mut output = Vec::with_capacity(width * width / 8);
    for y in (0..width / 2).step_by(2) {
        let step = 2. * PI / width as f32;
        let a = ((y as f32 + 0.5) * step).sin();
        let b = ((y as f32 + 1.5) * step).sin();
        for x in (0..width).step_by(2) {
            let pair = |i| Vec3::from_array(data[i]) + Vec3::from_array(data[i + 1]);
            let offset = y * width + x;
            output.push(((pair(offset) * a + pair(offset + width) * b) / (2. * (a + b))).into());
        }
    }
    output
}

fn upload_map(gpu: &Gpu, width: u32, mut pixels: Cow<'_, [Point]>) -> (w::TextureView, u64) {
    let mut size = w::Extent3d {
        width,
        height: width / 2,
        depth_or_array_layers: 1,
    };
    let levels = width.ilog2();
    let map = gpu.device.create_texture(&w::TextureDescriptor {
        label: Some("Linear latitude-longitude pyramid"),
        size,
        mip_level_count: levels,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: HDR,
        usage: w::TextureUsages::COPY_DST | w::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let mut bytes = 0;
    for mip_level in 0..levels {
        let encoded: Vec<[u16; 4]> = pixels
            .iter()
            .map(|rgb| {
                let [r, g, b] = rgb.map(|x| half::f16::from_f32(x).to_bits());
                [r, g, b, 0x3c00]
            })
            .collect();
        gpu.queue.write_texture(
            w::TexelCopyTextureInfo {
                mip_level,
                ..map.as_image_copy()
            },
            cast_slice(&encoded),
            w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 8),
                rows_per_image: None,
            },
            size,
        );
        bytes += encoded.len() as u64 * 8;
        if size.height > 1 {
            pixels = Cow::Owned(reduce(&pixels, size.width as usize));
            size.width /= 2;
            size.height /= 2;
        }
    }
    (map.create_view(&Default::default()), bytes)
}

// A shared power of two keeps very bright radiance and irradiance in the
// normal range of the half-float target. Reserve headroom for the SH lobes,
// the factor of pi in irradiance and the finite background.
pub(super) fn linear_scale(peak: f32, gain: f32, ambient: f32, direct: bool) -> f32 {
    // The existing direct-light path can already approach the binary16 ceiling.
    let direct_bound = if direct { 65504. } else { 0. };
    let bound = direct_bound + 4. * peak * gain * ambient.max(1.);
    ((bound / 60000.).ceil() as u32).next_power_of_two() as f32
}

impl Maps {
    pub fn new(gpu: &Gpu, ibl: &Ibl, model: &Model, scene: &Scene) -> Option<Self> {
        let (width, pixels) = match &ibl.source {
            Radiance::Hdr { .. } => {
                let hdr = model.panorama.as_ref()?;
                (hdr.width(), Cow::Borrowed(hdr.pixels()))
            }
            source => (512, Cow::Owned(analytic(source))),
        };
        let d = &gpu.device;
        let peak = pixels.iter().flatten().copied().fold(0., f32::max);
        let coeff = project(width, &pixels);
        let mut rows: HarmonicRows = [[0.; 4]; 9 + 3 * 32];
        rows[..9].copy_from_slice(&coeff);
        let shapes = scene
            .spheres
            .iter()
            .filter(|_| ibl.probes.is_none())
            .map(|s| (s.center, s.radius, [0.; 3], s.material))
            .chain(
                scene
                    .blocks
                    .iter()
                    .map(|b| (b.center, 0., b.half_size, b.material)),
            );
        for (row, (center, radius, extent, material)) in rows[9..].chunks_exact_mut(3).zip(shapes) {
            row[0] = Vec3::from(center).extend(radius).into();
            row[1] = Vec3::from(extent).extend(material.roughness).into();
            row[2] = Vec3::from(material.base_color)
                .extend(material.metallic)
                .into();
        }
        let sh = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Cosine-convolved SH9"),
            contents: cast_slice(&rows),
            usage: w::BufferUsages::UNIFORM,
        });
        let (map, upload_bytes) = upload_map(gpu, width, pixels);
        let sampler_desc = w::SamplerDescriptor {
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            mipmap_filter: w::FilterMode::Linear,
            ..Default::default()
        };
        let sampler = d.create_sampler(&sampler_desc);
        let wrap = d.create_sampler(&w::SamplerDescriptor {
            address_mode_u: w::AddressMode::Repeat,
            ..sampler_desc
        });
        let module = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Environment filtering"),
            source: w::ShaderSource::Wgsl(FILTER.into()),
        });
        let pipe = d.create_compute_pipeline(&w::ComputePipelineDescriptor {
            label: Some("Solid-angle GGX and cosine"),
            layout: None,
            module: &module,
            entry_point: Some("filter_environment"),
            compilation_options: Default::default(),
            cache: None,
        });
        let layout = pipe.get_bind_group_layout(0);
        let mut encoder = d.create_command_encoder(&Default::default());
        let (side, levels, samples) = match ibl.quality {
            IblQuality::Balanced => (128, 6, 256),
            IblQuality::High => (256, 7, 1024),
        };
        let mut bytes = sh.size();
        let mut bake = |side: u32, levels: u32, cosine: bool| {
            let cube = d.create_texture(&w::TextureDescriptor {
                label: Some("IBL cube"),
                size: w::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 6,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: HDR,
                usage: w::TextureUsages::STORAGE_BINDING | w::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            for level in 0..levels {
                let size = side >> level;
                bytes += u64::from(6 * size * size * 8);
                let rough = level as f32 / (levels - 1).max(1) as f32;
                let count = if cosine {
                    samples * 4
                } else if level == 0 {
                    1
                } else {
                    samples
                };
                let settings = d.create_buffer_init(&w::util::BufferInitDescriptor {
                    label: Some("Filter kernel"),
                    contents: cast_slice(&[rough, count as f32, f32::from(cosine), 0.]),
                    usage: w::BufferUsages::UNIFORM,
                });
                let dest = cube.create_view(&w::TextureViewDescriptor {
                    dimension: Some(w::TextureViewDimension::D2Array),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                let bind = d.create_bind_group(&w::BindGroupDescriptor {
                    label: Some("Environment bake"),
                    layout: &layout,
                    entries: &[
                        entry(0, w::BindingResource::TextureView(&map)),
                        entry(1, w::BindingResource::Sampler(&wrap)),
                        entry(2, w::BindingResource::TextureView(&dest)),
                        entry(3, settings.as_entire_binding()),
                    ],
                });
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&pipe);
                pass.set_bind_group(0, &bind, &[]);
                pass.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), 6);
            }
            cube.create_view(&w::TextureViewDescriptor {
                dimension: Some(w::TextureViewDimension::Cube),
                ..Default::default()
            })
        };
        let specular = bake(side, levels, false);
        let cosine = bake(32, 1, true);
        gpu.queue.submit([encoder.finish()]);
        let report = json!({"active":true,"input_size":[width,width/2],"face_size":side,"levels":levels,
            "samples":samples,"cosine_samples":samples*4,"precompute_dispatches":levels+1,
            "resident_bytes":bytes,"panorama_upload_bytes":upload_bytes,"mean_rgb":&coeff[0][..3]});
        Some(Self {
            specular,
            cosine,
            sampler,
            sh,
            levels,
            peak,
            bytes,
            report,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constants_and_linear_gradient_project_to_correct_bands() {
        let mut pixels = vec![];
        directions(256, |w, _| pixels.push([1., 1. + w.x, 1. + w.z]));
        let c = project(256, &pixels);
        for (i, row) in c.iter().enumerate() {
            for (k, x) in row.iter().enumerate().take(3) {
                let expected = match (i, k) {
                    (0, _) => 1.,
                    (1, 1) | (3, 2) => 2. / 3.,
                    _ => 0.,
                };
                assert!((x - expected).abs() < 0.0002);
            }
        }
    }
    #[test]
    fn harmonics_and_shape_rows_match_the_uniform_layout() {
        let source = shader(lights::shader(false), true, None);
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        let mut layout = naga::proc::Layouter::default();
        layout.update(module.to_ctx()).unwrap();
        let (id, ty) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Harmonics"))
            .unwrap();
        assert_eq!(layout[id].size as usize, size_of::<HarmonicRows>());
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            unreachable!()
        };
        assert_eq!(members[1].offset, 144);
        let naga::TypeInner::Array { stride, .. } = module.types[members[1].ty].inner else {
            unreachable!()
        };
        assert_eq!(stride, 48);
    }

    #[test]
    fn filter_and_combined_shaders_are_valid() {
        for source in [
            Cow::Borrowed(FILTER),
            shader(lights::shader(true), true, Some(ProbeOrder::Sh18)),
            shader(lights::shader(false), true, None),
            shader(lights::shader(true), true, None),
            shader(lights::shader(true), true, Some(ProbeOrder::Sh9)),
            shader(lights::shader(false), true, Some(ProbeOrder::Sh9)),
        ] {
            let m = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
        }
    }
}
