//! Mutually exclusive forward shading policies. No dormant parameters.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Cel,
    Gooch,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "model", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shading {
    Standard {},
    Ggx {
        multiple_scattering: bool,
        /// Unit radiance from all directions, excluding the sun and occlusion (beauty only).
        furnace: bool,
    },
    Illustration {
        tone: Tone,
        #[schemars(range(min = 2, max = 8))]
        bands: u8,
        /// Contour sampling radius in render pixels. Zero disables ink.
        #[schemars(range(min = 0., max = 4.))]
        ink_width: f32,
        #[schemars(range(min = 0., max = 1.))]
        hatch: f32,
        /// Cycles per object-space unit.
        #[schemars(range(min = 1., max = 512.))]
        hatch_scale: f32,
        #[schemars(inner(range(min = 0., max = 1.)))]
        cool: Point,
        #[schemars(inner(range(min = 0., max = 1.)))]
        warm: Point,
        #[schemars(inner(range(min = 0., max = 1.)))]
        ink: Point,
    },
}
impl Default for Shading {
    fn default() -> Self {
        Self::Standard {}
    }
}
impl Shading {
    pub(crate) fn validate(self) -> Result<(), String> {
        if let Self::Illustration {
            bands,
            ink_width,
            hatch,
            hatch_scale,
            cool,
            warm,
            ink,
            ..
        } = self
        {
            for (name, ok) in [
                ("bands", (2..=8).contains(&bands)),
                ("ink_width", (0.0..=4.0).contains(&ink_width)),
                ("hatch", (0.0..=1.0).contains(&hatch)),
                ("hatch_scale", (1.0..=512.0).contains(&hatch_scale)),
                ("cool", valid_color(cool)),
                ("warm", valid_color(warm)),
                ("ink", valid_color(ink)),
            ] {
                if !ok {
                    return Err(format!("/render/shading/{name}: outside supported range"));
                }
            }
        }
        Ok(())
    }
}
