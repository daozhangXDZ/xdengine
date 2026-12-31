use super::*;

pub(super) struct Passes {
    pub ibl: Option<ibl::Maps>,
    pub probes: Option<probes::Atlas>,
    pub rig: Option<lights::Rig>,
    pub policy: xd_scene::PipelineOptions,
    pub timer: Option<timer::Timer>,
    pub blend: Option<w::RenderPipeline>,
    pub order: Vec<Transparent>,
    pub history: bool,
    pub environment: Option<w::RenderPipeline>,
    pub uniform: w::Buffer,
    pub opaque: w::RenderPipeline,
    pub display: w::RenderPipeline,
    pub shadow: w::TextureView,
    pub sampler: w::Sampler,
    pub layers: Layers,
    pub diffusion: Option<[w::RenderPipeline; 2]>,
    pub contours: Option<w::RenderPipeline>,
    pub lut: Option<w::Buffer>,
}
pub(super) struct Reflection {
    pub uniform: w::Buffer,
    pub bind: w::BindGroup,
    pub image: w::TextureView,
}
pub(super) struct Diffusion {
    pub scattered: w::TextureView,
    pub msaa: w::TextureView,
    pub temporary: w::TextureView,
    pub horizontal: w::BindGroup,
    pub vertical: w::BindGroup,
}
pub(super) struct Illustration {
    pub msaa: w::TextureView,
    pub normals: w::TextureView,
    pub surface: w::TextureView,
    pub bind: w::BindGroup,
}
pub(super) struct Targets {
    pub grid: Option<lights::Grid>,
    pub blend: Option<w::BindGroup>,
    pub history: Option<History>,
    pub environment: Option<w::BindGroup>,
    pub illustration: Option<Illustration>,
    pub depth: w::TextureView,
    pub color: w::TextureView,
    pub hdr: w::Texture,
    pub resolved: w::TextureView,
    pub display: w::BindGroup,
    pub opaque: w::BindGroup,
    pub mirror: Option<Reflection>,
    pub diffusion: Option<Diffusion>,
}
fn tex(binding: u32, view: &w::TextureView) -> w::BindGroupEntry<'_> {
    entry(binding, w::BindingResource::TextureView(view))
}
impl Targets {
    pub fn new(gpu: &Gpu, size: [u32; 2], p: &Passes) -> Result<Self, String> {
        gpu.check_extent(size[0], size[1])?;
        let d = &gpu.device;
        let ms = |format| {
            attachment(d, size, format, MSAA, w::TextureUsages::empty())
                .create_view(&Default::default())
        };
        let view = |size| {
            attachment(d, size, HDR, 1, w::TextureUsages::TEXTURE_BINDING)
                .create_view(&Default::default())
        };
        let hdr = attachment(
            d,
            size,
            HDR,
            1,
            w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_SRC,
        );
        let resolved = hdr.create_view(&Default::default());
        let group = |pipeline: &w::RenderPipeline, entries: &[w::BindGroupEntry<'_>]| {
            d.create_bind_group(&w::BindGroupDescriptor {
                label: Some("Forward attachments"),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            })
        };
        let display = group(
            &p.display,
            &[entry(0, p.uniform.as_entire_binding()), tex(3, &resolved)],
        );
        let grid = p
            .rig
            .as_ref()
            .map(|rig| rig.grid(d, size, p.policy, &p.uniform))
            .transpose()?;
        let bind = |pipeline: &w::RenderPipeline, uniform: &w::Buffer, mirror: &w::TextureView| {
            let mut bindings = vec![
                entry(0, uniform.as_entire_binding()),
                tex(1, &p.shadow),
                entry(2, w::BindingResource::Sampler(&p.sampler)),
                entry(4, p.layers.table.as_entire_binding()),
                tex(5, mirror),
                // The implicit layout retains override-guarded bindings.
                entry(
                    8,
                    p.lut
                        .as_ref()
                        .unwrap_or(&p.layers.table)
                        .as_entire_binding(),
                ),
            ];
            if let (Some(rig), Some(grid)) = (&p.rig, &grid) {
                bindings.extend([
                    entry(13, grid.data.as_entire_binding()),
                    entry(14, grid.indices.as_entire_binding()),
                    tex(15, &rig.atlas),
                ]);
            }
            if let Some(ibl) = &p.ibl {
                bindings.extend([
                    tex(16, &ibl.specular),
                    entry(17, w::BindingResource::Sampler(&ibl.sampler)),
                    entry(18, ibl.sh.as_entire_binding()),
                    tex(19, &ibl.cosine),
                ]);
            }
            if let Some(probes) = &p.probes {
                bindings.push(entry(20, probes.buffer.as_entire_binding()));
            }
            group(pipeline, &bindings)
        };
        // Keep read and write resources disjoint even when the reflected
        // view does not sample the mirror. WebGPU validates at bind time.
        let empty = view([1, 1]);
        let mirror = p.layers.plane.map(|_| {
            let uniform = d.create_buffer(&w::BufferDescriptor {
                label: Some("Mirror camera"),
                size: size_of::<Frame>() as u64,
                usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            Reflection {
                bind: bind(&p.opaque, &uniform, &empty),
                uniform,
                image: view(size),
            }
        });
        let blend = p
            .blend
            .as_ref()
            .map(|pipeline| bind(pipeline, &p.uniform, &empty));
        let opaque = bind(
            &p.opaque,
            &p.uniform,
            mirror.as_ref().map_or(&empty, |m| &m.image),
        );
        let color = if p.diffusion.is_some() {
            attachment(d, size, HDR, MSAA, w::TextureUsages::TEXTURE_BINDING)
                .create_view(&Default::default())
        } else {
            ms(HDR)
        };
        let diffusion = p.diffusion.as_ref().map(|[x, y]| {
            let scattered = view(size);
            let temporary = view(size);
            let axis = |pipeline: &w::RenderPipeline, input: &w::TextureView| {
                group(
                    pipeline,
                    &[
                        entry(0, p.uniform.as_entire_binding()),
                        entry(4, p.layers.table.as_entire_binding()),
                        tex(6, &color),
                        tex(7, input),
                    ],
                )
            };
            Diffusion {
                horizontal: axis(x, &scattered),
                vertical: axis(y, &temporary),
                scattered,
                temporary,
                msaa: ms(HDR),
            }
        });
        let environment = p.environment.as_ref().map(|pipeline| {
            if let Some(ibl) = &p.ibl {
                return group(
                    pipeline,
                    &[
                        entry(0, p.uniform.as_entire_binding()),
                        tex(16, &ibl.specular),
                        entry(17, w::BindingResource::Sampler(&ibl.sampler)),
                    ],
                );
            }
            group(
                pipeline,
                &[
                    entry(0, p.uniform.as_entire_binding()),
                    tex(1, &p.shadow),
                    entry(2, w::BindingResource::Sampler(&p.sampler)),
                ],
            )
        });
        let history = p.history.then(|| {
            let previous = || {
                attachment(
                    d,
                    size,
                    HDR,
                    1,
                    w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
                )
            };
            let flow = attachment(
                d,
                size,
                HDR,
                1,
                w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_SRC,
            );
            History {
                msaa: ms(HDR),
                guide: flow.create_view(&Default::default()),
                flow,
                last_guide: previous(),
                last_color: previous(),
            }
        });
        let illustration = p.contours.as_ref().map(|pipeline| {
            let surface = view(size);
            let normals = view(size);
            let mut bindings = vec![
                entry(0, p.uniform.as_entire_binding()),
                tex(3, &surface),
                tex(9, &normals),
            ];
            let (last_color, last_guide);
            if let Some(h) = &history {
                last_color = h.last_color.create_view(&Default::default());
                last_guide = h.last_guide.create_view(&Default::default());
                bindings.extend([
                    tex(10, &h.guide),
                    tex(11, &last_guide),
                    tex(12, &last_color),
                ]);
            }
            let bind = group(pipeline, &bindings);
            Illustration {
                msaa: ms(HDR),
                normals,
                surface,
                bind,
            }
        });
        Ok(Self {
            grid,
            blend,
            history,
            environment,
            illustration,
            depth: ms(DEPTH),
            color,
            hdr,
            resolved,
            display,
            opaque,
            mirror,
            diffusion,
        })
    }
}

pub(super) fn geometry(
    encoder: &mut w::CommandEncoder,
    p: &Passes,
    t: &Targets,
    batches: &[Batch],
    bg: w::Color,
    mirror: Option<&Reflection>,
) {
    let retain = p.policy.store == xd_scene::StorePolicy::Retain;
    let color = |input, output, clear| {
        let output: Option<&w::TextureView> = output;
        Some(w::RenderPassColorAttachment {
            view: input,
            depth_slice: None,
            resolve_target: output,
            ops: w::Operations {
                load: w::LoadOp::Clear(clear),
                store: if output.is_none() || retain {
                    w::StoreOp::Store
                } else {
                    w::StoreOp::Discard
                },
            },
        })
    };
    let dest = t
        .diffusion
        .is_none()
        .then_some(t.illustration.as_ref().map_or(&t.resolved, |i| &i.surface));
    let (label, bind, output) = match mirror {
        Some(m) => ("Mirror view", &m.bind, Some(&m.image)),
        None => ("Forward MSAA", &t.opaque, dest),
    };
    let targets = [
        color(&t.color, output, bg),
        t.diffusion
            .as_ref()
            .and_then(|s| color(&s.msaa, Some(&s.scattered), w::Color::TRANSPARENT))
            .or_else(|| {
                t.illustration
                    .as_ref()
                    .and_then(|i| color(&i.msaa, Some(&i.normals), w::Color::TRANSPARENT))
            }),
        t.history
            .as_ref()
            .and_then(|h| color(&h.msaa, Some(&h.guide), w::Color::TRANSPARENT)),
    ];
    let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
        label: Some(label),
        timestamp_writes: p
            .timer
            .as_ref()
            .filter(|_| mirror.is_none())
            .and_then(timer::Timer::writes),
        color_attachments: &targets
            [..1 + usize::from(targets[1].is_some()) + usize::from(targets[2].is_some())],
        depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
            view: &t.depth,
            depth_ops: Some(w::Operations {
                load: w::LoadOp::Clear(0.),
                store: if retain {
                    w::StoreOp::Store
                } else {
                    w::StoreOp::Discard
                },
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    if let (Some(pipe), Some(bind)) = (&p.environment, &t.environment) {
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
    pass.set_pipeline(&p.opaque);
    pass.set_bind_group(0, bind, &[]);
    for batch in batches {
        if !batch.blended {
            batch.draw(&mut pass, false, 0..batch.count);
        }
    }
    if let (Some(pipeline), Some(bind)) = (&p.blend, &t.blend) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        for item in &p.order {
            batches[item.batch].draw(&mut pass, false, item.instance..item.instance + 1);
        }
    }
}

pub(super) struct History {
    msaa: w::TextureView,
    flow: w::Texture,
    guide: w::TextureView,
    last_guide: w::Texture,
    last_color: w::Texture,
}
impl History {
    pub fn store(&self, encoder: &mut w::CommandEncoder, hdr: &w::Texture) {
        for (source, dest) in [(hdr, &self.last_color), (&self.flow, &self.last_guide)] {
            encoder.copy_texture_to_texture(
                source.as_image_copy(),
                dest.as_image_copy(),
                hdr.size(),
            );
        }
    }
}
pub(super) fn environment_pipeline(
    device: &w::Device,
    module: &w::ShaderModule,
    ibl: bool,
) -> w::RenderPipeline {
    device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some("Sky and ocean"),
        layout: None,
        vertex: w::VertexState {
            module,
            entry_point: Some("fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(w::FragmentState {
            module,
            entry_point: Some(if ibl { "panorama_sky" } else { "atmosphere" }),
            compilation_options: Default::default(),
            targets: &[Some(HDR.into())],
        }),
        primitive: Default::default(),
        depth_stencil: Some(w::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: false,
            depth_compare: w::CompareFunction::GreaterEqual,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: w::MultisampleState {
            count: MSAA,
            ..Default::default()
        },
        multiview: None,
        cache: None,
    })
}
