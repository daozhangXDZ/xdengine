use super::*;
use xd_scene::{PipelineOptions, Submission};
pub(super) struct Stream {
    pub instances: w::Buffer,
    pub args: w::Buffer,
    select: w::BindGroup,
    gather: w::BindGroup,
}
pub(super) struct Indirect {
    select: w::ComputePipeline,
    gather: w::ComputePipeline,
    pub bytes: u64,
}
impl Indirect {
    pub fn create(
        gpu: &Gpu,
        batches: &mut [Batch],
        options: PipelineOptions,
    ) -> (Option<Self>, Option<&'static str>) {
        if options.submission == Submission::Direct {
            return (None, None);
        }
        let required = w::DownlevelFlags::INDIRECT_EXECUTION | w::DownlevelFlags::COMPUTE_SHADERS;
        if !gpu
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(required)
        {
            return (None, Some("indirect unsupported"));
        }
        if batches.iter().any(|b| b.blended) {
            return (None, Some("transparent sorting"));
        }
        if batches.iter().map(|b| b.count).sum::<u32>() > options.indirect_capacity {
            return (None, Some("capacity"));
        }
        let d = &gpu.device;
        let module = d.create_shader_module(w::include_wgsl!("../indirect.wgsl"));
        let pipeline = |name| {
            d.create_compute_pipeline(&w::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let select = pipeline("select_instances");
        let gather = pipeline("gather");
        let mut bytes = 0;
        for b in batches {
            let mut alloc = |size, extra| {
                bytes += size;
                d.create_buffer(&w::BufferDescriptor {
                    label: Some("Indirect stream"),
                    size,
                    usage: w::BufferUsages::STORAGE | extra,
                    mapped_at_creation: false,
                })
            };
            let visible = alloc(4 * u64::from(b.count), w::BufferUsages::empty());
            let args = alloc(20, w::BufferUsages::INDIRECT);
            let instances = alloc(b.instances.size(), w::BufferUsages::VERTEX);
            let settings = d.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("Batch selection"),
                contents: cast_slice(&[b.indices, b.count, u32::from(options.hide_instances), 0]),
                usage: w::BufferUsages::UNIFORM,
            });
            bytes += 16;
            let group = |pipeline: &w::ComputePipeline, entries: &[w::BindGroupEntry<'_>]| {
                d.create_bind_group(&w::BindGroupDescriptor {
                    label: Some("Batch resources"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries,
                })
            };
            let a = group(
                &select,
                &[
                    entry(0, settings.as_entire_binding()),
                    entry(1, visible.as_entire_binding()),
                    entry(2, args.as_entire_binding()),
                ],
            );
            let bgroup = group(
                &gather,
                &[
                    entry(1, visible.as_entire_binding()),
                    entry(2, args.as_entire_binding()),
                    entry(3, b.instances.as_entire_binding()),
                    entry(4, instances.as_entire_binding()),
                ],
            );
            b.stream = Some(Stream {
                instances,
                args,
                select: a,
                gather: bgroup,
            });
        }
        (
            Some(Self {
                select,
                gather,
                bytes,
            }),
            None,
        )
    }
    pub fn encode(&self, encoder: &mut w::CommandEncoder, batches: &[Batch]) {
        let mut pass = encoder.begin_compute_pass(&w::ComputePassDescriptor {
            label: Some("GPU instance selection"),
            timestamp_writes: None,
        });
        for (pipe, second) in [(&self.select, false), (&self.gather, true)] {
            pass.set_pipeline(pipe);
            for b in batches {
                let stream = b.stream.as_ref().unwrap();
                pass.set_bind_group(
                    0,
                    if second {
                        &stream.gather
                    } else {
                        &stream.select
                    },
                    &[],
                );
                pass.dispatch_workgroups(b.count.div_ceil(64).max(1), 1, 1);
            }
        }
    }
}
