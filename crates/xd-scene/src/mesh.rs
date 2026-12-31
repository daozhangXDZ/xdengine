use crate::{Material, Point};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub struct Vertex {
    pub position: Point,
    pub normal: Point,
    pub uv: [f32; 2],
    pub tangent: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bounds: Bounds,
}

impl Mesh {
    pub fn new(mut vertices: Vec<Vertex>, indices: Vec<u32>) -> Result<Self, String> {
        if indices.is_empty()
            || !indices.len().is_multiple_of(3)
            || indices.iter().any(|&i| i as usize >= vertices.len())
        {
            return Err("triangle index out of bounds or incomplete triangle".into());
        }
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for v in &vertices {
            if bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(v))
                .iter()
                .any(|x| !x.is_finite())
            {
                return Err("non-finite vertex attribute".into());
            }
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        // Generate smooth normals where absent. Degenerate faces contribute zero.
        let mut normals = vec![Vec3::ZERO; vertices.len()];
        for face in indices.chunks_exact(3) {
            let p = |i: usize| Vec3::from(vertices[face[i] as usize].position);
            let n = (p(1) - p(0)).cross(p(2) - p(0));
            for &i in face {
                normals[i as usize] += n;
            }
        }
        for (v, n) in vertices.iter_mut().zip(normals) {
            v.normal = Vec3::from(v.normal)
                .try_normalize()
                .or_else(|| n.try_normalize())
                .unwrap_or(Vec3::Y)
                .into();
        }
        Ok(Self {
            vertices,
            indices,
            bounds: Bounds {
                min: min.into(),
                max: max.into(),
            },
        })
    }

    pub fn cube() -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for normal in [
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            Vec3::NEG_X,
            Vec3::NEG_Y,
            Vec3::NEG_Z,
        ] {
            let u = if normal.y == 0. {
                Vec3::Y.cross(normal)
            } else {
                Vec3::X
            };
            let v = normal.cross(u);
            let start = vertices.len() as u32;
            for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                vertices.push(Vertex {
                    position: (normal + u * x + v * y).into(),
                    normal: normal.into(),
                    uv: [x * 0.5 + 0.5, 0.5 - y * 0.5],
                    tangent: u.extend(-1.).into(),
                });
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| i + start));
        }
        Self::new(vertices, indices).unwrap()
    }
    pub fn sphere() -> Self {
        const ROWS: u32 = 32;
        const COLS: u32 = 64;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for row in 0..=ROWS {
            let v = row as f32 / ROWS as f32;
            let (r, y) = (v * std::f32::consts::PI).sin_cos();
            for col in 0..=COLS {
                let u = col as f32 / COLS as f32;
                let (s, c) = (u * std::f32::consts::TAU).sin_cos();
                let p = [r * c, y, r * s];
                vertices.push(Vertex {
                    position: p,
                    normal: p,
                    uv: [u, v],
                    tangent: [-s, 0., c, 1.],
                });
                if row == ROWS || col == COLS {
                    continue;
                }
                let a = row * (COLS + 1) + col;
                let b = a + COLS + 1;
                if row > 0 {
                    indices.extend([a, a + 1, b]);
                }
                if row + 1 < ROWS {
                    indices.extend([a + 1, b + 1, b]);
                }
            }
        }
        Self::new(vertices, indices).unwrap()
    }
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Address {
    Clamp,
    Mirror,
    #[default]
    Repeat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Sampling {
    pub wrap: [Address; 2],
    pub nearest_mag: bool,
    pub nearest_min: bool,
    pub nearest_mip: bool,
    pub no_mips: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Alpha {
    Opaque,
    /// Texture threshold after accounting for the material alpha factor.
    Mask(f32),
    Blend(f32),
}
pub struct Primitive {
    pub alpha: Alpha,
    pub samplers: [Sampling; 3],
    pub material_name: Option<String>,
    pub has_uv: bool,
    pub mesh: Mesh,
    pub material: Material,
    pub transforms: Vec<Mat4>,
    /// Base color, metallic-roughness, tangent-space normal.
    pub textures: [Option<usize>; 3],
    pub unlit: bool,
    pub normal_scale: f32,
    pub double_sided: bool,
}

#[derive(Default)]
pub struct Model {
    /// Optional decoded scene radiance, independent of mesh primitives.
    pub panorama: Option<crate::Panorama>,
    pub primitives: Vec<Primitive>,
    pub images: Vec<Image>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outward_triangles() {
        for m in [Mesh::cube(), Mesh::sphere()] {
            for tri in m.indices.chunks_exact(3) {
                let p = |i: usize| Vec3::from(m.vertices[tri[i] as usize].position);
                assert!((p(1) - p(0)).cross(p(2) - p(0)).dot(p(0)) > 0.);
            }
        }
    }
}
