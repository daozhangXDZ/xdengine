"""Check fixed-tick motion, occlusion, contact effects, shadows and signed motion AOVs."""
from array import array
import argparse
from pathlib import Path
from statistics import median
import json
import math
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'artifacts' / 'crossing'
OUT.mkdir(parents=True, exist_ok=True)
XD = (ROOT / os.environ.get('XD_BIN', 'xd')).resolve()
W, H = 640, 400
SIZE = ('--set', f'/render/width={W}', '--set', f'/render/height={H}')


def call(*args):
    result = subprocess.run([str(XD), *args], cwd=ROOT, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return json.loads(result.stdout)['data']


def pixels(path):
    rgb = array('f')
    with path.open('rb') as reader:
        assert reader.readline() == b'PF\n'
        assert list(map(int, reader.readline().split())) == [W, H]
        assert reader.readline() == b'-1.0\n'
        rgb.frombytes(reader.read())
    if sys.byteorder == 'big':
        rgb.byteswap()
    assert len(rgb) == W*H*3 and all(map(math.isfinite, rgb)), path
    return rgb


def capture(name, tick=196, channel='beauty', edits=()):
    path = OUT/name
    args = [v for edit in edits for v in ('--set', edit)]
    data = call('render', 'crossing', '--tick', str(tick), *SIZE, *args,
                '--set', f'/render/channel="{channel}"',
                '--out', str(path.with_suffix('.png')), '--linear', str(path.with_suffix('.pfm')))
    path.with_suffix('.json').write_text(json.dumps(data, indent=2)+'\n', encoding='utf8')
    return pixels(path.with_suffix('.pfm')), data


def project_x(point, camera):
    x, y, z = (v - t for v, t in zip(point, camera['target']))
    yaw, pitch = camera['yaw'], camera['pitch']
    along = math.sin(yaw)*x + math.cos(yaw)*z
    depth = camera['distance'] - math.cos(pitch)*along - math.sin(pitch)*y
    focal = .5*H / math.tan(math.radians(camera['fov_y_degrees'])/2)
    return W*.5 + focal*(math.cos(yaw)*x - math.sin(yaw)*z) / depth


def motion_vectors(ids, reference):
    # Sphere 0 is the ball and sphere 1 the pelvis. Reject the antialiased silhouette.
    pelvis = [i for i in range(0, len(ids), 3) if ids[i] == 2. and ids[i+1] == 0.]
    assert len(pelvis) > 100
    checks = {}
    for hz in (30, 60, 120):
        folder = OUT/f'hz{hz}'
        data = call('sequence', 'crossing', '--tick', '192', '--fps', str(hz),
                    '--frames', str(hz//30+1), '--aovs', 'motion', *SIZE, '--out', str(folder))
        take = json.loads(Path(data['manifest']).read_text(encoding='utf8'))
        frames = take['tracks'][0]['frames']
        assert frames[-1]['simulation_tick'] == 196
        assert frames[-1]['motion'] == reference
        assert all(f['shadow_updated'] for f in frames)
        first = pixels(folder/(frames[0]['stem']+'.pfm'))
        assert max(abs(first[i]) for i in pelvis) < .01
        last = pixels(folder/(frames[-1]['stem']+'.pfm'))
        x0, x1 = (project_x(f['motion']['root'], f['camera']) for f in frames[-2:])
        measured = median(last[i] for i in pelvis)
        # Surface pixels include the rotation of the pelvis about its moving centre.
        assert x1 > x0 and abs(measured - (x1-x0)) < .75, (hz, measured, x1-x0)
        checks[hz] = {'projected_px': x1-x0, 'median_px': measured, 'pixels': len(pelvis)}
    return checks


def benchmark():
    times = {'full': [], 'reduced': []}
    for run in range(3):
        configs = [('full', []), ('reduced', ['--set', '/motion/particles=0',
                                              '--set', '/motion/cloth=false'])]
        for label, edits in (configs[::-1] if run % 2 else configs):
            data = call('bench', 'crossing', '--mode', 'physics', '--warmup', '300',
                        '--frames', '1800', *edits)
            path = OUT/f'bench-{label}-{run}.json'
            path.write_text(json.dumps(data, indent=2)+'\n', encoding='utf8')
            times[label].append(data['bench'])
    return times


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bench', action='store_true', help='also run three pairs of native benchmarks')
    args = parser.parse_args()
    colour, data = capture('crossing')
    stats = data['stats']
    motion = stats['motion']
    events = motion['events']
    foot = next(e for e in events if e['objects'][1] == 'foot:1')
    panel = next(e for e in events if e['objects'][1] == 'block:1')
    assert foot['tick'] < panel['tick'] == motion['fracture_tick']
    assert stats['physics_ticks'] == 196 and motion['fragments'] == 6
    assert motion['particles'] > 0 and not motion['dropped_events']
    assert all(abs(math.hypot(*e['normal'])-1.) < .001 and e['impulse_ns'] > 0 for e in events)
    checks = {'device': data['adapter'], 'backend': data['backend'], 'size': [W, H],
              'foot': foot, 'panel': panel, 'raster': stats['raster'], 'effects': {}}
    for key, edit in [('particles', '/motion/particles=0'), ('seed', '/motion/seed=9'),
                      ('cloth', '/motion/cloth=false'), ('panel', '/motion/fracture_impulse=1000')]:
        other, result = capture('off-'+key, edits=[edit])
        changed = sum(abs(a-b) > .03 for a, b in zip(colour, other))
        assert changed > 90, (key, changed)
        state = result['stats']['motion']
        if key == 'panel':
            assert state['fracture_tick'] is None and state['fragments'] == 0
            assert panel in state['events']
        else:
            for field in ('events', 'ball', 'ball_velocity', 'ankles', 'knees', 'root', 'velocity'):
                assert state[field] == motion[field], field
        checks['effects'][key] = {'changed_channels': changed, 'particles': state['particles']}
    _, offscreen = capture('offscreen', edits=['/camera/target=[60,18,0]'])
    assert offscreen['stats']['motion'] == motion
    _, miss = capture('miss', edits=['/geometry/spheres/0/center/2=-0.58'])
    assert not miss['stats']['motion']['events'] and miss['stats']['motion']['fragments'] == 0
    _, legacy = capture('legacy', 1800, edits=['/motion=null'])
    assert 'motion' not in legacy['stats'] and not legacy['stats']['moving']
    assert legacy['stats']['raster']['instances'] < stats['raster']['instances']
    checks['legacy_sleep_tick'] = legacy['stats']['physics_ticks']

    # Unchanged view-space depth excludes the moving shapes from the shadow measurement.
    direct0, _ = capture('light-0', 0, 'direct')
    direct1, _ = capture('light-196', 196, 'direct')
    z0, _ = capture('depth-0', 0, 'depth_meters')
    z1, _ = capture('depth-196', 196, 'depth_meters')
    region = range(3*W*(H//4), 3*W*(H//2), 3)
    shadows = sum(abs(z0[i]-z1[i]) < .001 and abs(direct0[i]-direct1[i]) > .06 for i in region)
    depth = sum(abs(a-b) > .1 for a, b in zip(z0[::3], z1[::3]))
    assert shadows > 250 and depth > 4500, (shadows, depth)
    checks.update(shadow_pixels=shadows, depth_pixels=depth)

    ids, _ = capture('objects', channel='object_id')
    blocks = call('inspect', 'crossing')['scene']['geometry']['blocks']
    blocks.append({'center': [.84, 1.02, 1.6], 'half_size': [.44, .92, .03],
                   'material': blocks[0]['material']})
    hidden, state = capture('occluded', channel='object_id',
                            edits=['/geometry/blocks='+json.dumps(blocks)])
    assert state['stats']['motion'] == motion
    before, after = (image[::3].count(2.) for image in (ids, hidden))
    assert after < .05*before, (before, after)
    checks['occlusion'] = [before, after]
    checks['motion'] = motion_vectors(ids, motion)
    # New slots must not carry a vector from the old buried geometry to the collision point.
    birth = OUT/'birth'
    call('sequence', 'crossing', '--tick', str(motion['fracture_tick']-1),
         '--frames', '2', '--fps', '120', '--aovs', 'motion', *SIZE, '--out', str(birth))
    flow = pixels(birth/'C-motion-00001.pfm')
    peak = max(max(map(abs, flow[c::3])) for c in (0, 1))
    assert .5 < peak < 12, peak
    checks['birth_max_component_px'] = peak
    _, final = capture('end', 1200)
    end = final['stats']
    assert not end['moving'] and end['physics_ticks'] < 1200
    assert not end['motion']['particles']
    checks['sleep_tick'] = end['physics_ticks']
    if args.bench:
        checks['host_frame_wait_ms'] = benchmark()
    report = json.dumps(checks, indent=2)
    (OUT/'checks.json').write_text(report+'\n', encoding='utf8')
    print(report)


if __name__ == '__main__':
    main()
