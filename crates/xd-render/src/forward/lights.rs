use super::*;
use xd_scene::{LightMode, PipelineOptions};
pub(super) const SIZE: u32 = 512;
const SOURCE: &str = concat!(
    include_str!("../lamps.wgsl"),
    "\n",
    include_str!("../bin.wgsl")
);
const LOCAL: &str = concat!(
    include_str!("../lamps.wgsl"),
    "\n",
    include_str!("../local.wgsl")
);
pub(super) fn shader(active: bool) -> std::borrow::Cow<'static, str> {
    if !active {
        return SHADER.into();
    }
    let call = "local_energy(i,n,select(ng,-ng,back),v,base,metal,rough,f0,mode)";
    let shader = SHADER
        .replace("// LOCAL_DEFINITIONS", LOCAL)
        .replace(
            "// LOCAL_PROBE",
            &format!("if mode>=14u && mode<=16u {{return opaque({call});}}"),
        )
        .replace("// LOCAL_COLOR", &format!("spec+={call};"));
    shader.into()
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Header {
    setup: [u32; 4],
    dims: [u32; 4],
    scale: [f32; 4],
    projections: [[[f32; 4]; 4]; 24],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lamp {
    origin: [f32; 4],
    energy: [f32; 4],
    axis: [f32; 4],
    cone: [f32; 4],
}
struct Shadow {
    depth: w::TextureView,
    bind: w::BindGroup,
}
struct Kernels {
    project: w::ComputePipeline,
    fill: w::ComputePipeline,
}
pub(super) struct Rig {
    lamps: Vec<Lamp>,
    header: Header,
    pub atlas: w::TextureView,
    faces: Vec<Shadow>,
    kernels: Option<Kernels>,
}
struct Bins {
    project: w::BindGroup,
    fill: w::BindGroup,
    lamps: u32,
    cells: u32,
}
pub(super) struct Grid {
    pub data: w::Buffer,
    pub indices: w::Buffer,
    bins: Option<Bins>,
}
impl Rig {
    pub fn create(device: &w::Device, file: &SceneFile, depth: &w::RenderPipeline) -> Option<Self> {
        let p = file.render.pipeline;
        let lights = &file.lighting.local;
        if lights.is_empty() && p.lights == LightMode::All {
            return None;
        }
        let mut matrices = vec![];
        let mut lamps = vec![];
        for l in lights {
            let pos = Vec3::from(l.position);
            let dir = l.spot.map(|s| Vec3::from(s.direction).normalize());
            let slot = if p.local_shadows && l.shadow {
                let base = matrices.len();
                let mut push = |axis: Vec3, fov: f32| {
                    let up = if axis.y.abs() > 0.99 {
                        Vec3::Z
                    } else {
                        Vec3::Y
                    };
                    let vp = Mat4::perspective_rh(fov, 1., 0.02, l.range_m)
                        * Mat4::look_to_rh(pos, axis, up);
                    matrices.push(vp.to_cols_array_2d());
                };
                if let Some(s) = l.spot {
                    push(dir.unwrap(), 2. * s.outer_deg.to_radians());
                } else {
                    for a in [Vec3::X, Vec3::Y, Vec3::Z] {
                        for axis in [a, -a] {
                            push(axis, std::f32::consts::FRAC_PI_2);
                        }
                    }
                }
                base as f32
            } else {
                -1.
            };
            lamps.push(Lamp {
                origin: pos.extend(l.range_m).into(),
                energy: Vec3::from(l.color).extend(l.candela).into(),
                axis: dir
                    .unwrap_or_default()
                    .extend(l.spot.map_or(-1., |s| s.outer_deg.to_radians().cos()))
                    .into(),
                cone: [
                    l.spot.map_or(1., |s| s.inner_deg.to_radians().cos()),
                    slot,
                    0.,
                    0.,
                ],
            });
        }
        let size = if matrices.is_empty() { 1 } else { SIZE };
        let texture = device.create_texture(&w::TextureDescriptor {
            label: Some("Local depth array"),
            size: w::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: matrices.len().max(1) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: DEPTH,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let atlas = texture.create_view(&w::TextureViewDescriptor {
            dimension: Some(w::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let mut header = Header::zeroed();
        let mut faces = vec![];
        for (k, light) in matrices.into_iter().enumerate() {
            header.projections[k] = light;
            let view = texture.create_view(&w::TextureViewDescriptor {
                dimension: Some(w::TextureViewDimension::D2),
                base_array_layer: k as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let cam = device.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("Local projection"),
                contents: bytes_of(&Frame {
                    light,
                    ..Frame::zeroed()
                }),
                usage: w::BufferUsages::UNIFORM,
            });
            let bind = device.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Caster view"),
                layout: &depth.get_bind_group_layout(0),
                entries: &[entry(0, cam.as_entire_binding())],
            });
            faces.push(Shadow { depth: view, bind });
        }
        let kernels = (p.lights != LightMode::All).then(|| {
            let module = device.create_shader_module(w::ShaderModuleDescriptor {
                label: Some("Conservative bins"),
                source: w::ShaderSource::Wgsl(SOURCE.into()),
            });
            let make = |name| {
                device.create_compute_pipeline(&w::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: None,
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
            Kernels {
                project: make("project_lamps"),
                fill: make("fill_cells"),
            }
        });
        Some(Self {
            lamps,
            header,
            atlas,
            faces,
            kernels,
        })
    }
    pub fn intensity(
        &mut self,
        queue: &w::Queue,
        grid: &Grid,
        index: usize,
        cd: f32,
    ) -> Result<(), String> {
        let lamp = self
            .lamps
            .get_mut(index)
            .ok_or("light index out of bounds")?;
        let offset = size_of::<Header>()
            + index * size_of::<Lamp>()
            + std::mem::offset_of!(Lamp, energy)
            + 3 * size_of::<f32>();
        lamp.energy[3] = cd;
        queue.write_buffer(&grid.data, offset as u64, bytes_of(&cd));
        Ok(())
    }
    pub fn views(&self) -> u32 {
        self.faces.len() as u32
    }
    pub fn shadows(
        &self,
        e: &mut w::CommandEncoder,
        pipeline: &w::RenderPipeline,
        batches: &[Batch],
    ) {
        for face in &self.faces {
            let mut pass = e.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("Local shadow"),
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &face.depth,
                    depth_ops: Some(w::Operations {
                        load: w::LoadOp::Clear(1.),
                        store: w::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &face.bind, &[]);
            for b in batches.iter().filter(|b| !b.blended) {
                b.draw(&mut pass, true, 0..b.count);
            }
        }
    }
    pub fn grid(
        &self,
        d: &w::Device,
        size: [u32; 2],
        p: PipelineOptions,
        uniform: &w::Buffer,
    ) -> Result<Grid, String> {
        let bytes = p.list_bytes(size);
        if bytes > 64 * 1024 * 1024 || bytes > u64::from(d.limits().max_storage_buffer_binding_size)
        {
            return Err("light list storage exceeds budget".into());
        }
        let mut h = self.header;
        let [x, y, z] = p.grid(size);
        h.dims = [x, y, z, 0];
        h.setup = [
            self.lamps.len() as u32,
            p.tile,
            p.capacity,
            u32::from(self.kernels.is_some()),
        ];
        h.scale = [
            0.03,
            z as f32 / (p.cluster_far_m / 0.03).log2(),
            size[0] as f32,
            size[1] as f32,
        ];
        let mut encoded = bytes_of(&h).to_vec();
        encoded.extend_from_slice(cast_slice(&self.lamps));
        if self.lamps.is_empty() {
            encoded.extend_from_slice(bytes_of(&Lamp::zeroed()));
        }
        let data = d.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("Local lights"),
            contents: &encoded,
            usage: w::BufferUsages::STORAGE | w::BufferUsages::COPY_DST,
        });
        let indices = d.create_buffer(&w::BufferDescriptor {
            label: Some("Cell lists"),
            size: bytes.max(4),
            usage: w::BufferUsages::STORAGE | w::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let bins = self.kernels.as_ref().map(|k| {
            let bounds = d.create_buffer(&w::BufferDescriptor {
                label: Some("Projected bounds"),
                size: self.lamps.len().max(1) as u64 * 32,
                usage: w::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let group = |pipeline: &w::ComputePipeline, entries: &[w::BindGroupEntry<'_>]| {
                d.create_bind_group(&w::BindGroupDescriptor {
                    label: Some("Light bin inputs"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries,
                })
            };
            let project = group(
                &k.project,
                &[
                    entry(0, data.as_entire_binding()),
                    entry(1, uniform.as_entire_binding()),
                    entry(2, bounds.as_entire_binding()),
                ],
            );
            let fill = group(
                &k.fill,
                &[
                    entry(0, data.as_entire_binding()),
                    entry(2, bounds.as_entire_binding()),
                    entry(3, indices.as_entire_binding()),
                ],
            );
            Bins {
                project,
                fill,
                lamps: self.lamps.len() as u32,
                cells: x * y * z,
            }
        });
        Ok(Grid {
            data,
            indices,
            bins,
        })
    }
    pub fn bin(&self, encoder: &mut w::CommandEncoder, grid: &Grid) {
        let k = self.kernels.as_ref().unwrap();
        let b = grid.bins.as_ref().unwrap();
        let mut pass = encoder.begin_compute_pass(&w::ComputePassDescriptor {
            label: Some("Local lights"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&k.project);
        pass.set_bind_group(0, &b.project, &[]);
        pass.dispatch_workgroups(b.lamps.div_ceil(64).max(1), 1, 1);
        pass.set_pipeline(&k.fill);
        pass.set_bind_group(0, &b.fill, &[]);
        pass.dispatch_workgroups(b.cells.div_ceil(64), 1, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wgsl_modules_and_struct_layout() {
        let main = shader(true);
        for source in [main.as_ref(), SOURCE, include_str!("../indirect.wgsl")] {
            let m = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
            for (_, s) in m.types.iter() {
                if let naga::TypeInner::Struct { members, span } = &s.inner {
                    match s.name.as_deref() {
                        Some("Lamp") => assert_eq!(*span as usize, size_of::<Lamp>()),
                        Some("Rig") => {
                            assert_eq!(members.last().unwrap().offset as usize, size_of::<Header>())
                        }
                        Some("Instances") => assert_eq!(*span as usize, size_of::<Instance>()),
                        _ => {}
                    }
                }
            }
        }
    }
}
