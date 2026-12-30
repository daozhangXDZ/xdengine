//! Optional native benchmark instrumentation. A pass owns its pair until the
//! whole interval has completed. Do not reuse or resolve counters mid-frame.
use super::*;

const MAX_FRAMES: u32 = 11000;
const PER_PAGE: u32 = 1024;
pub(super) struct Timer {
    pages: Vec<w::QuerySet>,
    count: u32,
}

impl Timer {
    pub fn new(d: &w::Device) -> Option<Self> {
        if !d.features().contains(w::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let pages = (0..MAX_FRAMES.div_ceil(PER_PAGE))
            .map(|_| {
                d.create_query_set(&w::QuerySetDescriptor {
                    label: Some("Main pass timestamp pairs"),
                    ty: w::QueryType::Timestamp,
                    count: 2 * PER_PAGE,
                })
            })
            .collect();
        Some(Self { pages, count: 0 })
    }

    pub fn writes(&self) -> Option<w::RenderPassTimestampWrites<'_>> {
        let first = 2 * (self.count % PER_PAGE);
        Some(w::RenderPassTimestampWrites {
            query_set: self.pages.get((self.count / PER_PAGE) as usize)?,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        })
    }

    pub fn finish(&mut self) {
        self.count = self.count.saturating_add(1);
    }

    pub fn resolve(&self, gpu: &Gpu) -> Option<w::Buffer> {
        if self.count == 0 || self.count > MAX_FRAMES {
            return None;
        }
        let size = u64::from(self.count) * 16;
        let alloc = |usage| {
            gpu.device.create_buffer(&w::BufferDescriptor {
                label: Some("Benchmark timestamps"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let resolve = alloc(w::BufferUsages::QUERY_RESOLVE | w::BufferUsages::COPY_SRC);
        let samples = alloc(w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for (i, page) in self.pages.iter().enumerate() {
            let start = i as u32 * PER_PAGE;
            if start >= self.count {
                break;
            }
            encoder.resolve_query_set(
                page,
                0..2 * (self.count - start).min(PER_PAGE),
                &resolve,
                u64::from(start) * 16,
            );
        }
        encoder.copy_buffer_to_buffer(&resolve, 0, &samples, 0, size);
        gpu.queue.submit([encoder.finish()]);
        Some(samples)
    }
}
