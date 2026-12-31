//! Distant incident radiance, in linear sRGB. Resource names never contain host paths.
use crate::{Channel, Path, Point, SceneFile, Shading, Vec3};
use image::{ImageDecoder, codecs::hdr::HdrDecoder};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const MAX_HDR_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Radiance {
    Constant {
        rgb: Point,
    },
    Lobe {
        direction: Point,
        rgb: Point,
        #[schemars(range(min = 1, max = 256))]
        power: u32,
    },
    Hdr {
        file: String,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DiffuseFilter {
    Sh9,
    Cosine,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum IblQuality {
    Balanced,
    High,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ibl {
    pub source: Radiance,
    /// Rotate the environment about +Y. Positive 90 degrees carries +Z to +X.
    #[schemars(range(min = -360, max = 360))]
    pub rotation_deg: f32,
    #[schemars(range(min = 0, max = 16))]
    pub intensity: f32,
    pub background: bool,
    #[serde(default)]
    pub local_hits: bool,
    pub diffuse: DiffuseFilter,
    pub quality: IblQuality,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probes: Option<crate::ProbeGrid>,
}

impl Channel {
    pub fn is_ibl(self) -> bool {
        matches!(
            self,
            Self::Irradiance | Self::IblDiffuse | Self::IblSpecular | Self::ProbeWeight
        )
    }
}

impl SceneFile {
    pub fn hdr_name(&self) -> Option<&str> {
        match &self.render.ibl.as_ref()?.source {
            Radiance::Hdr { file } => Some(file),
            _ => None,
        }
    }

    pub(crate) fn validate_ibl(&self) -> Result<(), String> {
        let r = &self.render;
        let Some(ibl) = &r.ibl else {
            return if r.channel.is_ibl() {
                Err("/render/channel: environment diagnostic requires ibl".into())
            } else {
                Ok(())
            };
        };
        if r.path != Path::Forward
            || r.environment.is_some()
            || !self.finishes.is_empty()
            || !matches!(
                r.shading,
                Shading::Standard {} | Shading::Ggx { furnace: false, .. }
            )
        {
            return Err("/render/ibl: requires standard or non-furnace GGX Forward without finishes or weather".into());
        }
        if ibl.local_hits
            && (self.model.is_some()
                || self.physics
                || self.geometry.spheres.len() + self.geometry.blocks.len() > 32)
        {
            return Err(
                "/render/ibl/local_hits: supports up to 32 static analytic shapes only".into(),
            );
        }
        if let Some(grid) = &ibl.probes {
            if ibl.local_hits {
                return Err(
                    "/render/ibl/probes: disable local_hits to avoid double occlusion".into(),
                );
            }
            grid.validate(self)?;
        } else if r.channel == Channel::ProbeWeight {
            return Err("/render/channel: probe_weight requires probes".into());
        }
        ibl.validate()
    }
}

impl Ibl {
    /// Returns whether the existing world-space coefficients still apply.
    pub fn same_probe_bake(&self, next: &Self) -> bool {
        match (&self.probes, &next.probes) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.same_bake(b)
                    && self.rotation_deg == next.rotation_deg
                    && self.source == next.source
            }
            _ => false,
        }
    }

    pub fn check_source(&self, next: &Self) -> Result<(), String> {
        if self.source != next.source || self.quality != next.quality {
            return Err("reload scene to change IBL source or quality".into());
        }
        Ok(())
    }

    /// Shared by Session edits and callers that submit frames directly to Forward.
    pub fn check_reuse(&self, next: &Self) -> Result<(), String> {
        self.check_source(next)?;
        if !self.same_probe_bake(next) {
            return Err("reload scene to change the probe bake or its orientation".into());
        }
        if next.probes.is_some() && next.local_hits {
            return Err("/render/ibl/probes: disable local_hits to avoid double occlusion".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(-360.0..=360.).contains(&self.rotation_deg) || !(0.0..=16.).contains(&self.intensity) {
            return Err(
                "/render/ibl: rotation_deg must be within ±360 and intensity in 0..16".into(),
            );
        }
        let valid = |c: &Point| c.iter().all(|x| (0.0..=65000.).contains(x));
        match &self.source {
            Radiance::Constant { rgb } if valid(rgb) => Ok(()),
            Radiance::Lobe { direction, rgb, power }
                if valid(rgb)
                    && (1..=256).contains(power)
                    && (0.0001..=10000.).contains(&Vec3::from(*direction).length()) => Ok(()),
            Radiance::Hdr { file }
                if (5..=128).contains(&file.len())
                    && file.ends_with(".hdr")
                    && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) => Ok(()),
            _ => Err("/render/ibl/source: expected finite linear radiance, valid lobe or adjacent .hdr filename".into()),
        }
    }
}

// image-rs decodes channel lengths but ignores the width encoded in each modern
// RLE scanline. Validate the packet framing before allocating the float image.
fn check_scanlines(mut data: &[u8], width: usize, height: u32) -> Result<(), String> {
    const BAD: &str = "HDR: invalid or truncated scanline";
    for _ in 0..height {
        let (tag, tail) = data.split_at_checked(4).ok_or(BAD)?;
        if tag[0..2] == [2, 2] && tag[2] < 128 {
            if usize::from(u16::from_be_bytes([tag[2], tag[3]])) != width {
                return Err("HDR: inconsistent scanline width".into());
            }
            data = tail;
            for _ in 0..4 {
                let mut left = width;
                while left > 0 {
                    let (&code, rest) = data.split_first().ok_or(BAD)?;
                    let code = usize::from(code);
                    let (count, bytes) = if code > 128 {
                        (code - 128, 1)
                    } else {
                        (code, code)
                    };
                    if count == 0 || count > left {
                        return Err(BAD.into());
                    }
                    left -= count;
                    data = rest.get(bytes..).ok_or(BAD)?;
                }
            }
        } else {
            // Flat RGBE and old-style runs. At most two base-256 digits can
            // be necessary for the largest supported width (2048).
            let mut left = width;
            let mut factor = 1;
            while left > 0 {
                let (pixel, rest) = data.split_at_checked(4).ok_or(BAD)?;
                data = rest;
                if pixel[0..3] == [1, 1, 1] {
                    if left == width || factor > 256 {
                        return Err(BAD.into());
                    }
                    left = left
                        .checked_sub(usize::from(pixel[3]) * factor)
                        .ok_or(BAD)?;
                    factor *= 256;
                } else {
                    left -= 1;
                    factor = 1;
                }
            }
        }
    }
    Ok(())
}

pub struct Panorama {
    name: String,
    width: u32,
    pixels: Vec<Point>,
}
impl Panorama {
    pub fn decode(name: &str, bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > MAX_HDR_BYTES {
            return Err("HDR: expected 1 byte to 16 MiB".into());
        }
        let mut payload = bytes;
        let (width, height) = HdrDecoder::new(&mut payload)
            .map_err(|e| format!("HDR: {e}"))?
            .dimensions();
        if !(16..=1024).contains(&height) || width != 2 * height || !width.is_power_of_two() {
            return Err("HDR: expected 2:1 power-of-two panorama, 32x16 to 2048x1024".into());
        }
        check_scanlines(payload, width as usize, height)?;
        let decoder = HdrDecoder::new(bytes).map_err(|e| format!("HDR: {e}"))?;
        let mut pixels = vec![[0.; 3]; (width * height) as usize];
        decoder
            .read_image(bytemuck::cast_slice_mut(&mut pixels))
            .map_err(|e| format!("HDR: {e}"))?;
        if pixels.iter().flatten().any(|v| !(0.0..=65504.).contains(v)) {
            return Err("HDR: radiance outside finite RGBA16Float range".into());
        }
        Ok(Self {
            name: name.into(),
            width,
            pixels,
        })
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn pixels(&self) -> &[Point] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_paths_bad_lobes_nan_and_incompatible_modes() {
        let mut f = SceneFile::parse(include_str!("../../../web/scenes/alloy.json")).unwrap();
        let mut ibl = Ibl {
            source: Radiance::Constant { rgb: [1.; 3] },
            rotation_deg: 0.,
            intensity: 1.,
            background: true,
            local_hits: false,
            diffuse: DiffuseFilter::Sh9,
            quality: IblQuality::High,
            probes: None,
        };
        f.render.channel = Channel::Irradiance;
        assert!(f.validate().is_err());
        f.render.ibl = Some(ibl.clone());
        f.validate().unwrap();
        f.render.shading = Shading::Ggx {
            multiple_scattering: true,
            furnace: true,
        };
        assert!(f.validate().is_err());
        for file in [
            "../a.hdr",
            "x\\a.hdr",
            "bad.exr",
            "https://example.com/a.hdr",
        ] {
            ibl.source = Radiance::Hdr { file: file.into() };
            assert!(ibl.validate().is_err());
        }
        ibl.source = Radiance::Lobe {
            direction: [0.; 3],
            power: 2,
            rgb: [2.; 3],
        };
        assert!(ibl.validate().is_err());
        ibl.source = Radiance::Constant { rgb: [f32::NAN; 3] };
        assert!(ibl.validate().is_err());
    }
    #[test]
    fn scanline_width_and_packet_lengths_match_the_header() {
        let mut bytes = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 16 +X 32\n".to_vec();
        let start = bytes.len();
        bytes.extend([2, 2, 0, 32, 160, 128, 160, 64, 160, 32, 160, 129].repeat(16));
        let map = Panorama::decode("test.hdr", &bytes).unwrap();
        assert_eq!(map.pixels()[0], [1., 0.5, 0.25]);
        for (index, value) in [(15 * 12 + 3, 16), (4, 0), (6, 161), (8, 127)] {
            let mut invalid = bytes.clone();
            invalid[start + index] = value;
            assert!(Panorama::decode("test.hdr", &invalid).is_err());
        }
        assert!(check_scanlines(&[0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 0], 32, 1).is_err());
    }

    #[test]
    fn malformed_and_oversize_hdr_fail_before_allocation() {
        for size in [
            "-Y 1024 +X 1024",
            "-Y 9999 +X 19998",
            "-Y 16 +X 32",
            "+Y 16 +X 32",
        ] {
            let data = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n{size}\n");
            assert!(Panorama::decode("light.hdr", data.as_bytes()).is_err());
        }
    }
}
