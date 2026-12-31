//! One browser device. Switching scenes replaces only the resources of the session.
use crate::{Pipeline, Session};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;
use wgpu::{Surface, SurfaceConfiguration, SurfaceError};
use xd_rhi::Gpu;
use xd_scene::{Channel, Model, Panorama, SceneFile, load_glb};

fn assets(file: &SceneFile, asset: &[u8], hdr: &[u8]) -> Result<Model, String> {
    let mut model = if asset.is_empty() {
        Model::default()
    } else {
        load_glb(asset)?
    };
    if !hdr.is_empty() {
        model.panorama = Some(Panorama::decode(
            file.hdr_name().ok_or("unexpected HDR data")?,
            hdr,
        )?);
    }
    Ok(model)
}

#[wasm_bindgen]
pub struct Lab {
    gpu: Gpu,
    canvas: HtmlCanvasElement,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    session: Option<Session>,
}

#[wasm_bindgen]
impl Lab {
    pub async fn open(canvas: HtmlCanvasElement) -> Result<Lab, JsValue> {
        console_error_panic_hook::set_once();
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| e.to_string())?;
        let gpu = Gpu::request(&instance, Some(&surface)).await?;
        let config = surface
            .get_default_config(&gpu.adapter, canvas.width(), canvas.height())
            .ok_or("No canvas format")?;
        Ok(Self {
            gpu,
            canvas,
            surface,
            config,
            session: None,
        })
    }

    pub fn device_info(&self) -> String {
        self.gpu.report().to_string()
    }
    pub fn mark_lost(&self) {
        self.gpu.mark_lost();
    }
    pub fn destroy_device(&self) {
        self.gpu.device.destroy();
    }
    pub fn restore(&mut self, old: &mut Lab, asset: &[u8], hdr: &[u8]) -> Result<(), JsValue> {
        let previous = old.session.as_mut().ok_or("No scene")?;
        let model = assets(previous.file(), asset, hdr)?;
        let session = previous.rebuild(&self.gpu, self.config.format, &model)?;
        self.configure_surface([session.file.render.width, session.file.render.height]);
        self.session = Some(session);
        Ok(())
    }
    pub fn load(&mut self, config: &str, asset: &[u8], hdr: &[u8]) -> Result<(), JsValue> {
        let file = SceneFile::parse(config)?;
        let model = assets(&file, asset, hdr)?;
        let size = [file.render.width, file.render.height];
        let next = Session::new(&self.gpu, self.config.format, file, &model)?;
        self.configure_surface(size);
        self.session = Some(next);
        Ok(())
    }
    /// Replace only the lighting resources, preserving the active physics snapshot.
    pub fn switch_ibl(&mut self, value: &str, asset: &[u8], hdr: &[u8]) -> Result<(), JsValue> {
        let current = self.session.as_mut().ok_or("No scene")?;
        let mut file = current.file().clone();
        file.render.ibl = serde_json::from_str(value).map_err(|e| e.to_string())?;
        if file.render.channel.is_ibl()
            && (file.render.ibl.is_none() || (file.hdr_name().is_some() && hdr.is_empty()))
        {
            file.render.channel = Channel::Beauty;
        }
        if file.render.ibl.is_some()
            && let xd_scene::Shading::Ggx { furnace, .. } = &mut file.render.shading
        {
            *furnace = false;
        }
        file.validate()?;
        let model = assets(&file, asset, hdr)?;
        let next = current.rebuild_for(&self.gpu, self.config.format, &model, file)?;
        self.session = Some(next);
        Ok(())
    }
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        let session = self.session.as_mut().ok_or("No scene")?;
        let mut file = session.file.clone();
        file.render.width = width;
        file.render.height = height;
        file.validate()?;
        match &mut session.pipeline {
            Pipeline::Forward(f) => f.resize(&self.gpu, [width, height])?,
            Pipeline::Reference(r) => r.resize(&self.gpu, [width, height])?,
        }
        session.file = file;
        self.configure_surface([width, height]);
        Ok(())
    }
    pub fn orbit(&mut self, dx: f32, dy: f32, zoom: f32) -> Result<(), JsValue> {
        let session = self.session.as_mut().ok_or("No scene")?;
        if ![dx, dy, zoom].iter().all(|v| v.is_finite()) {
            return Err("invalid orbit".into());
        }
        session.orbit(dx, dy, zoom);
        Ok(())
    }
    pub fn display(&mut self, channel: &str, ev: f32, smooth: bool) -> Result<(), JsValue> {
        let session = self.session.as_mut().ok_or("No scene")?;
        let channel: Channel = serde_json::from_value(serde_json::Value::String(channel.into()))
            .map_err(|e| e.to_string())?;
        if matches!(session.pipeline, Pipeline::Reference(_)) && !channel.supports_reference() {
            return Err("unsupported reference channel".into());
        }
        if channel == Channel::Reprojection && session.file.render.stroke_history == 0. {
            return Err("reprojection needs history".into());
        }
        if channel == Channel::ProbeWeight
            && session
                .file
                .render
                .ibl
                .as_ref()
                .and_then(|i| i.probes.as_ref())
                .is_none()
        {
            return Err("probe_weight requires probes".into());
        }
        if channel.is_ibl()
            && !matches!(&session.pipeline,Pipeline::Forward(f) if f.ibl_report().is_some())
        {
            return Err("IBL diagnostic requires a loaded environment".into());
        }
        if !(-4.0..=4.0).contains(&ev) {
            return Err("invalid exposure".into());
        }
        session.file.render.channel = channel;
        session.file.render.exposure = ev;
        session.file.render.smooth = smooth;
        Ok(())
    }
    pub fn features(&self) -> String {
        crate::FEATURES.into()
    }
    pub fn preset(&mut self, id: &str) -> Result<String, JsValue> {
        let session = self.session.as_mut().ok_or("No scene")?;
        session.preset(&self.gpu, id)?;
        serde_json::to_string(&session.file.finishes).map_err(|e| e.to_string().into())
    }
    pub fn finish(&mut self, index: usize, value: &str) -> Result<(), JsValue> {
        let next = serde_json::from_str(value).map_err(|e| e.to_string())?;
        self.session
            .as_mut()
            .ok_or("No scene")?
            .edit_finish(&self.gpu, index, next)?;
        Ok(())
    }
    pub fn shading(&mut self, value: &str) -> Result<(), JsValue> {
        let next = serde_json::from_str(value).map_err(|e| e.to_string())?;
        self.session
            .as_mut()
            .ok_or("No scene")?
            .edit_shading(next)?;
        Ok(())
    }
    pub fn seek(&mut self, tick: u32) -> Result<(), JsValue> {
        self.session.as_mut().ok_or("No scene")?.seek(tick)?;
        Ok(())
    }
    pub fn intensity(&mut self, id: &str, cd: f32) -> Result<(), JsValue> {
        self.session
            .as_mut()
            .ok_or("No scene")?
            .set_light_intensity(&self.gpu, id, cd)?;
        Ok(())
    }
    /// Compare parsed f32 values, including full edits round-tripped through JS.
    pub fn needs_probe_bake(&self, value: &str) -> Result<bool, JsValue> {
        let next: xd_scene::Ibl = serde_json::from_str(value).map_err(|e| e.to_string())?;
        let current = self
            .session
            .as_ref()
            .and_then(|s| s.file().render.ibl.as_ref())
            .ok_or("No IBL")?;
        current.check_source(&next)?;
        Ok(current.probes.is_some() && next.probes.is_some() && !current.same_probe_bake(&next))
    }
    pub fn ibl(&mut self, value: &str) -> Result<String, JsValue> {
        let next = serde_json::from_str(value).map_err(|e| e.to_string())?;
        let session = self.session.as_mut().ok_or("No scene")?;
        session.edit_ibl(next)?;
        serde_json::to_string(&session.file().render.ibl).map_err(|e| e.to_string().into())
    }
    pub fn time(&mut self, seconds: f32) -> Result<(), JsValue> {
        self.session.as_mut().ok_or("No scene")?.set_time(seconds)?;
        Ok(())
    }
    pub fn water_height(&self, x: f32, z: f32) -> Result<f32, JsValue> {
        if !x.is_finite() || !z.is_finite() || x.abs() > 10000. || z.abs() > 10000. {
            return Err("invalid water query".into());
        }
        let env = self
            .session
            .as_ref()
            .ok_or("No scene")?
            .file
            .render
            .environment
            .ok_or("No environment")?;
        env.height(x, z).ok_or_else(|| "No water".into())
    }
    pub fn pause_roll(&mut self) -> Result<(), JsValue> {
        self.session.as_mut().ok_or("No scene")?.pause_roll()?;
        Ok(())
    }
    pub fn launch(&mut self) -> Result<(), JsValue> {
        self.session.as_mut().ok_or("No scene")?.launch()?;
        Ok(())
    }
    pub fn stats(&self) -> Result<String, JsValue> {
        Ok(self.session.as_ref().ok_or("No scene")?.stats().to_string())
    }
    pub fn config(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.as_ref().ok_or("No scene")?.file)
            .map_err(|e| e.to_string().into())
    }
    #[wasm_bindgen(getter)]
    pub fn motion_tick(&self) -> u32 {
        self.session
            .as_ref()
            .map_or(0, |s| s.ticks.min(u64::from(u32::MAX)) as u32)
    }
    #[wasm_bindgen(getter)]
    pub fn moving(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.moving)
    }

    pub fn tick(&mut self, seconds: f64) -> Result<u32, JsValue> {
        let s = self.session.as_mut().ok_or("No scene")?;
        s.advance(seconds);
        if s.moving
            && let Some(sim) = s.simulation.as_mut()
        {
            sim.interpolate();
        }
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(SurfaceError::Outdated | SurfaceError::Lost) => {
                self.surface.configure(&self.gpu.device, &self.config);
                return Ok(0);
            }
            Err(SurfaceError::Timeout) => return Ok(0),
            Err(e) => return Err(e.to_string().into()),
        };
        let view = frame.texture.create_view(&Default::default());
        let n = s.render(&self.gpu, &view)?;
        frame.present();
        Ok(n)
    }
}
impl Lab {
    fn configure_surface(&mut self, [width, height]: [u32; 2]) {
        if self.canvas.width() != width {
            self.canvas.set_width(width);
        }
        if self.canvas.height() != height {
            self.canvas.set_height(height);
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.gpu.device, &self.config);
    }
}
