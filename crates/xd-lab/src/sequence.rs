//! Deterministic, pass-major offline replay. No readbacks enter the live render loop.
use super::{Result, create};
use serde_json::{Value, json};
use std::io::Write;
use xd_lab::{Session, offscreen::read_pixels};
use xd_rhi::Gpu;
use xd_scene::{Channel, Model, SceneFile};

#[derive(Default)]
pub(super) struct Take {
    pub folder: String,
    pub frames: u32,
    pub fps: u32,
    pub tick: u32,
    pub ipd: f32,
    pub pan: f32,
    pub orbit: f32,
    pub zoom: f32,
    pub white: f32,
    pub layers: String,
}
impl Take {
    fn validate(&self, file: &SceneFile) -> Result<Vec<(String, Channel)>> {
        if !matches!(self.fps, 30 | 60 | 120)
            || self.frames == 0
            || self.frames > 3601
            || self.tick > 3600
            || self.tick + (self.frames - 1) * (120 / self.fps) > 3600
            || !(0.0..=200.).contains(&self.ipd)
            || !(0.0..=10000.).contains(&self.white)
            || [self.pan, self.zoom, self.orbit]
                .iter()
                .any(|v| !v.is_finite())
        {
            return Err("sequence: use 30/60/120 fps, ticks 0..3600, eye separation 0..200 mm, white 0..10000 nits".into());
        }
        if file.render.path != xd_scene::Path::Forward {
            return Err("sequence requires forward".into());
        }
        let mut list = Vec::new();
        for name in self.layers.split(',') {
            let channel = serde_json::from_value(Value::from(name))?;
            if list.iter().any(|(_, c)| *c == channel) {
                return Err("duplicate layer".into());
            }
            let mut check = file.clone();
            check.render.channel = channel;
            check.validate()?;
            list.push((name.to_owned(), channel));
        }
        if self.white > 0. && !list.iter().any(|(_, c)| *c == Channel::Beauty) {
            return Err("PQ output requires beauty".into());
        }
        // Camera and time are affine. Validate both ends before writing a take.
        for step in [self.tick, self.tick + (self.frames - 1) * (120 / self.fps)] {
            let mut check = file.clone();
            check.camera = self.camera_at(file, step);
            if let Some(env) = &mut check.render.environment {
                env.time_s += step as f32 / 120.;
            }
            check.validate()?;
        }
        Ok(list)
    }

    fn camera_at(&self, file: &SceneFile, tick: u32) -> xd_scene::Camera {
        let time = tick as f32 / 120.;
        let mut cam = file.camera;
        cam.target[0] += self.pan * time;
        cam.yaw += self.orbit * time;
        cam.distance += self.zoom * time;
        cam
    }

    pub fn record(
        &self,
        gpu: &Gpu,
        target: &wgpu::Texture,
        file: &SceneFile,
        model: &Model,
    ) -> Result<Value> {
        let layers = self.validate(file)?;
        if file.hdr_name().is_some()
            && model.panorama.is_none()
            && layers.iter().any(|(_, c)| c.is_ibl())
        {
            return Err("IBL diagnostic requires a loaded environment".into());
        }
        let mut ibl = None;
        let eyes = if self.ipd > 0. {
            vec![("L", -self.ipd * 0.0005), ("R", self.ipd * 0.0005)]
        } else {
            vec![("C", file.render.eye_offset_m)]
        };
        let mut tracks = Vec::new();
        let view = target.create_view(&Default::default());
        let (w, h) = (target.width(), target.height());
        for (eye, offset) in eyes {
            for (name, channel) in &layers {
                let mut source = file.clone();
                source.render.channel = *channel;
                source.render.eye_offset_m = offset;
                let mut session = Session::new(gpu, target.format(), source, model)?;
                if file.physics {
                    session.launch()?;
                }
                let mut stamps = Vec::new();
                let mut elapsed = 0;
                for i in 0..self.frames {
                    let tick = self.tick + i * (120 / self.fps);
                    while elapsed < tick {
                        session.advance(1. / 120.);
                        elapsed += 1;
                    }
                    session.set_camera(self.camera_at(file, tick))?;
                    if let Some(env) = file.render.environment {
                        session.set_time(env.time_s + tick as f32 / 120.)?;
                    }
                    session.render(gpu, &view)?;
                    let stem = format!("{eye}-{name}-{i:05}");
                    let path = format!("{}/{stem}", self.folder);
                    let png = read_pixels(gpu, target)?;
                    write_sdr(&format!("{path}.png"), w, h, &png)?;
                    let hdr = linear_pixels(gpu, &session)?;
                    write_pfm(&format!("{path}.pfm"), w, h, &hdr)?;
                    if self.white > 0. && *channel == Channel::Beauty {
                        write_pq(&format!("{path}-pq.png"), w, h, &hdr, self.white)?;
                    }
                    let stats = session.stats();
                    if file.render.ibl.is_some() && ibl.is_none() {
                        ibl = stats.get("ibl").cloned();
                        // Each track is exported in restored, unscaled units.
                        if let Some(Value::Object(map)) = &mut ibl {
                            map.remove("linear_scale");
                        }
                    }
                    stamps.push(json!({"stem":stem,"tick":tick,"simulation_tick":session.ticks,
                       "updated_views":stats["pipeline"]["updated_views"],"passes":stats["pipeline"]["graph"]["passes"],
                       "camera":session.file().camera,"shadow_updated":stats["raster"]["shadow_updated"],
                       "history_valid":stats["raster"]["history_valid"],
                       "motion":stats["motion"]}));
                }
                tracks
                    .push(json!({"eye":eye,"eye_offset_m":offset,"channel":name,"frames":stamps}));
            }
        }
        let dest = format!("{}/take.json", self.folder);
        let mut data = json!({"version":1,"source":file,"fps":self.fps,"ipd_mm":self.ipd,"frames":self.frames,
            "sdr":"sRGB PNG","linear":"linear sRGB PFM or unscaled AOV","pq_white_nits":self.white,
            "tracks":tracks});
        let mut report = json!({"manifest":dest,"frames":self.frames,"tracks":tracks.len(),
            "fps":self.fps,"adapter":gpu.adapter.get_info().name});
        if let Some(ibl) = ibl {
            data["ibl"] = ibl.clone();
            report["ibl"] = ibl;
        }
        let mut writer = create(&dest)?;
        serde_json::to_writer_pretty(&mut writer, &data)?;
        writer.flush()?;
        Ok(report)
    }
}

pub fn write_sdr(path: &str, w: u32, h: u32, data: &[u8]) -> Result<()> {
    let mut encoder = png::Encoder::new(create(path)?, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()?;
    Ok(())
}

pub fn linear_pixels(gpu: &Gpu, session: &Session) -> Result<Vec<[f32; 3]>> {
    let texture = session.linear().ok_or("missing linear target")?;
    let scale = session.linear_scale();
    let bytes = read_pixels(gpu, texture)?;
    let size = if texture.format() == wgpu::TextureFormat::Rgba32Float {
        4
    } else {
        2
    };
    let mut pixels = Vec::with_capacity(bytes.len() / (4 * size));
    for pixel in bytes.chunks_exact(4 * size) {
        let mut rgb = [0.; 3];
        for (v, component) in rgb.iter_mut().zip(pixel.chunks_exact(size)) {
            *v = if size == 4 {
                f32::from_le_bytes(component.try_into()?)
            } else {
                half::f16::from_le_bytes(component.try_into()?).to_f32()
            };
            *v *= scale;
            if !v.is_finite() {
                return Err("non-finite HDR radiance".into());
            }
        }
        pixels.push(rgb);
    }
    Ok(pixels)
}
pub fn write_pfm(path: &str, w: u32, h: u32, pixels: &[[f32; 3]]) -> Result<()> {
    let mut writer = create(path)?;
    writeln!(writer, "PF\n{w} {h}\n-1.0")?;
    for row in pixels.chunks_exact(w as usize).rev() {
        for c in row.iter().flatten() {
            writer.write_all(&c.to_le_bytes())?;
        }
    }
    writer.flush()?;
    Ok(())
}

// ST 2084 inverse EOTF, full-range codes. Use double precision on the CPU.
fn pq(nits: f64) -> u16 {
    let p = (nits / 10000.).clamp(0., 1.).powf(2610. / 16384.);
    let code = ((3424. / 4096. + 2413. / 128. * p) / (1. + 2392. / 128. * p)).powf(2523. / 32.);
    (65535. * code).round() as u16
}

fn write_pq(path: &str, w: u32, h: u32, pixels: &[[f32; 3]], white: f32) -> Result<()> {
    let mut bytes = Vec::with_capacity(pixels.len() * 6);
    for rgb in pixels {
        let [r, g, b] = rgb.map(f64::from);
        let wide = [
            0.627404 * r + 0.329283 * g + 0.043313 * b,
            0.069097 * r + 0.919540 * g + 0.011363 * b,
            0.016391 * r + 0.088013 * g + 0.895596 * b,
        ];
        for c in wide {
            bytes.extend(pq(c * f64::from(white)).to_be_bytes());
        }
    }
    let mut png = png::Encoder::new(create(path)?, w, h);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Sixteen);
    let mut writer = png.write_header()?;
    writer.write_chunk(png::chunk::ChunkType(*b"cICP"), &[9, 16, 0, 1])?;
    writer.write_image_data(&bytes)?;
    writer.finish()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn absolute_luminance() {
        for (n, c) in [
            (0., 0),
            (100., 33297),
            (1000., 49271),
            (10000., 65535),
            (20000., 65535),
        ] {
            assert!(super::pq(n).abs_diff(c) <= 1);
        }
    }
}
