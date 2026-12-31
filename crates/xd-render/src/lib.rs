//! Progressive reference pipeline. All backends use the same shader and scene encoding.
mod forward;
use bytemuck::{Pod, Zeroable};
pub use forward::{Forward, Stats, bake_probes};
use wgpu::{Device, TextureFormat, TextureView, util::DeviceExt};
use xd_rhi::Gpu;
use xd_scene::{
    Decal, DecalMask, MAX_DECALS, Material, OpticalProbe, Optics, Scene, SceneFile, ShadowMode,
    Vec3,
};

const SHADER: &str = include_str!("studio.wgsl");
// Running means can stall when the update falls below the precision of f16.
const HDR: TextureFormat = TextureFormat::Rgba32Float;
const CAPACITY: usize = 32;
pub const MAX_SAMPLES: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum View {
    Beauty,
    Direct,
    Albedo,
    Normal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub exposure: f32,
    pub target: [f32; 3],
    pub fov_y_degrees: f32,
    pub sun: [f32; 4],
    pub smooth: bool,
    pub sample_limit: u32,
    pub view: View,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            yaw: 0.36,
            pitch: 0.27,
            distance: 6.65,
            exposure: -0.65,
            target: [0., 0.94, 0.2],
            fov_y_degrees: 32.872,
            sun: [-0.84, 1.13, 0.52, 4.8],
            smooth: true,
            sample_limit: MAX_SAMPLES,
            view: View::Beauty,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
struct Shape {
    center_radius: [f32; 4],
    extent: [f32; 4],
    albedo_metal: [f32; 4],
    surface: [f32; 4],
}

impl Shape {
    fn new(center: [f32; 3], radius: f32, half_size: [f32; 3], m: Material) -> Self {
        let [x, y, z] = center;
        let [a, b, c] = half_size;
        let [r, g, blue] = m.base_color;
        Self {
            center_radius: [x, y, z, radius],
            extent: [a, b, c, 0.],
            albedo_metal: [r, g, blue, m.metallic],
            surface: [m.roughness, 0., 0., 0.],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
struct Frame {
    camera: [f32; 4],
    focus: [f32; 4],
    sun: [f32; 4],
    viewport: [f32; 4],
    counts: [u32; 4],
    shapes: [Shape; CAPACITY],
}

impl Frame {
    fn encode(scene: &Scene, settings: Settings, size: [u32; 2]) -> Result<Self, String> {
        let n = scene.spheres.len() + scene.blocks.len();
        if n > CAPACITY {
            return Err(format!(
                "Reference tracer supports {CAPACITY} primitives, got {n}"
            ));
        }
        if ![
            settings.yaw,
            settings.pitch,
            settings.distance,
            settings.exposure,
        ]
        .iter()
        .all(|x| x.is_finite())
            || settings.distance <= 0.
        {
            return Err("Camera and exposure must be finite, distance must be positive".into());
        }
        let mut frame = Self::zeroed();
        frame.camera = [settings.yaw, settings.pitch, settings.distance, 0.];
        let [x, y, z] = settings.target;
        frame.focus = [
            x,
            y,
            z,
            2. * (settings.fov_y_degrees.to_radians() * 0.5).tan(),
        ];
        frame.sun = settings.sun;
        frame.viewport = [
            size[0] as f32,
            size[1] as f32,
            settings.exposure,
            u8::from(settings.smooth) as f32,
        ];
        frame.counts = [
            scene.spheres.len() as u32,
            n as u32,
            0,
            settings.view as u32,
        ];
        let spheres = scene
            .spheres
            .iter()
            .map(|s| Shape::new(s.center, s.radius, [0.; 3], s.material));
        let blocks = scene
            .blocks
            .iter()
            .map(|b| Shape::new(b.center, 0., b.half_size, b.material));
        for (i, (slot, shape)) in frame
            .shapes
            .iter_mut()
            .zip(spheres.chain(blocks))
            .enumerate()
        {
            if !shape.center_radius.iter().all(|v| v.is_finite())
                || !shape
                    .albedo_metal
                    .iter()
                    .chain(&shape.surface[..1])
                    .all(|v| (0.0..=1.0).contains(v))
                || (i < scene.spheres.len() && shape.center_radius[3] <= 0.)
                || (i >= scene.spheres.len()
                    && shape.extent[..3].iter().any(|x| !x.is_finite() || *x <= 0.))
            {
                return Err(format!("Invalid geometry or material on primitive {i}"));
            }
            *slot = shape;
        }
        Ok(frame)
    }

    fn same_radiance(&self, other: &Self) -> bool {
        self.camera == other.camera
            && self.focus == other.focus
            && self.sun == other.sun
            && self.counts[..2] == other.counts[..2]
            && self.counts[3] == other.counts[3]
            && self.viewport[..2] == other.viewport[..2]
            && self.shapes == other.shapes
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Boundary {
    absorption_ior: [f32; 4],
    // Parent plus one (0 = air), decal begin, end, nesting depth (0 = opaque).
    links: [u32; 4],
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Projector {
    center_opacity: [f32; 4],
    right_mask: [f32; 4],
    up_count: [f32; 4],
    direction_width: [f32; 4],
    color_roughness: [f32; 4],
    material: [f32; 4],
}

impl Projector {
    fn encode(decal: Decal) -> Self {
        let normal = Vec3::from(decal.normal).normalize();
        let right = Vec3::from(decal.up).cross(normal).normalize();
        let up = normal.cross(right);
        let [x, y, z] = decal.half_size;
        let (mask, count, width) = match decal.mask {
            DecalMask::Rectangle {} => (0., 0., 0.),
            DecalMask::Disc {} => (1., 0., 0.),
            DecalMask::Ring { width } => (2., 0., width),
            DecalMask::Stripes { count, width } => (3., f32::from(count), width),
            DecalMask::Ticks { count, width } => (4., f32::from(count), width),
        };
        let [sx, sy] = decal.normal_slope.unwrap_or_default();
        Self {
            center_opacity: Vec3::from(decal.center).extend(decal.opacity).to_array(),
            right_mask: (right / x).extend(mask).to_array(),
            up_count: (up / y).extend(count).to_array(),
            direction_width: (normal / z).extend(width).to_array(),
            color_roughness: Vec3::from(decal.base_color.unwrap_or([-1.; 3]))
                .extend(decal.roughness.unwrap_or(-1.))
                .to_array(),
            material: [decal.metallic.unwrap_or(-1.), sx, sy, 0.],
        }
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct OpticalTable {
    environment: [f32; 4],
    controls: [f32; 4],
    boundaries: [Boundary; CAPACITY],
    decals: [Projector; MAX_DECALS],
}

impl OpticalTable {
    fn encode(scene: &Scene, optics: &Optics) -> Result<Self, String> {
        let mut table = Self::zeroed();
        table.environment = Vec3::from(optics.constant_environment.unwrap_or_default())
            .extend(u8::from(optics.constant_environment.is_some()) as f32)
            .to_array();
        // Half-angle form avoids cancellation for small solar discs.
        let half = 0.5 * optics.sun_radius_degrees.to_radians();
        table.controls = [
            2. * half.sin().powi(2),
            optics.radiance_clamp,
            optics.interface_limit as f32,
            u8::from(optics.shadow_mode == ShadowMode::Straight) as f32,
        ];
        for (row, medium) in optics.bindings(scene)?.iter().zip(&optics.media) {
            let b = &mut table.boundaries[row.primitive];
            if optics.absorption {
                b.absorption_ior[..3].copy_from_slice(&medium.absorption_per_m);
            }
            b.absorption_ior[3] = if optics.refraction { medium.ior } else { 1. };
            b.links[0] = row.parent.map_or(0, |i| i as u32 + 1);
            b.links[3] = row.depth as u32;
        }
        if optics.decals_enabled {
            // Stable partitions keep authored 'over' order within each receiver.
            let mut offset = 0;
            for (i, b) in table.boundaries.iter_mut().enumerate() {
                b.links[1] = offset as u32;
                for d in &optics.decals {
                    if d.opacity > 0. && d.target.index(scene) == Some(i) {
                        table.decals[offset] = Projector::encode(*d);
                        offset += 1;
                    }
                }
                b.links[2] = offset as u32;
            }
        }
        Ok(table)
    }
}

struct OpticalBinding {
    group: wgpu::BindGroup,
    geometry: Scene,
    probe: OpticalProbe,
}

struct History {
    size: [u32; 2],
    views: [TextureView; 2],
    groups: [wgpu::BindGroup; 2],
    last: Option<Frame>,
    samples: u32,
}

impl History {
    fn new(
        gpu: &Gpu,
        size: [u32; 2],
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
    ) -> Result<Self, String> {
        let [width, height] = size;
        gpu.check_extent(width, height)?;
        let views = ["A", "B"].map(|name| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(name),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HDR,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        });
        let groups = views.each_ref().map(|view| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("History + scene"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                ],
            })
        });
        Ok(Self {
            size,
            views,
            groups,
            last: None,
            samples: 0,
        })
    }
}

pub struct Renderer {
    generation: u32,
    uniform: wgpu::Buffer,
    trace: wgpu::RenderPipeline,
    display: wgpu::RenderPipeline,
    history: History,
    optical: Option<OpticalBinding>,
}

impl Renderer {
    /// Display shader writes sRGB code values to a non-sRGB 8-bit target.
    pub fn new(gpu: &Gpu, size: [u32; 2], format: TextureFormat) -> Result<Self, String> {
        Self::create(gpu, size, format, None)
    }

    pub fn for_scene(gpu: &Gpu, file: &SceneFile, format: TextureFormat) -> Result<Self, String> {
        file.validate()?;
        if file.render.path != xd_scene::Path::Reference {
            return Err("expected reference scene".into());
        }
        Self::create(
            gpu,
            [file.render.width, file.render.height],
            format,
            file.optics.as_ref().map(|o| (&file.geometry, o)),
        )
    }

    /// Unexposed linear running mean. Alpha stores the latest primary primitive ID.
    pub fn linear(&self) -> &wgpu::Texture {
        self.history.views[self.history.samples as usize % 2].texture()
    }

    pub fn optics_bytes(&self) -> usize {
        if self.optical.is_some() {
            size_of::<OpticalTable>()
        } else {
            0
        }
    }

    fn create(
        gpu: &Gpu,
        size: [u32; 2],
        format: TextureFormat,
        input: Option<(&Scene, &Optics)>,
    ) -> Result<Self, String> {
        if !matches!(
            format,
            TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm
        ) {
            return Err(format!("Unsupported output format {format:?}"));
        }
        let device = &gpu.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Studio"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Frame + HDR input"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    count: None,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(size_of::<Frame>() as u64),
                    },
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    count: None,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
            ],
        });
        let shared = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shared history"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let (trace, optical) = if let Some((scene, optics)) = input {
            let table = OpticalTable::encode(scene, optics)?;
            let optical_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Closed media and ink"),
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        count: None,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                size_of::<OpticalTable>() as u64
                            ),
                        },
                    }],
                });
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Static optical table"),
                contents: bytemuck::bytes_of(&table),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Static optical table"),
                layout: &optical_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            let optical_pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Optical trace"),
                bind_group_layouts: &[&layout, &optical_layout],
                push_constant_ranges: &[],
            });
            (
                pipeline(
                    device,
                    &module,
                    "trace_optics",
                    HDR,
                    Some(&optical_pipeline),
                ),
                Some(OpticalBinding {
                    group,
                    geometry: scene.clone(),
                    probe: optics.probe,
                }),
            )
        } else {
            (pipeline(device, &module, "trace", HDR, Some(&shared)), None)
        };
        let display = pipeline(device, &module, "display", format, Some(&shared));
        let history = History::new(gpu, size, &layout, &uniform)?;
        Ok(Self {
            generation: gpu.generation,
            uniform,
            trace,
            display,
            history,
            optical,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        if size != self.history.size {
            self.history = History::new(
                gpu,
                size,
                &self.trace.get_bind_group_layout(0),
                &self.uniform,
            )?;
        }
        Ok(())
    }

    pub fn render(
        &mut self,
        gpu: &Gpu,
        target: &TextureView,
        scene: &Scene,
        settings: Settings,
    ) -> Result<u32, String> {
        gpu.check_generation(self.generation)?;
        let h = &mut self.history;
        let mut frame = Frame::encode(scene, settings, h.size)?;
        if let Some(optical) = &self.optical {
            if *scene != optical.geometry {
                return Err("reload static optics after changing scene geometry".into());
            }
            if settings.view == View::Beauty {
                frame.counts[3] = match optical.probe {
                    OpticalProbe::None => 0,
                    OpticalProbe::Fresnel => 4,
                    OpticalProbe::Direction => 5,
                    OpticalProbe::Transmittance => 6,
                    OpticalProbe::Coverage => 7,
                };
            }
        }
        if !h
            .last
            .as_ref()
            .is_some_and(|last| last.same_radiance(&frame))
        {
            h.samples = 0;
        }
        h.last = Some(frame);
        frame.counts[2] = h.samples;
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        if h.samples < settings.sample_limit.clamp(1, MAX_SAMPLES) {
            let read = h.samples as usize % 2;
            draw_optical(
                &mut encoder,
                "Trace + accumulate",
                &self.trace,
                &h.groups[read],
                self.optical.as_ref().map(|o| &o.group),
                &h.views[1 - read],
            );
            h.samples += 1;
        }
        draw(
            &mut encoder,
            "Tone map",
            &self.display,
            &h.groups[h.samples as usize % 2],
            target,
        );
        gpu.queue.submit([encoder.finish()]);
        Ok(h.samples)
    }
}

fn pipeline(
    device: &Device,
    shader: &wgpu::ShaderModule,
    entry: &str,
    format: TextureFormat,
    layout: Option<&wgpu::PipelineLayout>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

fn draw(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    view: &TextureView,
) {
    draw_optical(encoder, label, pipeline, group, None, view);
}

fn draw_optical(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    optical: Option<&wgpu::BindGroup>,
    view: &TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    if let Some(group) = optical {
        pass.set_bind_group(1, group, &[]);
    }
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_validates_and_uniform_size_matches() {
        let module = naga::front::wgsl::parse_str(SHADER)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("portable WGSL");
        let mut layout = naga::proc::Layouter::default();
        layout.update(module.to_ctx()).unwrap();
        for (name, bytes) in [
            ("frame", size_of::<Frame>()),
            ("optics", size_of::<OpticalTable>()),
        ] {
            let (_, global) = module
                .global_variables
                .iter()
                .find(|(_, v)| v.name.as_deref() == Some(name))
                .unwrap();
            assert_eq!(global.space, naga::AddressSpace::Uniform);
            assert_eq!(layout[global.ty].size as usize, bytes);
        }
        assert_eq!(std::mem::offset_of!(OpticalTable, boundaries), 32);
        assert_eq!(std::mem::offset_of!(OpticalTable, decals), 1056);
        assert_eq!(size_of::<Projector>(), 96);
    }

    #[test]
    fn optical_upload_preserves_receiver_order_and_independent_controls() {
        let mut file = SceneFile::parse(include_str!("../../../web/scenes/orbis.json")).unwrap();
        let optics = file.optics.as_mut().unwrap();
        let scene = &file.geometry;
        let table = OpticalTable::encode(scene, optics).unwrap();
        let child = table.boundaries[1];
        assert_eq!(child.links[0], 1);
        assert_eq!(child.links[3], 2);
        assert_eq!(child.absorption_ior[3], optics.media[1].ior);
        assert_eq!(
            &child.absorption_ior[..3],
            &optics.media[1].absorption_per_m
        );
        for (target, boundary) in table.boundaries.iter().enumerate() {
            let rows = &table.decals[boundary.links[1] as usize..boundary.links[2] as usize];
            let expected = optics
                .decals
                .iter()
                .filter(|d| d.target.index(scene) == Some(target) && d.opacity > 0.);
            assert_eq!(rows.len(), expected.clone().count());
            for (row, decal) in rows.iter().zip(expected) {
                assert_eq!(row.center_opacity[..3], decal.center);
                assert_eq!(row.center_opacity[3], decal.opacity);
            }
        }
        optics.refraction = false;
        optics.absorption = false;
        optics.decals_enabled = false;
        let disabled = OpticalTable::encode(scene, optics).unwrap();
        assert_eq!(disabled.boundaries[1].absorption_ior, [0., 0., 0., 1.]);
        for row in disabled.boundaries {
            assert_eq!(row.links[1..3], [0, 0]);
        }
    }

    #[test]
    fn invalid_inputs_do_not_poison_history() {
        let mut scene = xd_scene::studio();
        let encode = |s: &Scene| Frame::encode(s, Settings::default(), [8, 8]);
        scene.spheres[1].material.roughness = f32::NAN;
        assert!(encode(&scene).is_err());
        scene.spheres[1].material.roughness = 0.5;
        scene.blocks[0].half_size[2] = -1.;
        assert!(encode(&scene).is_err());
    }

    #[test]
    fn history_tracks_geometry_camera_and_view_but_not_exposure() {
        let mut scene = xd_scene::studio();
        let mut settings = Settings::default();
        let encode = |s: &Scene, c| Frame::encode(s, c, [100, 100]).unwrap();
        let a = encode(&scene, settings);
        settings.exposure = 1.;
        settings.smooth = false;
        assert!(a.same_radiance(&encode(&scene, settings)));
        assert!(!a.same_radiance(&encode(
            &scene,
            Settings {
                yaw: 1.,
                ..settings
            }
        )));
        assert!(!a.same_radiance(&encode(
            &scene,
            Settings {
                view: View::Normal,
                ..settings
            }
        )));
        scene.spheres[1].center[1] += 0.1;
        assert!(!a.same_radiance(&encode(&scene, settings)));
        scene.blocks.resize(CAPACITY, scene.blocks[0]);
        assert!(Frame::encode(&scene, settings, [1, 1]).is_err());
    }
}
