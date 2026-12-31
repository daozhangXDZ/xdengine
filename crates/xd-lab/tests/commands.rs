use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn invoke(args: &[&str], stdin: Option<&Value>, ok: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_xd"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(value) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(value.to_string().as_bytes())
            .unwrap();
    }
    let result = child.wait_with_output().unwrap();
    let output: Value = serde_json::from_slice(&result.stdout).expect("one JSON response");
    assert_eq!(result.status.success(), ok, "{output}");
    assert_eq!(output["api"], 1);
    assert_eq!(output["ok"], ok);
    output[if ok { "data" } else { "error" }].clone()
}

#[test]
fn documentation_contract() {
    let index = invoke(&["docs"], None, true);
    let source: Value =
        serde_json::from_str(include_str!("../../../docs/features/index.json")).unwrap();
    assert_eq!(index, source);
    let existing = invoke(&["features"], None, true);
    for row in existing["features"].as_array().unwrap() {
        let doc = index["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == row["id"])
            .unwrap();
        assert_eq!(doc["scene"], row["scene"]);
        assert_eq!(doc["disable"], row["disable"]);
        assert_eq!(doc["status"], "experiment");
    }
    let selected = invoke(&["docs", "eon"], None, true);
    assert_eq!(selected["design"], "docs/features/eon/design.md");
    assert!(selected["acceptance"].as_array().unwrap().len() >= 2);
    invoke(&["docs", "../README.md"], None, false);
    invoke(&["docs", "eon", "extra"], None, false);
}

#[test]
fn roadmap_contract() {
    let plan = invoke(&["roadmap"], None, true);
    assert_eq!(plan["scope"], "planning");
    let focus = plan["focus"].as_str().unwrap();
    assert_eq!(invoke(&["roadmap", focus], None, true)["id"], focus);
    let tasks = plan["tasks"].as_array().unwrap();
    let scenes = invoke(&["list"], None, true);
    for task in tasks {
        assert!(
            scenes
                .as_array()
                .unwrap()
                .iter()
                .any(|scene| scene["id"] == task["baseline"])
        );
    }
    let selected = invoke(&["roadmap", "forward_plus"], None, true);
    assert_eq!(
        Some(&selected),
        tasks.iter().find(|task| task["id"] == "forward_plus")
    );
    assert!(
        invoke(&["roadmap", "unknown"], None, false)["message"]
            .as_str()
            .unwrap()
            .contains("unknown roadmap task")
    );
    invoke(&["roadmap", "forward_plus", "extra"], None, false);
}

#[test]
fn command_contract() {
    let schema = invoke(&["schema"], None, true);
    assert_eq!(schema["additionalProperties"], false);
    let finish = &schema["$defs"]["Finish"];
    assert_eq!(finish["required"], json!(["name"]));
    assert!(finish["properties"]["name"].get("default").is_none());
    assert_eq!(
        finish["properties"]["diffusion_mm"]["items"]["minimum"],
        0.001
    );
    let saved: Value =
        serde_json::from_str(include_str!("../../../docs/scene.schema.json")).unwrap();
    assert_eq!(
        schema, saved,
        "refresh docs/scene.schema.json with make schema"
    );
    let list = invoke(&["list"], None, true);
    let ids = list.as_array().unwrap();
    assert!(ids.len() >= 4);
    for scene in ids {
        let id = scene["id"].as_str().unwrap();
        let report = invoke(&["inspect", id], None, true);
        assert_eq!(report["scene"]["id"], id);
        if id == "camera" {
            assert_eq!(report["images"].as_array().unwrap().len(), 3);
        }
    }
    let mut input = invoke(
        &["inspect", "studio", "--set", "/camera/yaw=0.5"],
        None,
        true,
    )["scene"]
        .take();
    assert_eq!(input["camera"]["yaw"], 0.5);
    assert_eq!(
        invoke(&["validate", "-"], Some(&input), true)["valid"],
        true
    );
    input["unknown"] = json!(1);
    assert!(
        invoke(&["validate", "-"], Some(&input), false)["message"]
            .as_str()
            .unwrap()
            .contains("unknown")
    );
    let error = invoke(
        &["render", "studio", "--set", "/render/width=0"],
        None,
        false,
    );
    assert!(error["message"].as_str().unwrap().contains("/render"));
    let error = invoke(&["validate", "studio", "--set", "/typo=0"], None, false);
    assert!(error["message"].as_str().unwrap().contains("/typo"));
}

#[test]
#[ignore = "requires GPU"]
fn capture_and_bench() {
    let folder = std::env::temp_dir().join(format!("xd-regression-{}", std::process::id()));
    let png = folder.join("frame.png");
    let pfm = folder.join("linear.pfm");
    let data = invoke(
        &[
            "render",
            "camera",
            "--set",
            "/render/width=301",
            "--set",
            "/render/height=189",
            "--out",
            png.to_str().unwrap(),
            "--linear",
            pfm.to_str().unwrap(),
        ],
        None,
        true,
    );
    assert_eq!(data["stats"]["raster"]["opaque_draws"], 12);
    assert!(std::fs::metadata(&png).unwrap().len() > 5000);
    let floats = std::fs::read(&pfm).unwrap();
    let pixels = floats.strip_prefix(b"PF\n301 189\n-1.0\n").unwrap();
    assert_eq!(pixels.len(), 301 * 189 * 12);
    assert!(
        pixels
            .chunks_exact(4)
            .any(|p| f32::from_le_bytes(p.try_into().unwrap()) > 1.)
    );
    let before = std::fs::read(&png).unwrap();
    let data = invoke(
        &[
            "render",
            "kinetic",
            "--tick",
            "32",
            "--out",
            png.to_str().unwrap(),
        ],
        None,
        true,
    );
    assert_eq!(data["stats"]["physics_ticks"], 32);
    assert_ne!(before, std::fs::read(&png).unwrap());
    let data = invoke(
        &["bench", "studio", "--frames", "6", "--warmup", "2"],
        None,
        true,
    );
    assert_eq!(data["frame_ms"].as_array().unwrap().len(), 6);
    assert_eq!(data["stats"]["raster"]["shadow_frames"], 1);
    std::fs::remove_file(png).unwrap();
    std::fs::remove_file(pfm).unwrap();
    std::fs::remove_dir(folder).unwrap();
}

#[test]
fn numeric_preset_contract() {
    let manifest = invoke(&["features"], None, true);
    for (scene, presets) in manifest["presets"].as_object().unwrap() {
        for item in presets.as_array().unwrap() {
            let name = item["id"].as_str().unwrap();
            let data = invoke(&["inspect", scene, "--preset", name], None, true);
            for (path, value) in item["set"].as_object().unwrap() {
                let n = data["scene"].pointer(path).unwrap().as_f64().unwrap();
                assert!((n - value.as_f64().unwrap()).abs() < 1e-6);
            }
        }
    }
    invoke(&["validate", "clay", "--preset", "blue"], None, false);
    let mut file = invoke(&["inspect", "clay"], None, true)["scene"].take();
    let data = invoke(
        &[
            "inspect",
            "clay",
            "--preset",
            "lambert",
            "--set",
            "/finishes/0/diffuse_roughness=0.5",
        ],
        None,
        true,
    );
    assert_eq!(data["scene"]["finishes"][0]["diffuse_roughness"], 0.5);
    assert_eq!(
        file["finishes"][1]["ior"],
        data["scene"]["finishes"][1]["ior"]
    );
    file["finishes"][2]["diffuse_roughness"] = Value::Null;
    let unchanged = file.clone();
    assert!(xd_lab::apply_preset(&mut file, "lambert").is_err());
    assert_eq!(file, unchanged);
}

#[test]
fn sheet_config_and_replay() {
    let original = invoke(&["inspect", "amber"], None, true)["scene"].take();
    let edited = invoke(
        &[
            "inspect",
            "amber",
            "--preset",
            "even",
            "--set",
            "/finishes/0/thin_transmission/thickness_mm=0.25",
        ],
        None,
        true,
    )["scene"]
        .take();
    assert_eq!(
        edited["finishes"][0]["thin_transmission"]["thickness_mm"],
        0.25
    );
    assert_eq!(edited["camera"], original["camera"]);
    let restored = invoke(
        &[
            "inspect", "amber", "--preset", "opaque", "--preset", "steps",
        ],
        None,
        true,
    );
    assert_eq!(restored["scene"], original);
    let mut partial = original.clone();
    partial["finishes"][2]["thin_transmission"] = Value::Null;
    let unchanged = partial.clone();
    assert!(xd_lab::apply_preset(&mut partial, "even").is_err());
    assert_eq!(partial, unchanged);
    for setting in [
        "/finishes/0/thin_transmission/thickness_mm=-1",
        "/finishes/0/thin_transmission/thickness_mm=1001",
        "/finishes/0/thin_transmission/extinction_per_mm=[0,-1,0]",
        "/finishes/0/thin_transmission/extinction_per_mm=[101,1,0]",
        "/finishes/0/thin_transmission/weight=1.1",
        "/finishes/0/thin_transmission/weight=-0.1",
    ] {
        let error = invoke(
            &[
                "validate",
                "amber",
                "--set",
                "/render/finishes=false",
                "--set",
                setting,
            ],
            None,
            false,
        );
        assert!(
            error["message"]
                .as_str()
                .unwrap()
                .contains(setting.split('=').next().unwrap()),
            "{error}"
        );
    }
    for (field, value) in [
        ("mirror", json!(1)),
        ("subsurface", json!(0.5)),
        ("varnish", json!({})),
        ("coat", json!(1)),
        ("sheen", json!([0, 1, 0])),
        ("weave", json!(1)),
        ("iridescence", json!(1)),
        ("flakes", json!(1)),
        ("anisotropy", json!(1)),
    ] {
        let mut row = original["finishes"][0].clone();
        row[field] = value;
        let setting = format!("/finishes/0={row}");
        let error = invoke(&["validate", "amber", "--set", &setting], None, false);
        assert!(
            error["message"]
                .as_str()
                .unwrap()
                .contains("/thin_transmission"),
            "{error}"
        );
    }
    for name in ["bronze", "leaf"] {
        let setting = format!(r#"/finishes/0/name="{name}""#);
        let error = invoke(&["validate", "amber", "--set", &setting], None, false);
        assert!(
            error["message"]
                .as_str()
                .unwrap()
                .contains("planar dielectric")
        );
    }
    let mut proxy = edited;
    proxy["model"] = Value::Null;
    proxy["finishes"].as_array_mut().unwrap().truncate(1);
    proxy["geometry"]["blocks"][0]["material"]["finish"] = json!(0);
    assert_eq!(
        invoke(&["inspect", "-"], Some(&proxy), true)["scene"],
        proxy
    );
    for setting in [
        "/geometry/blocks/0/material/metallic=0.1",
        "/geometry/blocks/0/half_size=[1,1,1]",
        r#"/geometry/spheres=[{"center":[0,0,0],"radius":1,"material":{"base_color":[1,1,1],"metallic":0,"roughness":1,"finish":0}}]"#,
        "/finishes/0/thin_transmission={}",
        "/finishes/0/thin_transmission/extinction_per_mm=[1,1]",
        "/render/path=\"reference\"",
    ] {
        invoke(&["validate", "-", "--set", setting], Some(&proxy), false);
    }
}

#[test]
fn finish_config_contract() {
    let manifest = invoke(&["features"], None, true);
    let mut ids = std::collections::HashSet::new();
    for feature in manifest["features"].as_array().unwrap() {
        assert!(ids.insert(feature["id"].as_str().unwrap()));
        let scene = feature["scene"].as_str().unwrap();
        let setting = feature["disable"].as_str().unwrap();
        invoke(&["validate", scene, "--set", setting], None, true);
    }
    assert_eq!(ids.len(), 27);
    for id in [
        "skin",
        "hair",
        "cornea",
        "stroke_history",
        "nested_dielectric",
        "projected_decals",
        "seascape",
        "alpha_layers",
    ] {
        assert!(ids.contains(id));
    }
    assert!(ids.contains("thin_transmission"));
    invoke(
        &[
            "validate",
            "ink",
            "--set",
            r#"/render/shading={"model":"standard","hatch":1}"#,
        ],
        None,
        false,
    );
    for setting in [
        "/render/shading/bands=1",
        "/render/shading/hatch=-1",
        "/render/shading/ink_width=5",
        "/render/shading/cool=[0,0,1.1]",
        "/render/path=\"reference\"",
    ] {
        let error = invoke(&["validate", "ink", "--set", setting], None, false);
        assert!(
            error["message"]
                .as_str()
                .unwrap()
                .contains("/render/shading")
        );
    }
    invoke(
        &[
            "validate",
            "film",
            "--set",
            r#"/render={"path":"forward","width":960,"height":600,"channel":"beauty","exposure":0,"smooth":true,"samples":1,"shading":{"model":"ggx","multiple_scattering":true,"furnace":false}}"#,
        ],
        None,
        false,
    );
    let report = invoke(&["inspect", "film"], None, true);
    let primitives = report["primitives"].as_array().unwrap();
    assert!(
        primitives
            .iter()
            .any(|p| p["material_name"] == "titanium" && p["finish"] == 0)
    );
    for (id, setting, expected) in [
        ("film", "/finishes/0/film_nm=-1", "/finishes/0/film_nm"),
        ("film", "/finishes/0/name=\"unknown\"", "unknown GLB"),
        (
            "mirror",
            "/geometry/blocks/0/material/finish=9",
            "index out of range",
        ),
        (
            "film",
            r#"/finishes/0={"name":"titanium","mirror":1}"#,
            "mirror GLB",
        ),
        ("velvet", "/finishes/0/name=\"lagoon\"", "unique"),
        (
            "clay",
            "/finishes/0/diffuse_roughness=1.1",
            "diffuse_roughness",
        ),
        (
            "patina",
            "/finishes/0/varnish/thickness_um=-1",
            "thickness_um",
        ),
        ("patina", "/finishes/0/varnish/texture=99", "texture"),
        (
            "patina",
            "/finishes/0/varnish/absorption_per_mm=[-1,2,3]",
            "absorption_per_mm",
        ),
        ("patina", "/finishes/0/varnish/texture=null", "texture"),
        (
            "clay",
            r#"/finishes/0={"name":"terracotta","varnish":{"base_scale":0}}"#,
            "normalTexture",
        ),
        ("wax", "/finishes/0/diffusion_mm=[1,0,1]", "diffusion_mm"),
        ("wax", "/render/path=\"reference\"", "forward only"),
    ] {
        let error = invoke(&["validate", id, "--set", setting], None, false);
        assert!(
            error["message"].as_str().unwrap().contains(expected),
            "{setting}: {error}"
        );
    }
    let mut scene = invoke(&["inspect", "studio"], None, true)["scene"].take();
    scene["finishes"] = json!([{"name":"top","mirror":1.0}]);
    scene["geometry"]["blocks"][0]["material"]["finish"] = json!(0);
    invoke(&["validate", "-"], Some(&scene), true);
    scene["geometry"]["blocks"][1]["material"]["finish"] = json!(0);
    let error = invoke(&["validate", "-"], Some(&scene), false);
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("one horizontal")
    );
}

#[test]
fn validate_counts_all_history_instances_before_rendering() {
    let mut data: Value =
        serde_json::from_str(include_str!("../../../web/scenes/passage.json")).unwrap();
    let block = data["geometry"]["blocks"][0].clone();
    let model = data["model"].take();
    data["geometry"]["blocks"] = json!(vec![&block; 2048]);
    invoke(&["validate", "-"], Some(&data), true);
    data["geometry"]["blocks"]
        .as_array_mut()
        .unwrap()
        .push(block);
    let error = invoke(&["validate", "-"], Some(&data), false);
    assert!(error["message"].as_str().unwrap().contains("2048"));
    data["geometry"]["blocks"].as_array_mut().unwrap().pop();
    data["model"] = model;
    let mut file: xd_scene::SceneFile = serde_json::from_value(data).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web/scenes")
        .join(file.model.as_ref().unwrap());
    let imported = xd_scene::load_glb(&std::fs::read(path).unwrap()).unwrap();
    let count: usize = imported.primitives.iter().map(|p| p.transforms.len()).sum();
    file.geometry.blocks.truncate(2048 - count + 1);
    file.validate().unwrap();
    assert!(file.validate_model(&imported).unwrap_err().contains("2048"));
    file.render.stroke_history = 0.;
    file.validate_model(&imported).unwrap();
    file.render.stroke_history = 0.6;
    file.geometry.blocks.pop();
    file.validate_model(&imported).unwrap();
}

#[test]
#[ignore = "requires two logical GPU devices"]
fn stale_gpu_cannot_mutate_finishes_or_resolve_queries() {
    use xd_rhi::Gpu;
    let instance = wgpu::Instance::default();
    let owner = pollster::block_on(Gpu::request_with(&instance, None, true)).unwrap();
    let other = pollster::block_on(Gpu::request(&instance, None)).unwrap();
    assert_ne!(owner.generation, other.generation);
    let mut file =
        xd_scene::SceneFile::parse(include_str!("../../../web/scenes/patina.json")).unwrap();
    file.render.width = 32;
    file.render.height = 32;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/scenes/patina.glb");
    let model = xd_scene::load_glb(&std::fs::read(path).unwrap()).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut session = xd_lab::Session::new(&owner, format, file, &model).unwrap();
    let view = test_view(&owner, format);
    session.render(&owner, &view).unwrap();
    let original = session.file().finishes.clone();
    let mut next = original[0].clone();
    next.ior = 1.71;
    assert_eq!(
        session.edit_finish(&other, 0, next).unwrap_err(),
        "stale device generation"
    );
    assert_eq!(
        session.preset(&other, "thin").unwrap_err(),
        "stale device generation"
    );
    assert_eq!(session.file().finishes, original);
    assert!(session.timing_buffer(&other).is_none());
    assert_eq!(
        session.timing_buffer(&owner).is_some(),
        owner
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
    );
    session.preset(&owner, "thin").unwrap();
    assert_ne!(session.file().finishes, original);
    session.render(&owner, &view).unwrap();
}

#[test]
fn portable_pipeline_defaults_and_validation_before_device_creation() {
    // The input predates render.pipeline. Nested overrides must work even on stdin.
    let raw: Value = serde_json::from_str(include_str!("../../../web/scenes/studio.json")).unwrap();
    let base = invoke(&["inspect", "-"], Some(&raw), true);
    let options = &base["scene"]["render"]["pipeline"];
    assert_eq!(options["schedule"], "fixed");
    assert_eq!(options["lights"], "all");
    assert_eq!(options["store"], "discard");
    assert_eq!(options["submission"], "direct");
    let lamp = json!({"id":"key","position":[2,3,1],"range_m":5,"color":[1,0.7,0.4],"candela":100});
    let lamps = format!("/lighting/local=[{lamp}]");
    let data = invoke(
        &[
            "inspect",
            "-",
            "--set",
            &lamps,
            "--set",
            r#"/render/pipeline/lights="clustered""#,
            "--set",
            "/render/pipeline/tile=8",
            "--set",
            "/render/pipeline/capacity=1",
        ],
        Some(&raw),
        true,
    );
    let scene = &data["scene"];
    assert_eq!(scene["lighting"]["local"][0]["id"], "key");
    assert_eq!(scene["render"]["pipeline"]["capacity"], 1);
    assert_eq!(
        invoke(&["inspect", "-"], Some(scene), true)["scene"],
        *scene
    );
    for item in [
        "/render/pipeline/slices=0",
        "/render/pipeline/tile=13",
        "/render/pipeline/capacity=129",
        "/render/pipeline/ambient_scale=-1",
        "/render/pipeline/indirect_capacity=65537",
        r#"/render/path="reference""#,
        "/lighting/local/0/range_m=0",
    ] {
        invoke(&["validate", "-", "--set", item], Some(scene), false);
    }
    let duplicate = format!("/lighting/local=[{lamp},{lamp}]");
    invoke(&["validate", "-", "--set", &duplicate], Some(&raw), false);
    invoke(&["validate", "wax", "--set", &lamps], None, false);
    invoke(&["validate", "headland", "--set", &lamps], None, false);
    invoke(&["validate", "ink", "--set", &lamps], None, false);
}

fn test_view(owner: &xd_rhi::Gpu, format: wgpu::TextureFormat) -> wgpu::TextureView {
    let target = owner.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen test"),
        size: wgpu::Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    target.create_view(&Default::default())
}

#[test]
#[ignore = "requires GPU"]
fn probe_pages_restore_linear_light_and_reject_stale_bakes() {
    let gpu = pollster::block_on(xd_rhi::Gpu::request(&wgpu::Instance::default(), None)).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let view = test_view(&gpu, format);
    let mut file =
        xd_scene::SceneFile::parse(include_str!("../../../web/scenes/atrium.json")).unwrap();
    file.render.width = 32;
    file.render.height = 32;
    file.render.channel = xd_scene::Channel::Irradiance;
    let model = xd_scene::Model::default();
    let mut session = xd_lab::Session::new(&gpu, format, file.clone(), &model).unwrap();
    let sample = |session: &mut xd_lab::Session| {
        session.render(&gpu, &view).unwrap();
        let data = xd_lab::offscreen::read_pixels(&gpu, session.linear().unwrap()).unwrap();
        data.chunks_exact(2)
            .enumerate()
            .filter(|(i, _)| i % 4 != 3)
            .map(|(_, c)| {
                let linear =
                    half::f16::from_le_bytes([c[0], c[1]]).to_f32() * session.linear_scale();
                assert!(linear.is_finite());
                linear
            })
            .collect::<Vec<_>>()
    };
    let delta = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0., f32::max)
    };
    let before = sample(&mut session);
    assert!(before.iter().any(|v| *v > 0.1));
    let mut config = file.render.ibl.clone().unwrap();
    config.probes.as_mut().unwrap().missing_pages = vec![7, 8];
    session.edit_ibl(config.clone()).unwrap();
    let lost = sample(&mut session);
    config.probes.as_mut().unwrap().missing_pages.clear();
    session.edit_ibl(config).unwrap();
    let restored = sample(&mut session);
    eprintln!(
        "probe eviction delta {} restore delta {}",
        delta(&before, &lost),
        delta(&before, &restored)
    );
    assert!(delta(&before, &lost) > 0.01);
    assert!(delta(&before, &restored) < 0.001);
    assert_eq!(session.stats()["ibl"]["probes"]["page_writes"], 4);

    // Raw Forward clients can pass a different, independently valid SceneFile.
    let grid = |f: &mut xd_scene::SceneFile, nx, pages| {
        let g = f.render.ibl.as_mut().unwrap().probes.as_mut().unwrap();
        g.counts = [nx, 2, 2];
        g.missing_pages = pages;
    };
    grid(&mut file, 2, vec![]);
    file.render.channel = xd_scene::Channel::Beauty;
    let mut raw = xd_render::Forward::new(&gpu, &file, &model, format).unwrap();
    raw.render(&gpu, &view, &file, &file.geometry).unwrap();
    let scale = raw.linear_scale();
    assert!(scale > 1.);
    let mut changed = file.clone();
    grid(&mut changed, 3, vec![2]);
    changed.validate().unwrap();
    assert!(
        raw.render(&gpu, &view, &changed, &changed.geometry)
            .is_err()
    );
    grid(&mut changed, 2, vec![999]);
    assert!(
        raw.render(&gpu, &view, &changed, &changed.geometry)
            .is_err()
    );
    changed = file.clone();
    changed.render.ibl.as_mut().unwrap().rotation_deg = 90.;
    assert!(
        raw.render(&gpu, &view, &changed, &changed.geometry)
            .is_err()
    );
    let mut snapshot = file.geometry.clone();
    snapshot.blocks[0].center[1] -= 0.5;
    assert!(raw.render(&gpu, &view, &file, &snapshot).is_err());
    snapshot = file.geometry.clone();
    snapshot.block_rotations.push([0., 1., 0., 0.]);
    assert!(raw.render(&gpu, &view, &file, &snapshot).is_err());
    assert_eq!(raw.linear_scale(), scale);
    changed = file.clone();
    grid(&mut changed, 2, vec![0]);
    changed.geometry.spheres.push(changed.geometry.spheres[0]);
    assert!(
        raw.render(&gpu, &view, &changed, &changed.geometry)
            .is_err()
    );
    assert_eq!(raw.probe_report().unwrap()["page_writes"], 0);
    assert_eq!(raw.linear_scale(), scale);
    raw.render(&gpu, &view, &file, &file.geometry).unwrap();

    let mut disabled = file.clone();
    disabled.render.ibl = None;
    let mut plain = xd_render::Forward::new(&gpu, &disabled, &model, format).unwrap();
    assert!(plain.render(&gpu, &view, &file, &file.geometry).is_err());
    file.render.channel = xd_scene::Channel::ProbeWeight;
    assert!(plain.render(&gpu, &view, &file, &file.geometry).is_err());
    let mut absent = file.clone();
    absent.render.channel = xd_scene::Channel::Beauty;
    absent.render.ibl.as_mut().unwrap().source = xd_scene::Radiance::Hdr {
        file: "missing.hdr".into(),
    };
    let mut fallback = xd_render::Forward::new(&gpu, &absent, &model, format).unwrap();
    fallback
        .render(&gpu, &view, &absent, &absent.geometry)
        .unwrap();
    absent.render.channel = xd_scene::Channel::ProbeWeight;
    assert!(
        fallback
            .render(&gpu, &view, &absent, &absent.geometry)
            .is_err()
    );
}
