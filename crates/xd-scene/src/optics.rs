//! Static, closed analytic media. The same containment tree drives all camera views.
use super::*;

pub const MAX_DECALS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Receiver {
    Sphere(usize),
    Block(usize),
}

impl Receiver {
    /// Shared analytic ordering, spheres followed by blocks.
    pub fn index(self, scene: &Scene) -> Option<usize> {
        match self {
            Self::Sphere(i) if i < scene.spheres.len() => Some(i),
            Self::Block(i) if i < scene.blocks.len() => Some(scene.spheres.len() + i),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Medium {
    pub target: Receiver,
    /// Relative to the surrounding air, including for nested volumes.
    #[schemars(range(min = 1., max = 2.5))]
    pub ior: f32,
    /// Linear RGB absorption coefficient in inverse metres.
    #[schemars(inner(range(min = 0., max = 1000.)))]
    pub absorption_per_m: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum DecalMask {
    Rectangle {},
    Disc {},
    Ring {
        /// Fraction of projected radius.
        #[schemars(range(min = 0.001, max = 1.))]
        width: f32,
    },
    Stripes {
        #[schemars(range(min = 1, max = 256))]
        count: u16,
        /// Fraction of each period covered by ink.
        #[schemars(range(min = 0.001, max = 1.))]
        width: f32,
    },
    Ticks {
        #[schemars(range(min = 1, max = 256))]
        count: u16,
        /// Fraction of each angular period covered by ink.
        #[schemars(range(min = 0.001, max = 1.))]
        width: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Decal {
    pub target: Receiver,
    /// Projector centre relative to the target's centre in metres.
    pub center: Point,
    /// Outward direction of the surface receiving the projection.
    pub normal: Point,
    pub up: Point,
    #[schemars(inner(range(min = 0.0001, max = 1000.)))]
    pub half_size: Point,
    pub mask: DecalMask,
    #[schemars(range(min = 0., max = 1.))]
    pub opacity: f32,
    #[schemars(inner(range(min = 0., max = 1.)))]
    pub base_color: Option<Point>,
    #[schemars(range(min = 0., max = 1.))]
    pub metallic: Option<f32>,
    #[schemars(range(min = 0., max = 1.))]
    pub roughness: Option<f32>,
    /// Tangent slopes along the projector's right and up directions.
    #[schemars(inner(range(min = -1., max = 1.)))]
    pub normal_slope: Option<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OpticalProbe {
    #[default]
    None,
    Fresnel,
    Direction,
    Transmittance,
    Coverage,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShadowMode {
    /// Follow specular chains to the finite sun cone.
    #[default]
    Caustics,
    /// Straight shadow ray with interface and volume attenuation.
    Straight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Optics {
    pub refraction: bool,
    pub absorption: bool,
    pub decals_enabled: bool,
    #[schemars(range(min = 1, max = 32))]
    pub interface_limit: u32,
    #[serde(default)]
    pub shadow_mode: ShadowMode,
    /// Optional controlled environment. None keeps the studio sky and softboxes.
    #[schemars(inner(range(min = 0., max = 1.)))]
    pub constant_environment: Option<Point>,
    /// Angular radius of the directional light in degrees.
    #[schemars(range(min = 0.1, max = 30.))]
    pub sun_radius_degrees: f32,
    /// Zero keeps full HDR radiance. Nonzero limits each sample before accumulation.
    #[schemars(range(min = 0., max = 10000.))]
    pub radiance_clamp: f32,
    #[serde(default)]
    pub probe: OpticalProbe,
    #[schemars(length(max = 32))]
    pub media: Vec<Medium>,
    #[serde(default)]
    #[schemars(length(max = 32))]
    pub decals: Vec<Decal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediumBinding {
    pub primitive: usize,
    /// Immediate enclosing primitive, or air.
    pub parent: Option<usize>,
    pub depth: usize,
}

#[derive(Clone, Copy)]
struct Solid {
    center: Vec3,
    half: Vec3,
    radius: f32,
}

// Distinct boundaries need a gap larger than the ray's minimum travel.
const GAP: f32 = 0.0001;

impl Solid {
    fn get(scene: &Scene, index: usize) -> Self {
        if let Some(s) = scene.spheres.get(index) {
            Self {
                center: s.center.into(),
                half: Vec3::ZERO,
                radius: s.radius,
            }
        } else {
            let b = scene.blocks[index - scene.spheres.len()];
            Self {
                center: b.center.into(),
                half: b.half_size.into(),
                radius: 0.,
            }
        }
    }

    fn contains(self, other: Self) -> bool {
        let farthest = (self.center - other.center).abs() + other.half;
        if self.radius > 0. {
            farthest.length() + other.radius + GAP < self.radius
        } else {
            (self.half - farthest).min_element() > other.radius + GAP
        }
    }

    fn separated(self, other: Self) -> bool {
        let delta = (self.center - other.center).abs() - self.half - other.half;
        delta.max(Vec3::ZERO).length() > self.radius + other.radius + GAP
    }
}

impl Optics {
    /// Resolve parents independently of declaration order and reject ambiguous intersections.
    pub fn bindings(&self, scene: &Scene) -> Result<Vec<MediumBinding>, String> {
        if self.media.len() > 32 {
            return Err("/optics/media: at most 32 closed volumes".into());
        }
        let mut rows = Vec::new();
        for (i, medium) in self.media.iter().enumerate() {
            let path = format!("/optics/media/{i}");
            let primitive = medium
                .target
                .index(scene)
                .ok_or_else(|| format!("{path}/target: missing primitive"))?;
            if !(1.0..=2.5).contains(&medium.ior) {
                return Err(format!("{path}/ior: expected 1..2.5"));
            }
            if !medium
                .absorption_per_m
                .iter()
                .all(|x| (0.0..=1000.).contains(x))
            {
                return Err(format!(
                    "{path}/absorption_per_m: expected 0..1000 per metre"
                ));
            }
            rows.push(MediumBinding {
                primitive,
                parent: None,
                depth: 1,
            });
        }
        for i in 0..rows.len() {
            let inner = Solid::get(scene, rows[i].primitive);
            for j in 0..rows.len() {
                if i == j {
                    continue;
                }
                let outer = Solid::get(scene, rows[j].primitive);
                if outer.contains(inner) {
                    rows[i].depth += 1;
                    if rows[i]
                        .parent
                        .is_none_or(|p| Solid::get(scene, p).contains(outer))
                    {
                        rows[i].parent = Some(rows[j].primitive);
                    }
                } else if !inner.contains(outer) && !inner.separated(outer) {
                    return Err(format!(
                        "/optics/media/{i}/target: duplicate, touching or intersecting medium {j}"
                    ));
                }
            }
        }
        Ok(rows)
    }

    pub(crate) fn validate(&self, scene: &Scene) -> Result<(), String> {
        self.bindings(scene)?;
        if !(1..=32).contains(&self.interface_limit) {
            return Err("/optics/interface_limit: expected 1..32".into());
        }
        if !self.constant_environment.is_none_or(valid_color) {
            return Err("/optics/constant_environment: expected linear RGB in 0..1".into());
        }
        if !(0.1..=30.).contains(&self.sun_radius_degrees) {
            return Err("/optics/sun_radius_degrees: expected 0.1..30".into());
        }
        if !(0.0..=10000.).contains(&self.radiance_clamp) {
            return Err("/optics/radiance_clamp: expected 0..10000".into());
        }
        if self.decals.len() > MAX_DECALS {
            return Err(format!("/optics/decals: at most {MAX_DECALS} layers"));
        }
        for (i, decal) in self.decals.iter().enumerate() {
            let path = format!("/optics/decals/{i}");
            if decal.target.index(scene).is_none() {
                return Err(format!("{path}/target: missing primitive"));
            }
            let normal = Vec3::from(decal.normal);
            let up = Vec3::from(decal.up);
            if !decal.center.iter().all(|x| x.abs() <= 10000.)
                || !decal.half_size.iter().all(|x| (0.0001..=1000.).contains(x))
                || !(0.001..=10000.).contains(&normal.length())
                || !(0.001..=10000.).contains(&up.length())
                || normal.normalize().cross(up.normalize()).length() < 0.001
            {
                return Err(format!(
                    "{path}: invalid projector size, position, normal or up"
                ));
            }
            let mask_valid = match decal.mask {
                DecalMask::Rectangle {} | DecalMask::Disc {} => true,
                DecalMask::Ring { width } => (0.001..=1.).contains(&width),
                DecalMask::Stripes { count, width } | DecalMask::Ticks { count, width } => {
                    (1..=256).contains(&count) && (0.001..=1.).contains(&width)
                }
            };
            if !mask_valid {
                return Err(format!("{path}/mask: invalid count or width"));
            }
            let unit = |x: f32| (0.0..=1.).contains(&x);
            if !unit(decal.opacity)
                || !decal.base_color.is_none_or(valid_color)
                || !decal.metallic.is_none_or(unit)
                || !decal.roughness.is_none_or(unit)
                || !decal
                    .normal_slope
                    .is_none_or(|s| s.iter().all(|x| x.abs() <= 1.))
                || (decal.base_color.is_none()
                    && decal.metallic.is_none()
                    && decal.roughness.is_none()
                    && decal.normal_slope.is_none())
            {
                return Err(format!("{path}: missing or invalid ink channels"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> SceneFile {
        let mut f = SceneFile::parse(include_str!("../../../web/scenes/studio.json")).unwrap();
        f.physics = false;
        f.render.path = Path::Reference;
        let material = Material::new([0.5; 3], 0.5, 0.);
        f.geometry = Scene {
            spheres: vec![
                Sphere {
                    center: [0.; 3],
                    radius: 2.,
                    material,
                },
                Sphere {
                    center: [0.; 3],
                    radius: 0.25,
                    material,
                },
            ],
            blocks: vec![Block {
                center: [0.; 3],
                half_size: [0.75; 3],
                material,
            }],
            ..Scene::default()
        };
        f.optics = Some(Optics {
            absorption: true,
            refraction: true,
            decals_enabled: true,
            probe: OpticalProbe::None,
            interface_limit: 16,
            shadow_mode: ShadowMode::Caustics,
            constant_environment: None,
            sun_radius_degrees: 5.,
            radiance_clamp: 0.,
            decals: Vec::new(),
            media: [Receiver::Sphere(1), Receiver::Sphere(0), Receiver::Block(0)]
                .into_iter()
                .map(|target| Medium {
                    target,
                    ior: 1.5,
                    absorption_per_m: [0.; 3],
                })
                .collect(),
        });
        f
    }

    #[test]
    fn mask_variants_reject_inapplicable_controls() {
        for malformed in [
            r#"{"shape":"disc","width":0.25}"#,
            r#"{"shape":"rectangle","count":16}"#,
            r#"{"shape":"ring","width":0.25,"count":16}"#,
        ] {
            assert!(serde_json::from_str::<DecalMask>(malformed).is_err());
        }
    }

    #[test]
    fn mixed_boundaries_resolve_the_immediate_parent_in_any_order() {
        let mut scene = fixture();
        scene.validate().unwrap();
        let optics = scene.optics.as_mut().unwrap();
        let rows = optics.bindings(&scene.geometry).unwrap();
        assert_eq!(
            rows[0],
            MediumBinding {
                primitive: 1,
                parent: Some(2),
                depth: 3
            }
        );
        assert_eq!(
            rows[1],
            MediumBinding {
                primitive: 0,
                parent: None,
                depth: 1
            }
        );
        assert_eq!(
            rows[2],
            MediumBinding {
                primitive: 2,
                parent: Some(0),
                depth: 2
            }
        );
        optics.media.reverse();
        let reversed = optics.bindings(&scene.geometry).unwrap();
        assert!(rows.iter().rev().eq(&reversed));
    }

    #[test]
    fn rejects_intersections_non_finite_values_and_incompatible_paths() {
        let mut scene = fixture();
        for x in [0.5, 0.51, 1.75, 2.25] {
            scene.geometry.spheres[1].center[0] = x;
            assert!(scene.validate().unwrap_err().contains("/optics/media"));
        }
        scene.geometry.spheres[1].center[0] = 3.;
        scene.validate().unwrap();
        scene.physics = true;
        assert!(scene.validate().unwrap_err().contains("/optics"));
        scene.physics = false;
        scene.render.path = Path::Forward;
        assert!(scene.validate().unwrap_err().contains("/optics"));
        scene.render.path = Path::Reference;
        scene.optics.as_mut().unwrap().media[0].absorption_per_m[1] = f32::NAN;
        assert!(scene.validate().unwrap_err().contains("absorption_per_m"));
    }
}
