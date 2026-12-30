"""Check the M04 optical paths from public CLI linear reads, with CPU references."""
import json
import math
import os
import subprocess
import sys
from array import array
from copy import deepcopy
from pathlib import Path

root = Path(__file__).resolve().parents[1]
folder = root/'artifacts'/'gaze'
folder.mkdir(parents=True, exist_ok=True)
executable = Path(os.environ.get('XD_BIN', root/'xd')).resolve()
model = root/'web'/'scenes'
scene = json.loads((model/'gaze.json').read_text())
scene['render'].update(width=480, height=300)


def call(*args, data=scene, reject=None):
    run = subprocess.run([str(executable), *args], text=True, cwd=model,
                         input=json.dumps(data), capture_output=True)
    if not run.stdout:
        raise RuntimeError(run.stderr)
    reply = json.loads(run.stdout)
    if reject:
        assert run.returncode and not reply['ok'] and reject in reply['error']['message'], reply
        return
    if run.returncode or not reply['ok']:
        raise RuntimeError(run.stdout+run.stderr)
    return reply['data']


def read(key, *overrides, data=scene, preset=None):
    args = ['--preset', preset] if preset else []
    for value in overrides:
        args.extend(['--set', value])
    pfm = folder/(key+'.pfm')
    report = call('render', '-', *args, '--out', str(folder/(key+'.png')),
                  '--linear', str(pfm), data=data)
    rgb = array('f')
    with pfm.open('rb') as f:
        assert f.readline() == b'PF\n'
        w, h = map(int, f.readline().split())
        assert f.readline() == b'-1.0\n'
        rgb.frombytes(f.read())
    if sys.byteorder == 'big':
        rgb.byteswap()
    assert len(rgb) == w*h*3
    assert all(math.isfinite(c) and c >= 0 for c in rgb), key
    return rgb, report['stats']['raster']


def delta(a, b):
    assert len(a) == len(b)
    return sum(abs(x-y) for x, y in zip(a, b))/len(a)


def card(row):
    # A 2 mm thick plane proxy. At this shadow extent the incident-side
    # offset is 4.88 mm. There are no external occluders in this fixture.
    src = deepcopy(scene)
    src['model'] = None
    src['finishes'] = [row]
    src['camera'].update(target=[0, 0, 0], yaw=0, pitch=0, distance=1, fov_y_degrees=42)
    src['lighting'].update(intensity=math.pi, sun=[0, 0, 1], shadow_extent=2.5)
    src['render'].update(width=321, height=161, channel='direct')
    white = dict(base_color=[1, 1, 1], roughness=.51, metallic=0, finish=0)
    src['geometry']['blocks'] = [dict(center=[0, 0, -.001], half_size=[1, 1, .001], material=white)]
    return src


def center(rgb, x=160):
    i = 3*(80*321+x)
    return list(rgb[i:i+3])


def skin():
    row = deepcopy(scene['finishes'][0])
    row.update(ior=1, subsurface=0)
    src = card(row)
    low = center(read('skin-clear', '/finishes/0/skin/melanin=0', data=src)[0])
    signal = center(read('skin', data=src)[0])
    ratios = [b/a for a, b in zip(low, signal)]
    ref = []
    for nm in [610, 550, 460]:
        base = .244+85.3*math.exp(-(nm-154)/66.2)
        pigment = 6.6e11*nm**-3.33
        ref.append(math.exp(-.012*.07*(pigment-base)))
    assert ratios[0] > ratios[1] > ratios[2]
    assert max(abs(a-b) for a, b in zip(ref, ratios)) < .005, (ratios, ref)
    row['ior'] = 1.4
    src['geometry']['blocks'][0]['material']['base_color'] = [0]*3
    broad = read('broad', '/finishes/0/skin/oil=0', data=src)[0]
    oily = read('oily', data=src)[0]
    diffused = read('oily-diffusion', '/finishes/0/subsurface=1', data=src)[0]
    peaks = [center(i)[0] for i in [broad, oily]]
    off_axis = [center(i, 270)[0] for i in [broad, oily]]
    assert peaks[1] > peaks[0] and off_axis[1] < off_axis[0], (peaks, off_axis)
    assert delta(oily, diffused) < 1e-5
    return dict(attenuation=ratios, expected=ref, peak=peaks, off_axis=off_axis,
                specular_diffusion_mae=delta(oily, diffused))


def hair_reference(path, sigma, eta, beta, rough, channel):
    # Independent integration, uniform in projected width instead of angle.
    # At perpendicular incidence compute I0 from the defining integral,
    # without the shader's power series or asymptotic expansion.
    samples = 4096
    scale = math.sqrt(math.pi/8)*(.265*beta+1.194*beta**2+5.372*beta**22)
    var = (.726*rough+.812*rough**2+3.7*rough**20)**2*(1, .25, 4)[path]
    bessel = sum(math.exp(math.cos((k+.5)*math.pi/1024)/var) for k in range(1024))/1024
    longitudinal = bessel/(2*var*math.sinh(1/var))
    norm = 4*scale*math.tanh(math.pi/(2*scale))
    result = [0., 0.]
    for i in range(samples):
        h = -1+(i+.5)*2/samples
        u, v = math.asin(h), math.asin(h/eta)
        a, b = math.cos(u), math.cos(v)
        f = .5*(((a-eta*b)/(a+eta*b))**2+((eta*a-b)/(eta*a+b))**2)
        angle = math.remainder(2*u-2*path*v, math.tau)
        azimuth = 1/(math.cosh(angle/(2*scale))**2)
        for j, diameter in enumerate([.05, .10]):
            t = math.exp(-sigma*diameter*b)
            result[j] += azimuth*(f, (1-f)**2*t, (1-f)**2*t*t*f)[path]
    amplitude = math.pi*channel*longitudinal*result[0]/(samples*norm)
    return result[1]/result[0], amplitude


def hair():
    row = deepcopy(scene['finishes'][1])
    h = row['hair']
    h.update(tilt_degrees=0, diameter_um=50, absorption_per_mm=[8, 14, 22])
    src = card(row)
    src['geometry']['blocks'][0]['material']['roughness'] = .28
    report = {}
    for side in [1, -1]:
        key = 'front' if side > 0 else 'back'
        src['lighting']['sun'] = [0, 0, side]
        paths = []
        for p, label in enumerate(['R', 'TT', 'TRT']):
            h['r_tt_trt'] = [int(path == p) for path in range(3)]
            rgb = read(f'hair-{key}-{label}', data=src)[0]
            paths.append(rgb)
            if (p == 1) == (side < 0):
                coarse = read(f'hair-{key}-{label}-wide', '/finishes/0/hair/diameter_um=100', data=src)[0]
                ratio = [a/b for a, b in zip(center(coarse), center(rgb))]
                ref, absolute = zip(*(hair_reference(p, s, row['ior'], h['radial_roughness'], .28, c)
                                      for s, c in zip(h['absorption_per_mm'], [1, .92, .83])))
                assert max(abs(a-b) for a, b in zip(ratio, ref)) < .01, (label, ratio, ref)
                error = max(abs(v/r-1) for v, r in zip(center(rgb), absolute))
                assert error < .005, (label, center(rgb), absolute)
                report[label] = dict(ratio=ratio, expected=ref, center=center(rgb),
                                     predicted=absolute, max_relative_error=error)
        h['r_tt_trt'] = [1]*3
        combined = read(f'hair-{key}', data=src)[0]
        summed = [a+b+c for a, b, c in zip(*paths)]
        error = delta(combined, summed)
        assert error < .0005, (key, error)
        report[key] = dict(paths=[center(rgb)[0] for rgb in paths], sum_mae=error)
        if side > 0:
            h['r_tt_trt'] = [1, 0, 0]
            shifted = read('hair-tilt', '/finishes/0/hair/tilt_degrees=6', data=src)[0]

            def peak(image):
                return max(range(321), key=lambda x: center(image, x)[0])
            report['R']['peak_x'] = [peak(paths[0]), peak(shifted)]
            assert abs(peak(paths[0])-peak(shifted)) >= 15, report
    assert report['back']['paths'][1] > 2*report['front']['paths'][1]
    return report


def trace(x, yaw, width, height, fov, depth, flat):
    # Trace a horizontal camera ray in the XZ meridian in millimetres.
    u = (2*x-width)*math.tan(math.radians(fov)/2)/height
    s, c = math.sin(yaw), math.cos(yaw)
    px, pz = 66*s, 66*c
    dx, dz = (u*c-s)/math.hypot(1, u), (-c-s*u)/math.hypot(1, u)
    for center_z, radius, ratio in [(-7.7, 7.7, 1/1.376), (-7.3, 6.8, 1.376/1.336)]:
        impact = px*dz-(pz-center_z)*dx
        if abs(impact) >= radius:
            return None
        distance = -(px*dx+(pz-center_z)*dz)-math.sqrt(radius**2-impact**2)
        px, pz = px+distance*dx, pz+distance*dz
        if flat:
            return px
        # Signed Snell angles, independently of WGSL's vector implementation.
        n = math.atan2(px, pz-center_z)
        theta = math.asin((dx*math.cos(n)-dz*math.sin(n))*ratio)-n
        dx, dz = math.sin(theta), -math.cos(theta)
    return px-(depth+pz)*dx/dz


def cornea():
    src = deepcopy(scene)
    w, h, fov = 640, 401, 17
    src['camera'].update(target=[0, 0, 0], pitch=0, distance=.066, fov_y_degrees=fov)
    src['render'].update(width=w, height=h, channel='albedo')
    eye = src['finishes'][2]['cornea']
    results = {}
    for key, yaw, diameter, weight in [
            ('front', 0, 3.6, 1), ('large', 0, 6, 1),
            ('left', -.34, 3.6, 1), ('right', .34, 3.6, 1),
            ('left-flat', -.34, 3.6, 0), ('right-flat', .34, 3.6, 0)]:
        src['camera']['yaw'] = yaw
        eye.update(pupil_mm=diameter, weight=weight)
        pixels = read('pupil-'+key, data=src)[0]
        midline = (h//2)*w

        def in_pupil(x):
            i = 3*(midline+x)
            return max(pixels[i:i+3]) < .012

        lo = hi = w//2
        while lo > 0 and in_pupil(lo-1):
            lo -= 1
        while hi < w and in_pupil(hi):
            hi += 1
        actual = [lo, hi]
        measured = []
        for x in range(w):
            rx = trace(x+.5, yaw, w, h, fov, 3.6, not weight)
            if rx is not None and abs(rx) < diameter/2:
                measured.append(x)
        expected = [min(measured), max(measured)+1]
        assert max(abs(x-y) for x, y in zip(actual, expected)) <= 2, (key, actual, expected)
        results[key] = dict(edges=actual, predicted=expected, width=hi-lo, center=.5*(hi+lo))
    differences = [results[k]['center']-results[k+'-flat']['center'] for k in ['left', 'right']]
    assert differences[0]*differences[1] < -10, differences
    assert results['large']['width'] > 1.5*results['front']['width']
    normal = '/render/channel="normal"'
    base = read('normal', normal)[0]
    wide = read('normal-wide', normal, '/finishes/2/cornea/pupil_mm=6')[0]
    assert delta(base, wide) < 1e-6
    read('oblique', '/camera/yaw=1.18', '/finishes/2/ior=1.5')
    results.update(shift_px=differences, normal_mae=delta(base, wide))
    return results


def controls():
    initial, stats = read('initial')
    authored = call('inspect', '-')['scene']
    assert stats['diffusion_passes'] == 2 and stats['finish_bytes'] == 1024
    removed = deepcopy(scene)
    for row, layer in zip(removed['finishes'], ['skin', 'hair', 'cornea']):
        del row[layer]
    old = read('removed', data=removed)[0]
    presets = call('features')['presets']['gaze']
    assert {p['id'] for p in presets} >= {'portrait', 'bare', 'tan', 'blond',
                                            'dilated', 'matte', 'plain', 'flat'}
    errors = {}
    for preset in presets:
        key = preset['id']
        image = read(key, preset=key)[0]
        errors[key] = delta(initial, image)
        if key == 'portrait':
            assert errors[key] < 1e-6
        else:
            assert errors[key] > .0001, errors
        if key == 'bare':
            errors['removed_vs_bare'] = delta(old, image)
            assert errors['removed_vs_bare'] < 1e-5
        replay = call('inspect', '-', '--preset', key, '--preset', 'portrait')['scene']
        assert replay['finishes'] == authored['finishes']
    for setting, reason in [
            ('/finishes/0/skin/melanin=-0.1', '/skin/melanin'),
            ('/finishes/0/coat=1', 'incompatible'),
            ('/finishes/1/hair/diameter_um=0', '/hair/diameter_um'),
            ('/finishes/1/hair/tilt_degrees=-0.1', '/hair/tilt_degrees'),
            ('/finishes/1/hair/r_tt_trt/1=2', '/hair/r_tt_trt'),
            ('/finishes/2/cornea/pupil_mm=9', '/cornea/pupil_mm'),
            ('/finishes/2/ior=1', '/ior'),
            ('/finishes/1/name="rim"', '/hair'),
            ('/finishes/2/name="rim"', '/cornea'),
            ('/finishes/2/name="sclera"', '/cornea')]:
        call('validate', '-', '--set', setting, data=authored, reject=reason)
    call('validate', '-', '--preset', 'unknown', reject='unknown preset')
    for row in scene['finishes'][:2]:
        invalid = card(row)
        invalid['geometry']['blocks'][0]['material']['metallic'] = .2
        call('validate', '-', data=invalid, reject='dielectric')
    return dict(mae=errors, raster=stats)


if __name__ == '__main__':
    summary = {}
    for test in [skin, hair, cornea, controls]:
        summary[test.__name__] = test()
        print(test.__name__, json.dumps(summary[test.__name__]), flush=True)
    (folder/'checks.json').write_text(json.dumps(summary, indent=2)+'\n')
