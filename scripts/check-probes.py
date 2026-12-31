"""Static sky integration, thin walls and a fixed-step doorway, in linear RGB."""
from copy import deepcopy
import json
import math
from pathlib import Path
import runpy
import shutil

tools = runpy.run_path(str(Path(__file__).with_name('check-pipeline.py')))
call, pfm = tools['call'], tools['pfm']
OUT = tools['ROOT']/'artifacts'/'light-probe'
OUT.mkdir(parents=True, exist_ok=True)
ROOM = json.loads((tools['SCENES']/'atrium.json').read_text(encoding='utf-8'))
RESULT = {}
WHITE = [1, 1, 1]


def save(tag, data):
    path = OUT/(tag+'.json')
    path.write_text(json.dumps(data, ensure_ascii=False)+'\n', encoding='utf-8')
    return path


def render(tag, data, channel='irradiance', *args):
    scene = deepcopy(data)
    scene['render']['channel'] = channel
    rgb = OUT/(tag+'.pfm')
    report = call('render', save(tag, scene), '--linear', rgb, '--out', OUT/(tag+'.png'), *args)
    return pfm(rgb), report['stats']


def center(*args):
    pixels, _ = render(*args)
    i = len(pixels)//6*3
    return list(pixels[i:i+3])


def delta(a, b):
    assert len(a) == len(b)
    return max(abs(x-y) for x, y in zip(a, b))


def block(p, half, color=WHITE):
    return dict(center=p, half_size=half, material=dict(base_color=color, roughness=.8, metallic=0))


def fixture():
    data = deepcopy(ROOM)
    del data['launch_velocity']
    data['physics'] = False
    data['geometry'] = dict(spheres=[], blocks=[block([0, -.05, 0], [1000, .05, 1000])])
    data['lighting'].update(local=[], intensity=0)
    data['camera'] = dict(target=[.05, 0, 0], yaw=0, pitch=1.54, distance=1, fov_y_degrees=30)
    r = data['render']
    r.update(width=65, height=65, exposure=0, smooth=False)
    r['ibl'].update(source=dict(kind='constant', rgb=WHITE), intensity=1)
    r['ibl']['probes'].update(origin=[-.4, .02, -.4], spacing=[.8, .05, .8], counts=[2, 2, 2],
                              samples=2048, order="sh9", bounce=False, contact=False)
    return data


def evaluate(node, n):
    x, y, z = n
    factors = [1, x, y, z, x*y, y*z, z*x, x*x-y*y, 3*z*z-1]
    return [sum(row[c]*k for row, k in zip(node['sh'], factors)) for c in range(3)]


def bake():
    cfg = fixture()
    # All samples for the downward hemisphere hit this floor. The secondary
    # cosine hemisphere is open. In the limit the two axial means are L and ρL.
    rho = [.61, .23, .08]
    cfg['geometry']['blocks'][0]['material']['base_color'] = rho
    ibl = cfg['render']['ibl']
    grid = ibl['probes']
    grid['bounce'] = True
    baked = call('bake', save('color-floor', cfg))
    assert len(baked['nodes']) == 8 and all(n['valid'] for n in baked['nodes'])
    for node in baked['nodes']:
        up = evaluate(node, (0, 1, 0))
        down = evaluate(node, (0, -1, 0))
        assert delta(up, WHITE) < .002 and delta(down, rho) < .002, (up, down)
    # With no walls, receiver spheres do not influence the sky acquisition.
    cfg['geometry'] = dict(blocks=[], spheres=[dict(center=[0, 0, 0], radius=.35,
                           material=dict(base_color=WHITE, metallic=0, roughness=.7))])
    grid.update(origin=[-.4, -.4, -.4], spacing=[.8]*3)
    clear = center('constant', cfg)
    assert delta(clear, [math.pi]*3) < .01*math.pi, clear
    ibl['source'] = dict(kind='lobe', direction=[0, 0, 1], power=8, rgb=WHITE)
    axis = []
    for angle, normal in [(0, (0, 0, 1)), (90, (1, 0, 0))]:
        ibl['rotation_deg'] = angle
        n = call('bake', save('lobe-'+str(angle), cfg))['nodes'][0]
        front = evaluate(n, normal)[0]
        side = evaluate(n, (0, 1, 0))[0]
        assert front > .18 and side < .04
        axis.append(front)
    assert abs(axis[0]-axis[1]) < .002
    RESULT['projection'] = dict(floor_up=up, floor_down=down, albedo=rho, sky_E=clear, rotated_mean=axis)


def grazing():
    # Hold the world-space lobe fixed while rotating the panorama through a
    # sector boundary. The open +X face of a broad white wall must stay lit.
    cfg = fixture()
    cfg['geometry']['blocks'] = [block([-.05, 0, 0], [.05, 1000, 1000])]
    sky = cfg['render']['ibl']
    grid = sky['probes']
    grid.update(origin=[.02, -.4, -.4], spacing=[.05, .8, .8])
    results = {}
    for samples in (128, 512):
        means = []
        for angle in (0, 8.385211):
            a = -.05 - math.radians(angle)
            sky.update(rotation_deg=angle, source=dict(kind='lobe', power=256,
                       rgb=[1000]*3, direction=[math.sin(a), 0, math.cos(a)]))
            grid.update(samples=samples, bounce=False)
            def average():
                return call('bake', save('grazing', cfg))['nodes'][0]['sh'][0][0]
            direct = average()
            grid['bounce'] = True
            means.append(2*(average()-direct))
        assert min(means) > .05 and abs(means[0]-means[1]) < .002, (samples, means)
        results[samples] = means
    RESULT['grazing'] = results


def wall():
    cfg = fixture()
    # +X is closed by six faces with bounce off. Camera and test point are inside.
    # Only the negative-X probes have any path to the sky.
    cfg['geometry']['blocks'] += [
        block([0, 1.5, 0], [.001, 1.6, 3.1]), block([3, 1.5, 0], [.05, 1.6, 3.1]),
        block([1.5, 3, 0], [1.5, .05, 3.1]),
        *[block([1.5, 1.5, z], [1.5, 1.6, .05]) for z in [-3, 3]]]
    grid = cfg['render']['ibl']['probes']
    grid.update(origin=[-.4, .25, -.4], spacing=[.8, .5, .8])
    rejected = center('protected', cfg)
    w = center('wall-weight', cfg, 'probe_weight')
    assert delta(w, [.5625, .4375, 0]) < .001, w
    grid['visibility'] = False
    leak = center('leak', cfg)
    assert min(leak) > .4 and max(rejected) < .01*min(leak), (rejected, leak)
    grid['visibility'] = True
    grid['missing_pages'] = [0]
    assert delta(center('page-left', cfg), rejected) < .0001
    assert delta(center('page-left-mask', cfg, 'probe_weight'), [.5625, 0, 0]) < .001
    grid['missing_pages'] = [1]
    fallback = center('page-right', cfg)
    assert delta(fallback, [math.pi]*3) < .003
    # An evicted base page must retain the blocker bits of its cell.
    cfg['camera']['target'][0] = -.05
    grid['missing_pages'] = [0]
    lost = center('missing-base', cfg, 'probe_weight')
    assert delta(lost, [0, .4375, 1]) < .001, lost
    grid['missing_pages'] = []
    cfg['camera']['target'][0] = .05
    restored = center('restored', cfg)
    assert delta(restored, rejected) < .0001
    grid['origin'] = [4, .25, -.4]
    assert delta(center('outside', cfg), fallback) < .0001
    grid['origin'] = [-.4, .25, -.4]
    cfg['geometry']['blocks'].append(block([.4, .5, 0], [.05, .45, .5]))
    invalid = call('bake', save('invalid', cfg))['nodes']
    assert [p['valid'] for p in invalid] == [True]*4+[False]*4
    assert delta(center('inside-wall', cfg), fallback) < .0001
    RESULT['thin_wall'] = dict(width_m=.002, checked=rejected, unchecked=leak, weights=w,
                               no_valid_neighbor=fallback, missing_base_weights=lost, restored=restored)


def doorway():
    d = deepcopy(ROOM)
    # At the target plane one pixel spans exactly 10 mm. The camera is just
    # below the roof. Remove the sphere for this independent spatial scan.
    d.pop('launch_velocity')
    d.update(physics=False, camera=dict(target=[0, 0, 0], yaw=0, pitch=1.54, distance=1.8,
             fov_y_degrees=math.degrees(2*math.atan(.605/1.8))))
    d['geometry']['spheres'] = []
    d['render'].update(width=401, height=121, smooth=False)
    d['render']['ibl']['probes']['contact'] = False
    pixels, _ = render('doorway', d)
    weights, _ = render('doorway-weights', d, 'probe_weight')
    line = (401*60+50)*3
    profile = []
    for i in range(line, line+301*3, 3):
        assert weights[i] > .99 and weights[i+2] == 0, (i, weights[i:i+3])
        profile.append(sum(c*v for c, v in zip([.2126, .7152, .0722], pixels[i:i+3])))
    jump = max(abs(a-b) for a, b in zip(profile, profile[1:]))
    assert profile[0] > profile[-1]*2 and jump < .05*profile[0], (profile[0], profile[-1], jump)
    save('door-profile', profile)
    RESULT['doorway'] = dict(step_m=.01, samples=len(profile), left=profile[0], right=profile[-1],
                             peak_jump=jump, relative=jump/profile[0])


def contact():
    # The wall ray's origin bias must not change the geometric distance to a
    # ball, including the smallest sphere allowed by the scene contract.
    results = {}
    for name, offset, height, radius in [('oblique', -.23, .22, .14),
                                         ('normal', 0, .02, .01),
                                         ('tiny', -.0015, .002, .001)]:
        cfg = fixture()
        if not offset:
            cfg['camera']['pitch'] = .5  # Keep the ball outside the central pixel.
        if name == 'tiny':
            cfg['camera']['distance'] = .05
        cfg['geometry']['spheres'] = [dict(center=[.05+offset, height, 0], radius=radius,
             material=dict(base_color=WHITE, metallic=0, roughness=.5))]
        clear = center(name+'-clear', cfg)
        cfg['render']['ibl']['probes']['contact'] = True
        shadow = center(name+'-occluded', cfg)
        d = math.hypot(offset, height)
        expected = (radius/d)**2 * height/d
        actual = 1 - shadow[0]/clear[0]
        assert abs(expected-actual) < .002, (name, actual, expected)
        results[name] = dict(measured=actual, expected=expected)
    RESULT['contact'] = results


def separate():
    cfg = deepcopy(ROOM)
    cfg['render'].update(width=192, height=121, smooth=False)
    off = deepcopy(cfg)
    off['render']['ibl']['probes'] = None
    terms = {}
    for channel in ['direct', 'ibl_specular', 'ibl_diffuse', 'beauty']:
        on, stats = render('on-'+channel, cfg, channel, '--tick', '120')
        disabled, other = render('off-'+channel, off, channel, '--tick', '120')
        assert 'probes' not in other['ibl']
        assert not any(r['name']=='light_probes' for r in other['pipeline']['graph']['resources'])
        assert stats['sphere_centers'] == other['sphere_centers']
        assert stats['physics_ticks'] == other['physics_ticks'] == 120
        maximum = delta(on, disabled)
        if channel in ['direct', 'ibl_specular']:
            assert maximum < .001 and max(on) > .02, (channel, maximum)
        else:
            assert maximum > .1
        terms[channel] = maximum
    # No direct term. The two reflected components must sum to beauty exactly
    # apart from the final rounding to the half float target.
    cfg['lighting'].update(local=[], intensity=0, background=[0, 0, 0])
    a, b, c = [render('term-'+ch, cfg, ch)[0] for ch in ('beauty', 'ibl_diffuse', 'ibl_specular')]
    error = max(abs(x-y-z) for x, y, z in zip(a, b, c))
    assert error < .002, error
    RESULT['terms'] = dict(max_differences=terms, recomposition=error)


def rolling():
    cfg = deepcopy(ROOM)
    w, h = 256, 160
    cfg['render'].update(width=w, height=h, smooth=False)
    folder = OUT/'take'
    call('sequence', save('rolling', cfg), '--tick', 96, '--frames', 41, '--fps', 120,
         '--out', folder, '--aovs', 'object_id,irradiance')
    take = json.loads((folder/'take.json').read_text())
    ids, illumination = (track['frames'] for track in take['tracks'])
    samples = []
    for i, (a, b) in enumerate(zip(ids, illumination)):
        assert a['simulation_tick']==b['simulation_tick']==96+i
        label = pfm(folder/(a['stem']+'.pfm'))
        light = pfm(folder/(b['stem']+'.pfm'))
        region = [j for j in range(w*h) if label[3*j]==1 and label[3*j+1]==0 and label[3*j+2]==1]
        assert len(region) >= 120, (i, len(region))
        x = sum(j%w for j in region)/len(region)
        y = sum(j//w for j in region)/len(region)
        interior = [j for j in region if (j%w-x)**2 + (j//w-y)**2 < 16]
        assert len(interior) > 38
        e = sum(light[3*j+1] for j in interior)/len(interior)
        samples.append([96+i, x, e])
    motion = samples[-1][1]-samples[0][1]
    relative = max(abs(a[2]-b[2]) for a, b in zip(samples, samples[1:]))/samples[0][2]
    assert motion > 12 and relative < .05, (motion, relative)
    RESULT['rolling'] = dict(samples=samples, shift_px=motion, peak_jump_relative=relative)


def photographs():
    measured = runpy.run_path(str(Path(__file__).with_name('check-ibl.py')))['measured_reference']
    cfg = fixture()
    cfg['geometry'] = dict(blocks=[], spheres=[dict(center=[0, 0, 0], radius=.35,
                           material=dict(base_color=WHITE, metallic=0, roughness=.7))])
    cfg['camera'].update(target=[0, 0, 0], pitch=0)
    ibl = cfg['render']['ibl']
    grid = ibl['probes']
    grid.update(origin=[-.4, -.4, -.4], spacing=[.8]*3)
    records = {}
    for stem, rotation in [('venice_sunset', 136), ('studio_small_09', 0)]:
        source = tools['SCENES']/(stem+'.hdr')
        shutil.copyfile(source, OUT/source.name)
        expected = measured(source, rotation)['irradiance']
        ibl.update(source=dict(kind='hdr', file=source.name), rotation_deg=rotation)
        rows = dict(reference=expected)
        for order in ['sh9', 'sh18']:
            for samples in (128, 512):
                key = order+'-'+str(samples)
                grid.update(order=order, samples=samples)
                frame = center(stem+'-'+key, cfg)
                error = max(abs(a/b-1) for a, b in zip(frame, expected))
                assert error < (.04 if order=='sh18' else .1), (stem, key, frame, expected, error)
                rows[key] = dict(rgb=frame, relative=error)
            assert delta(rows[order+'-128']['rgb'], rows[order+'-512']['rgb']) < .005
        records[stem] = rows
    RESULT['photographs'] = records


def recovery():
    cfg = deepcopy(ROOM)
    cfg['render'].update(width=129, height=81)
    grid = cfg['render']['ibl']['probes']
    grid['missing_pages'] = [7, 8]
    path = save('residency', cfg)
    replay = call('recover', path, '--tick', 120)
    for state in [replay['before'], replay['stats']]:
        assert state['physics_ticks']==120
        assert state['ibl']['probes']['missing_mask']==384
    assert replay['stale_rejected'] and replay['max_linear_error'] < .001
    call('render', path, '--max-bindings', 20, error='bindings requires 21')
    call('bake', 'laguna', error='requires probes')
    for key, value in [('missing_pages', [1, 1]), ('counts', [2, 2, 0]), ('spacing', [0, 1, 1]), ('samples', 1024)]:
        call('bake', path, '--set', '/render/ibl/probes/'+key+'='+json.dumps(value), error='probes')
    call('validate', path, '--set', '/render/ibl/local_hits=true', error='local_hits')
    cfg['render']['ibl']['source'] = dict(kind='hdr', file='absent.hdr')
    missing = save('absent', cfg)
    call('bake', missing, error='absent.hdr')
    call('render', missing, '--set', '/render/channel="probe_weight"', error='requires a loaded environment')
    _, unavailable = render('absent-color', cfg, 'beauty')
    assert unavailable['ibl']['fallback']=='studio' and 'probes' not in unavailable['ibl']
    cfg = fixture()
    ibl = cfg['render']['ibl']
    hdr = 'venice_sunset.hdr'
    shutil.copyfile(tools['SCENES']/hdr, OUT/hdr)
    ibl.update(source=dict(kind='hdr', file=hdr), rotation_deg=136)
    hdr_result = center('hdr', cfg)
    coeff = call('bake', save('hdr-bake', cfg))['nodes']
    cpu = [math.pi * sum(evaluate(n, (0, 1, 0))[i] for n in coeff)/len(coeff) for i in range(3)]
    assert all(v > .02 for v in cpu)
    err = max(abs(a/b-1) for a, b in zip(hdr_result, cpu))
    assert err < .002, (cpu, hdr_result)
    RESULT['recovery'] = dict(delta=replay['max_linear_error'], missing_mask=384,
                              hdr_rgb=hdr_result, hdr_cpu=cpu, hdr_relative_error=err)


if __name__ == '__main__':
    for test in (bake, grazing, wall, doorway, contact, separate, rolling, photographs, recovery):
        test()
        print('light_probe', test.__name__, 'OK', flush=True)
    save('checks', RESULT)
