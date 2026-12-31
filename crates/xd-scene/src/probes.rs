//! World-space diffuse grid. X slices are the independently addressable pages.
use crate::{Point, Scene, SceneFile, Vec3};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProbeOrder {
    #[default]
    Sh9,
    Sh18,
}
impl ProbeOrder {
    pub fn terms(self) -> usize {
        match self {
            Self::Sh9 => 9,
            Self::Sh18 => 18,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProbeGrid {
    pub origin: Point,
    pub spacing: Point,
    pub counts: [u32; 3],
    #[schemars(range(min = 128, max = 4096))]
    pub samples: u32,
    #[serde(default)]
    pub order: ProbeOrder,
    pub bounce: bool,
    pub enabled: bool,
    pub visibility: bool,
    #[serde(default)]
    pub contact: bool,
    #[serde(default)]
    #[schemars(length(max = 16))]
    pub missing_pages: Vec<u32>,
}

impl ProbeGrid {
    pub(crate) fn validate(&self, file: &SceneFile) -> Result<(), String> {
        let bad = |why: &str| format!("/render/ibl/probes: {why}");
        let blocks = file.geometry.blocks.len();
        self.validate_snapshot(&file.geometry)?;
        if file.model.is_some() || file.motion.is_some() || blocks > 31 {
            return Err(bad(
                "expected at most 31 static blocks, no GLB or articulated motion",
            ));
        }
        if !self.counts.iter().all(|v| (2..=16).contains(v))
            || !self.spacing.iter().all(|v| (0.02..=100.).contains(v))
            || !self.origin.iter().all(|v| (-1000.0..=1000.).contains(v))
        {
            return Err(bad(
                "expected 2..16 nodes per axis, spacing 0.02..100 m and origin within ±1000 m",
            ));
        }
        let count = self.counts.iter().product::<u32>();
        if !(128..=4096).contains(&self.samples)
            || !self.samples.is_power_of_two()
            || count * self.samples > 2_097_152
            || count * self.samples * (blocks as u32) > 16_777_216
        {
            return Err(bad(
                "use 128..4096 power-of-two samples, at most 2^21 directions and 2^24 primary box tests",
            ));
        }
        self.missing_mask()?;
        Ok(())
    }

    /// Renderer snapshots may include runtime-only transforms skipped by serde.
    pub fn validate_snapshot(&self, scene: &Scene) -> Result<(), String> {
        if scene
            .block_rotations
            .iter()
            .any(|q| *q != [0., 0., 0., 1.] && *q != [0., 0., 0., -1.])
        {
            return Err("/render/ibl/probes: only static axis-aligned blocks are supported".into());
        }
        if self.contact
            && (scene.spheres.len() > 4 || scene.sphere_scales.iter().any(|s| *s != [1.; 3]))
        {
            return Err("/render/ibl/probes: contact supports up to four unscaled spheres".into());
        }
        Ok(())
    }

    pub fn missing_mask(&self) -> Result<u32, String> {
        let mut mask = 0;
        for &x in &self.missing_pages {
            if x >= self.counts[0].min(16) || mask & (1u32 << x) != 0 {
                return Err(
                    "/render/ibl/probes: missing_pages must contain unique in-range X indices"
                        .into(),
                );
            }
            mask |= 1u32 << x;
        }
        Ok(mask)
    }

    /// Runtime edits leave ray directions, walls and the coefficient lattice intact.
    pub(crate) fn same_bake(&self, other: &Self) -> bool {
        self.origin == other.origin
            && self.spacing == other.spacing
            && self.counts == other.counts
            && self.order == other.order
            && self.samples == other.samples
            && self.bounce == other.bounce
    }
    pub fn position(&self, index: [u32; 3]) -> Vec3 {
        Vec3::from(self.origin) + Vec3::from(self.spacing) * Vec3::from(index.map(|v| v as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn malformed_grids_are_rejected_before_any_bake_or_allocation() {
        let file = SceneFile::parse(include_str!("../../../web/scenes/atrium.json")).unwrap();
        let value = serde_json::to_value(&file).unwrap();
        for (path, bad) in [
            ("/launch_velocity", json!([52, 0, 0])),
            ("/physics", json!(false)),
            ("/render/ibl/local_hits", json!(true)),
            ("/render/ibl/probes/counts", json!([17, 1, 0])),
            ("/render/ibl/probes/order", json!("invalid")),
            ("/render/ibl/probes/spacing", json!([0, 1, 1])),
            ("/render/ibl/probes/missing_pages", json!([0, 0])),
            ("/render/ibl/probes/missing_pages", json!([16])),
            ("/render/ibl/probes/samples", json!(4096)),
            ("/render/ibl/probes/samples", json!(257)),
            ("/render/ibl/probes/origin", json!([0, 0, 1001])),
        ] {
            let mut invalid = value.clone();
            *invalid.pointer_mut(path).unwrap() = bad;
            assert!(SceneFile::parse(&invalid.to_string()).is_err(), "{path}");
        }
        let mut altered = file.clone();
        altered.geometry.blocks.push(file.geometry.blocks[0]);
        assert!(altered.validate().is_err());
        let mut rotated = file.clone();
        rotated.geometry.block_rotations.push([0., 1., 0., 0.]);
        assert!(rotated.validate().is_err());
        rotated.geometry.block_rotations.clear();
        rotated.geometry.sphere_scales.push([1., 2., 1.]);
        assert!(rotated.validate().is_err());
        let mut without = file;
        without.render.ibl.as_mut().unwrap().probes = None;
        without.render.channel = crate::Channel::ProbeWeight;
        assert!(without.validate().is_err());
    }
}
