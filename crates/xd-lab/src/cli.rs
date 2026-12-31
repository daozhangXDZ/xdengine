//! Non-interactive CLI. stdout is always one JSON document, including on errors.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::Instant,
};
use xd_lab::{Session, offscreen::read_pixels};
#[path = "audit.rs"]
mod audit;
#[path = "sequence.rs"]
mod sequence;
use xd_rhi::Gpu;
use xd_scene::{MAX_GLB_BYTES, MAX_HDR_BYTES, Model, Panorama, SceneFile, load_glb};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn main() {
    match run() {
        Ok(data) => println!("{}", json!({"api":1,"ok":true,"data":data})),
        Err(error) => {
            println!(
                "{}",
                json!({"api":1,"ok":false,"error":{"message":error.to_string()}})
            );
            std::process::exit(1);
        }
    }
}

fn help() -> Value {
    json!({
        "commands":{
            "list":"List bundled scenes",
            "docs":"List feature documentation or look up one feature ID, including draft designs. No GPU required.",
            "roadmap":"Show planned stages and experiments, or one task by ID. No GPU required.",
            "features":"Describe material and imaging experiments, demo IDs, A/B overrides, sources and limits without a GPU",
            "recover":"Destroy and recreate device, replay CPU state and compare linear RGB",
            "capabilities":"Report adapter, pipeline limits, supported input and output formats",
            "schema":"Return the versioned JSON Schema",
            "bake":"Export static box visibility and 9 or 18 world-space irradiance coefficients without a GPU",
            "inspect":"Resolve config and inspect GLB without a GPU",
            "validate":"Check schema, scene constraints and assets without a GPU",
            "render":"Render PNG, optionally also linear RGB PFM",
            "sequence":"Offline Forward replay. Writes independent PNG/PFM tracks and take.json",
            "bench":"Measure per-frame host submit + GPU completion in milliseconds"
        },
        "scene":"First positional argument after command: bundled ID, JSON path or - for stdin (default studio)",
        "options":{"--audit":"render: on | off, check GPU light lists against projected spheres","--max-dimension":"render/recover: simulate a lower texture ceiling","--max-bindings":"render/recover: lower binding ceiling","--timestamps":"bench: on | off, native Forward main pass","--preset":"Scene-specific numeric edits from features.presets, applied in argument order",
         "--set":"/json/pointer=JSON, repeatable, existing fields only",
         "--out":"render: .png file, sequence: directory","--linear":"render: .pfm file, unexposed mean",
         "--tick":"render: fixed physics step, sequence: first tick on a 120 Hz clock (0..3600)",
         "--fps":"sequence: 30 | 60 | 120","--ipd-mm":"sequence: stereo eye separation, 0 for mono",
         "--aovs":"sequence: comma-separated channels, default beauty","--pq-white":"sequence: nits per linear unit, 0 disables PQ",
         "--orbit":"sequence: yaw radians/s","--pan":"sequence: target x m/s","--zoom":"sequence: distance m/s",
         "--mode":"bench: static | orbit | physics","--frames":"bench: 1..10000, sequence: timeline up to 3600 ticks","--warmup":"bench: 0..1000"},
        "examples":["./xd list","./xd docs eon","./xd render patina --preset thin","./xd roadmap forward_plus","./xd render camera --out camera.png","./xd inspect studio --set /render/exposure=-1","./xd bench kinetic --mode physics"]
    })
}

fn scenes() -> PathBuf {
    env::var_os("XD_SCENES").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/scenes"),
        PathBuf::from,
    )
}

fn read_config(input: &str) -> Result<(Value, PathBuf)> {
    let path = if input == "-" {
        PathBuf::from("-")
    } else if input.ends_with(".json") {
        input.into()
    } else {
        scenes().join(format!("{input}.json"))
    };
    let mut text = String::new();
    let source: Box<dyn Read> = if input == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?)
    };
    source.take(2_097_153).read_to_string(&mut text)?;
    if text.len() > 2_097_152 {
        return Err("scene exceeds 2 MiB".into());
    }
    Ok((
        serde_json::from_str(&text)?,
        path.parent().unwrap_or(Path::new(".")).into(),
    ))
}
fn list() -> Result<Value> {
    let mut paths = fs::read_dir(scenes())?.collect::<io::Result<Vec<_>>>()?;
    paths.sort_by_key(|e| e.file_name());
    let mut result = Vec::new();
    for entry in paths {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            let file = SceneFile::parse(&fs::read_to_string(&path)?)?;
            result.push(json!({"id":file.id,"title":file.title,"description":file.description,"physics":file.physics,"model":file.model}));
        }
    }
    Ok(json!(result))
}
fn features() -> Value {
    serde_json::from_str(xd_lab::FEATURES).expect("built-in features manifest")
}
fn lookup(cmd: &str, id: Option<String>) -> Result<Value> {
    let (data, collection, kind) = match cmd {
        "docs" => (
            include_str!("../../../docs/features/index.json"),
            "features",
            "feature documentation",
        ),
        _ => (
            include_str!("../../../web/roadmap.json"),
            "tasks",
            "roadmap task",
        ),
    };
    let plan: Value = serde_json::from_str(data)?;
    let Some(id) = id else {
        return Ok(plan);
    };
    plan[collection]
        .as_array()
        .expect("built-in index")
        .iter()
        .find(|task| task["id"] == id)
        .cloned()
        .ok_or_else(|| format!("unknown {kind} {id}").into())
}

fn run() -> Result<Value> {
    let mut args = env::args().skip(1).peekable();
    let command = args.next().unwrap_or_else(|| "help".into());
    let cmd = command.as_str();
    if matches!(
        cmd,
        "help" | "--help" | "-h" | "list" | "schema" | "capabilities" | "features"
    ) && args.peek().is_some()
    {
        return Err("unexpected argument".into());
    }
    match cmd {
        "help" | "--help" | "-h" => return Ok(help()),
        "list" => return list(),
        "features" => return Ok(features()),
        "docs" | "roadmap" => {
            let id = args.next();
            if args.next().is_some() {
                return Err(format!("{cmd} expects at most one ID").into());
            }
            return lookup(cmd, id);
        }
        "capabilities" => {
            let gpu = pollster::block_on(Gpu::request(&wgpu::Instance::default(), None))?;
            let caps = gpu.capabilities();
            let manifest = features();
            let ids: Vec<_> = manifest["features"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| !matches!(f["kind"].as_str(), Some("shading" | "optics" | "output")))
                .map(|f| &f["id"])
                .collect();
            return Ok(
                json!({"adapter":gpu.adapter.get_info().name,"backend":format!("{:?}",caps.backend),
                    "max_texture_dimension_2d":caps.max_dimension,"max_pixels":4194304,
                    "device":gpu.report(),"hardware_ray_query_enabled":false, "timestamps_enabled":false,
                    "forward":{"channels":["beauty","direct","albedo","normal","roughness","depth","coat_normal","coverage","thickness","diffuse_furnace","object_id","motion","depth_meters","reprojection","local_visibility","light_count","local_lux","irradiance","ibl_diffuse","ibl_specular","probe_weight"],
                        "ibl":{"probes":{"orders":["sh9","sh18"],"max_axis":16,"max_static_blocks":31,"binding_count":21,"fallback":"global_diffuse"},"sources":["constant","lobe","hdr"],"diffuse":["sh9","cosine"],"quality":["balanced","high"],"hdr_max_bytes":MAX_HDR_BYTES,"local_hits":{"shapes":["sphere","block"],"max_static":32},"fallback":"studio"},
                        "shading":["standard","ggx","illustration"],"tones":["cel","gooch"],
                        "pipeline":{"schedule":["fixed","graph"],"lights":["all","tiled","clustered"],"max_lights":1024,"local_shadow_views":24,"submission":["direct","indirect"],"store":["discard","retain"]},"glb_alpha":["OPAQUE","MASK","BLEND"],"stroke_history_max_instances":2048,"environment":{"cloud_steps_max":32,"water":true},
                        "formats":["png","pfm"],"finishes":ids,"max_finishes":256,"max_mirrors":1,"glb_max_bytes":MAX_GLB_BYTES,"max_shapes":4096},
                    "reference":{"channels":["beauty","direct","albedo","normal"],"formats":["png","pfm"],
                        "optics":["nested_dielectric","projected_decals"],"max_shapes":32,"max_samples":xd_render::MAX_SAMPLES,"glb":false},
                    "sequence":{"fps":[30,60,120],"stereo":"off_axis","hdr":"BT.2020 PQ PNG16"},"physics":{"hz":120,"max_dynamic_spheres":256}
                }),
            );
        }
        "schema" => return Ok(xd_scene::scene_schema()),
        "inspect" | "bake" | "validate" | "render" | "bench" | "sequence" | "recover" => {}
        _ => return Err(format!("unknown command {cmd}, try help").into()),
    }
    let input = args
        .next_if(|s| !s.starts_with("--"))
        .unwrap_or_else(|| "studio".into());
    let (mut value, base) = read_config(&input)?;
    // Materialize only optional defaults whose paths are part of the public contract.
    if let Some(r) = value.get_mut("render").and_then(Value::as_object_mut) {
        if let Some(ibl) = r.entry("ibl").or_insert(Value::Null).as_object_mut() {
            ibl.entry("probes").or_insert(Value::Null);
        }
        let defaults = json!(xd_scene::PipelineOptions::default());
        if let Some(opts) = r
            .entry("pipeline")
            .or_insert(defaults.clone())
            .as_object_mut()
        {
            for (key, field) in defaults.as_object().unwrap() {
                opts.entry(key).or_insert(field.clone());
            }
        }
    }
    if let Some(l) = value.get_mut("lighting").and_then(Value::as_object_mut) {
        l.entry("local").or_insert(json!([]));
    }
    let mut limits = [u32::MAX; 2];
    let mut audit = false;
    let mut timestamps = false;
    let mut out = String::from("artifacts/frame.png");
    let mut take = sequence::Take {
        folder: "artifacts/take".into(),
        frames: 1,
        fps: 60,
        layers: "beauty".into(),
        ..Default::default()
    };
    let mut linear = None;
    let mut tick = None;
    let (mut frames, mut warmup, mut mode) = (120u32, 20u32, String::from("orbit"));
    while let Some(flag) = args.next() {
        let v = args
            .next()
            .ok_or_else(|| format!("{flag} requires a value"))?;
        match flag.as_str() {
            "--frames" if cmd == "sequence" => take.frames = v.parse()?,
            "--out" if cmd == "sequence" => {
                if v.trim().is_empty() {
                    return Err("missing output directory".into());
                }
                take.folder = v;
            }
            "--fps" if cmd == "sequence" => take.fps = v.parse()?,
            "--ipd-mm" if cmd == "sequence" => take.ipd = v.parse()?,
            "--tick" if cmd == "sequence" => take.tick = v.parse()?,
            "--aovs" if cmd == "sequence" => take.layers = v,
            "--pq-white" if cmd == "sequence" => take.white = v.parse()?,
            "--orbit" if cmd == "sequence" => take.orbit = v.parse()?,
            "--zoom" if cmd == "sequence" => take.zoom = v.parse()?,
            "--pan" if cmd == "sequence" => take.pan = v.parse()?,
            "--preset" => xd_lab::apply_preset(&mut value, &v)?,
            "--set" => {
                let (pointer, literal) = v.split_once('=').ok_or("expected /pointer=JSON")?;
                let field = value
                    .pointer_mut(pointer)
                    .ok_or_else(|| format!("unknown field {pointer}"))?;
                *field = serde_json::from_str(literal).map_err(|e| format!("{pointer}: {e}"))?;
            }
            "--out" if cmd == "render" && v.ends_with(".png") => out = v,
            "--linear" if cmd == "render" && v.ends_with(".pfm") => linear = Some(v),
            "--max-dimension" if matches!(cmd, "render" | "recover") => limits[0] = v.parse()?,
            "--max-bindings" if matches!(cmd, "render" | "recover") => limits[1] = v.parse()?,
            "--audit" if cmd == "render" => {
                audit = match v.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return Err("expected on or off".into()),
                }
            }
            "--timestamps" if cmd == "bench" => {
                timestamps = match v.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return Err("expected on or off".into()),
                }
            }
            "--tick" if matches!(cmd, "render" | "recover") => tick = Some(v.parse::<u32>()?),
            "--mode" if cmd == "bench" => mode = v,
            "--frames" if cmd == "bench" => frames = v.parse()?,
            "--warmup" if cmd == "bench" => warmup = v.parse()?,
            _ => return Err(format!("invalid {cmd} option {flag} {v}").into()),
        }
    }
    let file: SceneFile = serde_json::from_value(value)?;
    file.validate()?;
    let mut model = if let Some(name) = &file.model {
        let path = base.join(name);
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .take(MAX_GLB_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        load_glb(&bytes).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        Model::default()
    };
    if let Some(name) = file.hdr_name() {
        let path = base.join(name);
        match fs::File::open(&path) {
            Ok(input) => {
                let mut bytes = Vec::new();
                input
                    .take(MAX_HDR_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)?;
                model.panorama = Some(
                    Panorama::decode(name, &bytes)
                        .map_err(|e| format!("{}: {e}", path.display()))?,
                );
            }
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    && !matches!(cmd, "validate" | "inspect" | "bake") => {}
            Err(e) => return Err(format!("{}: {e}", path.display()).into()),
        }
    }
    file.validate_model(&model)?;
    if cmd == "bake" {
        return Ok(xd_render::bake_probes(&file, &model)?);
    }
    if cmd == "validate" {
        return Ok(json!({"id":file.id,"valid":true}));
    }
    if cmd == "inspect" {
        return Ok(
            json!({"scene":file,"hdr_size":model.panorama.as_ref().map(|m|[m.width(),m.width()/2]),"primitives":model.primitives.iter().map(|p|json!({
            "material_name":p.material_name,"finish":file.finish_index(p),"vertices":p.mesh.vertices.len(),"indices":p.mesh.indices.len(),"instances":p.transforms.len(),
            "bounds":[p.mesh.bounds.min,p.mesh.bounds.max],"textures":p.textures,"samplers":p.samplers,"alpha":p.alpha
        })).collect::<Vec<_>>(),"images":model.images.iter().map(|i|[i.width,i.height]).collect::<Vec<_>>()}),
        );
    }
    if !(1..=10000).contains(&frames)
        || warmup > 1000
        || !matches!(mode.as_str(), "static" | "orbit" | "physics")
    {
        return Err("invalid benchmark parameters".into());
    }
    if tick.is_some_and(|n| n > 3600) {
        return Err("expected 0..3600 ticks".into());
    }
    if !file.physics && (tick.is_some() || mode == "physics") {
        return Err("physics disabled".into());
    }
    if file.render.path == xd_scene::Path::Reference
        && cmd == "bench"
        && mode != "orbit"
        && frames + warmup > file.render.samples
    {
        return Err("reference supports at most /render/samples static frames".into());
    }
    let device_start = Instant::now();
    let gpu = pollster::block_on(Gpu::request_with(
        &wgpu::Instance::default(),
        None,
        timestamps,
    ))?;
    let device_ms = device_start.elapsed().as_secs_f64() * 1000.;
    Session::admit(&gpu, &file, &model, limits)?;
    let [width, height] = [file.render.width, file.render.height];
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let make_target = |gpu: &Gpu| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CLI frame"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    let target = make_target(&gpu);
    if cmd == "sequence" {
        return take.record(&gpu, &target, &file, &model);
    }
    let view = target.create_view(&Default::default());
    let setup = Instant::now();
    let mut session = Session::new(&gpu, format, file, &model)?;
    let setup_ms = setup.elapsed().as_secs_f64() * 1000.;
    let info = gpu.adapter.get_info();
    let mut result = json!({"adapter":info.name,"backend":format!("{:?}",info.backend)});
    result["device"] = gpu.report();
    if cmd == "recover" {
        if let Some(n) = tick {
            session.seek(n)?;
        }
        session.render(&gpu, &view)?;
        let a = sequence::linear_pixels(&gpu, &session)?;
        let before = session.stats();
        drop(view);
        drop(target);
        gpu.device.destroy();
        let other = pollster::block_on(Gpu::request(&wgpu::Instance::default(), None))?;
        let output = make_target(&other);
        let target_view = output.create_view(&Default::default());
        if session.render(&other, &target_view).is_ok() {
            return Err("stale GPU accepted".into());
        }
        let mut fresh = session.rebuild(&other, format, &model)?;
        fresh.render(&other, &target_view)?;
        let b = sequence::linear_pixels(&other, &fresh)?;
        let mut max = 0.0f32;
        for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
            let delta = (x - y).abs();
            if !delta.is_finite() {
                return Err("nonfinite recovery readback".into());
            }
            max = max.max(delta);
        }
        return Ok(
            json!({"before":before,"stats":fresh.stats(),"device":other.report(),"max_linear_error":max,"stale_rejected":true}),
        );
    }
    if cmd == "bench" {
        let mut times = Vec::new();
        let mut submits = Vec::new();
        let mut waits = Vec::new();
        for i in 0..warmup + frames {
            let start = Instant::now();
            if mode == "orbit" {
                session.orbit(if i % 240 < 120 { 0.005 } else { -0.005 }, 0., 0.);
            }
            if mode == "physics" {
                if !session.moving {
                    session.launch()?;
                }
                session.advance(1. / 60.);
            }
            session.render(&gpu, &view)?;
            let submitted = timestamps.then(Instant::now);
            gpu.device.poll(wgpu::PollType::Wait)?;
            let end = Instant::now();
            let duration = end.duration_since(start).as_secs_f64() * 1000.;
            if i == 0 {
                result["startup_ms"] =
                    json!({"device":device_ms,"session":setup_ms,"first_frame_wait":duration});
            }
            if i >= warmup {
                times.push(duration);
                if let Some(sent) = submitted {
                    submits.push(sent.duration_since(start).as_secs_f64() * 1000.);
                    waits.push(end.duration_since(sent).as_secs_f64() * 1000.);
                }
            }
        }
        if timestamps {
            result["host_submit_ms"] = json!(submits);
            result["host_wait_ms"] = json!(waits);
            result["gpu_main_ms"] = if let Some(buffer) = session.timing_buffer(&gpu) {
                let slice = buffer.slice(u64::from(warmup) * 16..u64::from(warmup + frames) * 16);
                let (tx, rx) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |v| {
                    let _ = tx.send(v);
                });
                gpu.device.poll(wgpu::PollType::Wait)?;
                rx.recv()??;
                let mut values = Vec::new();
                for sample in slice.get_mapped_range().chunks_exact(16) {
                    let a = u64::from_le_bytes(sample[..8].try_into()?);
                    let b = u64::from_le_bytes(sample[8..].try_into()?);
                    if let Some(t) = b.checked_sub(a).filter(|v| *v > 0) {
                        values.push(t as f64 * f64::from(gpu.queue.get_timestamp_period()) * 1e-6);
                    }
                }
                buffer.unmap();
                values.sort_by(f64::total_cmp);
                if values.is_empty() {
                    Value::Null
                } else {
                    json!({"valid":values.len(),"rejected":frames as usize-values.len(),"p50":values[(values.len()-1)/2],"p95":values[(95*values.len()).div_ceil(100)-1],"sorted":values})
                }
            } else {
                Value::Null
            };
        }
        result["frame_ms"] = json!(times);
        times.sort_by(f64::total_cmp);
        let p = |q: usize| times[(times.len() * q).div_ceil(100) - 1];
        result["bench"] = json!({"mode":mode,"frames":frames,"warmup":warmup,"metric":"host_frame_wait_ms",
                                "p50":p(50),"p95":p(95),"p99":p(99)});
    } else {
        if let Some(count) = tick {
            session.launch()?;
            for i in 0..count {
                if i + 1 == count
                    && matches!(
                        session.file().render.channel,
                        xd_scene::Channel::Motion | xd_scene::Channel::Reprojection
                    )
                {
                    session.render(&gpu, &view)?;
                }
                session.advance(1. / 120.);
            }
        }
        let samples = if session.file().render.path == xd_scene::Path::Reference {
            session.file().render.samples
        } else {
            1
        };
        for _ in 0..samples {
            session.render(&gpu, &view)?;
        }
        if audit {
            result["audit"] = audit::check(&gpu, &session)?;
        }
        let bytes = read_pixels(&gpu, &target)?;
        sequence::write_sdr(&out, width, height, &bytes)?;
        result["png"] = json!(out);
        if let Some(path) = linear {
            let rgb = sequence::linear_pixels(&gpu, &session)?;
            sequence::write_pfm(&path, width, height, &rgb)?;
            result["pfm"] = json!(path);
        }
    }
    result["stats"] = session.stats();
    Ok(result)
}
fn create(path: &str) -> io::Result<io::BufWriter<fs::File>> {
    if let Some(dir) = Path::new(path).parent() {
        fs::create_dir_all(dir)?;
    }
    Ok(io::BufWriter::new(fs::File::create(path)?))
}
