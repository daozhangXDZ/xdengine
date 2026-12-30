//! Portable Forward policy. Lights use metres, linear RGB and axial candela.
use super::*;
use std::collections::HashSet;

macro_rules! option_enum {
    ($name:ident, $default:ident, $($choice:ident),+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all="snake_case")]
        pub enum $name { #[default] $default, $($choice),+ }
    }
}
option_enum!(Schedule, Fixed, Graph);
option_enum!(StorePolicy, Discard, Retain);
option_enum!(Submission, Direct, Indirect);
option_enum!(LightMode, All, Tiled, Clustered);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct PipelineOptions {
    pub schedule: Schedule,
    pub store: StorePolicy,
    pub submission: Submission,
    pub lights: LightMode,
    #[schemars(range(min = 8, max = 32))]
    pub tile: u32,
    #[schemars(range(min = 1, max = 32))]
    pub slices: u32,
    #[schemars(range(min = 1, max = 128))]
    pub capacity: u32,
    #[schemars(range(min = 1., max = 10000.))]
    pub cluster_far_m: f32,
    #[schemars(range(max = 65536))]
    pub indirect_capacity: u32,
    /// All-hidden control for testing zero-count submission.
    pub hide_instances: bool,
    pub local_shadows: bool,
    pub cache_shadows: bool,
    #[schemars(range(min = 0., max = 10.))]
    pub ambient_scale: f32,
}
impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            schedule: Schedule::Fixed,
            store: StorePolicy::Discard,
            submission: Submission::Direct,
            lights: LightMode::All,
            tile: 16,
            slices: 12,
            capacity: 32,
            cluster_far_m: 100.,
            indirect_capacity: 65536,
            hide_instances: false,
            local_shadows: true,
            cache_shadows: true,
            ambient_scale: 1.,
        }
    }
}
impl PipelineOptions {
    pub fn grid(self, [w, h]: [u32; 2]) -> [u32; 3] {
        [
            w.div_ceil(self.tile),
            h.div_ceil(self.tile),
            if self.lights == LightMode::Clustered {
                self.slices
            } else {
                1
            },
        ]
    }
    pub fn list_bytes(self, size: [u32; 2]) -> u64 {
        if self.lights == LightMode::All {
            return 0;
        }
        self.grid(size).into_iter().map(u64::from).product::<u64>()
            * 4
            * (u64::from(self.capacity) + 1)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cone {
    pub direction: Point,
    #[schemars(range(min = 0., max = 85.))]
    pub inner_deg: f32,
    #[schemars(range(min = 0.5, max = 85.))]
    pub outer_deg: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocalLight {
    pub id: String,
    pub position: Point,
    pub color: Point,
    #[schemars(range(min = 0., max = 1000000.))]
    pub candela: f32,
    #[schemars(range(min = 0.1, max = 10000.))]
    pub range_m: f32,
    #[serde(default)]
    pub spot: Option<Cone>,
    #[serde(default)]
    pub shadow: bool,
}
impl SceneFile {
    pub(crate) fn validate_pipeline(&self) -> Result<(), String> {
        let r = &self.render;
        let p = r.pipeline;
        let lights = &self.lighting.local;
        if !matches!(p.tile, 8 | 16 | 32)
            || !(1..=32).contains(&p.slices)
            || !(1..=128).contains(&p.capacity)
            || !(1.0..=10000.).contains(&p.cluster_far_m)
            || p.indirect_capacity > 65536
            || !(0.0..=10.).contains(&p.ambient_scale)
        {
            return Err(
                "/render/pipeline: invalid tile, slice, capacity, far plane or ambient scale"
                    .into(),
            );
        }
        if r.path == Path::Reference && (p != PipelineOptions::default() || !lights.is_empty()) {
            return Err("/render/pipeline: settings and local lights require Forward".into());
        }
        if p.list_bytes([r.width, r.height]) > 64 * 1024 * 1024 {
            return Err("/render/pipeline: light lists exceed 64 MiB, increase tile or reduce capacity/slices".into());
        }
        if (!lights.is_empty() || p.lights != LightMode::All || p.ambient_scale != 1.)
            && (r.shading != Shading::default()
                || !self.finishes.is_empty()
                || r.environment.is_some())
        {
            return Err(
                "/lighting/local: requires standard Forward without finishes or environment".into(),
            );
        }
        if lights.len() > 1024 {
            return Err("/lighting/local: maximum 1024 lamps".into());
        }
        let mut ids = HashSet::new();
        let mut faces = 0;
        for (i, l) in lights.iter().enumerate() {
            if l.id.is_empty()
                || l.id.len() > 64
                || !ids.insert(&l.id)
                || !l.position.iter().all(|v| v.abs() <= 10000.)
                || !valid_color(l.color)
                || !(0.0..=1e6).contains(&l.candela)
                || !(0.1..=10000.).contains(&l.range_m)
            {
                return Err(format!(
                    "/lighting/local/{i}: invalid id, position, color, range or candela"
                ));
            }
            if let Some(s) = l.spot {
                let d = Vec3::from(s.direction).length();
                if !d.is_finite()
                    || d < 0.001
                    || !(0.5..=85.).contains(&s.outer_deg)
                    || !(0.0..=s.outer_deg - 0.1).contains(&s.inner_deg)
                {
                    return Err(format!(
                        "/lighting/local/{i}/spot: expected a direction and separated cone half-angles"
                    ));
                }
            }
            if l.shadow && p.local_shadows {
                faces += if l.spot.is_some() { 1 } else { 6 };
            }
        }
        if faces > 24 {
            return Err("/lighting/local: maximum 24 shadow views, disable local_shadows or reduce casting lights".into());
        }
        Ok(())
    }
}
