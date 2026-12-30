"""Exercise the reference path through versioned JSON, PNG and unexposed RGB PFM."""
import argparse
import json
import math
import os
import statistics
import subprocess
import sys
from array import array
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("XD_BIN", ROOT / "xd")).resolve()
OUT = ROOT / "artifacts" / "optics-checks"
OUT.mkdir(exist_ok=True, parents=True)
DEMO = json.loads((ROOT / "web/scenes/orbis.json").read_text(encoding="utf8"))
RESULTS = {}


def call(*args, config=None, reject=False):
    process = subprocess.run([str(BIN), *args], text=True, capture_output=True, cwd=ROOT,
                             input=json.dumps(config) if config else "")
    if not process.stdout:
        raise RuntimeError(process.stderr)
    doc = json.loads(process.stdout)
    if reject:
        assert process.returncode and not doc['ok'] and '/optics' in doc['error']['message'], doc
        return doc['error']['message']
    if process.returncode:
        raise RuntimeError(process.stdout + process.stderr)
    return doc['data']


def read(name, config, *overrides):
    args = [s for field in overrides for s in ('--set', field)]
    pfm = OUT / (name + '.pfm')
    data = call('render', '-', *args, '--out', str(OUT / (name + '.png')),
                '--linear', str(pfm), config=config)
    s = data['stats']
    assert s['path'] == 'reference' and s['samples'] == config['render']['samples']
    assert s['reference']['history_bytes'] == 32 * s['width'] * s['height']
    RESULTS['device'] = [data['adapter'], data['backend']]
    rgb = array('f')
    with pfm.open('rb') as f:
        assert f.readline() == b'PF\n'
        assert list(map(int, f.readline().split())) == [s['width'], s['height']]
        assert f.readline() == b'-1.0\n'
        rgb.frombytes(f.read())
    if sys.byteorder == 'big':
        rgb.byteswap()
    assert len(rgb) == s['width'] * s['height'] * 3
    assert all(math.isfinite(v) and v >= 0 for v in rgb), name
    return rgb, s['reference']


def center(name, config, *overrides, radius=1):
    rgb, _ = read(name, config, *overrides)
    w, h = config['render']['width'], config['render']['height']
    offsets = [3 * ((h // 2 + y) * w + w // 2 + x)
               for x in range(-radius, radius + 1) for y in range(-radius, radius + 1)]
    return [statistics.fmean(rgb[i+c] for i in offsets) for c in range(3)]


def check(got, expected, tolerance=.0001):
    assert len(got) == len(expected)
    assert max(abs(a-b) for a, b in zip(got, expected)) < tolerance, (got, expected)


def mean_delta(a, b):
    assert len(a) == len(b)
    return statistics.fmean(abs(x-y) for x, y in zip(a, b))


def slab(center_z, half_z, size=3):
    return dict(center=[0, 0, center_z], half_size=[size, size, half_z],
                material=dict(base_color=[.1, .2, .3], roughness=.45, metallic=0))


def glass(index, ior, sigma=(0, 0, 0)):
    return dict(target=dict(block=index), ior=ior, absorption_per_m=sigma)


def fixture():
    scene = deepcopy(DEMO)
    scene['render'].update(width=65, height=65, samples=12, smooth=False)
    scene['camera'].update(yaw=0, pitch=0, distance=4, fov_y_degrees=10, target=[0]*3)
    scene['geometry'] = dict(spheres=[], blocks=[slab(0, .5)])
    scene['lighting'].update(intensity=0)
    scene['optics'].update(media=[glass(0, 1.5)], decals=[], constant_environment=[1]*3,
                           radiance_clamp=0, interface_limit=24)
    return scene


def fresnel(theta_i, n1, n2):
    # Double precision, using the sine and tangent forms of Fresnel's equations.
    if theta_i == 0:
        return ((n1-n2)/(n1+n2))**2
    theta_t = math.asin(n1 * math.sin(theta_i) / n2)
    return .5 * sum((f(theta_i-theta_t) / f(theta_i+theta_t))**2
                    for f in (math.sin, math.tan))


def check_interfaces():
    scene = fixture()
    reflectance = '/optics/probe="fresnel"'
    direction = '/optics/probe="direction"'
    normal = center('f0', scene, reflectance)
    check(normal, [.04]*3)
    angle = math.radians(48)
    scene['camera']['yaw'] = angle
    oblique = center('oblique', scene, reflectance)
    check(oblique, [fresnel(angle, 1, 1.5)]*3)
    transmitted = center('snell', scene, direction)
    theta = math.asin(math.sin(angle)/1.5)
    check(transmitted, [.5-.5*math.sin(theta), .5, .5-.5*math.cos(theta)], .0005)
    # At the back of the same box the incident ray now starts in glass.
    scene['camera']['distance'] = .1
    tir = center('tir', scene, reflectance)
    check(tir, [1]*3)
    bounced = center('tir-direction', scene, direction)
    check(bounced, [.5-.5*math.sin(angle), .5, .5+.5*math.cos(angle)], .0005)
    scene['camera']['yaw'] = 0
    inside = center('radiance-inside', scene)
    check(inside, [1.5**2]*3)
    scene['camera']['distance'] = 4
    furnace = center('furnace', scene, radius=6)
    check(furnace, [1]*3)
    # With a single allowed interface, only first-surface reflections reach
    # white. Exercise the sampled branch, independently of the Fresnel probe.
    scene['render']['samples'] = 128
    sampled = center('sampled-reflection', scene, '/optics/interface_limit=1', radius=10)
    check(sampled, [.04]*3, .004)
    # A visible source with known solid angle must survive unbounded HDR readback.
    scene['render']['samples'] = 4
    scene['geometry']['blocks'][0]['center'][0] = 20
    scene['lighting'].update(sun=[0, 0, -1], intensity=1)
    scene['optics']['sun_radius_degrees'] = 2
    visible = center('emitter', scene)
    omega = 2*math.pi*(1-math.cos(math.radians(2)))
    check(visible, [1+c/omega for c in (1, .92, .83)], .001)
    check(center('emitter-clamped', scene, '/optics/radiance_clamp=16'), [16]*3)
    RESULTS['interface'] = dict(normal=normal[0], oblique=oblique[0], direction=transmitted,
                                tir=tir[0], furnace=furnace[0], inside=inside[0],
                                sampled=sampled[0], emitter=visible[0])


def check_media():
    scene = fixture()
    outer = [.8, .2, 0]
    inner = [.22, 1.05, .09]
    scene['geometry']['blocks'].append(slab(0, .32, size=2))
    scene['optics'].update(media=[glass(0, 1.5, outer), glass(1, 1.333, inner)],
                           probe='transmittance')
    expected = [math.exp(-a*.36-b*.64) for a, b in zip(outer, inner)]
    direct = (1-fresnel(0, 1, 1.5))**2 * (1-fresnel(0, 1.5, 1.333))**2
    normal = center('layers', scene)
    check(normal, [v*direct for v in expected])
    scene['optics']['media'].reverse()
    check(center('layers-reversed', scene), normal)
    check(center('layers-clear', scene, '/optics/absorption=false'), [direct]*3)
    check(center('layers-matched', scene, '/optics/refraction=false', '/optics/probe="none"'),
          expected)
    check(center('layers-limit', scene, '/optics/interface_limit=2'), [0.]*3)
    # Camera starts inside the nested liquid, not in air or the outer shell.
    partial = [math.exp(-a*.18-b*.43) * math.sqrt(direct) for a, b in zip(outer, inner)]
    check(center('liquid-eye', scene, '/camera/distance=0.11'), partial)
    incidence = math.radians(35)
    first = math.asin(math.sin(incidence)/1.5)
    second = math.asin(math.sin(incidence)/1.333)
    mu = (1-fresnel(incidence, 1, 1.5))**2 * (1-fresnel(first, 1.5, 1.333))**2
    analytic = [mu * math.exp(-a*.36/math.cos(first)-b*.64/math.cos(second))
                for a, b in zip(outer, inner)]
    scene['camera']['yaw'] = incidence
    slanted = center('layers-oblique', scene)
    check(slanted, analytic, .0005)
    # A concentric pair exercises both quadratic roots and two changes of parent.
    scene['camera']['yaw'] = 0
    scene['geometry']['spheres'] = [
        dict(center=[0, 0, 0], radius=b['half_size'][2], material=b['material'])
        for b in scene['geometry']['blocks']]
    scene['geometry']['blocks'] = []
    for row in scene['optics']['media']:
        row['target'] = dict(sphere=row['target']['block'])
    sphere = center('nested-spheres', scene, radius=0)
    check(sphere, normal, .0005)
    RESULTS['layers'] = dict(normal=normal, oblique=slanted, analytic=analytic, sphere=sphere)


def check_shadows():
    scene = fixture()
    receiver = slab(-.5, .5)
    pane = slab(1, .2, size=.45)
    pane['center'][0] = 1
    scene['geometry']['blocks'] = [receiver, pane]
    sigma = [0, .8, 2]
    scene['optics'].update(media=[glass(1, 1, sigma)], shadow_mode='straight', sun_radius_degrees=.1)
    scene['lighting'].update(sun=[1, 0, 1], intensity=3)
    scene['render']['channel'] = 'direct'
    lit = center('shadow-clear', scene, '/optics/absorption=false')
    filtered = center('shadow-colored', scene)
    ratios = [f/l for f, l in zip(filtered, lit)]
    check(ratios, [math.exp(-s*.4*math.sqrt(2)) for s in sigma], .001)
    # At matched IOR the straight leg remains a direct path. Neither optical
    # mode should turn a purely absorbing boundary into an opaque shadow.
    check(center('shadow-matched', scene, '/optics/shadow_mode="caustics"'), filtered)
    check(center('shadow-opaque', scene, '/optics/media=[]'), [0.]*3)
    RESULTS['shadow'] = ratios


def ink(**changes):
    result = dict(target=dict(block=0), center=[0, 0, .5], normal=[0, 0, 1], up=[0, 1, 0],
                  half_size=[.5, .5, .02], mask=dict(shape='rectangle'), opacity=1)
    result.update(changes)
    return result


def check_decals():
    scene = fixture()
    scene['render']['channel'] = 'albedo'
    scene['optics'].update(media=[], decals=[
        ink(base_color=[1, 0, 0], opacity=.5), ink(base_color=[0, 1, 0], opacity=.5)])
    raw = [.1, .2, .3]
    forward = center('ink', scene)
    check(forward, [.275, .55, .075])
    coverage = center('ink-coverage', scene, '/render/channel="beauty"', '/optics/probe="coverage"')
    check(coverage, [.75]*3)
    scene['optics']['decals'].reverse()
    reverse = center('ink-reversed', scene)
    check(reverse, [.525, .3, .075])
    check(center('ink-off', scene, '/optics/decals_enabled=false'), raw)
    check(center('ink-zero', scene, '/optics/decals/0/opacity=0', '/optics/decals/1/opacity=0'), raw)
    scene['geometry']['blocks'].append(slab(-1.5, .5))
    scene['optics']['decals'] = [
        ink(base_color=[1, 0, 0], normal=[0, 0, -1]),
        ink(base_color=[1, 0, 0], center=[0, 0, .6]),
        ink(base_color=[1, 0, 0], target=dict(block=1), center=[0, 0, 2])]
    check(center('ink-isolation', scene), raw)
    scene['optics']['decals'] = [ink(normal_slope=[.35, -.15])]
    check(center('ink-normal-base', scene), raw)
    normal = center('ink-normal', scene, '/render/channel="normal"')
    slope = [.35, -.15, 1]
    check(normal, [.5 + .5*v/math.hypot(*slope) for v in slope])
    scene['optics']['decals'] = [ink(roughness=.88)]
    check(center('ink-rough-base', scene), raw)
    scene['lighting'].update(sun=[0, 0, 1], intensity=3)
    scene['optics']['sun_radius_degrees'] = 1
    rough = center('ink-rough', scene, '/render/channel="direct"')
    smooth = center('ink-smooth', scene, '/render/channel="direct"', '/optics/decals_enabled=false')
    assert smooth[0] > rough[0] + .05
    scene['render']['channel'] = 'beauty'
    scene['optics'].update(media=[glass(0, 1.5)], probe='transmittance',
                           decals=[ink(base_color=[1, 0, 0], mask=dict(shape='disc'))])
    check(center('ink-solid', scene), [0.]*3)
    check(center('ink-partial', scene, '/optics/decals/0/opacity=0.6'), [.4*.96**2]*3)
    scene['optics']['decals'][0]['mask'] = dict(shape='ring', width=.1)
    check(center('ink-ring', scene), [.96**2]*3)
    RESULTS['ink'] = dict(forward=forward, reverse=reverse, normal=normal, coverage=coverage[0])


def check_demo():
    scene = deepcopy(DEMO)
    scene['render'].update(width=192, height=120, samples=16)
    base, stats = read('orbis', scene)
    assert stats['optics_bytes'] == 4128
    edits = {'matched': '/optics/refraction=false', 'clear': '/optics/absorption=false',
             'no-ink': '/optics/decals_enabled=false', 'opaque': '/optics=null',
             'straight': '/optics/shadow_mode="straight"'}
    changes = {}
    for key, edit in edits.items():
        rgb, state = read('orbis-' + key, scene, edit)
        changes[key] = mean_delta(base, rgb)
        assert changes[key] > .005, (key, changes[key])
        if key == 'opaque':
            assert state['optics_bytes'] == 0 and state['optics'] is None
    display, _ = read('orbis-display', scene, '/render/smooth=false', '/render/exposure=1')
    assert mean_delta(base, display) < 1e-6
    RESULTS['demo_mae'] = changes
    for invalid in ['/optics/media/0/ior=0.96', '/optics/media/0/absorption_per_m/1=-0.1',
                    '/optics/media/0/target={"sphere":1}', '/optics/media/1/target={"block":555}',
                    '/optics/interface_limit=33', '/optics/decals/0/normal=[0,0,0]',
                    '/optics/decals/0/up=[0,0,1]', '/optics/decals/0/opacity=3',
                    '/optics/decals/0/half_size/2=-1', '/optics/decals/0/target={"sphere":55}',
                    '/optics/decals/0/mask={"shape":"ring","width":0}', '/render/path="forward"',
                    '/physics=true']:
        call('validate', '-', '--set', invalid, config=scene, reject=True)


def benchmark():
    variants = dict(studio=('studio', '/render/path="reference"'), opaque=('orbis', '/optics=null'),
                    no_ink=('orbis', '/optics/decals_enabled=false'),
                    straight=('orbis', '/optics/shadow_mode="straight"'), full=('orbis',))
    raw = {k: [] for k in variants}
    for repeat in range(3):
        keys = list(variants)
        if repeat == 1:
            keys.reverse()
        for key in keys:
            scene, *edits = variants[key]
            raw[key].append(call('bench', scene, '--set', '/render/width=480',
                                 '--set', '/render/height=300', '--mode', 'static',
                                 '--warmup', '20', '--frames', '90',
                                 *[s for edit in edits for s in ('--set', edit)]))
    (OUT / 'bench.json').write_text(json.dumps(raw), encoding='utf8')
    RESULTS['host_frame_wait_ms'] = {
        k: {p: statistics.median(r['bench'][p] for r in runs) for p in ('p50', 'p95')}
        for k, runs in raw.items()}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bench', action='store_true', help='Also measure static host frame waits')
    options = parser.parse_args()
    check_interfaces()
    check_media()
    check_shadows()
    check_decals()
    check_demo()
    if options.bench:
        benchmark()
    summary = json.dumps(RESULTS, indent=2)
    print(summary)
    (OUT / 'summary.json').write_text(summary + '\n', encoding='utf8')
