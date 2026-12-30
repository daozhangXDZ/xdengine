//! Explicit offline check. The runtime never waits on the list buffer.
use super::{Gpu, Result, Session, Value, json};
use xd_scene::{Mat4, SceneFile, Vec3};

/// Independent CPU reference: tangent lines of a sphere in camera space.
/// The GPU uses an enclosing cube. Extra candidates are legal.
fn expected(f: &SceneFile, mut visit: impl FnMut(usize, u32)) {
    let r = &f.render;
    let p = r.pipeline;
    let [nx, ny, nz] = p.grid([r.width, r.height]);
    let c = f.camera;
    let eye = c.eye();
    let view = Mat4::look_at_rh(eye, c.target.into(), Vec3::Y);
    let fy = 0.5 * f64::from(r.height) / (f64::from(c.fov_y_degrees) * 0.5).to_radians().tan();
    let shift = f64::from(r.eye_offset_m);
    let layer = |z: f64| {
        (((z / 0.03).max(1.).ln() * f64::from(nz) / (f64::from(p.cluster_far_m) / 0.03).ln())
            as u32)
            .min(nz - 1)
    };
    for (id, light) in f.lighting.local.iter().enumerate() {
        if light.candela == 0. {
            continue;
        }
        let center = view.transform_point3(Vec3::from(light.position));
        let z = -f64::from(center.z);
        let radius = f64::from(light.range_m);
        if z + radius < 0.03 {
            continue;
        }
        let span = |a: f64, offset: f64, extent: u32, tiles: u32| {
            if z <= radius {
                return Some(0..=tiles - 1);
            }
            let denominator = z * z - radius * radius;
            let mid = 0.5 * f64::from(extent) + fy * (a * z / denominator + offset);
            let d = fy * radius * (a * a + denominator).sqrt() / denominator;
            let tile = |k: f64| ((k / f64::from(p.tile)) as u32).min(tiles - 1);
            (mid + d >= 0. && mid - d <= f64::from(extent)).then(|| tile(mid - d)..=tile(mid + d))
        };
        let Some(xs) = span(
            f64::from(center.x) - shift,
            shift / f64::from(c.distance),
            r.width,
            nx,
        ) else {
            continue;
        };
        let Some(ys) = span(-f64::from(center.y), 0., r.height, ny) else {
            continue;
        };
        for k in layer(z - radius)..=layer(z + radius) {
            for j in ys.clone() {
                for i in xs.clone() {
                    visit((i + nx * (j + ny * k)) as usize, id as u32)
                }
            }
        }
    }
}
pub fn check(gpu: &Gpu, session: &Session) -> Result<Value> {
    let Some(src) = session.list_buffer() else {
        return Err("--audit on requires tiled or clustered lighting".into());
    };
    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Offline light lists"),
        size: src.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(src, 0, &staging, 0, src.size());
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device.poll(wgpu::PollType::Wait)?;
    rx.recv()??;
    let bytes = staging.slice(..).get_mapped_range();
    let file = session.file();
    let capacity = file.render.pipeline.capacity as usize;
    let stride = (capacity + 1) * 4;
    let n = bytes.len() / stride;
    let get = |cell: usize, i: usize| {
        let start = cell * stride + 4 * i;
        u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()) as usize
    };
    let mut counts = Vec::with_capacity(n);
    let mut overflow = 0;
    let lights = file.lighting.local.len();
    for c in 0..n {
        let count = get(c, 0);
        counts.push(count);
        if count > lights {
            return Err("invalid GPU light count".into());
        }
        if count > capacity {
            overflow += 1
        }
        for i in 1..=count.min(capacity) {
            if get(c, i) >= lights || (i > 1 && get(c, i - 1) >= get(c, i)) {
                return Err("invalid or unsorted GPU light index".into());
            }
        }
    }
    let (mut compared, mut missing, mut fallback) = (0u64, 0u64, 0u64);
    // IDs arrive in ascending order, one cursor per cell is sufficient.
    let mut cursor = vec![1u8; n];
    expected(file, |c, k| {
        if counts[c] > capacity {
            fallback += 1;
            return;
        }
        compared += 1;
        let mut at = usize::from(cursor[c]);
        while at <= counts[c] && get(c, at) < k as usize {
            at += 1;
        }
        cursor[c] = at as u8;
        if at > counts[c] || get(c, at) != k as usize {
            missing += 1
        }
    });
    let listed = counts.iter().filter(|&&v| v <= capacity).sum::<usize>() as u64;
    let extra = listed - (compared - missing);
    counts.sort_unstable();
    Ok(
        json!({"cells":n,"capacity":capacity,"p50":counts[n/2],"p95":counts[(n-1)*95/100],"max":counts[n-1],
        "overflow_cells":overflow,"listed":listed,"extra":extra,"compared":compared,"fallback_pairs":fallback,"missing":missing}),
    )
}
