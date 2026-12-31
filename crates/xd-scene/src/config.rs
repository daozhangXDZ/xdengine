//! Versioned authoring data. No host paths, GPU handles or scheduler state.
use super::*;
use glam::{Mat4, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Path {
    Forward,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Beauty,
    Direct,
    Albedo,
    Normal,
    Roughness,
    Depth,
    CoatNormal,
    Coverage,
    Thickness,
    DiffuseFurnace,
    ObjectId,
    Motion,
    DepthMeters,
    Reprojection,
    LightCount,
    LocalVisibility,
    LocalLux,
    Irradiance,
    IblDiffuse,
    IblSpecular,
    ProbeWeight,
}
impl Channel {
    pub fn supports_reference(self) -> bool {
        matches!(
            self,
            Self::Beauty | Self::Direct | Self::Albedo | Self::Normal
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub target: Point,
    /// Radians around world Y.
    pub yaw: f32,
    /// Radians above the horizontal plane.
    #[schemars(range(min = -1.54, max = 1.54))]
    pub pitch: f32,
    #[schemars(range(min = 0.05, max = 10000.))]
    pub distance: f32,
    #[schemars(range(min = 10., max = 120.))]
    pub fov_y_degrees: f32,
}

impl Camera {
    pub fn eye(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (up, horizontal) = self.pitch.sin_cos();
        Vec3::from(self.target) + self.distance * Vec3::new(s * horizontal, up, c * horizontal)
    }
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        let projection =
            Mat4::perspective_infinite_reverse_rh(self.fov_y_degrees.to_radians(), aspect, 0.03);
        projection * Mat4::look_at_rh(self.eye(), self.target.into(), Vec3::Y)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lighting {
    #[serde(default)]
    #[schemars(length(max = 1024))]
    pub local: Vec<LocalLight>,
    /// Unitless direction towards the key light.
    pub sun: Point,
    #[schemars(range(min = 0., max = 30.))]
    pub intensity: f32,
    pub background: Point,
    /// Half-width of the orthographic shadow camera around the target, in metres.
    #[schemars(range(min = 0.2, max = 1000.))]
    pub shadow_extent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Output {
    #[serde(default)]
    pub pipeline: PipelineOptions,
    pub path: Path,
    pub channel: Channel,
    #[schemars(range(min = 16, max = 4096))]
    pub width: u32,
    #[schemars(range(min = 16, max = 4096))]
    pub height: u32,
    #[schemars(range(min = -4., max = 4.))]
    pub exposure: f32,
    #[schemars(range(min = 1, max = 512))]
    pub samples: u32,
    pub smooth: bool,
    #[serde(default = "enabled")]
    pub finishes: bool,
    #[serde(default = "enabled")]
    pub alpha_layers: bool,
    #[serde(default)]
    pub shading: Shading,
    #[serde(default)]
    #[schemars(range(min = 0., max = 0.9))]
    pub stroke_history: f32,
    /// Off-axis parallel cameras converge at the orbit target.
    #[serde(default)]
    #[schemars(range(min=-0.1,max=0.1))]
    pub eye_offset_m: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<Environment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ibl: Option<Ibl>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneFile {
    #[schemars(range(min = 1, max = 1))]
    pub version: u32,
    pub id: String,
    pub title: String,
    pub description: String,
    pub camera: Camera,
    pub lighting: Lighting,
    pub render: Output,
    /// Dynamic spheres and fixed boxes. Imported meshes are visual-only.
    pub physics: bool,
    /// Initial velocity in m/s on playback, shared by the unconstrained spheres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_velocity: Option<Point>,
    /// Optional articulated walk with two kinematic feet, cloth and breakable scenery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub geometry: Scene,
    /// Static closed media and projected ink, available on the reference path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optics: Option<Optics>,
    #[serde(default)]
    #[schemars(length(max = 256))]
    pub finishes: Vec<Finish>,
    /// An optional adjacent embedded GLB file.
    pub model: Option<String>,
}

fn enabled() -> bool {
    true
}

pub fn scene_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(SceneFile)).expect("schema is JSON")
}

fn check(ok: bool, message: &str) -> Result<(), String> {
    ok.then_some(()).ok_or_else(|| message.into())
}

pub(crate) fn valid_color(c: Point) -> bool {
    c.iter().all(|x| (0.0..=1.0).contains(x))
}

impl SceneFile {
    // RGBA16Float reprojection IDs must remain consecutive exact integers.
    pub(crate) fn check_history_instances(&self, imported: usize) -> Result<(), String> {
        if self.render.stroke_history > 0. {
            let count = self.geometry.spheres.len()
                + self.geometry.blocks.len()
                + self.motion.map_or(0, Motion::extra_instances)
                + imported;
            check(
                count <= 2048,
                "/render/stroke_history: expected at most 2048 instances including motion and GLB",
            )?;
        }
        Ok(())
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let scene: Self = serde_json::from_str(text).map_err(|e| format!("scene JSON: {e}"))?;
        scene.validate()?;
        Ok(scene)
    }
    pub fn validate(&self) -> Result<(), String> {
        check(self.version == 1, "/version: expected 1")?;
        check(
            !self.id.is_empty()
                && self.id.len() <= 64
                && self
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "/id: use 1..64 letters, digits, _ or -",
        )?;
        let r = &self.render;
        check(
            (16..=4096).contains(&r.width)
                && (16..=4096).contains(&r.height)
                && r.width * r.height <= 4_194_304,
            "/render: dimensions 16..4096, at most 4194304 pixels",
        )?;
        check(
            (-4.0..=4.0).contains(&r.exposure),
            "/render/exposure: expected -4..4",
        )?;
        check(
            (1..=512).contains(&r.samples),
            "/render/samples: expected 1..512",
        )?;
        let c = &self.camera;
        let position = |v: Point| v.iter().all(|x| x.abs() <= 10000.);
        check(
            position(c.target)
                && c.yaw.is_finite()
                && (-1.54..=1.54).contains(&c.pitch)
                && (0.05..=10000.).contains(&c.distance)
                && (10.0..=120.0).contains(&c.fov_y_degrees),
            "/camera: invalid orbit or field of view",
        )?;
        let l = &self.lighting;
        check(
            position(l.sun)
                && Vec3::from(l.sun).length() > 0.001
                && valid_color(l.background)
                && (0.0..=30.0).contains(&l.intensity)
                && (0.2..=1000.).contains(&l.shadow_extent),
            "/lighting: invalid direction, intensity, background or extent",
        )?;
        if let Some(name) = &self.model {
            check(
                name.ends_with(".glb")
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)),
                "/model: expected adjacent .glb filename",
            )?;
        }
        if r.shading != Shading::default() {
            check(
                r.path == Path::Forward && self.finishes.is_empty(),
                "/render/shading: requires forward with an empty finishes table",
            )?;
            r.shading.validate()?;
        }
        check(
            (0.0..=0.9).contains(&r.stroke_history)
                && (r.stroke_history == 0. || matches!(r.shading, Shading::Illustration { .. }))
                && (r.channel != Channel::Reprojection || r.stroke_history > 0.),
            "/render/stroke_history: expected 0..0.9, history needs illustration and reprojection needs history",
        )?;
        check(
            (-0.1..=0.1).contains(&r.eye_offset_m)
                && (r.eye_offset_m == 0. || r.path == Path::Forward),
            "/render/eye_offset_m: expected ±0.1 m, forward only",
        )?;
        if let Some(env) = r.environment {
            env.validate()?;
            check(
                r.path == Path::Forward
                    && matches!(r.shading, Shading::Standard { .. })
                    && self.finishes.is_empty(),
                "/render/environment: requires standard forward without finishes",
            )?;
        }
        self.validate_ibl()?;
        self.validate_pipeline()?;
        self.check_finishes()?;
        let g = &self.geometry;
        let n = g.spheres.len() + g.blocks.len();
        check(
            n <= 4096 && (n > 0 || self.model.is_some()),
            "/geometry: expected geometry or model, at most 4096 shapes",
        )?;
        check(
            !self.physics || (!g.spheres.is_empty() && g.spheres.len() <= 256),
            "/physics: expected 1..256 dynamic spheres",
        )?;
        if let Some(velocity) = self.launch_velocity {
            check(
                self.physics && self.motion.is_none() && Vec3::from(velocity).length() <= 50.,
                "/launch_velocity: requires ordinary rigid spheres and speed <= 50 m/s",
            )?;
        }
        if let Some(motion) = self.motion {
            check(
                self.physics && r.path == Path::Forward,
                "/motion: requires physics and forward",
            )?;
            motion.validate(g)?;
            if let Some(index) = g.blocks[motion.breakable].material.finish {
                let finish = &self.finishes[index];
                check(
                    finish.mirror == 0. && !finish.transmits(),
                    "/motion/breakable: a moving shard cannot be a planar mirror or thin sheet",
                )?;
            }
        }
        self.check_history_instances(0)?;
        if r.path == Path::Reference {
            check(
                self.model.is_none() && n <= 32,
                "/render/path: reference supports up to 32 analytic shapes and no GLB",
            )?;
            check(
                r.channel.supports_reference(),
                "/render/channel: unsupported reference channel",
            )?;
        }
        let material = |m: Material| {
            valid_color(m.base_color)
                && (0.0..=1.0).contains(&m.roughness)
                && (0.0..=1.0).contains(&m.metallic)
        };
        for (i, s) in g.spheres.iter().enumerate() {
            if !position(s.center) || !(0.001..=1000.).contains(&s.radius) || !material(s.material)
            {
                return Err(format!(
                    "/geometry/spheres/{i}: invalid position, radius or material"
                ));
            }
        }
        for (i, b) in g.blocks.iter().enumerate() {
            if !position(b.center)
                || !b.half_size.iter().all(|x| (0.001..=1000.).contains(x))
                || !material(b.material)
            {
                return Err(format!(
                    "/geometry/blocks/{i}: invalid position, half_size or material"
                ));
            }
        }
        if let Some(optics) = &self.optics {
            check(
                r.path == Path::Reference && !self.physics,
                "/optics: requires a static reference scene",
            )?;
            optics.validate(g)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_reserves_motion_slots_before_import() {
        let mut file = SceneFile::parse(include_str!("../../../web/scenes/crossing.json")).unwrap();
        let passage = SceneFile::parse(include_str!("../../../web/scenes/passage.json")).unwrap();
        file.render.shading = passage.render.shading;
        file.render.stroke_history = passage.render.stroke_history;
        file.model = None;
        let count = 2048 - file.geometry.spheres.len() - file.motion.unwrap().extra_instances();
        let block = file.geometry.blocks[0];
        file.geometry.blocks.resize(count, block);
        file.validate().unwrap();
        file.geometry.blocks.push(block);
        assert!(file.validate().unwrap_err().contains("2048"));
        file.render.stroke_history = 0.;
        file.validate().unwrap();
    }

    #[test]
    fn camera_center_corners_and_reverse_depth() {
        let camera = Camera {
            target: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            distance: 2.,
            fov_y_degrees: 90.,
        };
        let vp = camera.view_projection(2.);
        for x in [-1., 0., 1.] {
            for y in [-1., 0., 1.] {
                let p = vp.project_point3(Vec3::new(4. * x, 2. * y, 0.));
                assert!((p - Vec3::new(x, y, 0.015)).length() < 1e-5);
            }
        }
        assert!((vp.project_point3(Vec3::Z * 1.97).z - 1.).abs() < 1e-5);
    }
    #[test]
    fn rejects_incompatible_scene() {
        let mut f = SceneFile::parse(include_str!("../../../web/scenes/studio.json")).unwrap();
        f.render.path = Path::Reference;
        f.model = Some("model.glb".into());
        assert!(f.validate().unwrap_err().contains("/render/path"));
        f.model = None;
        f.geometry.spheres[1].radius = 0.;
        assert!(f.validate().unwrap_err().contains("/geometry/spheres/1"));
    }
}
