//! Shared session and host-independent reporting for CLI and browser.
#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
pub mod offscreen;

use serde_json::{Value, json};
use xd_physics::Simulation;
use xd_render::{Forward, Renderer, Settings, View};
use xd_rhi::Gpu;
use xd_scene::{Channel, Model, Path, Scene, SceneFile};

pub const FEATURES: &str = include_str!("../../../web/features.json");

/// Resolve the same numeric JSON Pointer edits on raw CLI inputs and live sessions.
pub fn apply_preset(scene: &mut Value, id: &str) -> Result<(), String> {
    let catalog: Value = serde_json::from_str(FEATURES).expect("built-in feature catalog");
    let key = scene["id"].as_str().ok_or("missing scene id")?;
    let changes = catalog["presets"][key]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["id"] == id))
        .and_then(|item| item["set"].as_object())
        .ok_or_else(|| format!("unknown preset {id} for {key}"))?;
    for (path, value) in changes {
        if !path.starts_with("/finishes/")
            || !value.is_number()
            || !scene.pointer(path).is_some_and(Value::is_number)
        {
            return Err(format!("preset {id} requires numeric field {path}"));
        }
    }
    for (path, value) in changes {
        *scene.pointer_mut(path).unwrap() = value.clone();
    }
    Ok(())
}

enum Pipeline {
    Forward(Box<Forward>),
    Reference(Box<Renderer>),
}

pub struct Session {
    generation: u32,
    file: SceneFile,
    pipeline: Pipeline,
    simulation: Option<Simulation>,
    pub moving: bool,
    pub frames: u64,
    pub samples: u32,
    pub ticks: u64,
    shadow_frames: u64,
    missing_uv: Vec<bool>,
    missing_normal: Vec<bool>,
    invalid_sheet: Vec<bool>,
}
impl Session {
    pub fn new(
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        file: SceneFile,
        model: &Model,
    ) -> Result<Self, String> {
        Self::admit(gpu, &file, model, [u32::MAX; 2])?;
        file.validate()?;
        file.validate_model(model)?;
        let simulation = if let Some(cfg) = file.motion {
            Some(Simulation::with_motion(file.geometry.clone(), cfg)?)
        } else {
            file.physics.then(|| Simulation::new(file.geometry.clone()))
        };
        // The renderer allocates the full fixed topology once. Export retains only authored data.
        let expanded;
        let render_file = if let (Some(_), Some(sim)) = (file.motion, &simulation) {
            expanded = SceneFile {
                motion: None,
                geometry: sim.scene().clone(),
                ..file.clone()
            };
            &expanded
        } else {
            &file
        };
        let pipeline = match file.render.path {
            Path::Forward => {
                Pipeline::Forward(Box::new(Forward::new(gpu, render_file, model, format)?))
            }
            Path::Reference => {
                Pipeline::Reference(Box::new(Renderer::for_scene(gpu, &file, format)?))
            }
        };
        let mut missing_uv = vec![false; file.finishes.len()];
        let mut missing_normal = vec![false; file.finishes.len()];
        let mut invalid_sheet = vec![false; file.finishes.len()];
        for p in &model.primitives {
            if let Some(i) = file.finish_index(p) {
                missing_uv[i] |= !p.has_uv;
                missing_normal[i] |= p.textures[2].is_none();
                // Active sheets have already passed validate_model. Retain the
                // eligibility of other bindings for edits after releasing the GLB.
                if !file.finishes[i].transmits() {
                    invalid_sheet[i] |= !p.supports_thin_transmission();
                }
            }
        }
        Ok(Self {
            generation: gpu.generation,
            missing_uv,
            missing_normal,
            invalid_sheet,
            file,
            pipeline,
            simulation,
            moving: false,
            frames: 0,
            samples: 0,
            ticks: 0,
            shadow_frames: 0,
        })
    }
    pub fn admit(
        gpu: &Gpu,
        file: &SceneFile,
        model: &Model,
        limits: [u32; 2],
    ) -> Result<(), String> {
        let r = &file.render;
        let mut dim = r.width.max(r.height);
        for img in &model.images {
            dim = dim.max(img.width).max(img.height);
        }
        if let Some(map) = &model.panorama {
            dim = dim.max(map.width());
        }
        let slots = if r.path == Path::Forward {
            dim = dim.max(1024);
            if r.ibl.is_some() && (file.hdr_name().is_none() || model.panorama.is_some()) {
                if r.ibl.as_ref().is_some_and(|i| i.probes.is_some()) {
                    21
                } else {
                    20
                }
            } else if file.lighting.local.is_empty()
                && r.pipeline.lights == xd_scene::LightMode::All
            {
                if r.stroke_history > 0. {
                    13
                } else if matches!(r.shading, xd_scene::Shading::Illustration { .. }) {
                    10
                } else {
                    9
                }
            } else {
                16
            }
        } else {
            // Reference uses bindings 0 and 1. The optical group only uses 0.
            2
        };
        gpu.admit(dim, slots, limits)
    }
    /// A new generation gets fresh GPU resources. Transfer CPU state only after successful construction.
    pub fn rebuild(
        &mut self,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        model: &Model,
    ) -> Result<Self, String> {
        self.rebuild_for(gpu, format, model, self.file.clone())
    }
    // Callers clone the running file and only replace render parameters. The
    // simulation, interpolation and tick counter stay on the same timeline.
    fn rebuild_for(
        &mut self,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        model: &Model,
        file: SceneFile,
    ) -> Result<Self, String> {
        let mut next = Self::new(gpu, format, file, model)?;
        std::mem::swap(&mut next.simulation, &mut self.simulation);
        next.moving = self.moving;
        next.ticks = self.ticks;
        Ok(next)
    }
    pub fn file(&self) -> &SceneFile {
        &self.file
    }
    pub fn scene(&self) -> &Scene {
        self.simulation
            .as_ref()
            .map_or(&self.file.geometry, Simulation::scene)
    }
    pub fn list_buffer(&self) -> Option<&wgpu::Buffer> {
        match &self.pipeline {
            Pipeline::Forward(f) => f.list_buffer(),
            _ => None,
        }
    }
    pub fn timing_buffer(&self, gpu: &Gpu) -> Option<wgpu::Buffer> {
        gpu.check_generation(self.generation).ok()?;
        match &self.pipeline {
            Pipeline::Forward(f) => f.timing_buffer(gpu),
            _ => None,
        }
    }
    /// Scale the stored RGB of the last rendered frame before reading its linear values.
    pub fn linear_scale(&self) -> f32 {
        match &self.pipeline {
            Pipeline::Forward(f) => f.linear_scale(),
            Pipeline::Reference(_) => 1.,
        }
    }
    /// The underlying linear target. Multiply its RGB by `linear_scale()`.
    pub fn linear(&self) -> Option<&wgpu::Texture> {
        match &self.pipeline {
            Pipeline::Forward(f) => Some(f.linear()),
            Pipeline::Reference(r) => Some(r.linear()),
        }
    }
    pub fn launch(&mut self) -> Result<(), String> {
        if self.moving {
            return Err("simulation already active".into());
        }
        self.simulation
            .as_mut()
            .ok_or("physics disabled")?
            .launch_with_velocity(self.file.launch_velocity);
        if self.file.motion.is_some()
            && self.ticks > 0
            && let Pipeline::Forward(renderer) = &mut self.pipeline
        {
            renderer.reset_history();
        }
        self.moving = true;
        Ok(())
    }
    /// Stop on the last completed physics step, discarding display interpolation.
    pub fn pause_roll(&mut self) -> Result<(), String> {
        if self.file.launch_velocity.is_none() {
            return Err("no velocity playback".into());
        }
        let sim = self.simulation.as_mut().ok_or("physics disabled")?;
        sim.sample_current();
        self.moving = false;
        Ok(())
    }
    /// Rebuild CPU state and display the exact completed tick, without interpolation.
    pub fn seek(&mut self, tick: u32) -> Result<(), String> {
        if !self.file.physics || tick > 3600 {
            return Err("seek requires physics and 0..3600 ticks".into());
        }
        self.simulation = Some(if let Some(cfg) = self.file.motion {
            Simulation::with_motion(self.file.geometry.clone(), cfg)?
        } else {
            Simulation::new(self.file.geometry.clone())
        });
        self.moving = false;
        self.ticks = 0;
        self.launch()?;
        for _ in 0..tick {
            self.advance(1. / 120.);
        }
        self.moving = false;
        if let Pipeline::Forward(renderer) = &mut self.pipeline {
            renderer.reset_history();
        }
        Ok(())
    }
    pub fn advance(&mut self, seconds: f64) {
        if self.moving
            && let Some(sim) = &mut self.simulation
        {
            self.ticks += u64::from(sim.advance(seconds));
            self.moving = !sim.resting();
        }
    }
    pub fn set_camera(&mut self, camera: xd_scene::Camera) -> Result<(), String> {
        let old = std::mem::replace(&mut self.file.camera, camera);
        if let Err(e) = self.file.validate() {
            self.file.camera = old;
            return Err(e);
        }
        Ok(())
    }
    /// Intensity does not change the projection or caster set.
    pub fn set_light_intensity(&mut self, gpu: &Gpu, id: &str, cd: f32) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        let Pipeline::Forward(renderer) = &mut self.pipeline else {
            return Err("lights require Forward".into());
        };
        let lights = &mut self.file.lighting.local;
        let index = lights
            .iter()
            .position(|l| l.id == id)
            .ok_or("unknown light id")?;
        renderer.update_intensity(gpu, index, cd)?;
        lights[index].candela = cd;
        Ok(())
    }
    /// Photometric parameters do not invalidate the world-space convolution.
    pub fn edit_ibl(&mut self, next: xd_scene::Ibl) -> Result<(), String> {
        let current = self.file.render.ibl.as_mut().ok_or("no IBL configured")?;
        if !matches!(&self.pipeline,Pipeline::Forward(f) if f.ibl_report().is_some()) {
            return Err("IBL source unavailable".into());
        }
        current.check_reuse(&next)?;
        let previous = std::mem::replace(current, next);
        if let Err(error) = self.file.validate() {
            self.file.render.ibl = Some(previous);
            return Err(error);
        }
        Ok(())
    }
    pub fn set_time(&mut self, seconds: f32) -> Result<(), String> {
        if !(0.0..=86400.).contains(&seconds) {
            return Err("time must be 0..86400 s".into());
        }
        let environment = self
            .file
            .render
            .environment
            .as_mut()
            .ok_or("no environment")?;
        environment.time_s = seconds;
        Ok(())
    }
    pub fn orbit(&mut self, dx: f32, dy: f32, zoom: f32) {
        let camera = &mut self.file.camera;
        camera.yaw += dx;
        camera.pitch = (camera.pitch + dy).clamp(-1.54, 1.54);
        camera.distance = (camera.distance + zoom).clamp(0.05, 10000.);
    }
    pub fn render(&mut self, gpu: &Gpu, view: &wgpu::TextureView) -> Result<u32, String> {
        gpu.check_generation(self.generation)?;
        let file = &self.file;
        let r = &file.render;
        let scene = self
            .simulation
            .as_ref()
            .map_or(&file.geometry, Simulation::scene);
        self.samples = match &mut self.pipeline {
            Pipeline::Forward(renderer) => {
                renderer.render(gpu, view, file, scene)?;
                self.shadow_frames += u64::from(renderer.stats().shadow_updated);
                1
            }
            Pipeline::Reference(renderer) => {
                let camera = file.camera;
                let [x, y, z] = file.lighting.sun;
                let settings = Settings {
                    yaw: camera.yaw,
                    pitch: camera.pitch,
                    distance: camera.distance,
                    target: camera.target,
                    fov_y_degrees: camera.fov_y_degrees,
                    sun: [x, y, z, file.lighting.intensity],
                    exposure: r.exposure,
                    smooth: r.smooth,
                    sample_limit: r.samples,
                    view: match r.channel {
                        Channel::Beauty => View::Beauty,
                        Channel::Direct => View::Direct,
                        Channel::Albedo => View::Albedo,
                        Channel::Normal => View::Normal,
                        _ => return Err("unsupported channel".into()),
                    },
                };
                renderer.render(gpu, view, scene, settings)?
            }
        };
        self.frames += 1;
        Ok(self.samples)
    }
    /// Change numeric parameters in-place. Changes to attachment requirements use load.
    pub fn edit_finish(
        &mut self,
        gpu: &Gpu,
        index: usize,
        next: xd_scene::Finish,
    ) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        let Pipeline::Forward(renderer) = &self.pipeline else {
            return Err("finishes require forward".into());
        };
        let current = self
            .file
            .finishes
            .get(index)
            .ok_or("finish index out of bounds")?;
        if next.transmits() && self.invalid_sheet[index] {
            return Err(format!(
                "/finishes/{index}/thin_transmission: incompatible GLB binding"
            ));
        }
        if !current.same_surface_binding(&next)
            || current.name != next.name
            || current.varnish_texture() != next.varnish_texture()
            || (self.missing_normal[index] && next.needs_base_normal())
            || (current.mirror > 0.) != (next.mirror > 0.)
            || (current.subsurface > 0.) != (next.subsurface > 0.)
            || (self.missing_uv[index]
                && (next.anisotropy > 0. || next.weave > 0. || next.flakes > 0.))
        {
            return Err("changed binding, UV or pass requirements, reload scene".into());
        }
        let previous = std::mem::replace(&mut self.file.finishes[index], next);
        if let Err(error) = self
            .file
            .validate()
            .and_then(|()| renderer.update_finish(gpu, index, &self.file.finishes[index]))
        {
            self.file.finishes[index] = previous;
            return Err(error);
        }
        Ok(())
    }
    /// Presets can span several finishes. Restore any earlier rows on a rejected edit.
    pub fn preset(&mut self, gpu: &Gpu, id: &str) -> Result<(), String> {
        gpu.check_generation(self.generation)?;
        if !self.file.render.finishes {
            return Err("enable finishes before comparing presets".into());
        }
        let mut data = json!({"id":self.file.id, "finishes":self.file.finishes});
        apply_preset(&mut data, id)?;
        let rows: Vec<xd_scene::Finish> =
            serde_json::from_value(data["finishes"].take()).map_err(|e| e.to_string())?;
        let mut undo = Vec::new();
        for (index, next) in rows.into_iter().enumerate() {
            if self.file.finishes[index] == next {
                continue;
            }
            let old = self.file.finishes[index].clone();
            if let Err(error) = self.edit_finish(gpu, index, next) {
                for (i, row) in undo {
                    self.edit_finish(gpu, i, row)?;
                }
                return Err(error);
            }
            undo.push((index, old));
        }
        Ok(())
    }
    /// Only changes uniforms. A different shading model changes pipeline resources.
    pub fn edit_shading(&mut self, next: xd_scene::Shading) -> Result<(), String> {
        let old = self.file.render.shading;
        if std::mem::discriminant(&old) != std::mem::discriminant(&next) {
            return Err("changed shading model, reload scene".into());
        }
        self.file.render.shading = next;
        if let Err(e) = self.file.validate() {
            self.file.render.shading = old;
            return Err(e);
        }
        Ok(())
    }
    pub fn stats(&self) -> Value {
        let mut report = json!({
            "device_generation":self.generation,"scene_submitted":self.frames>0,
            "shading":self.file.render.shading,
            "id":self.file.id,"path":self.file.render.path,"channel":self.file.render.channel,
            "width":self.file.render.width,"height":self.file.render.height,
            "submitted_frames":self.frames,"samples":self.samples,"physics_ticks":self.ticks,"moving":self.moving,
        });
        if self.file.launch_velocity.is_some() {
            report["sphere_centers"] = json!(
                self.scene()
                    .spheres
                    .iter()
                    .map(|s| s.center)
                    .collect::<Vec<_>>()
            );
        }
        if let Some(m) = self.simulation.as_ref().and_then(Simulation::motion) {
            let events: Vec<_> = m
                .events
                .iter()
                .map(|e| {
                    json!({
                        "tick":e.tick, "objects":["sphere:0",e.other], "point":e.point,
                        "normal":e.normal, "impulse_ns":e.impulse,
                    })
                })
                .collect();
            report["motion"] = json!({
                "tick":m.tick, "root":m.root, "knees":m.knees, "ankles":m.ankles,
                "velocity":m.velocity, "ball":m.ball, "ball_velocity":m.ball_velocity,
                "cloth_tip":m.cloth_tip, "particles":m.particles, "fragments":m.fragments,
                "fracture_tick":m.fracture_tick, "events":events, "dropped_events":m.dropped_events,
            });
        }
        if let Some(env) = self.file.render.environment {
            report["environment"] =
                json!({"time_s":env.time_s,"height_at_origin_m":env.height(0.,0.)});
        }
        if let Pipeline::Forward(renderer) = &self.pipeline {
            report["pipeline"] = renderer.pipeline_report();
            if let Some(config) = &self.file.render.ibl {
                let mut status=renderer.ibl_report().cloned().unwrap_or_else(||json!({
                    "active":false,"fallback":"studio","reason":"HDR unavailable","resident_bytes":0,"precompute_dispatches":0
                }));
                if let Some(probes) = renderer.probe_report() {
                    status["probes"] = probes;
                }
                status["settings"] = json!(config);
                status["linear_scale"] = json!(renderer.linear_scale());
                report["ibl"] = status;
            }
            let extra = report["pipeline"]["updated_views"]
                .as_u64()
                .unwrap_or_default() as u32;
            let s = renderer.stats();
            report["raster"] = json!({"instances":s.instances,"triangles":s.triangles,"opaque_draws":s.batches,"blended_draws":s.blended_draws,"alpha_primitives":s.alpha_primitives,
                "shadow_frames":self.shadow_frames,"shadow_updated":s.shadow_updated,"geometry_bytes":s.geometry_bytes,
                "u32_batches":s.u32_batches,"history_bytes":s.history_bytes,"history_valid":s.history_valid,"environment_draws":s.environment_draws,"contour_passes":s.contour_passes,"ggx_lut_bytes":s.ggx_lut_bytes,
                "mirror_draws":s.mirror_draws,"diffusion_passes":s.diffusion_passes,"finish_bytes":s.finish_bytes,
                "draws_last_frame":s.batches*(1+u32::from(s.shadow_updated)+extra)+1+s.mirror_draws+s.diffusion_passes+s.contour_passes+s.environment_draws+s.blended_draws});
        }
        if let Pipeline::Reference(renderer) = &self.pipeline {
            report["reference"] = json!({
                "history_bytes": 32 * self.file.render.width * self.file.render.height,
                "optics_bytes": renderer.optics_bytes(),
                "optics": self.file.optics.as_ref().map(|o| json!({
                    "media": o.media.len(), "decals": o.decals.len(), "decals_enabled": o.decals_enabled,
                    "interface_limit": o.interface_limit, "refraction": o.refraction,
                    "absorption": o.absorption, "shadow_mode": o.shadow_mode, "probe": o.probe,
                    "radiance_clamp": o.radiance_clamp,
                })),
            });
        }
        report
    }
}
