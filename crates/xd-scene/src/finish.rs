//! Optional, shared appearance data for procedural instances and named GLB materials.
use super::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("required" = ["name"]))]
pub struct Finish {
    /// Matches a GLB material name. Procedural materials refer to the array index.
    #[schemars(length(min = 1, max = 128), transform = remove_empty_name)]
    pub name: String,
    #[schemars(range(min = 1., max = 3.))]
    pub ior: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub coat: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub coat_roughness: f32,
    /// Opt into an absorbing dielectric above the base. Coat becomes area coverage.
    pub varnish: Option<Varnish>,
    /// EON diffuse roughness, independent of GGX roughness. Zero is Lambert.
    #[schemars(range(min = 0., max = 1.))]
    pub diffuse_roughness: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub flakes: f32,
    /// Flake cells across a unit UV interval.
    #[schemars(range(min = 1., max = 4096.))]
    pub flake_density: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub iridescence: f32,
    #[schemars(range(min = 1., max = 3.))]
    pub film_ior: f32,
    /// Physical film thickness, nanometres.
    #[schemars(range(min = 0., max = 2000.))]
    pub film_nm: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub anisotropy: f32,
    /// Rotation from the UV tangent, radians.
    #[schemars(range(min = -6.284, max = 6.284))]
    pub rotation: f32,
    #[schemars(inner(range(min = 0., max = 1.)))]
    pub sheen: Point,
    #[schemars(range(min = 0., max = 1.))]
    pub sheen_roughness: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub weave: f32,
    #[schemars(range(min = 1., max = 4096.))]
    pub threads: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub subsurface: f32,
    /// RGB diffusion lengths in mm. Not mean free paths.
    #[schemars(inner(range(min = 0.001, max = 1000.)))]
    pub diffusion_mm: Point,
    /// Directional backlighting through a single dielectric sheet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thin_transmission: Option<ThinTransmission>,
    /// Absorbing epidermis above the base diffuse profile and two surface lobes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<Skin>,
    /// Tangent-aligned circular fibres with R, TT and TRT paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hair: Option<Hair>,
    /// Spherical corneal cap and embedded iris map, with all lengths in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cornea: Option<Cornea>,
    /// Reflection weight for a horizontal block top, one plane per scene.
    #[schemars(range(min = 0., max = 1.))]
    pub mirror: f32,
}

// The unbound GPU sentinel uses an empty name, never valid for authored data.
fn remove_empty_name(schema: &mut schemars::Schema) {
    schema.remove("default");
}

impl Default for Finish {
    fn default() -> Self {
        Self {
            name: String::new(),
            ior: 1.5,
            coat: 0.,
            varnish: None,
            diffuse_roughness: 0.,
            coat_roughness: 0.14,
            flakes: 0.,
            flake_density: 180.,
            iridescence: 0.,
            film_ior: 1.35,
            film_nm: 400.,
            anisotropy: 0.,
            rotation: 0.,
            sheen: [0.; 3],
            sheen_roughness: 0.55,
            weave: 0.,
            threads: 90.,
            mirror: 0.,
            subsurface: 0.,
            diffusion_mm: [1.0, 0.5, 0.25],
            thin_transmission: None,
            skin: None,
            hair: None,
            cornea: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThinTransmission {
    #[schemars(range(min = 0., max = 1.))]
    pub weight: f32,
    /// Authored optical thickness, independent of proxy geometry.
    #[schemars(range(min = 0., max = 1000.))]
    pub thickness_mm: f32,
    #[schemars(inner(range(min = 0., max = 100.)))]
    pub extinction_per_mm: Point,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Skin {
    #[schemars(range(min = 0., max = 1.))]
    pub weight: f32,
    /// Melanosome volume fraction, independent of the dermal base color.
    #[schemars(range(min = 0., max = 1.))]
    pub melanin: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub epidermis_mm: f32,
    #[schemars(range(min = 0., max = 1.))]
    pub oil: f32,
    #[schemars(range(min = 0.1, max = 1.))]
    pub oil_roughness: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Hair {
    #[schemars(range(min = 0., max = 1.))]
    pub weight: f32,
    #[schemars(range(min = 1., max = 500.))]
    pub diameter_um: f32,
    #[schemars(inner(range(min = 0., max = 1000.)))]
    pub absorption_per_mm: Point,
    #[schemars(range(min = 0., max = 10.))]
    pub tilt_degrees: f32,
    #[schemars(range(min = 0.15, max = 0.65))]
    pub radial_roughness: f32,
    /// Amplitude multipliers for reflection, transmission and one internal bounce.
    #[schemars(inner(range(min = 0., max = 1.)))]
    pub r_tt_trt: Point,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cornea {
    #[schemars(range(min = 0., max = 1.))]
    pub weight: f32,
    /// Diameter on the iris plane.
    #[schemars(range(min = 1., max = 8.))]
    pub pupil_mm: f32,
    /// Measured from the anterior vertex.
    #[schemars(range(min = 3., max = 4.5))]
    pub iris_depth_mm: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Varnish {
    /// GLB images[] index, linear RG = tangent XY, B = coverage, A = thickness.
    pub texture: Option<usize>,
    #[schemars(range(min = 0., max = 1.))]
    pub map_strength: f32,
    #[schemars(range(min = 0., max = 1000.))]
    pub thickness_um: f32,
    #[schemars(inner(range(min = 0., max = 100.)))]
    pub absorption_per_mm: Point,
    #[schemars(range(min = 0., max = 2.))]
    pub normal_scale: f32,
    #[schemars(range(min = -6.284, max = 6.284))]
    pub rotation: f32,
    #[schemars(range(min = 0., max = 2.))]
    pub base_scale: f32,
    #[schemars(range(min = -6.284, max = 6.284))]
    pub base_rotation: f32,
}

impl Default for Varnish {
    fn default() -> Self {
        Self {
            texture: None,
            map_strength: 1.,
            thickness_um: 0.,
            absorption_per_mm: [0.; 3],
            normal_scale: 1.,
            rotation: 0.,
            base_scale: 1.,
            base_rotation: 0.,
        }
    }
}

impl Finish {
    pub fn specialized_surface(&self) -> bool {
        self.skin.is_some() || self.hair.is_some() || self.cornea.is_some()
    }

    /// Numeric edits retain the primitive-level validation performed at import.
    pub fn same_surface_binding(&self, next: &Self) -> bool {
        self.skin.is_some() == next.skin.is_some()
            && self.hair.is_some() == next.hair.is_some()
            && self.cornea.is_some() == next.cornea.is_some()
    }

    fn check_surface(&self, path: &str) -> Result<(), String> {
        if !self.specialized_surface() {
            return Ok(());
        }
        let count = u8::from(self.skin.is_some())
            + u8::from(self.hair.is_some())
            + u8::from(self.cornea.is_some());
        if count != 1
            || self.thin_transmission.is_some()
            || self.coat > 0.
            || self.varnish.is_some()
            || self.flakes > 0.
            || self.sheen != [0.; 3]
            || self.mirror > 0.
            || self.iridescence > 0.
            || self.anisotropy > 0.
            || self.weave > 0.
            || (self.skin.is_none() && (self.subsurface > 0. || self.diffuse_roughness > 0.))
            || (self.hair.is_none() && self.rotation != 0.)
        {
            return Err(format!("{path}: incompatible skin, hair or cornea layers"));
        }
        let check = |field: &str, v: f32, lo: f32, hi: f32| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{path}/{field}: expected {lo}..{hi}"))
            }
        };
        if let Some(s) = &self.skin {
            check("skin/weight", s.weight, 0., 1.)?;
            check("skin/melanin", s.melanin, 0., 1.)?;
            check("skin/epidermis_mm", s.epidermis_mm, 0., 1.)?;
            check("skin/oil", s.oil, 0., 1.)?;
            check("skin/oil_roughness", s.oil_roughness, 0.1, 1.)?;
        }
        if let Some(h) = &self.hair {
            check("ior", self.ior, 1.1, 3.)?;
            check("hair/weight", h.weight, 0., 1.)?;
            check("hair/diameter_um", h.diameter_um, 1., 500.)?;
            check("hair/tilt_degrees", h.tilt_degrees, 0., 10.)?;
            check("hair/radial_roughness", h.radial_roughness, 0.15, 0.65)?;
            for x in h.absorption_per_mm {
                check("hair/absorption_per_mm", x, 0., 1000.)?;
            }
            for x in h.r_tt_trt {
                check("hair/r_tt_trt", x, 0., 1.)?;
            }
        }
        if let Some(c) = &self.cornea {
            check("ior", self.ior, 1.336, 1.5)?;
            check("cornea/weight", c.weight, 0., 1.)?;
            check("cornea/pupil_mm", c.pupil_mm, 1., 8.)?;
            check("cornea/iris_depth_mm", c.iris_depth_mm, 3., 4.5)?;
        }
        Ok(())
    }

    pub fn transmits(&self) -> bool {
        self.thin_transmission
            .as_ref()
            .is_some_and(|t| t.weight > 0.)
    }

    fn check_transmission(&self, path: &str) -> Result<(), String> {
        let Some(t) = &self.thin_transmission else {
            return Ok(());
        };
        let path = format!("{path}/thin_transmission");
        if !(0.0..=1.).contains(&t.weight) {
            return Err(format!("{path}/weight: expected 0..1"));
        }
        if !(0.0..=1000.).contains(&t.thickness_mm) {
            return Err(format!("{path}/thickness_mm: expected 0..1000 mm"));
        }
        if !t.extinction_per_mm.iter().all(|x| (0.0..=100.).contains(x)) {
            return Err(format!("{path}/extinction_per_mm: expected RGB in 0..100"));
        }
        if t.weight > 0.
            && (self.coat > 0.
                || self.varnish.is_some()
                || self.mirror > 0.
                || self.subsurface > 0.
                || self.flakes > 0.
                || self.iridescence > 0.
                || self.anisotropy > 0.
                || self.weave > 0.
                || self.sheen != [0.; 3])
        {
            return Err(format!(
                "{path}: cannot combine active transmission with other layers"
            ));
        }
        Ok(())
    }

    pub fn varnish_texture(&self) -> Option<usize> {
        self.varnish.as_ref()?.texture
    }
    pub fn needs_base_normal(&self) -> bool {
        self.varnish
            .as_ref()
            .is_some_and(|v| v.base_scale != 1. || v.base_rotation != 0.)
    }
}

impl Primitive {
    /// In cap-local coordinates, +Z is the optical axis. The 12 mm iris
    /// texture square and the tangent projected from +X define the pupil frame.
    fn supports_cornea(&self) -> bool {
        if !self.has_uv || self.textures[0].is_none() || self.textures[2].is_some() {
            return false;
        }
        let rigid = self.transforms.iter().all(|m| {
            let axes = [
                m.x_axis.truncate(),
                m.y_axis.truncate(),
                m.z_axis.truncate(),
            ];
            axes.iter().all(|a| (a.length_squared() - 1.).abs() < 1e-4)
                && axes[0].cross(axes[1]).abs_diff_eq(axes[2], 1e-4)
                && axes[0].dot(axes[1]).abs() < 1e-4
        });
        rigid
            && self.mesh.vertices.iter().all(|v| {
                let x = (v.uv[0] - 0.5) * 12.;
                let y = (v.uv[1] - 0.5) * 12.;
                let r2 = x * x + y * y;
                let n = Vec3::new(x, y, (7.7 * 7.7 - r2).max(0.).sqrt()) / 7.7;
                let t = (Vec3::X - n * n.x).normalize_or_zero();
                let p = 0.0077 * (n - Vec3::Z);
                r2 <= 5.91 * 5.91
                    && p.abs_diff_eq(v.position.into(), 0.00001)
                    && n.abs_diff_eq(v.normal.into(), 0.002)
                    && t.extend(1.).abs_diff_eq(v.tangent.into(), 0.002)
            })
    }

    fn supports_hair(&self) -> bool {
        self.has_uv
            && self.textures[2].is_none()
            && self.mesh.vertices.iter().all(|v| {
                let [x, y, z, w] = v.tangent;
                let t = Vec3::new(x, y, z);
                w.abs() == 1.
                    && (t.length_squared() - 1.).abs() < 0.002
                    && t.dot(v.normal.into()).abs() < 0.002
            })
    }

    /// Only a single plane has an unambiguous incident surface without a second depth map.
    pub fn supports_thin_transmission(&self) -> bool {
        if self.unlit || self.material.metallic != 0. || self.textures[2].is_some() {
            return false;
        }
        let Some(first) = self.mesh.vertices.first() else {
            return false;
        };
        let origin = Vec3::from(first.position);
        let normal = Vec3::from(first.normal);
        let bounds = self.mesh.bounds;
        let tolerance = 1e-5 * (Vec3::from(bounds.max) - Vec3::from(bounds.min)).max_element();
        self.mesh.vertices.iter().all(|v| {
            (Vec3::from(v.position) - origin).dot(normal).abs() <= tolerance
                && Vec3::from(v.normal).dot(normal) > 0.99999
        })
    }
}

impl SceneFile {
    pub fn finish_index(&self, p: &Primitive) -> Option<usize> {
        self.finishes
            .iter()
            .position(|f| Some(&f.name) == p.material_name.as_ref())
    }
    pub fn validate_model(&self, model: &Model) -> Result<(), String> {
        if let Some(map) = &model.panorama
            && self.hdr_name() != Some(map.name())
        {
            return Err("/render/ibl: panorama and source disagree".into());
        }
        if self.model.is_some() == model.primitives.is_empty() {
            return Err("model and GLB payload disagree".into());
        }
        if self.render.stroke_history > 0. {
            self.check_history_instances(
                model.primitives.iter().map(|p| p.transforms.len()).sum(),
            )?;
        }
        if self.render.alpha_layers
            && model.primitives.iter().any(|p| p.alpha != Alpha::Opaque)
            && (!matches!(self.render.shading, Shading::Standard { .. })
                || !self.finishes.is_empty())
        {
            return Err(
                "/render/alpha_layers: non-opaque GLB needs standard forward without finishes"
                    .into(),
            );
        }
        let mut used = vec![false; self.finishes.len()];
        for p in &model.primitives {
            if let Some(i) = self.finish_index(p) {
                let f = &self.finishes[i];
                if f.specialized_surface() && p.material.metallic != 0. {
                    return Err(format!(
                        "/finishes/{i}: special surfaces require a dielectric"
                    ));
                }
                if f.hair.is_some() && !p.supports_hair() {
                    return Err(format!(
                        "/finishes/{i}/hair: expected UV and root-to-tip tangents, no normal map"
                    ));
                }
                if f.cornea.is_some() && !p.supports_cornea() {
                    return Err(format!(
                        "/finishes/{i}/cornea: expected a rigid mapped 7.7 mm cap with +X tangents"
                    ));
                }
                if f.transmits() && !p.supports_thin_transmission() {
                    return Err(format!(
                        "/finishes/{i}/thin_transmission: expected a planar dielectric GLB primitive without a normal map"
                    ));
                }
                if p.unlit || f.mirror > 0. {
                    return Err(format!(
                        "/finishes/{i}: unlit or mirror GLB binding is unsupported"
                    ));
                }
                if !p.has_uv && (f.flakes > 0. || f.weave > 0. || f.anisotropy > 0.) {
                    return Err(format!("/finishes/{i}: needs TEXCOORD_0"));
                }
                if let Some(id) = f.varnish_texture()
                    && (!p.has_uv || id >= model.images.len())
                {
                    return Err(format!(
                        "/finishes/{i}/varnish/texture: expected embedded image index and TEXCOORD_0"
                    ));
                }
                if f.needs_base_normal() && p.textures[2].is_none() {
                    return Err(format!(
                        "/finishes/{i}/varnish: base controls need normalTexture"
                    ));
                }
                used[i] = true;
            }
        }
        for (i, flag) in used.iter().enumerate() {
            if !flag
                && !self
                    .geometry
                    .spheres
                    .iter()
                    .any(|s| s.material.finish == Some(i))
                && !self
                    .geometry
                    .blocks
                    .iter()
                    .any(|b| b.material.finish == Some(i))
            {
                return Err(format!(
                    "/finishes/{i}: unused index or unknown GLB material name"
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn check_finishes(&self) -> Result<(), String> {
        if self.finishes.len() > 256
            || (!self.finishes.is_empty() && self.render.path == Path::Reference)
        {
            return Err("/finishes: forward only, at most 256 entries".into());
        }
        let mut names = std::collections::HashSet::new();
        for (i, f) in self.finishes.iter().enumerate() {
            let path = format!("/finishes/{i}");
            if f.name.trim().is_empty() || f.name.chars().count() > 128 || !names.insert(&f.name) {
                return Err(format!(
                    "{path}/name: expected unique nonempty name up to 128 characters"
                ));
            }
            macro_rules! check_range {
                ($min:literal, $max:literal, $($field:ident),+) => {$(
                    if !($min..=$max).contains(&f.$field) {
                        return Err(format!("{path}/{}: expected {}..{}",stringify!($field),$min,$max));
                    }
                )+}
            }
            check_range!(
                0.,
                1.,
                coat,
                coat_roughness,
                diffuse_roughness,
                flakes,
                iridescence,
                anisotropy,
                sheen_roughness,
                weave,
                subsurface,
                mirror
            );
            check_range!(1., 3., ior, film_ior);
            check_range!(1., 4096., threads, flake_density);
            check_range!(0., 2000., film_nm);
            check_range!(-6.284, 6.284, rotation);
            f.check_transmission(&path)?;
            f.check_surface(&path)?;
            if let Some(v) = &f.varnish {
                if f.mirror > 0. {
                    return Err(format!("{path}/varnish: incompatible with planar mirror"));
                }
                for (key, value, min, max) in [
                    ("thickness_um", v.thickness_um, 0., 1000.),
                    ("normal_scale", v.normal_scale, 0., 2.),
                    ("base_scale", v.base_scale, 0., 2.),
                    ("rotation", v.rotation, -6.284, 6.284),
                    ("base_rotation", v.base_rotation, -6.284, 6.284),
                    ("map_strength", v.map_strength, 0., 1.),
                ] {
                    if !(min..=max).contains(&value) {
                        return Err(format!("{path}/varnish/{key}: expected {min}..{max}"));
                    }
                }
                if !v.absorption_per_mm.iter().all(|x| (0.0..=100.).contains(x)) {
                    return Err(format!(
                        "{path}/varnish/absorption_per_mm: expected RGB in 0..100"
                    ));
                }
                if v.texture.is_none()
                    && (v.map_strength != 1. || v.normal_scale != 1. || v.rotation != 0.)
                {
                    return Err(format!(
                        "{path}/varnish/texture: map controls need a texture"
                    ));
                }
            }
            if !valid_color(f.sheen) {
                return Err(format!("{path}/sheen: expected linear RGB in 0..1"));
            }
            if !f.diffusion_mm.iter().all(|x| (0.001..=1000.).contains(x)) {
                return Err(format!(
                    "{path}/diffusion_mm: expected RGB lengths in 0.001..1000 mm"
                ));
            }
        }
        let mut mirror = false;
        let g = &self.geometry;
        for (kind, i, m) in g
            .spheres
            .iter()
            .enumerate()
            .map(|(i, s)| ("spheres", i, s.material))
            .chain(
                g.blocks
                    .iter()
                    .enumerate()
                    .map(|(i, b)| ("blocks", i, b.material)),
            )
        {
            if let Some(index) = m.finish {
                let path = format!("/geometry/{kind}/{i}/material/finish");
                let f = self
                    .finishes
                    .get(index)
                    .ok_or_else(|| format!("{path}: index out of range"))?;
                if f.varnish_texture().is_some() || f.needs_base_normal() {
                    return Err(format!("{path}: mapped varnish needs a GLB primitive"));
                }
                if f.cornea.is_some() || (f.specialized_surface() && m.metallic != 0.) {
                    return Err(format!(
                        "{path}: cornea needs a GLB cap, skin and hair require a dielectric"
                    ));
                }
                if f.transmits() {
                    if kind != "blocks" || m.metallic != 0. {
                        return Err(format!(
                            "{path}: thin_transmission requires a dielectric block"
                        ));
                    }
                    let mut size = g.blocks[i].half_size;
                    size.sort_by(f32::total_cmp);
                    if size[0] == size[1] {
                        return Err(format!(
                            "{path}: thin_transmission requires one shortest axis"
                        ));
                    }
                }
                if f.mirror > 0. {
                    if mirror || kind != "blocks" {
                        return Err(format!(
                            "{path}: only one horizontal block mirror supported"
                        ));
                    }
                    mirror = true;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gaze() -> SceneFile {
        SceneFile::parse(include_str!("../../../web/scenes/gaze.json")).unwrap()
    }

    #[test]
    fn hot_edits_retain_the_verified_surface_kind() {
        let f = gaze();
        for row in &f.finishes {
            assert!(row.specialized_surface());
            assert!(!row.same_surface_binding(&Finish::default()));
            let mut numeric = row.clone();
            numeric.ior += 0.01;
            assert!(row.same_surface_binding(&numeric));
        }
        assert!(!f.finishes[0].same_surface_binding(&f.finishes[1]));
        assert!(!f.finishes[2].same_surface_binding(&f.finishes[0]));
    }

    #[test]
    fn even_disabled_optics_must_be_valid_and_exclusive() {
        let mut file = gaze();
        file.render.finishes = false;
        file.finishes[0].skin.as_mut().unwrap().weight = 0.;
        file.finishes[0].skin.as_mut().unwrap().melanin = f32::NAN;
        assert!(file.validate().unwrap_err().contains("/skin/melanin"));
        file.finishes[0].skin.as_mut().unwrap().melanin = 0.25;
        file.finishes[0].hair = file.finishes[1].hair.clone();
        assert!(file.validate().unwrap_err().contains("incompatible"));
        file.finishes[0].hair = None;
        file.finishes[2].subsurface = 0.5;
        assert!(file.validate().unwrap_err().contains("incompatible"));
        file.finishes[2].subsurface = 0.;
        file.finishes[1].hair.as_mut().unwrap().r_tt_trt[2] = 1.01;
        assert!(file.validate().unwrap_err().contains("/hair/r_tt_trt"));
    }

    #[test]
    fn cap_frame_and_fibre_tangents_are_checked_at_import() {
        let file = gaze();
        let mut model = load_glb(include_bytes!("../../../web/scenes/gaze.glb")).unwrap();
        file.validate_model(&model).unwrap();
        for p in &mut model.primitives {
            match file.finish_index(p) {
                Some(1) => {
                    p.mesh.vertices[0].tangent = [0.; 4];
                    assert!(!p.supports_hair());
                }
                Some(2) => {
                    p.transforms[0] = Mat4::from_scale(Vec3::new(1., 2., 1.));
                    assert!(!p.supports_cornea());
                    p.transforms[0] = Mat4::from_rotation_x(0.5);
                    assert!(p.supports_cornea());
                    p.mesh.vertices[0].uv[0] += 0.1;
                    assert!(!p.supports_cornea());
                }
                _ => {}
            }
        }
        assert!(file.validate_model(&model).is_err());
    }
}
