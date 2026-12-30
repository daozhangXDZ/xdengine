//! Authoring controls for the procedural walk. Indices refer to the unexpanded scene.
use crate::Scene;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    /// Walk along +X on this block's upper face, centred about its midpoint.
    pub deck: usize,
    /// Thin upright block split in Y and Z if the ball exceeds the impulse threshold.
    pub breakable: usize,
    #[schemars(range(min = 36, max = 90))]
    pub step_ticks: u32,
    /// Distance travelled per step in metres.
    #[schemars(range(min = 0.35, max = 0.6))]
    pub stride_m: f32,
    /// Normal impulse in newton seconds.
    #[schemars(range(min = 0.01, max = 1000.))]
    pub fracture_impulse: f32,
    /// Maximum simultaneous impact particles, zero disables their allocation.
    #[schemars(range(max = 96))]
    pub particles: usize,
    pub seed: u32,
    pub cloth: bool,
    /// Headwind speed relative to the deck.
    #[schemars(range(min = 0., max = 16.))]
    pub wind_mps: f32,
}

impl Motion {
    /// Fixed slots in each physics snapshot, including dormant effects.
    /// The rig has 58 shapes, the scarf has 12 segments, and the panel has 6 shards.
    pub fn extra_instances(self) -> usize {
        58 + 12 + 6 + self.particles
    }

    pub fn validate(&self, scene: &Scene) -> Result<(), String> {
        if scene.spheres.len() != 1 || !(0.04..=0.35).contains(&scene.spheres[0].radius) {
            return Err("/motion: expected one ball with radius 0.04..0.35 m".into());
        }
        // Reserve room under the shared 4096-instance cap for the rig and effects.
        if scene.blocks.len() > 4096 - 256 {
            return Err("/motion: at most 3840 authored blocks".into());
        }
        if !(36..=90).contains(&self.step_ticks) {
            return Err("/motion/step_ticks: expected 36..90".into());
        }
        if !(0.35..=0.6).contains(&self.stride_m) {
            return Err("/motion/stride_m: expected 0.35..0.6 m".into());
        }
        if !(0.01..=1000.).contains(&self.fracture_impulse) {
            return Err("/motion/fracture_impulse: expected 0.01..1000 N s".into());
        }
        if self.particles > 96 {
            return Err("/motion/particles: expected 0..96".into());
        }
        if !(0.0..=16.0).contains(&self.wind_mps) {
            return Err("/motion/wind_mps: expected 0..16 m/s".into());
        }
        if !scene
            .blocks
            .get(self.deck)
            .is_some_and(|b| b.half_size[0] >= 4. * self.stride_m + 0.25 && b.half_size[2] >= 0.28)
        {
            return Err("/motion/deck: expected a block wide enough for eight steps".into());
        }
        if self.breakable == self.deck
            || !scene.blocks.get(self.breakable).is_some_and(|b| {
                let [x, y, z] = b.half_size;
                (0.01..=0.2).contains(&x) && (0.05..=1.).contains(&y) && (0.06..=1.).contains(&z)
            })
        {
            return Err("/motion/breakable: expected a separate upright panel".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Path, SceneFile};

    #[test]
    fn validate_rejects_incompatible_motion_and_invalid_controls() {
        let scene = SceneFile::parse(include_str!("../../../web/scenes/crossing.json")).unwrap();
        let invalid = |edit: fn(&mut SceneFile)| {
            let mut copy = scene.clone();
            edit(&mut copy);
            assert!(copy.validate().unwrap_err().contains("/motion"));
        };
        invalid(|s| s.physics = false);
        invalid(|s| s.render.path = Path::Reference);
        invalid(|s| s.motion.as_mut().unwrap().breakable = 0);
        invalid(|s| s.motion.as_mut().unwrap().deck = usize::MAX);
        invalid(|s| s.motion.as_mut().unwrap().particles = 97);
        invalid(|s| s.motion.as_mut().unwrap().step_ticks = 0);
        invalid(|s| s.motion.as_mut().unwrap().wind_mps = f32::NAN);
        invalid(|s| s.motion.as_mut().unwrap().stride_m = 1.);
        invalid(|s| s.motion.as_mut().unwrap().fracture_impulse = -0.5);
        invalid(|s| {
            s.finishes.push(crate::Finish {
                name: "mirror".into(),
                mirror: 1.,
                ..Default::default()
            });
            s.geometry.blocks[1].material.finish = Some(0);
        });
        assert!(crate::studio().sphere_rotations.is_empty());
    }
}
