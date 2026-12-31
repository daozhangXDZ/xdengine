//! A fixed, world-space, cosine-convolved radiance field. The CPU export and
//! GPU buffer use the same integrator. Only the static boxes scatter sky light.
use super::*;
mod quadrature;
use quadrature::{Ray, rays};
use std::f32::consts::{PI, TAU};
use xd_scene::{Ibl, Point, ProbeGrid, Radiance};

const INVALID: u32 = 1 << 31;
const EPS: f32 = 0.00025;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Node {
    position: Point,
    // The lower 31 bits belong to the cell whose lower corner this node is.
    flags: u32,
    sh: [[f32; 4]; 18],
}

struct Wall {
    low: Vec3,
    high: Vec3,
    albedo: Vec3,
}
fn nearest(walls: &[Wall], p: Vec3, dir: Vec3) -> Option<(usize, Vec3, Vec3)> {
    let inv = Vec3::select(
        dir.abs().cmplt(Vec3::splat(1e-9)),
        Vec3::splat(1e9),
        dir.recip(),
    );
    let mut best = f32::INFINITY;
    let mut hit = None;
    for (id, b) in walls.iter().enumerate() {
        let a = (b.low - p) * inv;
        let z = (b.high - p) * inv;
        let near = a.min(z);
        let t = near.max_element();
        if t <= 0. || t >= best || t >= a.max(z).min_element() {
            continue;
        }
        let axis = if near.x == t {
            0
        } else if near.y == t {
            1
        } else {
            2
        };
        let mut n = Vec3::ZERO;
        n[axis] = -dir[axis].signum();
        hit = Some((id, p + t * dir, n));
        best = t;
    }
    hit
}

fn integrate(walls: &[Wall], rays: &[Ray], p: Vec3, grid: &ProbeGrid) -> [[f32; 4]; 18] {
    let mut sums = [Vec3::ZERO; 18];
    let count = grid.order.terms();
    for ray in rays {
        if let Some((id, q, n)) = nearest(walls, p, ray.dir) {
            if !grid.bounce {
                continue;
            }
            let axis = if n.x != 0. {
                0
            } else if n.y != 0. {
                1
            } else {
                2
            };
            let (d, incident) = ray.bounce[axis * 2 + usize::from(n[axis] < 0.)];
            if nearest(walls, q + n * EPS, d).is_some() {
                continue;
            }
            let light = walls[id].albedo * incident;
            for (row, k) in sums[..count].iter_mut().zip(&ray.basis) {
                *row += light * (*k);
            }
        } else {
            for (row, term) in sums[..count].iter_mut().zip(&ray.sky) {
                *row += *term;
            }
        }
    }
    sums.map(|v| (v / rays.len() as f32).extend(0.).into())
}

fn bake(grid: &ProbeGrid, ibl: &Ibl, scene: &Scene, model: &Model) -> Vec<Node> {
    let walls: Vec<_> = scene
        .blocks
        .iter()
        .map(|b| {
            let p = Vec3::from(b.center);
            let half = Vec3::from(b.half_size);
            Wall {
                low: p - half,
                high: p + half,
                albedo: Vec3::from(b.material.base_color) * (1. - b.material.metallic),
            }
        })
        .collect();
    let rays = rays(grid, ibl, model);
    let size = Vec3::from(grid.spacing);
    let mut nodes = Vec::new();
    let [nx, ny, nz] = grid.counts;
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let index = [x, y, z];
                let p = grid.position(index);
                // The outermost cells cover an extra half-spacing at the boundary.
                let low = p - size * Vec3::from(index.map(|i| if i == 0 { 0.5 } else { 0. }));
                let high = p + size
                    * Vec3::from(std::array::from_fn::<_, 3, _>(|a| {
                        if index[a] + 2 == grid.counts[a] {
                            1.5
                        } else {
                            1.
                        }
                    }));
                let mut flags = 0;
                for (id, b) in walls.iter().enumerate() {
                    if p.cmpge(b.low).all() && p.cmple(b.high).all() {
                        flags |= INVALID;
                    }
                    if high.cmpge(b.low).all() && low.cmple(b.high).all() {
                        flags |= 1 << id;
                    }
                }
                let sh = if flags & INVALID == 0 {
                    integrate(&walls, &rays, p, grid)
                } else {
                    [[0.; 4]; 18]
                };
                nodes.push(Node {
                    position: p.into(),
                    flags,
                    sh,
                });
            }
        }
    }
    nodes
}

/// Export the full CPU bake independent of transient page residency.
pub fn bake_probes(file: &SceneFile, model: &Model) -> Result<Value, String> {
    file.validate()?;
    file.validate_model(model)?;
    let ibl = file.render.ibl.as_ref().ok_or("bake requires IBL")?;
    let grid = ibl.probes.as_ref().ok_or("bake requires probes")?;
    if file.hdr_name().is_some() && model.panorama.is_none() {
        return Err("bake requires HDR pixels".into());
    }
    let data = bake(grid, ibl, &file.geometry, model);
    let terms = grid.order.terms();
    let basis = [
        "1",
        "x",
        "y",
        "z",
        "xy",
        "yz",
        "zx",
        "x*x-y*y",
        "3*z*z-1",
        "(35*z^4-30*z^2+3)/8",
        "xz*(7*z^2-3)",
        "yz*(7*z^2-3)",
        "(x^2-y^2)*(7*z^2-1)",
        "2xy*(7*z^2-1)",
        "xz*(x^2-3*y^2)",
        "yz*(3*x^2-y^2)",
        "x^4-6*x^2*y^2+y^4",
        "4xy*(x^2-y^2)",
    ];
    Ok(
        json!({"version":1,"scene":file.id,"grid":grid,"source":ibl.source,"rotation_deg":ibl.rotation_deg,
        "space":"world, linear sRGB E/pi at unit intensity","order":"x,y,z (z fastest)",
        "basis":&basis[..terms],
        "blocks":file.geometry.blocks,"nodes":data.iter().map(|n|json!({"position":n.position,
            "valid":n.flags&INVALID==0,"cell_blockers":n.flags&!INVALID,
            "sh":&n.sh.map(|[r,g,b,_]|[r,g,b])[..terms]})).collect::<Vec<_>>() }),
    )
}

pub(super) struct Atlas {
    pub buffer: w::Buffer,
    encoded: Vec<u8>,
    stride: usize,
    missing: u32,
    valid: usize,
    page_len: usize,
    page_writes: u64,
    walls: Vec<xd_scene::Block>,
}
impl Atlas {
    pub fn new(
        gpu: &Gpu,
        grid: &ProbeGrid,
        ibl: &Ibl,
        scene: &Scene,
        model: &Model,
    ) -> Result<Self, String> {
        let nodes = bake(grid, ibl, scene, model);
        let valid = nodes.iter().filter(|p| p.flags & INVALID == 0).count();
        let stride = 16 * (1 + grid.order.terms());
        let mut encoded = Vec::with_capacity(stride * nodes.len());
        for node in &nodes {
            encoded.extend_from_slice(&bytes_of(node)[..stride]);
        }
        let buffer = gpu
            .device
            .create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("World irradiance SH"),
                contents: &encoded,
                usage: w::BufferUsages::STORAGE | w::BufferUsages::COPY_DST,
            });
        let page_len = encoded.len() / grid.counts[0] as usize;
        let mut atlas = Self {
            buffer,
            encoded,
            stride,
            valid,
            missing: 0,
            page_len,
            page_writes: 0,
            walls: scene.blocks.clone(),
        };
        atlas.sync(&gpu.queue, grid.missing_mask()?);
        Ok(atlas)
    }
    fn sync(&mut self, queue: &w::Queue, mask: u32) {
        let mut changed = mask ^ self.missing;
        while changed != 0 {
            let x = changed.trailing_zeros();
            changed &= changed - 1;
            let base = self.page_len * x as usize;
            let src = &self.encoded[base..base + self.page_len];
            // Cell blockers still govern neighbouring pages after an eviction.
            let mut empty;
            let page = if mask & (1 << x) != 0 {
                empty = src.to_vec();
                for row in empty.chunks_exact_mut(self.stride) {
                    let flags = bytemuck::pod_read_unaligned::<u32>(&row[12..16]) | INVALID;
                    row[12..16].copy_from_slice(&flags.to_ne_bytes());
                    row[16..].fill(0);
                }
                &empty[..]
            } else {
                src
            };
            queue.write_buffer(&self.buffer, base as u64, page);
            self.page_writes += 1;
        }
        self.missing = mask;
    }
    pub fn prepare(
        &mut self,
        queue: &w::Queue,
        frame: &mut Frame,
        grid: &ProbeGrid,
        scene: &Scene,
        authored: &Scene,
    ) -> Result<(), String> {
        for geometry in [authored, scene] {
            grid.validate_snapshot(geometry)?;
            if geometry.blocks != self.walls {
                return Err("reload scene to change baked geometry".into());
            }
        }
        self.sync(queue, grid.missing_mask()?);
        frame.waves[0] = Vec3::from(grid.origin)
            .extend(f32::from(grid.enabled))
            .into();
        frame.waves[1] = Vec3::from(grid.spacing)
            .recip()
            .extend(f32::from(grid.visibility))
            .into();
        frame.waves[3] = [f32::from(grid.contact), self.walls.len() as f32, 0., 0.];
        frame.waves[2] = Vec3::from(grid.counts.map(|x| x as f32)).extend(0.).into();
        Ok(())
    }
    pub fn report(&self) -> Value {
        json!({"nodes":self.encoded.len()/self.stride,"valid":self.valid,"resident_bytes":self.buffer.size(),
            "page_bytes":self.page_len,"missing_mask":self.missing,
            "page_writes":self.page_writes,"terms":self.stride/16-1,"basis":"world_sh_e_over_pi"})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xd_scene::ProbeOrder;

    #[test]
    fn fourth_band_reconstructs_the_zonal_legendre_kernel() {
        for dir in [Vec3::X, Vec3::Z, Vec3::new(1., -2., 3.).normalize()] {
            let k = quadrature::basis(dir, 18);
            for n in [Vec3::Y, Vec3::Z, Vec3::new(-3., -5., 7.).normalize(), dir] {
                let mu = dir.dot(n);
                let p4 = (35. * mu.powi(4) - 30. * mu * mu + 3.) / 8.;
                let result: f32 = k[9..]
                    .iter()
                    .zip(quadrature::fourth(n))
                    .map(|(a, b)| a * b)
                    .sum();
                assert!((result + 0.375 * p4).abs() < 2e-6);
            }
        }
    }

    #[test]
    fn both_probe_layouts_have_the_expected_storage_stride() {
        assert_eq!(size_of::<Node>(), 304);
        assert_eq!(std::mem::offset_of!(Node, flags), 12);
        assert_eq!(std::mem::offset_of!(Node, sh), 16);
        for order in [ProbeOrder::Sh9, ProbeOrder::Sh18] {
            let source = ibl::shader(lights::shader(false), true, Some(order));
            let module = naga::front::wgsl::parse_str(&source).unwrap();
            let mut layout = naga::proc::Layouter::default();
            layout.update(module.to_ctx()).unwrap();
            let (id, ty) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("ProbeNode"))
                .unwrap();
            assert_eq!(layout[id].size as usize, 16 * (order.terms() + 1));
            let naga::TypeInner::Struct { members, .. } = &ty.inner else {
                unreachable!()
            };
            assert_eq!((members[1].offset, members[2].offset), (12, 16));
            if order == ProbeOrder::Sh18 {
                assert_eq!(members[3].offset, 160);
            }
        }
    }

    #[test]
    fn axis_hit_uses_nearest_surface_and_misses_parallel_segments() {
        let walls = [Wall {
            low: Vec3::ZERO,
            high: Vec3::new(0.002, 2., 2.),
            albedo: Vec3::ONE,
        }];
        let p = Vec3::new(-1., 1., 1.);
        assert_eq!(
            nearest(&walls, p, Vec3::X),
            Some((0, Vec3::new(0., 1., 1.), -Vec3::X))
        );
        assert!(nearest(&walls, p, Vec3::Y).is_none());
        assert!(nearest(&walls, p, -Vec3::X).is_none());
    }
}
