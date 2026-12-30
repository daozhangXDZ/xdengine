"""Linear GPU checks against the public CLI. No third-party Python packages."""
from array import array
from pathlib import Path
import json
import math
import os
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
folder = root / 'artifacts' / 'material-checks'
folder.mkdir(exist_ok=True, parents=True)
results = {}
executable = (root/os.environ.get('XD_BIN', 'xd')).resolve()


def call(*args, config=None):
    process = subprocess.run([str(executable), *args], text=True, capture_output=True, cwd=root,
                             input=json.dumps(config) if config else '')
    if process.returncode:
        raise RuntimeError(process.stdout+process.stderr)
    return json.loads(process.stdout)['data']


def render(key, scene, *overrides, config=None, preset=None):
    stem = folder / key
    pfm = stem.with_suffix('.pfm')
    args = [arg for item in overrides for arg in ('--set', item)]
    if preset:
        args = ['--preset', preset, *args]
    report = call('render', scene, *args, '--out', str(stem.with_suffix('.png')),
                  '--linear', str(pfm), config=config)
    stats = report['stats']
    rgb = array('f')
    with pfm.open('rb') as f:
        assert f.readline() == b'PF\n'
        assert list(map(int, f.readline().split())) == [stats['width'], stats['height']]
        assert f.readline() == b'-1.0\n'
        rgb.frombytes(f.read())
    if sys.byteorder == 'big':
        rgb.byteswap()
    assert len(rgb) == stats['width']*stats['height']*3
    assert all(math.isfinite(x) and x >= 0 for x in rgb), key
    return rgb, stats['raster']


def delta(a, b):
    assert len(a) == len(b)
    return sum(abs(x-y) for x, y in zip(a, b)) / len(a)


def check_sheets():
    # A thick geometric proxy makes sampling visibility on the camera side
    # fail even at normal incidence. Optical thickness is supplied separately.
    scene = call('inspect', 'studio')['scene']
    scene.update(physics=False, finishes=[])
    scene['render'].update(width=480, height=300, channel='direct')
    scene['camera'].update(target=[0]*3, yaw=0, pitch=0, distance=4, fov_y_degrees=36.87)
    scene['lighting'].update(sun=[0, 0, -1], intensity=math.pi, background=[0]*3, shadow_extent=2.5)
    white = dict(base_color=[1]*3, roughness=.5, metallic=0)
    blocks = []
    scene['geometry'] = dict(spheres=[], blocks=blocks)
    depths = [.5, 1, 2]
    for i, d in enumerate(depths):
        blocks.append(dict(center=[1.2*(i-1), 0, -.015], half_size=[.54, 1, .015],
                           material=dict(white, finish=i)))
        sheet = dict(weight=1, thickness_mm=d, extinction_per_mm=[math.log(2)]*3)
        scene['finishes'].append(dict(name=str(i), ior=1, thin_transmission=sheet))
    blocks.append(dict(center=[0, -.5, -.26], half_size=[1.8, .5, .025], material=white))

    def read(key, *edits):
        return render('sheet-'+key, '-', *edits, config=scene)[0]

    def region(a, b, x, y):
        # Bottom-up PFM. Use absolute differences so leaks cannot cancel.
        offsets = [3*(j*480+i) for j in range(y-6, y+6) for i in range(x-6, x+6)]
        return [sum(abs(a[k+c]-b[k+c]) for k in offsets)/len(offsets) for c in range(3)]

    # Disable only transmission. The interface, geometry and shadow caster stay fixed.
    off = [f'/finishes/{i}/thin_transmission/weight=0' for i in range(len(depths))]
    blocked, blocked_base = read('blocked'), read('blocked-off', *off)
    blocks[-1]['center'][0] = 6
    opened, base = read('open'), read('open-off', *off)
    signals, leaks, recovery = [], [], []
    for x, depth in zip([105, 240, 375], depths):
        signal = region(blocked, blocked_base, x, 210)
        shadow = region(blocked, blocked_base, x, 90)
        restored = region(opened, base, x, 90)
        for c, key in enumerate([1., .92, .83]):
            expected = key * math.exp(-math.log(2)*depth)
            assert signal[c] > .1 and abs(signal[c] - expected) < .001, (signal, expected)
            assert shadow[c] <= .01*signal[c] and abs(restored[c] - signal[c]) < .001
        signals.append(signal)
        leaks.append(shadow)
        recovery.append(restored)
    ratios = [z/y for y, z in zip(signals[1], signals[2])]
    assert all(x > y > z for x, y, z in zip(*signals))
    assert all(abs(r-.5) <= .01 for r in ratios)

    # At zero depth, extinction vanishes while light still crosses the sheet.
    clear = read('zero-depth', '/finishes/1/thin_transmission/thickness_mm=0')
    zero_depth = region(clear, base, 240, 150)
    assert max(abs(x-y) for x, y in zip(zero_depth, [1., .92, .83])) < .001

    # Secant path, independent RGB extinction, partial weight and Schlick entry.
    mid = scene['finishes'][1]['thin_transmission']
    mid.update(weight=.5, extinction_per_mm=[0, .4, .85])
    scene['finishes'][1]['ior'] = 1.5
    scene['lighting']['sun'] = [math.sqrt(.75), 0, -.5]
    oblique = region(read('oblique'), read('oblique-off', *off), 240, 150)
    for y, k, sigma in zip(oblique, [1., .92, .83], mid['extinction_per_mm']):
        expected = k*.5*.5*.96**2*(1-.5**5)*math.exp(-2*sigma)
        assert abs(y-expected) < .001, (oblique, expected)
    scene['lighting']['sun'] = [0, 0, 1]
    front = read('front')
    front_error = delta(front, read('front-off', *off))
    assert max(front) > .1 and front_error < 1e-5

    # Check the actual planar GLB, with nonzero IOR held fixed by the preset.
    opts = ['/render/width=480', '/render/height=300', '/render/channel="direct"',
            '/camera/yaw=0', '/camera/pitch=0']
    lit, stats = render('amber-direct', 'amber', *opts)
    dark, control = render('amber-opaque-direct', 'amber', *opts, preset='opaque')
    mask, _ = render('amber-blocked', 'amber', *opts, '/geometry/blocks/0/center/1=0.82')
    assert stats == control and stats['finish_bytes'] == 4*256
    assert min(region(lit, dark, 240, 144)) > .01
    assert max(region(mask, dark, 240, 144)) < 1e-5
    assert max(region(mask, lit, 240, 181)) < 1e-5

    wax = call('inspect', 'wax')['scene']
    wax['finishes'][0]['thin_transmission'] = dict(mid, weight=0)
    direct = '/render/channel="direct"'
    old, _ = render('wax-absent', 'wax', direct)
    zero, _ = render('wax-zero', 'wax', direct, '/finishes='+json.dumps(wax['finishes']))
    wax_error = delta(old, zero)
    assert wax_error < 1e-5
    return dict(signal=signals, ratio=ratios, blocked=leaks, restored=recovery, zero_depth=zero_depth,
                oblique=oblique, front_mae=front_error, wax_mae=wax_error, raster=stats)


results['thin_transmission'] = check_sheets()


# Toggle each lobe independently. A difference is a sensitivity check, not a
# claim that the measured image matches physical ground truth.
manifest = call('features')
cases = {'patina': ['/finishes/0/varnish/map_strength=0', '/finishes/0/varnish/base_rotation=0',
                     '/finishes/0/varnish/absorption_per_mm=[0,0,0]'],
         'ink': ['/render/shading/bands=5', '/render/shading/hatch_scale=11'],
         'draft': ['/render/shading/cool=[0,0,0]', '/render/shading/warm=[0,0,0]'],
         'film': ['/finishes/0/film_nm=285'], 'wax': ['/finishes/0/diffusion_mm=[5,5,5]']}
for feature in manifest['features']:
    if feature.get('kind') in ('optics', 'output'):  # Independent reference and multi-frame tests.
        continue
    cases.setdefault(feature['scene'], []).append(feature['disable'])
for scene, edits in cases.items():
    # Test flakes at the authored resolution, then verify footprint filtering.
    size = [] if scene == 'lacquer' else ['/render/width=480', '/render/height=300']
    a, stats = render(scene, scene, *size)
    b, off = render(scene+'-off', scene, *size, manifest['disable_by_scene'].get(scene, manifest['disable_all']))
    assert stats['contour_passes'] == int(scene in ('ink', 'draft'))
    assert stats['ggx_lut_bytes'] == (49*49*16 if scene == 'alloy' else 0)
    assert not off['contour_passes']
    assert not off['mirror_draws'] and not off['diffusion_passes']
    assert stats['diffusion_passes'] == (2 if scene in ('wax', 'gaze') else 0)
    assert stats['mirror_draws'] == (stats['opaque_draws'] if scene == 'mirror' else 0)
    results[scene] = {'off': delta(a, b)}
    assert results[scene]['off'] > .0001
    for index, setting in enumerate(edits):
        image, _ = render(f'{scene}-{index}', scene, *size, setting)
        error = delta(a, image)
        results[scene][setting] = error
        assert error > .00001, (scene, setting, error)
    if scene == 'lacquer':
        half = ['/render/width=480', '/render/height=300']
        small, _ = render('small', scene, *half)
        smooth, _ = render('small-smooth', scene, *half, '/finishes/0/flakes=0')
        results[scene]['half_size_flake_delta'] = delta(small, smooth)
        assert delta(small, smooth) < results[scene]['/finishes/0/flakes=0']
    if scene == 'mirror':
        half = len(a)//2  # bottom-up PFM
        assert delta(a[:half], b[:half]) > 5*delta(a[half:], b[half:])


# Normal-incidence Fresnel on a black dielectric. Keep the light, GGX,
# visibility and camera fixed. The ratio cancels everything except F0.
f = call('inspect', 'studio')['scene']
f.update(physics=False, finishes=[dict(name='probe', ior=1.5)])
f['camera'].update(target=[0, 0, 0], yaw=0, pitch=0, distance=.2)
f['lighting'].update(sun=[0, 0, 1], shadow_extent=.2, background=[0]*3)
f['render'].update(width=321, height=321, channel='direct')
material = dict(base_color=[0]*3, roughness=.42, metallic=0, finish=0)
f['geometry'] = dict(spheres=[dict(center=[0]*3, radius=.04, material=material)], blocks=[])
center = (160*321+160)*3
low, _ = render('ior-15', '-', config=f)
high, _ = render('ior-25', '-', '/finishes/0/ior=2.5', config=f)
ratio = high[center]/low[center]
results['fresnel_ratio'] = ratio
assert abs(ratio-((2.5-1)/(2.5+1))**2/.04) < .01

# Zero thickness must recover the original material, at every angle.
f['finishes'][0].update(film_nm=0, iridescence=1)
bare, _ = render('film-zero', '-', config=f)
assert delta(low, bare) < 1e-6

# At the unlit side of the terminator, the wider red profile must carry
# more energy than green or blue. A fully metallic sphere cannot diffuse.
material.update(base_color=[.6]*3)
f['lighting']['sun'] = [1, 0, 0]
f['finishes'] = [dict(name='probe', subsurface=1, diffusion_mm=[2, .65, .2])]
lit, _ = render('diffused', '-', config=f)
plain, _ = render('local', '-', '/finishes/0/subsurface=0', config=f)
k = center - 3*4
rgb = list(lit[k:k+3])
results['terminator_rgb'] = rgb
assert rgb[0] > rgb[1] > rgb[2] and max(plain[k:k+3]) < 1e-5, rgb
material['metallic'] = 1
metal, _ = render('metal', '-', config=f)
control, _ = render('metal-local', '-', '/finishes/0/subsurface=0', config=f)
results['metal_diffusion_delta'] = delta(metal, control)
assert results['metal_diffusion_delta'] < 1e-5, results
# Two adjacent planes split the centre pixel between profiles 1 and 3.
# A third (green) plane just above them uses profile 2. Averaging the
# first two indices before filtering would carry green into the seam.
f['lighting']['sun'] = [0, 0, 1]
f['finishes'] = [dict(name=name, ior=1., subsurface=1., diffusion_mm=[2]*3)
                 for name in ['left', 'above', 'right']]
blocks = []
for index, (cx, cy, color) in enumerate([(-.05, -.047, [1, 0, 0]),
                                         (0, .053, [0, 1, 0]),
                                         (.05, -.047, [0, 0, 1])]):
    blocks.append(dict(center=[cx, cy, -.01], half_size=[.05, .05, .01],
                       material=dict(base_color=color, roughness=.5, metallic=0, finish=index)))
f['geometry'] = dict(blocks=blocks, spheres=[])
edge, _ = render('mixed-edge', '-', config=f)
seam = list(edge[center:center+3])
results['mixed_edge_rgb'] = seam
assert min(seam[0], seam[2]) > .1 and seam[1] < .0001, seam
assert edge[center+16*321*3+1] > .1


# A separate quadrature in incoming solid angle. No LUT, cap sampling or
# direction-to-index mapping from the implementation is reused here.
def white_single(mu, rough, steps=192):
    a2 = rough**4
    root_v = math.sqrt(a2 + (1-a2)*mu*mu)
    cosines = [math.cos(math.tau*(i+.5)/steps) for i in range(steps)]
    total = 0.
    for row in range(steps):
        nl = (row+.5)/steps
        tangent = math.sqrt((1-mu*mu)*(1-nl*nl))
        vis = .5/(nl*root_v + mu*math.sqrt(a2+(1-a2)*nl*nl))
        for c in cosines:
            nh2 = (nl+mu)**2/(2*(1+mu*nl+tangent*c))
            total += nl*vis*a2/(1-(1-a2)*nh2)**2
    return 2*total/(steps*steps)


probe = call('inspect','studio')['scene']
probe['camera'].update(target=[0,0,0], pitch=0, distance=2, fov_y_degrees=30)
probe['lighting'].update(sun=[0,0,1], intensity=1, background=[0]*3, shadow_extent=2)
probe['physics'] = False
probe['render'].update(width=101, height=101, channel='beauty',
                       shading=dict(model='ggx', multiple_scattering=True, furnace=True))
metallic = dict(base_color=[1]*3, roughness=1, metallic=1)
probe['geometry'] = dict(blocks=[dict(center=[0,0,-.05],half_size=[1,1,.05],material=metallic)], spheres=[])
center = 3*(50*101+50)
rows = []
for r in (.5, .75, 1.):
    for mu in (1., .6, .2):
        probe['camera']['yaw'] = math.acos(mu)
        metallic['roughness'] = r
        key = f'furnace-{len(rows)}'
        full, _ = render(key, '-', config=probe)
        one, _ = render(key+'-single', '-', '/render/shading/multiple_scattering=false', config=probe)
        ref = white_single(mu, r)
        assert abs(one[center]-ref) < .004, (r, mu, one[center], ref)
        assert max(abs(x-1) for x in full[center:center+3]) < .001, (r, mu, full[center])
        rows.append(dict(roughness=r, cosine=mu, integral=ref, single=one[center], multiple=full[center]))
results['white_furnace'] = rows
# At alpha=1, G2 simplifies. E(mu)=1-mu*log(1+1/mu).
# Integrate 2*mu*E(mu) analytically to obtain 4*(1-log(2))/3.
e_avg = 4*(1-math.log(2))/3
assert abs(rows[6]['single']-(1-math.log(2))) < .001
metallic['base_color'] = [1,.5,.02]
probe['camera']['yaw'] = 0
tinted, _ = render('furnace-color', '-', config=probe)
single, _ = render('furnace-color-single', '-', '/render/shading/multiple_scattering=false', config=probe)
for i, f0 in enumerate(metallic['base_color']):
    fav = f0+(1-f0)/21
    expected = math.log(2)*fav**2*e_avg/(1-fav*(1-e_avg))
    assert abs(tinted[center+i]-single[center+i]-expected) < .001
results['furnace_color'] = list(tinted[center:center+3])
# Verify the separate, reciprocal direct-light lobe after removing the cosine factor.
metallic['base_color'] = [1]*3
probe['render']['channel'] = 'direct'
direct = []
for view, light in [(.5, .8), (.8, .5)]:
    probe['camera']['yaw'] = math.acos(view)
    probe['lighting']['sun'] = [-math.sqrt(1-light*light),0,light]
    full, _ = render(f'direct-{view}', '-', config=probe)
    one, _ = render(f'direct-single-{view}', '-', '/render/shading/multiple_scattering=false', config=probe)
    brdf = (full[center]-one[center])/light
    predicted = view*math.log1p(1/view)*light*math.log1p(1/light)/(math.pi*(1-e_avg))
    assert abs(brdf-predicted) < .002, (brdf,predicted)
    direct.append(brdf)
results['reciprocal_brdf'] = direct
assert abs(direct[0]-direct[1]) < .001

# Check linear edge coverage and channel invariance on a plain, front-facing card.
probe['camera']['yaw'] = 0
probe['lighting'].update(sun=[0,0,1], background=[.9]*3)
probe['geometry']['blocks'][0]['half_size'] = [.23, .23, .05]
probe['render'].update(channel='beauty', shading=call('inspect','ink')['scene']['render']['shading'])
probe['render']['shading'].update(hatch=0, ink_width=1)
outlined, _ = render('outline', '-', config=probe)
plain, _ = render('no-outline', '-', '/render/shading/ink_width=0', config=probe)
wide, _ = render('wide-outline', '-', '/render/shading/ink_width=3', config=probe)
def darkened(a):
    return sum(x-y>.2 for x, y in zip(plain[::3], a[::3]))
results['contour_pixels'] = [darkened(outlined), darkened(wide)]
assert 120 < darkened(outlined) < darkened(wide) < 1500
assert plain[center] == outlined[center] and plain[0] == wide[0]
# At x=-0.5, the three-step ramp selects the cold endpoint. Gooch
# still retains its signed-cosine gradient on the same backlit surface.
probe['lighting']['sun'] = [math.sqrt(.75),0,-.5]
style = probe['render']['shading']
style['ink_width'] = 0
cel, _ = render('cel-backlit', '-', config=probe)
gooch, _ = render('gooch-backlit', '-', '/render/shading/tone="gooch"', config=probe)
weight = (.25-.13)/(.82-.13)
weight = weight*weight*(3-2*weight)
for i, low in enumerate((.22,.25,.34)):
    assert abs(cel[center+i]-(low+style['cool'][i])) < .001
    cold, hot = style['cool'][i]+.26, style['warm'][i]+.72
    assert abs(gooch[center+i]-(cold+weight*(hot-cold))) < .001
results['backlit_card'] = dict(cel=list(cel[center:center+3]), gooch=list(gooch[center:center+3]))

# Co-translate the card and camera and change the shadow target by the
# same amount. Hatching should keep its phase in object space.
probe['lighting']['sun'] = [0,0,-1]
probe['render']['shading'].update(hatch=1, hatch_scale=8, ink_width=0)
a, _ = render('hatch-origin', '-', config=probe)
b, _ = render('hatch-plain', '-', '/render/shading/hatch=0', config=probe)
probe['camera']['target'][0] = .317
probe['geometry']['blocks'][0]['center'][0] = .317
c, _ = render('hatch-moved', '-', config=probe)
results['hatch_translation'] = dict(contrast=delta(a,b), drift=delta(a,c))
assert delta(a,b) > .002 and delta(a,c) < .0002, results['hatch_translation']

size = ['/render/width=480', '/render/height=300']
for channel in ['normal','direct']:
    a,_ = render('guide-'+channel,'ink',*size, f'/render/channel="{channel}"')
    b,_ = render('standard-'+channel,'ink',*size, f'/render/channel="{channel}"',
                 '/render/shading={"model":"standard"}')
    assert delta(a,b) < .00001
# Independently integrate the FON single lobe over incoming solid angle,
# then over outgoing cosine. No analytic loss or mean from the shader.
def eon_reference(rough, view, light, azimuth, rho, steps=96):
    c = 1 / (1 + rough*(.5-2/(3*math.pi)))
    samples = [(i+.5)/steps for i in range(steps)]
    cos_phi = [math.cos(math.tau*i/steps) for i in range(steps)]

    def single(mu, nu, angle):
        s = math.sqrt((1-mu*mu)*(1-nu*nu))*angle
        return c*(1+rough*s/(max(mu, nu) if s > 0 else 1))

    def integral(mu):
        return 2*sum(nu*single(mu, nu, p) for nu in samples for p in cos_phi)/steps**2

    if not rough:
        return rho, rho
    avg = 2*sum(mu*integral(mu) for mu in samples)/steps
    eo, ei = integral(view), integral(light)
    multi = [x*x*avg/(1-x*(1-avg)) for x in rho]
    direct = [x*single(view, light, azimuth)+m*(1-eo)*(1-ei)/(1-avg)
              for x, m in zip(rho, multi)]
    return direct, [x*eo+m*(1-eo) for x, m in zip(rho, multi)]


def card(key, *edits):
    image, _ = render(key, '-', *edits, config=probe)
    return list(image[center:center+3])


# One white channel, two pigments. Subtract a black card to remove GGX.
probe['render'].update(shading=dict(model='standard'), channel='direct', finishes=True)
coat_test = dict(name='probe', ior=1., diffuse_roughness=0.)
probe['finishes'] = [coat_test]
pigment = [1., .45, .11]
metallic.update(metallic=0, base_color=pigment, finish=0, roughness=.75)
black = '/geometry/blocks/0/material/base_color=[0,0,0]'
rows = []
for r, mu, nl, sign in [(0, 1., 1., 1), (.25, .6, .8, -1), (.75, .3, .5, 1),
                        (1., 1., .7, 1), (1., .8, .5, -1), (1., .5, .8, -1), (1., .2, .2, 1)]:
    coat_test['diffuse_roughness'] = r
    probe['camera']['yaw'] = math.acos(mu)
    probe['lighting']['sun'] = [sign*math.sqrt(1-nl*nl), 0, nl]
    key = 'eon-'+str(len(rows))
    light_card, dark = card(key), card(key+'-black', black)
    furnace = card(key+'-white', '/render/channel="diffuse_furnace"')
    lh = math.sqrt(.5*(1+nl*mu+sign*math.sqrt((1-mu*mu)*(1-nl*nl))))
    actual = [(x-y)*math.pi/(nl*(1-(1-lh)**5)*power)
              for x, y, power in zip(light_card, dark, [1., .92, .83])]
    ref, integral = eon_reference(r, mu, nl, sign, pigment)
    direct_error = max(abs(x-y) for x, y in zip(ref, actual))
    white_error = max(abs(x-y) for x, y in zip(integral, furnace))
    # Dividing a half-float pixel by cos(theta) amplifies quantization at grazing angles.
    assert all(math.isclose(x, y, rel_tol=.0015, abs_tol=.001) for x, y in zip(ref, actual)), (ref,actual)
    assert white_error < .001 and abs(furnace[0]-1) < .001, (
        r, mu, nl, actual, ref, furnace, integral)
    rows.append(dict(roughness=r, view=mu, light=nl, azimuth_cosine=sign,
                     pi_brdf=actual, reference=ref, furnace=furnace, integral=integral,
                     direct_error=direct_error, furnace_error=white_error))
results['eon'] = rows
assert abs(rows[4]['pi_brdf'][0]-rows[5]['pi_brdf'][0]) < .002

# The interface remains when thickness goes to zero. A black substrate
# isolates it, so the ratio of the remaining signals measures absorption.
coat_test.update(coat=1., coat_roughness=.49, diffuse_roughness=0.,
                 varnish=dict(thickness_um=125, absorption_per_mm=[6., 3., 1.]))
rows = []
for mu, nl in [(1., 1.), (.35, .7)]:
    probe['camera']['yaw'] = math.acos(mu)
    probe['lighting']['sun'] = [math.sqrt(1-nl*nl), 0, nl]
    key = 'coat-'+str(len(rows))
    clear = '/finishes/0/varnish/thickness_um=0'
    surface = card(key+'-surface', black)
    no_depth = card(key+'-clear', clear)
    full = card(key+'-absorbing')
    half = card(key+'-partial', '/finishes/0/coat=0.5')
    bare = card(key+'-bare', '/finishes/0/coat=0')
    old = card(key+'-base', '/finishes/0/coat=0', '/finishes/0/varnish=null')
    assert max(abs(x-y) for x, y in zip(bare, old)) < .0001
    assert max(abs(x-(y+z)/2) for x,y,z in zip(half, bare, full)) < .001
    assert max(abs(x-y) for x, y in zip(surface, card(key+'-interface', black, clear))) < .0001
    if mu == 1:
        assert min(surface) > .01 and max(card(key+'-zero', black, '/finishes/0/coat=0')) < .0001
    ratio = [(a-t)/(b-t) for a,b,t in zip(full,no_depth,surface)]
    length = .125*sum(1/math.sqrt(1-(1-x*x)/2.25) for x in (mu, nl))
    ref = [math.exp(-s*length) for s in [6., 3., 1.]]
    assert max(abs(x-y) for x,y in zip(ratio,ref)) < .004, (ratio,ref)
    rows.append(dict(view=mu, light=nl, bare=bare, clear=no_depth, partial=half,
                     absorbing=full, interface=surface, ratio=ratio, reference=ref))
results['varnish'] = rows
size = ['/render/width=480', '/render/height=300']
for channel, varies, fixed in [('normal', 'base_rotation', 'rotation'),
                               ('coat_normal', 'rotation', 'base_rotation'),
                               ('coverage', 'map_strength', 'thickness_um'),
                               ('thickness', 'thickness_um', 'rotation')]:
    options = [*size, f'/render/channel="{channel}"']
    signal, _ = render('layer-'+channel, 'patina', *options)
    changes = []
    for param in (varies, fixed):
        setting = 2.5 if 'rotation' in param else 0
        image, _ = render('layer-'+channel+'-'+param, 'patina', *options,
                          f'/finishes/0/varnish/{param}={setting}')
        changes.append(delta(signal, image))
    assert changes[0] > 1e-5 and changes[1] < 1e-6, (channel, changes)
    results['layer_'+channel] = dict(zip((varies, fixed), changes))

# Matched A/B with fixed IOR, exposure, GGX roughness and camera.
for scene, controls in manifest['presets'].items():
    base, _ = render(scene+'-matched', scene, *size)
    for item in controls:
        key = item['id']
        image, _ = render(scene+'-'+key, scene, *size, preset=key)
        error = delta(base, image)
        results[scene]['preset_'+key] = error
        if key in ('blue', 'eon', 'steps', 'portrait'):
            assert error < 1e-6
        else:
            assert error > .0001, (scene,key,error)

doc = json.dumps(results, indent=2)
(folder/'checks.json').write_text(doc+'\n')
print(doc)
