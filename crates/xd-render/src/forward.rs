//! Instanced opaque mesh path. Attachments, pipeline states and bindings survive frames.
use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use wgpu::{self as w, util::DeviceExt};
use xd_rhi::Gpu;
use xd_scene::{
    Camera, Channel, Image, Lighting, Mat4, Material, Mesh, Model, Scene, SceneFile, Shading, Tone,
    Vec3, Vertex,
};

mod finish;
mod graph;
mod ibl;
mod probes;
pub use probes::bake_probes;
mod indirect;
mod lights;
mod timer;
use graph::Pass;
use serde_json::{Value, json};
mod targets;
use finish::Layers;
use targets::{Passes, Targets};
const SHADER: &str = concat!(
    include_str!("finish.wgsl"),
    "\n",
    include_str!("surface.wgsl"),
    "\n",
    include_str!("forward.wgsl"),
    "\n",
    include_str!("diffusion.wgsl"),
    "\n",
    include_str!("energy.wgsl"),
    "\n",
    include_str!("illustration.wgsl"),
    "\n",
    include_str!("environment.wgsl")
);
const GGX_LUT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ggx.bin"));
const SHADOW: u32 = 1024;
const MSAA: u32 = 4;
const HDR: w::TextureFormat = w::TextureFormat::Rgba16Float;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    vp: [[f32; 4]; 4],
    light: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    info: [f32; 4],
    extra: [f32; 4],
    proxies: [[f32; 4]; 8],
    style: [f32; 4],
    cool: [f32; 4],
    warm: [f32; 4],
    ink: [f32; 4],
    previous: [[f32; 4]; 4],
    view: [f32; 4],
    inv_projection: [[f32; 4]; 4],
    weather: [f32; 4],
    ocean: [f32; 4],
    absorption: [f32; 4],
    waves: [[f32; 4]; 6],
}

impl Frame {
    fn shading(&mut self, shading: Shading) {
        match shading {
            Shading::Standard {} => {}
            Shading::Ggx {
                multiple_scattering,
                furnace,
            } => {
                self.style = [f32::from(multiple_scattering), f32::from(furnace), 0., 0.];
            }
            Shading::Illustration {
                tone,
                bands,
                ink_width,
                hatch,
                hatch_scale,
                cool,
                warm,
                ink,
            } => {
                self.style = [
                    f32::from(tone == Tone::Cel),
                    f32::from(bands),
                    hatch,
                    hatch_scale,
                ];
                self.cool = Vec3::from(cool).extend(0.).into();
                self.warm = Vec3::from(warm).extend(0.).into();
                self.ink = Vec3::from(ink).extend(ink_width).into();
            }
        }
    }
    fn new(camera: Camera, light: &Lighting, channel: Channel, ev: f32, aspect: f32) -> Self {
        let center = Vec3::from(camera.target);
        let sun = Vec3::from(light.sun).normalize();
        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let h = light.shadow_extent;
        let light_view = Mat4::look_at_rh(center + sun * h * 4., center, up);
        let light_proj = Mat4::orthographic_rh(-h, h, -h, h, 0.01, h * 8.);
        let mode = match channel {
            Channel::Beauty => 0.,
            Channel::Direct => 1.,
            Channel::Albedo => 2.,
            Channel::Normal => 3.,
            Channel::Roughness => 4.,
            Channel::Depth => 5.,
            Channel::CoatNormal => 6.,
            Channel::Coverage => 7.,
            Channel::Thickness => 8.,
            Channel::DiffuseFurnace => 9.,
            Channel::ObjectId => 10.,
            Channel::Motion => 11.,
            Channel::DepthMeters => 12.,
            Channel::Reprojection => 13.,
            Channel::LightCount => 14.,
            Channel::LocalVisibility => 15.,
            Channel::LocalLux => 16.,
            Channel::Irradiance => 17.,
            Channel::IblDiffuse => 18.,
            Channel::IblSpecular => 19.,
            Channel::ProbeWeight => 20.,
        };
        Self {
            vp: camera.view_projection(aspect).to_cols_array_2d(),
            light: (light_proj * light_view).to_cols_array_2d(),
            eye: camera.eye().extend(ev).into(),
            sun: sun.extend(light.intensity).into(),
            extra: [0.; 4],
            proxies: [[0.; 4]; 8],
            style: [0.; 4],
            cool: [0.; 4],
            warm: [0.; 4],
            ink: [0.; 4],
            previous: [[0.; 4]; 4],
            view: [0.; 4],
            inv_projection: [[0.; 4]; 4],
            weather: [0.; 4],
            ocean: [0.; 4],
            absorption: [0.; 4],
            waves: [[0.; 4]; 6],
            info: [
                mode,
                camera.distance,
                1. / SHADOW as f32,
                2. * h / SHADOW as f32,
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq)]
struct Instance {
    transform: [[f32; 4]; 4],
    normal: [[f32; 4]; 3],
    color: [f32; 4],
    params: [f32; 4],
    // Previous submitted affine transform, stored as rows.
    previous: [[f32; 4]; 3],
}
impl Instance {
    fn previous_rows(transform: Mat4) -> [[f32; 4]; 3] {
        [0, 1, 2].map(|r| transform.row(r).to_array())
    }
    fn new(transform: Mat4, m: Material) -> Self {
        let n = transform.inverse().transpose();
        let mut normal = [
            n.x_axis.to_array(),
            n.y_axis.to_array(),
            n.z_axis.to_array(),
        ];
        normal[0][3] = transform.determinant().signum();
        normal[1][3] = m.finish.map_or(0., |id| (id + 1) as f32);
        normal[2][3] = 0.; // Single-surface geometry has no proxy offset.
        Self {
            transform: transform.to_cols_array_2d(),
            normal,
            color: Vec3::from(m.base_color).extend(m.metallic).into(),
            params: [m.roughness, 0., 0., 0.],
            previous: Self::previous_rows(transform),
        }
    }
}

fn layouts() -> [w::VertexBufferLayout<'static>; 2] {
    const V: [w::VertexAttribute; 4] =
        w::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4];
    const I: [w::VertexAttribute; 12] = w::vertex_attr_array![4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4,9=>Float32x4,10=>Float32x4,11=>Float32x4,12=>Float32x4,13=>Float32x4,14=>Float32x4,15=>Float32x4];
    [
        w::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: w::VertexStepMode::Vertex,
            attributes: &V,
        },
        w::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: w::VertexStepMode::Instance,
            attributes: &I,
        },
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum Raster {
    Solid,
    Blend,
    Shadow,
    CutoutShadow,
}

struct Transparent {
    batch: usize,
    instance: u32,
    center: Vec3,
    depth: f32,
}

fn mesh_pipeline(
    device: &w::Device,
    module: &w::ShaderModule,
    kind: Raster,
    layers: &Layers,
    shading: Shading,
    history: bool,
    outdoors: bool,
) -> w::RenderPipeline {
    let shadow = matches!(kind, Raster::Shadow | Raster::CutoutShadow);
    let blend = kind == Raster::Blend;
    let target = Some(w::ColorTargetState {
        format: HDR,
        blend: blend.then_some(w::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: w::ColorWrites::ALL,
    });
    let targets = [target.clone(), target.clone(), target];
    let illustrated = matches!(shading, Shading::Illustration { .. });
    let split = layers.sss || illustrated;
    let constants = [
        ("outdoors", f64::from(outdoors)),
        ("layered", f64::from(layers.active)),
        ("specialized_surface", f64::from(layers.specialized_surface)),
        ("illustrated", f64::from(illustrated)),
        (
            "integrated_ggx",
            f64::from(matches!(shading, Shading::Ggx { .. })),
        ),
    ];
    let entry = if kind == Raster::CutoutShadow {
        "mask_vertex"
    } else if shadow {
        "shadow"
    } else {
        "geometry"
    };
    device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some(entry),
        layout: None,
        vertex: w::VertexState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            buffers: &layouts(),
        },
        primitive: Default::default(),
        depth_stencil: Some(w::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: !blend,
            depth_compare: if shadow {
                w::CompareFunction::Less
            } else {
                w::CompareFunction::Greater
            },
            stencil: Default::default(),
            bias: if shadow {
                w::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.75,
                    clamp: 0.,
                }
            } else {
                Default::default()
            },
        }),
        multisample: w::MultisampleState {
            count: if shadow { 1 } else { MSAA },
            ..Default::default()
        },
        fragment: if kind == Raster::CutoutShadow {
            Some(w::FragmentState {
                module,
                entry_point: Some("mask_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            })
        } else if shadow {
            None
        } else {
            Some(w::FragmentState {
                module,
                entry_point: Some(if blend {
                    "transparent"
                } else if history {
                    "stroke_guides"
                } else if split {
                    "split_light"
                } else {
                    "shade"
                }),
                compilation_options: w::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &targets[..1 + usize::from(split) + usize::from(history)],
            })
        },
        multiview: None,
        cache: None,
    })
}

fn attachment(
    device: &w::Device,
    [width, height]: [u32; 2],
    format: w::TextureFormat,
    sample_count: u32,
    usage: w::TextureUsages,
) -> w::Texture {
    device.create_texture(&w::TextureDescriptor {
        label: Some("Forward attachment"),
        size: w::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: w::TextureDimension::D2,
        format,
        usage: w::TextureUsages::RENDER_ATTACHMENT | usage,
        view_formats: &[],
    })
}
fn entry(binding: u32, resource: w::BindingResource<'_>) -> w::BindGroupEntry<'_> {
    w::BindGroupEntry { binding, resource }
}
struct Batch {
    stream: Option<indirect::Stream>,
    hide: bool,
    vertex: w::Buffer,
    index: w::Buffer,
    instances: w::Buffer,
    count: u32,
    indices: u32,
    format: w::IndexFormat,
    group: w::BindGroup,
    cutout: Option<w::BindGroup>,
    blended: bool,
}
impl Batch {
    fn new(
        device: &w::Device,
        mesh: &Mesh,
        instances: &[Instance],
        groups: (w::BindGroup, Option<w::BindGroup>, bool),
    ) -> Self {
        let buffer = |label: &str, contents: &[u8], usage| {
            device.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let (format, index) = if mesh.vertices.len() <= 65536 {
            let compact: Vec<_> = mesh.indices.iter().map(|&i| i as u16).collect();
            (
                w::IndexFormat::Uint16,
                buffer("u16 indices", cast_slice(&compact), w::BufferUsages::INDEX),
            )
        } else {
            (
                w::IndexFormat::Uint32,
                buffer(
                    "u32 indices",
                    cast_slice(&mesh.indices),
                    w::BufferUsages::INDEX,
                ),
            )
        };
        Self {
            stream: None,
            hide: false,
            vertex: buffer(
                "vertices",
                cast_slice(&mesh.vertices),
                w::BufferUsages::VERTEX,
            ),
            index,
            format,
            instances: buffer(
                "instances",
                cast_slice(instances),
                w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST | w::BufferUsages::STORAGE,
            ),
            count: instances.len() as u32,
            indices: mesh.indices.len() as u32,
            group: groups.0,
            cutout: groups.1,
            blended: groups.2,
        }
    }
    fn draw(&self, pass: &mut w::RenderPass<'_>, shadow: bool, instances: std::ops::Range<u32>) {
        if !shadow {
            pass.set_bind_group(1, &self.group, &[]);
        } else if let Some(bind) = &self.cutout {
            pass.set_bind_group(1, bind, &[]);
        }
        pass.set_vertex_buffer(0, self.vertex.slice(..));
        pass.set_index_buffer(self.index.slice(..), self.format);
        if let Some(stream) = &self.stream {
            pass.set_vertex_buffer(1, stream.instances.slice(..));
            pass.draw_indexed_indirect(&stream.args, 0);
        } else {
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.draw_indexed(0..self.indices, 0, if self.hide { 0..0 } else { instances });
        }
    }
}

fn upload(gpu: &Gpu, image: &Image, srgb: bool) -> w::TextureView {
    let mut size = w::Extent3d {
        width: image.width,
        height: image.height,
        depth_or_array_layers: 1,
    };
    let levels = size.max_mips(w::TextureDimension::D2);
    let texture = gpu.device.create_texture(&w::TextureDescriptor {
        label: Some("Material mip chain"),
        size,
        mip_level_count: levels,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: if srgb {
            w::TextureFormat::Rgba8UnormSrgb
        } else {
            w::TextureFormat::Rgba8Unorm
        },
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut bytes = std::borrow::Cow::Borrowed(image.rgba.as_slice());
    for level in 0..levels {
        gpu.queue.write_texture(
            w::TexelCopyTextureInfo {
                mip_level: level,
                ..texture.as_image_copy()
            },
            &bytes,
            w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: None,
            },
            size,
        );
        if level + 1 < levels {
            bytes = std::borrow::Cow::Owned(downsample(&bytes, size.width, size.height, srgb));
            size.width = (size.width / 2).max(1);
            size.height = (size.height / 2).max(1);
        }
    }
    texture.create_view(&Default::default())
}

// Average albedo in linear space. Include the last row/column of odd-sized images.
fn downsample(data: &[u8], w: u32, h: u32, srgb: bool) -> Vec<u8> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut output = Vec::with_capacity((nw * nh * 4) as usize);
    let table: [f32; 256] = std::array::from_fn(|i| {
        let c = i as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    for y in 0..nh {
        for x in 0..nw {
            let mut rgba = [0.; 4];
            let mut count = 0.;
            for j in y * h / nh..(y + 1) * h / nh {
                for i in x * w / nw..(x + 1) * w / nw {
                    let start = ((j * w + i) * 4) as usize;
                    for k in 0..4 {
                        let value = data[start + k] as usize;
                        rgba[k] += if srgb && k < 3 {
                            table[value]
                        } else {
                            value as f32 / 255.
                        };
                    }
                    count += 1.;
                }
            }
            for (k, v) in rgba.into_iter().enumerate() {
                let c = v / count;
                let encoded = if srgb && k < 3 {
                    if c < 0.0031308 {
                        12.92 * c
                    } else {
                        1.055 * c.powf(1. / 2.4) - 0.055
                    }
                } else {
                    c
                };
                output.push((encoded * 255.).round() as u8);
            }
        }
    }
    output
}

fn shape(scene: &Scene, index: usize) -> Instance {
    let sphere_count = scene.spheres.len();
    let (scale, rotation, center, material) = if index < sphere_count {
        let s = scene.spheres[index];
        let scale = scene.sphere_scales.get(index).copied().unwrap_or([1.; 3]);
        (
            Vec3::from(scale) * s.radius,
            scene.sphere_rotations.get(index),
            s.center,
            s.material,
        )
    } else {
        let j = index - sphere_count;
        let b = scene.blocks[j];
        (
            Vec3::from(b.half_size),
            scene.block_rotations.get(j),
            b.center,
            b.material,
        )
    };
    let rot = rotation
        .copied()
        .map_or(xd_scene::Quat::IDENTITY, xd_scene::Quat::from_array);
    let mut instance = Instance::new(
        Mat4::from_scale_rotation_translation(scale, rot, center.into()),
        material,
    );
    instance.params[2] = (index + 1) as f32;
    if index >= sphere_count {
        instance.normal[2][3] = 2. * scale.min_element();
    }
    instance
}
fn shapes(scene: &Scene) -> Vec<Instance> {
    (0..scene.spheres.len() + scene.blocks.len())
        .map(|i| shape(scene, i))
        .collect()
}
fn batches(
    gpu: &Gpu,
    file: &SceneFile,
    model: &Model,
    layout: &w::BindGroupLayout,
    blend: Option<w::BindGroupLayout>,
    cutout: Option<w::BindGroupLayout>,
) -> (Vec<Batch>, Vec<Transparent>) {
    let mut order = Vec::new();
    let scene = &file.geometry;
    let device = &gpu.device;
    use xd_scene::{Address, Sampling};
    let mut samplers = std::collections::HashMap::new();
    let mut sampler = |s: Sampling| {
        samplers
            .entry(s)
            .or_insert_with(|| {
                let address = |w| match w {
                    Address::Clamp => w::AddressMode::ClampToEdge,
                    Address::Mirror => w::AddressMode::MirrorRepeat,
                    Address::Repeat => w::AddressMode::Repeat,
                };
                let filter = |nearest| {
                    if nearest {
                        w::FilterMode::Nearest
                    } else {
                        w::FilterMode::Linear
                    }
                };
                device.create_sampler(&w::SamplerDescriptor {
                    address_mode_u: address(s.wrap[0]),
                    address_mode_v: address(s.wrap[1]),
                    mag_filter: filter(s.nearest_mag),
                    min_filter: filter(s.nearest_min),
                    mipmap_filter: filter(s.nearest_mip),
                    lod_max_clamp: if s.no_mips { 0. } else { 32. },
                    ..Default::default()
                })
            })
            .clone()
    };
    let fallback = sampler(Sampling::default());
    let white = upload(
        gpu,
        &Image {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        },
        false,
    );
    let mut textures = std::collections::HashMap::new();
    let mut group = |maps: [Option<usize>; 4], settings: [Sampling; 3], blended: bool| {
        let filters = settings.map(&mut sampler);
        let mut views = [&white; 4];
        for (slot, id) in maps.iter().enumerate() {
            if let Some(i) = id {
                textures
                    .entry((*i, slot == 0))
                    .or_insert_with(|| upload(gpu, &model.images[*i], slot == 0));
            }
        }
        for (slot, id) in maps.iter().enumerate() {
            if let Some(i) = id {
                views[slot] = &textures[&(*i, slot == 0)];
            }
        }
        let mask = cutout.as_ref().map(|layout| {
            device.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Alpha cutout"),
                layout,
                entries: &[
                    entry(0, w::BindingResource::TextureView(views[0])),
                    entry(3, w::BindingResource::Sampler(&filters[0])),
                ],
            })
        });
        let layout = if blended {
            blend.as_ref().unwrap()
        } else {
            layout
        };
        let main = device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("PBR maps"),
            layout,
            entries: &[
                entry(0, w::BindingResource::TextureView(views[0])),
                entry(1, w::BindingResource::TextureView(views[1])),
                entry(2, w::BindingResource::TextureView(views[2])),
                entry(3, w::BindingResource::Sampler(&filters[0])),
                entry(5, w::BindingResource::Sampler(&filters[1])),
                entry(6, w::BindingResource::Sampler(&filters[2])),
                entry(7, w::BindingResource::Sampler(&fallback)),
                entry(4, w::BindingResource::TextureView(views[3])),
            ],
        });
        (main, mask, blended)
    };
    let mut result = Vec::new();
    let instances = shapes(scene);
    let (balls, boxes) = instances.split_at(scene.spheres.len());
    if !balls.is_empty() {
        result.push(Batch::new(
            device,
            &Mesh::sphere(),
            balls,
            group([None; 4], [Sampling::default(); 3], false),
        ));
    }
    if !boxes.is_empty() {
        result.push(Batch::new(
            device,
            &Mesh::cube(),
            boxes,
            group([None; 4], [Sampling::default(); 3], false),
        ));
    }
    let mut id = instances.len();
    for p in &model.primitives {
        use xd_scene::Alpha;
        let alpha = if file.render.alpha_layers {
            p.alpha
        } else {
            Alpha::Opaque
        };
        let blended = matches!(alpha, Alpha::Blend(_));
        let items: Vec<_> = p
            .transforms
            .iter()
            .map(|&transform| {
                let mut i = Instance::new(
                    transform,
                    Material {
                        finish: file.finish_index(p),
                        ..p.material
                    },
                );
                if p.textures[2].is_some() {
                    i.params[1] = p.normal_scale;
                }
                id += 1;
                // Signed depth tag: zero for opaque GLB, positive for analytic
                // boxes, <= -2 for cutoff, <= -5 for blend opacity.
                i.normal[2][3] = match alpha {
                    Alpha::Opaque => 0.,
                    Alpha::Mask(t) => -2. - t,
                    Alpha::Blend(a) => -5. - a,
                };
                i.params[2] = if p.unlit { -(id as f32) } else { id as f32 };
                i.params[3] = u8::from(p.double_sided) as f32;
                i
            })
            .collect();
        if blended {
            let local = (Vec3::from(p.mesh.bounds.min) + Vec3::from(p.mesh.bounds.max)) * 0.5;
            for (j, transform) in p.transforms.iter().enumerate() {
                order.push(Transparent {
                    batch: result.len(),
                    instance: j as u32,
                    center: transform.transform_point3(local),
                    depth: 0.,
                });
            }
        }
        let [color, mr, normal] = p.textures;
        let extra = file
            .finish_index(p)
            .filter(|_| file.render.finishes)
            .and_then(|i| file.finishes[i].varnish_texture());
        result.push(Batch::new(
            device,
            &p.mesh,
            &items,
            group([color, mr, normal, extra], p.samplers, blended),
        ));
    }
    (result, order)
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub triangles: u64,
    pub instances: u32,
    pub batches: u32,
    pub shadow_updated: bool,
    pub geometry_bytes: u64,
    pub mirror_draws: u32,
    pub diffusion_passes: u32,
    pub contour_passes: u32,
    pub ggx_lut_bytes: u64,
    pub finish_bytes: u64,
    pub blended_draws: u32,
    pub alpha_primitives: u32,
    pub u32_batches: u32,
    pub history_bytes: u64,
    pub history_valid: bool,
    pub environment_draws: u32,
}
pub struct Forward {
    initial_ibl: Option<xd_scene::Ibl>,
    generation: u32,
    indirect: Option<indirect::Indirect>,
    fallback: Option<&'static str>,
    layout: graph::Layout,
    plans: Vec<graph::Plan>,
    active: usize,
    local_dirty: bool,
    passes: Passes,
    depth: w::RenderPipeline,
    shadow_bind: w::BindGroup,
    batches: Vec<Batch>,
    targets: Targets,
    stats: Stats,
    positions: Vec<Instance>,
    last_shadow: Option<[[f32; 4]; 4]>,
    sphere_count: usize,
    generations: Vec<u32>,
    last_view: Option<(Frame, Shading)>,
    linear_scale: f32,
}

impl Forward {
    pub fn new(
        gpu: &Gpu,
        file: &SceneFile,
        model: &Model,
        format: w::TextureFormat,
    ) -> Result<Self, String> {
        file.validate()?;
        file.validate_model(model)?;
        let device = &gpu.device;
        let ibl = file
            .render
            .ibl
            .as_ref()
            .and_then(|config| ibl::Maps::new(gpu, config, model, &file.geometry));
        if file.render.channel.is_ibl() && ibl.is_none() {
            return Err("IBL diagnostic requires a loaded environment".into());
        }
        let probes = if let (Some(_), Some(config)) = (&ibl, &file.render.ibl) {
            config
                .probes
                .as_ref()
                .map(|g| probes::Atlas::new(gpu, g, config, &file.geometry, model))
                .transpose()?
        } else {
            None
        };
        let module = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("XD Forward"),
            source: w::ShaderSource::Wgsl(ibl::shader(
                lights::shader(
                    !file.lighting.local.is_empty()
                        || file.render.pipeline.lights != xd_scene::LightMode::All,
                ),
                ibl.is_some(),
                file.render
                    .ibl
                    .as_ref()
                    .and_then(|cfg| cfg.probes.as_ref())
                    .map(|grid| grid.order),
            )),
        });
        let layers = Layers::new(device, file);
        let shading = file.render.shading;
        let history = file.render.stroke_history > 0.;
        let outdoors = file.render.environment.is_some();
        let masked = file.render.alpha_layers
            && model
                .primitives
                .iter()
                .any(|p| matches!(p.alpha, xd_scene::Alpha::Mask(_)));
        let blended = file.render.alpha_layers
            && model
                .primitives
                .iter()
                .any(|p| matches!(p.alpha, xd_scene::Alpha::Blend(_)));
        let raster =
            |kind| mesh_pipeline(device, &module, kind, &layers, shading, history, outdoors);
        let opaque = raster(Raster::Solid);
        let depth = raster(if masked {
            Raster::CutoutShadow
        } else {
            Raster::Shadow
        });
        let blend = blended.then(|| raster(Raster::Blend));
        let contours = matches!(shading, Shading::Illustration { .. }).then(|| {
            super::pipeline(
                device,
                &module,
                if history { "reproject" } else { "contours" },
                HDR,
                None,
            )
        });
        let lut = (ibl.is_some() || matches!(shading, Shading::Ggx { .. })).then(|| {
            device.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("GGX directional albedo"),
                contents: GGX_LUT,
                usage: w::BufferUsages::STORAGE,
            })
        });
        let display = super::pipeline(device, &module, "display", format, None);
        let uniform = device.create_buffer(&w::BufferDescriptor {
            label: Some("View"),
            size: size_of::<Frame>() as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_view = attachment(
            device,
            [SHADOW; 2],
            DEPTH,
            1,
            w::TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            compare: Some(w::CompareFunction::LessEqual),
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_bind = device.create_bind_group(&w::BindGroupDescriptor {
            label: Some("Sun view"),
            layout: &depth.get_bind_group_layout(0),
            entries: &[entry(0, uniform.as_entire_binding())],
        });
        let (mut batches, order) = batches(
            gpu,
            file,
            model,
            &opaque.get_bind_group_layout(1),
            blend.as_ref().map(|p| p.get_bind_group_layout(1)),
            masked.then(|| depth.get_bind_group_layout(1)),
        );
        let diffusion = layers.sss.then(|| {
            ["horizontal", "vertical"].map(|name| super::pipeline(device, &module, name, HDR, None))
        });
        let environment = (outdoors || ibl.is_some())
            .then(|| targets::environment_pipeline(device, &module, ibl.is_some()));
        let policy = file.render.pipeline;
        for b in &mut batches {
            b.hide = policy.hide_instances;
        }
        let (indirect, fallback) = indirect::Indirect::create(gpu, &mut batches, policy);
        let passes = Passes {
            ibl,
            probes,
            rig: lights::Rig::create(device, file, &depth),
            policy,
            timer: timer::Timer::new(device),
            blend,
            order,
            environment,
            history,
            uniform,
            opaque,
            display,
            shadow: shadow_view,
            sampler,
            layers,
            diffusion,
            contours,
            lut,
        };
        let targets = Targets::new(gpu, [file.render.width, file.render.height], &passes)?;
        let mut stats = Stats {
            alpha_primitives: model
                .primitives
                .iter()
                .filter(|p| p.alpha != xd_scene::Alpha::Opaque)
                .count() as u32,
            ..Default::default()
        };
        for b in &batches {
            stats.batches += u32::from(!b.blended);
            if b.blended {
                stats.blended_draws += b.count;
            }
            stats.u32_batches += u32::from(b.format == w::IndexFormat::Uint32);
            stats.instances += b.count;
            if !b.hide {
                stats.triangles += u64::from(b.indices / 3) * u64::from(b.count);
            }
            stats.geometry_bytes += b.vertex.size() + b.index.size() + b.instances.size();
        }
        if history {
            stats.history_bytes = u64::from(file.render.width) * u64::from(file.render.height) * 56;
        }
        stats.environment_draws = u32::from(passes.environment.is_some());
        stats.mirror_draws = if targets.mirror.is_some() {
            stats.batches
        } else {
            0
        };
        stats.diffusion_passes = if targets.diffusion.is_some() { 2 } else { 0 };
        stats.contour_passes = u32::from(targets.illustration.is_some());
        stats.ggx_lut_bytes = passes.lut.as_ref().map_or(0, w::Buffer::size);
        stats.finish_bytes = passes.layers.table.size();
        let layout = graph::Layout {
            probe_bytes: passes.probes.as_ref().map_or(0, |p| p.buffer.size()),
            ibl_bytes: passes.ibl.as_ref().map_or(0, |maps| maps.bytes),
            size: [file.render.width, file.render.height],
            epoch: graph::next_epoch(),
            schedule: policy.schedule,
            store: policy.store,
            mirror: targets.mirror.is_some(),
            diffusion: targets.diffusion.is_some(),
            contours: targets.illustration.is_some(),
            history,
            indirect_bytes: indirect.as_ref().map_or(0, |i| i.bytes),
            grid_bytes: policy.list_bytes([file.render.width, file.render.height]),
            local_bytes: passes.rig.as_ref().map_or(0, |r| {
                u64::from(r.views()) * u64::from(lights::SIZE).pow(2) * 4
            }),
        };
        Ok(Self {
            generation: gpu.generation,
            initial_ibl: file.render.ibl.clone(),
            layout,
            plans: layout.plans()?,
            active: 3,
            indirect,
            fallback,
            local_dirty: true,
            passes,
            depth,
            targets,
            shadow_bind,
            batches,
            stats,
            positions: shapes(&file.geometry),
            sphere_count: file.geometry.spheres.len(),
            generations: file.geometry.block_generations.clone(),
            last_view: None,
            linear_scale: 1.,
            last_shadow: None,
        })
    }
    pub fn update_intensity(&mut self, gpu: &Gpu, index: usize, cd: f32) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        if !(0.0..=1e6).contains(&cd) {
            return Err("expected 0..1000000 cd".into());
        }
        let rig = self.passes.rig.as_mut().ok_or("no local lights")?;
        let grid = self.targets.grid.as_ref().ok_or("no light buffer")?;
        rig.intensity(&gpu.queue, grid, index, cd)
    }
    pub fn update_finish(
        &self,
        gpu: &Gpu,
        index: usize,
        f: &xd_scene::Finish,
    ) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        if self.passes.layers.active
            && (index as u64
                >= self.passes.layers.table.size() / size_of::<finish::Layer>() as u64 - 1)
        {
            return Err("finish index out of bounds".into());
        }
        self.passes.layers.update(&gpu.queue, index, f);
        Ok(())
    }
    pub fn pipeline_report(&self) -> Value {
        let policy = self.passes.policy;
        let views = self.passes.rig.as_ref().map_or(0, lights::Rig::views);
        // Count actual pipeline objects constructed for this session, including display and shadow.
        let raster = 3
            + usize::from(self.passes.blend.is_some())
            + usize::from(self.passes.environment.is_some())
            + usize::from(self.passes.contours.is_some())
            + 2 * usize::from(self.passes.diffusion.is_some());
        let compute = 2 * usize::from(self.indirect.is_some())
            + 2 * usize::from(self.layout.grid_bytes > 0)
            + usize::from(self.passes.ibl.is_some());
        json!({"graph":self.plans[self.active].report,
            "compiled":{"render":raster,"compute":compute},
            "lights":policy.lights,"grid":policy.grid(self.layout.size),"list_bytes":self.layout.grid_bytes,
            "shadow_views":views,"updated_views":if self.active&2!=0{views}else{0},
            "capacity":policy.capacity,"cache_shadows":policy.cache_shadows,
            "submission":if self.indirect.is_some(){"indirect"}else{"direct"},
            "direct_fallback":self.fallback,"indirect_bytes":self.layout.indirect_bytes,
            "candidates":self.stats.instances,"submitted_instances":if policy.hide_instances{0}else{self.stats.instances}})
    }
    pub fn probe_report(&self) -> Option<Value> {
        self.passes.probes.as_ref().map(probes::Atlas::report)
    }
    pub fn ibl_report(&self) -> Option<&Value> {
        self.passes.ibl.as_ref().map(|maps| &maps.report)
    }
    pub fn list_buffer(&self) -> Option<&w::Buffer> {
        self.targets
            .grid
            .as_ref()
            .filter(|_| self.layout.grid_bytes > 0)
            .map(|grid| &grid.indices)
    }
    pub fn timing_buffer(&self, gpu: &Gpu) -> Option<w::Buffer> {
        gpu.check_generation(self.generation).ok()?;
        self.passes.timer.as_ref().and_then(|t| t.resolve(gpu))
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    /// Multiply stored RGB by this factor to recover the last frame's linear values.
    pub fn linear_scale(&self) -> f32 {
        self.linear_scale
    }
    /// The underlying HDR texture. See `linear_scale` before consuming its RGB.
    pub fn linear(&self) -> &w::Texture {
        &self.targets.hdr
    }
    pub fn reset_history(&mut self) {
        self.last_view = None;
    }
    pub fn resize(&mut self, gpu: &Gpu, size: [u32; 2]) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        if self.layout.size == size {
            return Ok(());
        }
        let layout = graph::Layout {
            size,
            epoch: graph::next_epoch(),
            grid_bytes: self.passes.policy.list_bytes(size),
            ..self.layout
        };
        let plans = layout.plans()?;
        self.targets = Targets::new(gpu, size, &self.passes)?;
        self.layout = layout;
        self.plans = plans;
        self.last_view = None;
        if self.passes.history {
            self.stats.history_bytes = u64::from(size[0]) * u64::from(size[1]) * 56;
        }
        Ok(())
    }
    pub fn render(
        &mut self,
        gpu: &Gpu,
        target: &w::TextureView,
        file: &SceneFile,
        scene: &Scene,
    ) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        // Reject incompatible snapshots before writing any pages, history or
        // parameters used to interpret the previous frame's linear target.
        if self.sphere_count != scene.spheres.len()
            || self.positions.len() != scene.spheres.len() + scene.blocks.len()
        {
            return Err("changed topology requires reloading the scene".into());
        }
        let r = &file.render;
        match (&self.initial_ibl, &r.ibl) {
            (None, None) => {}
            (Some(initial), Some(next)) => initial.check_reuse(next)?,
            _ => return Err("IBL layout changed, reload scene".into()),
        }
        if r.channel.is_ibl() && self.passes.ibl.is_none() {
            return Err("IBL diagnostic requires a loaded environment".into());
        }
        if r.channel == Channel::ProbeWeight && self.passes.probes.is_none() {
            return Err("probe_weight requires probes".into());
        }
        let mut frame = Frame::new(
            file.camera,
            &file.lighting,
            r.channel,
            r.exposure,
            r.width as f32 / r.height as f32,
        );
        frame.shading(r.shading);
        frame.extra[3] = r.pipeline.ambient_scale;
        let offset = r.eye_offset_m;
        if offset != 0. {
            let cam = file.camera;
            let eye = cam.eye();
            let right = Vec3::new(cam.yaw.cos(), 0., -cam.yaw.sin());
            let shift = offset * right;
            let mut vp = Mat4::from_cols_array_2d(&frame.vp) * Mat4::from_translation(-shift);
            let d = offset * vp.row(0).truncate().length() / cam.distance;
            for j in 0..4 {
                vp.col_mut(j).x += d * vp.col(j).w;
            }
            frame.vp = vp.to_cols_array_2d();
            frame.eye = (eye + shift).extend(r.exposure).into();
        }
        if let Some(env) = r.environment {
            frame.inv_projection = Mat4::from_cols_array_2d(&frame.vp)
                .inverse()
                .to_cols_array_2d();
            frame.weather = [
                env.time_s,
                env.cloud_cover,
                env.fog_per_m,
                env.cloud_steps as f32,
            ];
            frame.ocean = [1., f32::from(env.water), env.sea_level_m, env.wave_strength];
            frame.absorption = Vec3::from(env.absorption_per_m).extend(0.).into();
            frame.waves = env.waves();
        }
        let mut linear_scale = 1.;
        if let (Some(maps), Some(cfg)) = (&self.passes.ibl, &r.ibl) {
            if let Some(atlas) = &mut self.passes.probes {
                let grid = cfg
                    .probes
                    .as_ref()
                    .ok_or("probe layout changed, reload scene")?;
                atlas.prepare(&gpu.queue, &mut frame, grid, scene, &file.geometry)?;
            }
            if r.channel == Channel::Beauty
                || (r.channel.is_ibl() && r.channel != Channel::ProbeWeight)
            {
                let direct = r.channel == Channel::Beauty
                    && (file.lighting.intensity > 0. || !file.lighting.local.is_empty());
                linear_scale =
                    ibl::linear_scale(maps.peak, cfg.intensity, r.pipeline.ambient_scale, direct);
            }
            let (s, c) = cfg.rotation_deg.to_radians().sin_cos();
            frame.inv_projection = Mat4::from_cols_array_2d(&frame.vp)
                .inverse()
                .to_cols_array_2d();
            frame.weather = [c, s, cfg.intensity, f32::from(cfg.background)];
            frame.ocean = [
                (maps.levels - 1) as f32,
                f32::from(cfg.diffuse == xd_scene::DiffuseFilter::Cosine),
                if cfg.local_hits && !r.pipeline.hide_instances {
                    (scene.spheres.len() + scene.blocks.len()).min(32) as f32
                } else {
                    0.
                },
                linear_scale,
            ];
            if r.shading == Shading::default() {
                frame.style[0] = 1.;
            }
        }
        frame.view = [r.width as f32, r.height as f32, r.stroke_history, 0.];
        frame.previous = frame.vp;
        if let Some((old, shading)) = self.last_view
            && old.info[0] == frame.info[0]
            && old.sun == frame.sun
            && shading == r.shading
        {
            let axis = |a: Frame| Mat4::from_cols_array_2d(&a.vp).row(3).truncate();
            let eye = |a: Frame| Vec3::new(a.eye[0], a.eye[1], a.eye[2]);
            if axis(old).dot(axis(frame)) > 0.94
                && eye(old).distance(eye(frame)) < frame.info[1] * 0.35
            {
                frame.previous = old.vp;
                frame.view[3] = 1.;
            }
        }
        self.stats.history_valid = self.passes.history && frame.view[3] > 0.;
        self.last_view = Some((frame, r.shading));
        // Small analytic scenes can afford four sphere occluders. Never scale
        // fragment work with the size of an instance array.
        if scene.spheres.len() <= 4 {
            for (index, s) in scene
                .spheres
                .iter()
                .enumerate()
                .filter(|_| !r.pipeline.hide_instances)
            {
                frame.proxies[index * 2] = Vec3::from(s.center).extend(s.radius).into();
                frame.proxies[index * 2 + 1] = Vec3::from(s.material.base_color)
                    .extend(s.material.metallic)
                    .into();
            }
        }
        let mut changed = self.last_shadow != Some(frame.light) || !r.pipeline.cache_shadows;
        let mut local_dirty = self.local_dirty || !r.pipeline.cache_shadows;
        if file.physics {
            let counts = [self.sphere_count, self.positions.len() - self.sphere_count];
            let mut start = 0;
            for (batch, len) in self
                .batches
                .iter()
                .zip(counts.into_iter().filter(|n| *n > 0))
            {
                let slice = &mut self.positions[start..start + len];
                let mut dirty = false;
                for (j, item) in slice.iter_mut().enumerate() {
                    let mut next = shape(scene, start + j);
                    let fresh = (start + j).checked_sub(self.sphere_count).is_some_and(|i| {
                        scene.block_generations.get(i).copied().unwrap_or_default()
                            != self.generations.get(i).copied().unwrap_or_default()
                    });
                    if fresh {
                        next.params[3] = -1.;
                    } else if frame.view[3] > 0. {
                        next.previous =
                            Instance::previous_rows(Mat4::from_cols_array_2d(&item.transform));
                    }
                    local_dirty |= next.transform != item.transform;
                    changed |= next.transform != item.transform;
                    dirty |= next != *item;
                    *item = next;
                }
                if dirty {
                    gpu.queue
                        .write_buffer(&batch.instances, 0, cast_slice(slice));
                }
                start += len;
            }
        }
        self.generations.clone_from(&scene.block_generations);
        self.stats.shadow_updated = changed;
        frame.extra[2] =
            0.5 * r.height as f32 / (file.camera.fov_y_degrees.to_radians() * 0.5).tan();
        gpu.queue
            .write_buffer(&self.passes.uniform, 0, bytes_of(&frame));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let [r, g, b] = file
            .lighting
            .background
            .map(|value| f64::from(value) / f64::from(linear_scale));
        let bg = if frame.info[0] >= 10. {
            w::Color::TRANSPARENT
        } else {
            w::Color { r, g, b, a: 0. }
        };
        for item in &mut self.passes.order {
            item.depth = Mat4::from_cols_array_2d(&frame.vp)
                .row(3)
                .dot(item.center.extend(1.));
        }
        self.passes.order.sort_unstable_by(|a, b| {
            b.depth
                .total_cmp(&a.depth)
                .then_with(|| (a.batch, a.instance).cmp(&(b.batch, b.instance)))
        });
        let t = &self.targets;
        let p = &self.passes;
        self.active = usize::from(changed) + 2 * usize::from(local_dirty);
        self.local_dirty = false;
        for op in &self.plans[self.active].order {
            match *op {
                Pass::Prepare => self
                    .indirect
                    .as_ref()
                    .unwrap()
                    .encode(&mut encoder, &self.batches),
                Pass::Bin => p
                    .rig
                    .as_ref()
                    .unwrap()
                    .bin(&mut encoder, t.grid.as_ref().unwrap()),
                Pass::Local => {
                    p.rig
                        .as_ref()
                        .unwrap()
                        .shadows(&mut encoder, &self.depth, &self.batches)
                }
                Pass::Sun => {
                    self.last_shadow = Some(frame.light);
                    let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                        label: Some("Cached sun shadow"),
                        depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                            view: &self.passes.shadow,
                            depth_ops: Some(w::Operations {
                                load: w::LoadOp::Clear(1.),
                                store: w::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        ..Default::default()
                    });
                    pass.set_pipeline(&self.depth);
                    pass.set_bind_group(0, &self.shadow_bind, &[]);
                    for b in &self.batches {
                        if !b.blended {
                            b.draw(&mut pass, true, 0..b.count);
                        }
                    }
                }

                Pass::Mirror => {
                    let m = t.mirror.as_ref().unwrap();
                    let y = p.layers.plane.unwrap();
                    let mut reflected = frame;
                    let flip = Mat4::from_translation(Vec3::Y * (2. * y))
                        * Mat4::from_scale(Vec3::new(1., -1., 1.));
                    reflected.vp = (Mat4::from_cols_array_2d(&frame.vp) * flip).to_cols_array_2d();
                    reflected.eye[1] = 2. * y - frame.eye[1];
                    reflected.extra[0] = 1.;
                    reflected.extra[1] = y;
                    gpu.queue.write_buffer(&m.uniform, 0, bytes_of(&reflected));
                    targets::geometry(&mut encoder, p, t, &self.batches, bg, Some(m));
                }
                Pass::Main => targets::geometry(&mut encoder, p, t, &self.batches, bg, None),
                Pass::Contours => super::draw(
                    &mut encoder,
                    "Illustration contours",
                    p.contours.as_ref().unwrap(),
                    &t.illustration.as_ref().unwrap().bind,
                    &t.resolved,
                ),
                Pass::History => t.history.as_ref().unwrap().store(&mut encoder, &t.hdr),
                Pass::Horizontal | Pass::Vertical => {
                    let d = t.diffusion.as_ref().unwrap();
                    let [x, y] = p.diffusion.as_ref().unwrap();
                    if *op == Pass::Horizontal {
                        super::draw(&mut encoder, "Diffuse X", x, &d.horizontal, &d.temporary);
                    } else {
                        super::draw(
                            &mut encoder,
                            "Diffuse Y + specular",
                            y,
                            &d.vertical,
                            &t.resolved,
                        );
                    }
                }
                Pass::Display => {
                    super::draw(&mut encoder, "SDR output", &p.display, &t.display, target)
                }
            }
        }
        if let Some(timer) = &mut self.passes.timer {
            timer.finish();
        }
        gpu.queue.submit([encoder.finish()]);
        self.linear_scale = linear_scale;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_forward_shader() {
        let m = naga::front::wgsl::parse_str(SHADER)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        let mut layout = naga::proc::Layouter::default();
        layout.update(m.to_ctx()).unwrap();
        let (_, f) = m
            .global_variables
            .iter()
            .find(|(_, v)| v.space == naga::AddressSpace::Uniform)
            .unwrap();
        assert_eq!(layout[f.ty].size as usize, size_of::<Frame>());
        let (id, _) = m
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Finish"))
            .unwrap();
        assert_eq!(layout[id].size as usize, size_of::<finish::Layer>());
        let naga::TypeInner::Struct { members, .. } = &m.types[id].inner else {
            unreachable!()
        };
        let sheet = members
            .iter()
            .find(|m| m.name.as_deref() == Some("sheet"))
            .unwrap();
        assert_eq!(sheet.offset, 128);
    }
    #[test]
    fn directional_albedo_is_bounded_and_matches_the_rough_limit() {
        const N: usize = 49;
        assert_eq!(GGX_LUT.len(), N * N * 16);
        for (index, cell) in GGX_LUT.chunks_exact(16).enumerate() {
            let load = |i: usize| f32::from_le_bytes(cell[i..i + 4].try_into().unwrap());
            let (e, b, avg) = (load(0), load(4), load(8));
            assert!((0.0..=1.0).contains(&e));
            assert!((0.0..=e).contains(&b));
            assert!((0.0..=1.0).contains(&avg));
            if index / N == N - 1 {
                let mu = ((index % N) as f32 / (N - 1) as f32).powi(2).max(0.001);
                let expected = 1. - mu * (1. / mu).ln_1p();
                assert!((e - expected).abs() < 0.001);
                assert!((avg - 4. * (1. - 2_f32.ln()) / 3.).abs() < 0.001);
            }
        }
    }
    #[test]
    fn mip_respects_color_space_and_odd_edge() {
        let ramp = [0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255];
        assert_eq!(downsample(&ramp, 3, 1, false), [85, 85, 85, 255]);
        assert_eq!(downsample(&ramp, 3, 1, true), [156, 156, 156, 255]);
    }
}
