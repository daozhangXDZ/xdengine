//! Render-independent scene data. Metres, right-handed, Y up, linear sRGB.
mod pipeline;
pub use pipeline::*;
mod probes;
pub use probes::{ProbeGrid, ProbeOrder};
mod ibl;
pub use ibl::*;
mod environment;
pub use environment::Environment;
mod config;
mod optics;
pub use optics::*;
mod motion;
pub use motion::Motion;
mod shading;
pub use shading::*;
mod finish;
pub use finish::*;
mod import;
mod mesh;
pub use config::*;
pub use glam::{Mat4, Quat, Vec3};
pub use import::{MAX_GLB_BYTES, load_glb};
pub use mesh::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
pub type Point = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub base_color: [f32; 3],
    #[schemars(range(min = 0., max = 1.))]
    pub roughness: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub metallic: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<usize>,
}

impl Material {
    pub const fn new(base_color: [f32; 3], roughness: f32, metallic: f32) -> Self {
        Self {
            base_color,
            roughness,
            metallic,
            finish: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sphere {
    pub center: Point,
    #[schemars(range(min = 0.001, max = 1000.0))]
    pub radius: f32,
    pub material: Material,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub center: Point,
    pub half_size: Point,
    pub material: Material,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub spheres: Vec<Sphere>,
    pub blocks: Vec<Block>,
    /// Runtime snapshot only. Missing entries have unit scale and identity XYZW rotation.
    #[serde(skip)]
    pub sphere_scales: Vec<Point>,
    #[serde(skip)]
    pub sphere_rotations: Vec<[f32; 4]>,
    #[serde(skip)]
    pub block_rotations: Vec<[f32; 4]>,
    /// Reused block slots get a new generation to invalidate stale motion vectors.
    #[serde(skip)]
    pub block_generations: Vec<u32>,
}

/// Material and contact-shadow fixture. All boxes also act as static colliders.
pub fn studio() -> Scene {
    serde_json::from_str::<SceneFile>(include_str!("../../../web/scenes/studio.json"))
        .expect("checked studio fixture")
        .geometry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spheres_rest_on_geometry_without_interpenetrating() {
        let scene = studio();
        for s in scene.spheres {
            let mut gap = f32::INFINITY;
            for b in &scene.blocks {
                let dist_sq = (0..3)
                    .map(|i| {
                        ((s.center[i] - b.center[i]).abs() - b.half_size[i])
                            .max(0.)
                            .powi(2)
                    })
                    .sum::<f32>();
                gap = gap.min(dist_sq.sqrt() - s.radius);
            }
            assert!(gap.abs() < 1e-5, "{s:?} gap={gap}");
        }
    }
}
