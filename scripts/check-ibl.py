"""Linear readback tests for distant light and bounded near-field visibility."""
from copy import deepcopy
import json
from math import atan, degrees, hypot, pi, sqrt, tan
from pathlib import Path
import runpy

# Use exactly the same CLI failure checks and finite, little-endian PFM reader as M5.
tools = runpy.run_path(str(Path(__file__).with_name("check-pipeline.py")))
call, pfm = tools["call"], tools["pfm"]
BASE = json.loads((tools["SCENES"]/"laguna.json").read_text(encoding="utf-8"))
OUT = tools["ROOT"]/"artifacts"/"ibl"
OUT.mkdir(parents=True, exist_ok=True)
SIZE = 65
RGB = [2, 1, .25]
WHITE = [1, 1, 1]


def sample_scene():
    data = deepcopy(BASE)
    data["render"].update(width=SIZE, height=SIZE, exposure=0)
    data["render"]["ibl"].update(source=dict(kind="constant", rgb=RGB), rotation_deg=0,
                                 local_hits=False)
    data["camera"] = dict(target=[0, 0, 0], yaw=0, pitch=0, distance=3, fov_y_degrees=32)
    data["geometry"] = dict(spheres=[], blocks=[
        dict(center=[0, 0, -.05], half_size=[3, 3, .05],
             material=dict(base_color=WHITE, roughness=.5, metallic=1))])
    return data


def save(tag, data):
    path = OUT/(tag+".json")
    path.write_text(json.dumps(data, indent=2)+"\n")
    return path


def frame(tag, data, channel="beauty"):
    scene = deepcopy(data)
    scene["render"]["channel"] = channel
    path = OUT/(tag+".pfm")
    report = call("render", save(tag, scene), "--out", OUT/(tag+".png"), "--linear", path)
    return pfm(path), report["stats"].get("ibl")


def center(*args):
    values, _ = frame(*args)
    i = 3 * (SIZE * SIZE // 2)
    return list(values[i:i+3])


def relative(actual, factor):
    error = max(abs(a / (b * factor) - 1) for a, b in zip(actual, RGB))
    assert error < .01, (actual, factor, error)
    return error


def reference(roughness, power, steps=60000):
    # V=N, white conductor. Integrate the BRDF over incoming cosines independently
    # of the GPU's half-vector sampler and the renderer's directional albedo LUT.
    a2 = roughness**4
    energy = reflected = numerator = denominator = 0.
    for i in range(steps):
        mu = (i+.5)/steps
        d = a2 / (pi * (1 + (a2-1)*(1+mu)/2)**2)
        g = 2*mu / (mu + sqrt(a2 + (1-a2)*mu**2))
        flux = pi/2 * d * g / steps
        energy += flux
        reflected += flux * mu**power
        numerator += d * mu * mu**power
        denominator += d * mu
    return energy, reflected, energy * numerator / denominator


def constant():
    scene = sample_scene()
    render = scene["render"]
    result = {}
    for diffuse in ("sh9", "cosine"):
        render["ibl"]["diffuse"] = diffuse
        rgb = center("pi-"+diffuse, scene, "irradiance")
        result[diffuse] = dict(rgb=rgb, relative=relative(rgb, pi))
    for r in (.2, .5, .95):
        scene["geometry"]["blocks"][0]["material"]["roughness"] = r
        energy, _, _ = reference(r, 0)
        for multi in (True, False):
            render["shading"]["multiple_scattering"] = multi
            tag = f"white-{r}-{multi}"
            rgb = center(tag, scene, "ibl_specular")
            target = 1 if multi else energy
            result[tag] = dict(rgb=rgb, expected=target, relative=relative(rgb, target))
    return result


def lobe():
    scene = sample_scene()
    render = scene["render"]
    render["shading"]["multiple_scattering"] = False
    ibl = render["ibl"]
    power = 8
    ibl["source"] = dict(kind="lobe", direction=[0, 0, 1], power=power, rgb=WHITE)
    expected = 2*pi/(power+2)
    result = {"irradiance_exact": expected, "specular": []}
    for method, limit in (("sh9", .06), ("cosine", .02)):
        ibl["diffuse"] = method
        value = center("spot-"+method, scene, "irradiance")[0]
        result[method] = dict(measured=value, relative=abs(value/expected-1))
        assert result[method]["relative"] < limit, result
    last = 1.
    for level in (1, 2, 3, 4, 5, 6):
        rough = level/6
        scene["geometry"]["blocks"][0]["material"]["roughness"] = rough
        _, physical, split = reference(rough, power)
        value = center(f"lobe-{level}", scene, "ibl_specular")[0]
        row = dict(roughness=rough, measured=value, exact=physical, classic_cosine=split,
                   physical_abs=abs(value-physical), classic_abs=abs(split-physical))
        assert 0 < value < last and row["physical_abs"] < .01, row
        last = value
        result["specular"].append(row)
    # At a 30 degree viewing offset, the broader lobe must retain more of its peak.
    data = deepcopy(scene)
    data["camera"]["yaw"] = pi/6
    widths = []
    for level in (1, 3, 6):
        data["geometry"]["blocks"][0]["material"]["roughness"] = level/6
        offset = center(f"offset-{level}", data, "ibl_specular")[0]
        widths.append(offset/result["specular"][level-1]["measured"])
    assert widths[0] < widths[1] < widths[2], widths
    result["off_axis_fraction"] = widths
    ibl["rotation_deg"] = 180
    rear = center("rear", scene, "irradiance")[0]
    assert rear < .002, rear
    result["rear"] = rear
    return result


def orientation():
    data = sample_scene()
    data["geometry"]["blocks"][0]["center"] = [50, 0, 0]
    ibl = data["render"]["ibl"]
    ibl["source"] = dict(kind="lobe", direction=[1, 0, 0], rgb=WHITE, power=64)
    frontal, _ = frame("start", data)
    assert max(frontal) < .001
    ibl["rotation_deg"] = 360
    lap, _ = frame("lap", data)
    ibl["rotation_deg"] = 90
    rotated, _ = frame("rotated", data)
    assert max(rotated) > .99
    ibl["rotation_deg"] = 0
    ibl["source"]["direction"] = [1, 0, -1]
    data["camera"]["yaw"] = -pi/4
    seam, _ = frame("edge", data)
    bright = max(range(SIZE*SIZE), key=lambda i: seam[3*i])
    radius = hypot(bright%SIZE-SIZE//2, bright//SIZE-SIZE//2)
    angle = degrees(atan(radius * 2*tan(16*pi/180)/SIZE))
    k = 3*(SIZE*SIZE//2)
    assert angle <= 3 and min(seam[k-3:k+6]) > .98, (angle, seam[k-3:k+6])
    ibl["rotation_deg"] = 360
    wrapped, _ = frame("edge-lap", data)
    error = max(abs(a-b) for a, b in zip(seam, wrapped))
    assert error < .003 and max(abs(a-b) for a, b in zip(frontal, lap)) < .003, error
    data["render"]["exposure"] = -3
    dark, _ = frame("exposed", data)
    assert max(abs(a-b) for a, b in zip(dark, wrapped)) < .001
    ibl["intensity"] = .5
    half, _ = frame("dimmed", data)
    assert max(abs(2*a-b) for a, b in zip(half, dark)) < .002
    return dict(rotated_peak=max(rotated), seam_peak=max(seam), seam_angle_deg=angle,
                lap_max_abs=error, half_intensity_peak=max(half))


def visibility():
    data = sample_scene()
    data["lighting"].update(sun=[0, 0, 1], intensity=1)
    ibl = data["render"]["ibl"]
    ibl["source"]["rgb"] = WHITE
    surface = data["geometry"]["blocks"][0]["material"]
    surface["metallic"] = 0
    ball = dict(center=[.8, 0, .6], radius=.4,
                material=dict(base_color=[1, .01, 0], metallic=0, roughness=.5))
    data["geometry"]["spheres"].append(ball)
    unblocked = center("open", data, "ibl_diffuse")[0]
    direct, _ = frame("sun", data, "direct")
    ibl["local_hits"] = True
    blocked = center("shadow", data, "ibl_diffuse")[0]
    ratio = 1-blocked/unblocked
    assert abs(ratio-.4**2*.6) < .01, ratio
    lit, _ = frame("sun-hits", data, "direct")
    error = max(abs(a-b) for a, b in zip(lit, direct))
    assert max(lit) > .1 and error < .001, error
    spec = center("gloss", data, "ibl_specular")[0]
    beauty = center("sum", data)[0]
    composition = abs(beauty - (blocked + spec + lit[3*(SIZE*SIZE//2)]))
    assert composition < .003, composition
    surface.update(metallic=1, roughness=.06)
    ball.update(center=[0, 0, 5], radius=.5)
    red = center("offscreen", data, "ibl_specular")
    ibl["local_hits"] = False
    white = center("distant", data, "ibl_specular")
    assert red[0] > .95 and red[2] < .08 and min(white) > .99, (red, white)
    ibl["local_hits"] = True
    for tag, kwargs in (("dynamic", {"physics": True}), ("glb", {"model": "camera.glb"}),
                        ("many", {"geometry": dict(spheres=[ball]*32, blocks=data["geometry"]["blocks"])})):
        call("validate", save(tag, data | kwargs), error="local_hits")
    return dict(projected=.4**2*.6, measured=ratio, direct_max_abs=error,
                closure_abs=composition, offscreen=red, distant=white)


def mirror_rotation():
    data = sample_scene()
    data["geometry"]["blocks"][0]["material"]["roughness"] = .06
    ibl = data["render"]["ibl"]
    ibl.update(source=dict(kind="lobe", direction=[1, 0, 0], rgb=WHITE, power=128),
               background=False)
    readings = {}
    for angle in range(-99, -80, 3):
        ibl["rotation_deg"] = angle
        readings[angle] = center("mirror"+str(angle), data, "ibl_specular")[0]
    peak = max(readings, key=readings.get)
    assert abs(peak+90) <= 3 and readings[peak] > .8 and max(readings[-99], readings[-81]) < .3
    return dict(scan=readings, peak_error_deg=abs(peak+90))


def file_axes():
    # Write a raw RGBE fixture independent of the procedural sampler. -Y means
    # northern rows first; test both sides of the longitudinal wrap and both poles.
    header = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 32 +X 64\n"
    def texel(x, y):
        if y < 6:
            return [128, 128, 0, 129]
        if y >= 26:
            return [0, 128, 128, 129]
        if 24 <= x < 40:
            return [128, 0, 0, 129]
        if 40 <= x < 56:
            return [0, 128, 0, 129]
        if x < 8 or x >= 56:
            return [0, 0, 128, 129]
        return [128, 0, 128, 129]
    (OUT/"axes.hdr").write_bytes(header + b"".join(bytes(texel(x, y)) for y in range(32) for x in range(64)))
    scene = sample_scene()
    scene["geometry"]["blocks"][0]["center"] = [50, 0, 0]
    scene["render"]["ibl"].update(source=dict(kind="hdr", file="axes.hdr"), quality="balanced")
    result = {}
    for tag, yaw, pitch, expected in [
        ("front", pi, 0, [1, 0, 0]), ("right", -pi/2, 0, [0, 1, 0]),
        ("back", 0, 0, [0, 0, 1]), ("left", pi/2, 0, [1, 0, 1]),
        ("north", 0, -1.3, [1, 1, 0]), ("south", 0, 1.3, [0, 1, 1]),
    ]:
        scene["camera"].update(yaw=yaw, pitch=pitch)
        rgb = center("file-"+tag, scene)
        assert max(abs(a-b) for a, b in zip(rgb, expected)) < .01, (tag, rgb)
        result[tag] = rgb
    return result


def measured_reference(path, rotation):
    # Decode only the two known 1024x512 modern-RLE fixtures. Integrate their
    # original linear pixels, independent of image-rs, the mipmaps and the LUT.
    from math import cos, radians, sin
    step = pi/512
    front = [(x, cos((x+.5)*step - pi + radians(rotation))) for x in range(1024)]
    result = {"irradiance": [0.]*3, "ibl_specular": [0.]*3}
    a2 = .5**4
    with path.open("rb") as src:
        assert src.read(50).endswith(b"-Y 512 +X 1024\n")
        for y in range(512):
            assert src.read(4) == bytes([2, 2, 4, 0])
            channels = []
            for _ in range(4):
                row = bytearray()
                while len(row) < 1024:
                    count = src.read(1)[0]
                    assert count
                    row.extend(src.read(1)*(count-128) if count > 128 else src.read(count))
                assert len(row) == 1024
                channels.append(row)
            radius = sin((y+.5)*step)
            area = step*(cos(y*step)-cos((y+1)*step))
            for x, cosine in front:
                mu = radius*cosine
                if mu <= 0 or not channels[3][x]:
                    continue
                d = a2 / (pi*(1+(a2-1)*(1+mu)/2)**2)
                g = 2*mu / (mu + sqrt(a2+(1-a2)*mu**2))
                scale = area * 2.**(channels[3][x]-136)
                for c in range(3):
                    light = channels[c][x]*scale
                    result["irradiance"][c] += light*mu
                    result["ibl_specular"][c] += light*d*g/4
        assert not src.read(1)
    return result


def photographs():
    from shutil import copyfile
    scene = sample_scene()
    scene["render"]["shading"]["multiple_scattering"] = False
    result = {}
    for name, rotation in (("venice_sunset", 136), ("studio_small_09", 0)):
        source = tools["SCENES"]/(name+".hdr")
        copyfile(source, OUT/source.name)
        scene["render"]["ibl"].update(source=dict(kind="hdr", file=source.name), rotation_deg=rotation)
        for channel, exact in measured_reference(source, rotation).items():
            tag = name+"-"+channel
            measured = center(tag, scene, channel)
            relative = max(abs(x/y-1) for x, y in zip(measured, exact))
            result[tag] = dict(rotation=rotation, measured=measured, exact=exact, relative=relative)
            assert relative < .05, (tag, result[tag])
    return result


def bright():
    data = sample_scene()
    ibl = data["render"]["ibl"]
    rgb = [40000, 10000, 1]
    ibl["source"]["rgb"] = rgb
    result = {}
    for channel, gain, factor in (("irradiance", 1, pi), ("ibl_specular", 4, 4), ("beauty", 16, 16)):
        ibl.update(intensity=gain, diffuse="sh9")
        tag = "bright-"+channel
        pixels, status = frame(tag, data, channel)
        k = 3*(SIZE*SIZE//2)
        actual = list(pixels[k:k+3])
        error = max(abs(a/(b*factor)-1) for a, b in zip(actual, rgb))
        assert status["linear_scale"] > 1 and error < .01, (channel, actual, status)
        result[channel] = dict(rgb=actual, relative=error, scale=status["linear_scale"])
    # No object in front of the camera. Check both HDR sky and unlit clear color.
    data["geometry"]["blocks"][0]["center"][0] = 50
    assert center("bright-sky", data)[0] > 630000
    ibl["background"] = False
    clear = center("dim-clear", data)
    assert max(abs(x-y) for x, y in zip(clear, data["lighting"]["background"])) < .0001
    seq = call("sequence", OUT/"bright-beauty.json", "--out", OUT/"bright-take",
               "--aovs", "beauty,ibl_specular,irradiance")
    assert seq["ibl"]["active"] and pfm(OUT/"bright-take"/"C-irradiance-00000.pfm")[k] > 2e6
    return result


def combined_highlights():
    data = sample_scene()
    data["geometry"]["blocks"][0]["material"]["roughness"] = .06
    data["lighting"].update(sun=[0, 0, 1], intensity=30)
    render = data["render"]
    render["shading"] = dict(model="standard")
    render["pipeline"] = dict(ambient_scale=0)
    config = render.pop("ibl")
    original = center("sun-only", data)
    render["ibl"] = config
    config["source"]["rgb"] = [40000, 10000, 1]
    isolated = center("sun-isolated", data)
    assert min(original) > 64000 and max(abs(a-b) for a, b in zip(original, isolated)) < 1.
    data["lighting"]["intensity"] = 10
    render["pipeline"]["ambient_scale"] = 1
    config["source"]["rgb"] = [10000]*3
    sun = center("mix-direct", data, "direct")
    indirect = center("mix-indirect", data, "ibl_specular")
    combined = center("mix-combined", data)
    delta = max(abs((a+b)/c-1) for a,b,c in zip(sun,indirect,combined))
    assert combined[0] > 70000 and delta < .002, (sun, indirect, combined)
    return dict(original=original, isolated=isolated, sun=sun, indirect=indirect,
                combined=combined, relative=delta)


def translucent():
    config = sample_scene()["render"]["ibl"]
    config.update(background=False, source=dict(kind="constant", rgb=WHITE))
    options = ["--set", "/render/width=161", "--set", "/render/height=101",
               "--set", "/render/ibl="+json.dumps(config), "--set", "/lighting/intensity=0",
               "--set", "/lighting/background=[0,0,0]", "--set", "/camera/yaw=0", "--set", "/camera/pitch=0"]
    images = []
    for channel in ("beauty", "direct", "ibl_diffuse", "ibl_specular"):
        path = OUT/("alpha-"+channel+".pfm")
        call("render", "vitrail", *options, "--set", "/render/channel="+json.dumps(channel),
             "--out", path.with_suffix(".png"), "--linear", path)
        images.append(pfm(path))
    assert max(images[0]) > .25 and max(images[1]) == 0
    delta = max(abs(total-sun-diff-spec) for total, sun, diff, spec in zip(*images))
    assert delta < .003, delta
    return dict(composition_max_abs=delta)


def standard():
    data = sample_scene()
    data["render"]["shading"] = dict(model="standard")
    data["lighting"].update(sun=[.5, .2, 1], intensity=2)
    direct, _ = frame("standard-sun", data, "direct")
    config = data["render"].pop("ibl")
    old, _ = frame("old-sun", data, "direct")
    delta = max(abs(a-b) for a, b in zip(direct, old))
    assert max(old) > .05 and delta < .001, delta
    rgb = {}
    for scene in ("camera", "arcade"):
        linear = OUT/(scene+".pfm")
        options = ["--set", "/render/width=160", "--set", "/render/height=100",
                   "--set", "/render/ibl="+json.dumps(config), "--set", '/render/channel="ibl_specular"']
        report = call("render", scene, *options, "--out", OUT/(scene+".png"), "--linear", linear)
        rgb[scene] = max(pfm(linear))
        assert report["stats"]["ibl"]["active"] and rgb[scene] > .01
    data["render"]["pipeline"] = {"ambient_scale": 0}
    data["geometry"]["blocks"][0]["center"][2] = -10.05
    data["lighting"].update(sun=[0, 0, 1], shadow_extent=15)
    legacy = center("far-legacy", data)[0]
    data["render"]["ibl"] = config
    far = center("far-ibl", data)[0]
    assert legacy > .05 and abs(far - legacy) < .001, (far, legacy)
    return dict(direct_max_abs=delta, far_legacy=legacy, far_ibl=far, peak=rgb)


def assets():
    assert call("inspect", "laguna")["hdr_size"] == [1024, 512]
    call("render", "laguna", "--max-bindings", 19, error="bindings requires 20")
    replay = call("recover", "laguna", "--set", "/render/width=192", "--set", "/render/height=120")
    assert replay["stale_rejected"] and replay["max_linear_error"] < .001
    scene = sample_scene()
    scene["render"]["ibl"]["source"] = dict(kind="hdr", file="absent.hdr")
    fallback, report = frame("missing", scene)
    assert report["fallback"] == "studio" and not report["active"] and not report["resident_bytes"]
    call("validate", OUT/"missing.json", error="absent.hdr")
    call("render", OUT/"missing.json", "--set", '/render/channel="irradiance"', error="diagnostic")
    seq = call("sequence", OUT/"missing.json", "--out", OUT/"missing-take")
    manifest = json.loads(Path(seq["manifest"]).read_text(encoding="utf-8"))
    assert seq["ibl"] == manifest["ibl"] and seq["ibl"]["fallback"] == "studio"
    call("sequence", OUT/"missing.json", "--aovs", "beauty,irradiance", "--out", OUT/"invalid-take",
         error="diagnostic")
    (OUT/"damaged.hdr").write_bytes(b"bad data")
    call("render", OUT/"missing.json", "--set", '/render/ibl/source/file="damaged.hdr"', error="HDR")
    call("render", OUT/"missing.json", "--set", '/render/ibl/source/file="../bad.hdr"', error="source")
    scene["render"]["ibl"] = None
    studio, status = frame("off", scene)
    error = max(abs(a-b) for a, b in zip(studio, fallback))
    assert status is None and error < .001
    return dict(recovery_max_abs=replay["max_linear_error"], fallback_max_abs=error,
                precompute_dispatches=replay["before"]["ibl"]["precompute_dispatches"])


if __name__ == "__main__":
    results = {}
    for check in (constant, lobe, orientation, mirror_rotation, file_axes, bright, combined_highlights, translucent, photographs, visibility, standard, assets):
        results[check.__name__] = check()
        print(check.__name__, "passed", flush=True)
        (OUT/"checks.json").write_text(json.dumps(results, indent=2)+"\n")
