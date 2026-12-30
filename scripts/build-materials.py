"""Original parametric fixtures. Rebuilds only the four meshes and five scene files."""
import json
from math import cos, sin, pi, tau, sqrt, exp, dist
from procedural import ROOT, palette, grid, lathe, mesh, floor, sub, unit, cross


def scene(key, title, desc, finishes, target, yaw, pitch, distance, sun, power, ev,
          ground=None, model=None, spheres=()):
    if model is None:
        mesh(key)
    doc = dict(version=1, id=key, title=title, description=desc, physics=False,
               model=(model or key)+'.glb', finishes=finishes,
               camera=dict(target=target, yaw=yaw, pitch=pitch, distance=distance, fov_y_degrees=33),
               lighting=dict(sun=sun, intensity=power, background=[.0006, .0008, .0012], shadow_extent=3.8),
               render=dict(path='forward', channel='beauty', finishes=True, width=960, height=600,
                           exposure=ev, samples=128, smooth=True),
               geometry=dict(spheres=spheres, blocks=[ground or floor([.026, .033, .05])]))
    (ROOT / (key+'.json')).write_text(json.dumps(doc, indent=2, ensure_ascii=False)+'\n')


# A suspended torus knot, over a machined plinth.
palette['titanium'] = ([.49, .5, .53], .195, .88)


def knot(t):
    r = 1.06+.39*cos(3*t)
    return r*sin(2*t), 1.84+r*cos(2*t), .54*sin(3*t)


def tube(u, v):
    t = tau*v
    p = knot(t)
    tangent = unit(sub(knot(t+.0001), knot(t-.0001)))
    f = unit(cross(tangent, (0, 0, 1)))
    g = cross(tangent, f)
    return [p[i]+.325*(cos(tau*u)*f[i]+sin(tau*u)*g[i]) for i in range(3)]


grid('titanium', 64, 360, tube, (1, 9))
lathe('obsidian', 0, 0, [(1.4, 0), (1.4, .05), (1.32, .14), (1.32, .21), (1.28, .25), (0, .25)])
lathe('gold', 0, 0, [(1.33, .14), (1.33, .17)])
scene('film', '虹彩钛结', '旋转看弯曲表面上的干涉色。改变纳米膜厚，让同一条高光经过不同色相。',
      [dict(name='titanium', iridescence=1, film_nm=420, film_ior=1.7)],
      [0, 1.73, 0], .34, .265, 8.12, [-.7, 1, .67], 4.5, -.56)


# A hanging fabric triptych. Alternating thread directions follow the authored UVs.
palette.update(wine=([.29, .009, .03], .56, 0), lagoon=([.009, .088, .107], .38, .1),
               marigold=([.74, .297, .032], .36, .18))
swatches = [
    dict(name='wine', sheen=[1, .28, .37], sheen_roughness=.63, weave=.28, threads=56),
    dict(name='marigold', sheen=[1, .65, .23], sheen_roughness=.35,
         anisotropy=.78, rotation=1.57, weave=.64, threads=51),
    dict(name='lagoon', sheen=[.14, .7, .92], sheen_roughness=.55,
         anisotropy=.45, rotation=0, weave=.92, threads=47),
]
for j, sample in enumerate(swatches):
    def drape(u, v):
        a = tau*(u*2.7+.10*sin(4*v+j)+.105*cos(5*u+2.2*v+j))
        z = .21*cos(a)+.069*cos(2*a+.48)+.13*sin(4*v+j)+.42*(1-v)**5
        x = (u-.5)*(1.69+.29*(1-v))+(j-1)*1.62+.1*sin(4*v+.3*j)
        y = .09+3.2*v+.08*cos(a+.18)+.11*cos(5*u+3*j)
        return x, y, z + .39*j
    grid(sample['name'], 144, 64, drape, (1, 1.8))
    for edge in [.035, .053]:
        grid('gold', 144, 2, lambda u, v: [x+d for x, d in zip(drape(u, edge+.004*v), (0, 0, .004))])

scene('velvet', '绒面与织锦', '酒红绒面、金色缎面、青色平纹。靠近观察经纬交替，转动高光比较布面方向。',
      swatches, [0, 1.62, .2], .11, .095, 7.4, [-1, .56, .42], 4.6, -.63)


# Three cast wax forms. Deep spiral flutes break up the terminator.
palette.update(rose=([.81, .18, .083], .34, 0), porcelain=([.89, .68, .41], .33, 0),
               jade=([.063, .46, .335], .32, 0))
profiles = []
for j, (name, x, z, w, height, count, rgb) in enumerate([
        ('rose', -1.38, .17, .67, 1.77, 19, [59, 14, 6]),
        ('porcelain', 0, -.44, .83, 2.7, 24, [56, 28, 12]),
        ('jade', 1.38, .38, .62, 1.34, 18, [13, 49, 29])]):
    def vessel(u, v):
        a = tau*u
        t = a*count+(v-.5)*(9-3*j)
        body = sin(pi*(.065+.91*v))**2
        r = (.345+.69*body+.064*cos(2*t)*body+.113*sin(t)*body+.07*cos(3*pi*v))*w
        return x+r*cos(a), .076+v*height, z-r*sin(a)
    grid(name, count*10, 68, vessel)
    for v in [0, 1]:
        r = dist(vessel(0, v), (x, .076+height*v, z))
        y = .076+height*v
        if v:
            lathe(name, x, z, [(r*1.01, y-.03), (r*1.01, y), (r*.86, y+.035),
                               (r*.73, y+.035), (r*.63, y-.018), (r*.55, y-.38), (0, y-.38)])
        else:
            lathe('gold', x, z, [(r*1.06, 0), (r*1.06, .076), (r*.99, .098), (0, .098)])
    profiles.append(dict(name=name, subsurface=1, diffusion_mm=rgb, ior=1.42))
scene('wax', '彩蜡浮雕', '观察侧光下凹槽的明暗交界。关掉扩散后比较红、绿光的传播范围和镜面高光。',
      profiles, [0, 1.33, 0], .07, .34, 5.98, [-1, .48, -.08], 6.1, -.62,
      floor([.092, .062, .053]))

scene('mirror', '镜中相机', '从斜上方看镜面里的机底、镜筒与球。倒影来自同一帧的镜像视图。',
      [dict(name='polished', mirror=.91)], [0, .48, .2], -.51, .225, 7.94, [-.81, 1.2, .8],
      4.3, -.55, floor([.09, .108, .14], top=.175, finish=0), 'camera',
      [dict(center=[x, r+.175, z], radius=r, material=dict(base_color=c, roughness=.24, metallic=m))
       for x, r, z, c, m in [(-2.18, .39, .07, [.73, .074, .035], .27), (1.82, .52, 1.1, [.04, .39, .44], .73)]])

# XD streamliner, a retro concept racer. Longitudinal loft with a glass canopy.
palette.update(candy=([.48, .013, .012], .29, .52), tyre=([.012, .014, .018], .68, 0),
               glass=([.012, .024, .036], .115, .75), white=([.88, .81, .64], .25, .23),
               graphite=([.068, .076, .083], .32, .68))


def signed(x, power):
    return (1 if x >= 0 else -1) * abs(x)**power


def body(u, v):
    a = tau*u
    t = v*2-1
    envelope = max(0.000001, 1-t**6)**.38
    x = 2.46*t
    wheel = exp(-((abs(x)-1.45)/.56)**2)
    width = envelope*(.90+.115*wheel)
    z = signed(sin(a), .73)*width
    roof = .365+.117*wheel*(.5+.5*abs(sin(a)))+.086*t
    return x, .614+.10*t+envelope*roof*signed(cos(a), .69), z


grid('candy', 136, 160, body, (1, 1.44))
for side in [-1, 1]:
    def stripe(u, v):
        val = (.025+u*.093)*side
        x, y, z = body(val/tau, v)
        return x, y+.005, z
    grid('white', 4, 130, stripe)

# Windshield surround and canopy sides.
for name, y, r in [('silver', .975, 1), ('glass', .995, .977)]:
    def roof(u, v):
        a = tau*u
        b = v*pi*.5
        h = sin(b)
        return (.22+.135*h+1.24*cos(a)*cos(b)*r,
                y+(.105 if name=="silver" else .60)*h, -.726*sin(a)*cos(b)*r*(1-.19*h))
    grid(name, 96, 32, roof)


def ellipsoid(name, center, scale, power=1):
    def shape(u, v):
        a, b = tau*u, pi*(v-.5)
        local = (cos(a)*cos(b), sin(b), -sin(a)*cos(b))
        return [x+r*signed(y, power) for x, r, y in zip(center, scale, local)]
    grid(name, 48, 24, shape)


def wheel_ring(name, x, side, shape, n=88):
    for (r, z), (r2, z2) in zip(shape, shape[1:]):
        def spin(u, v):
            a = tau*u
            rad = r+(r2-r)*v
            return x+side*rad*cos(a), .487+rad*sin(a), side*(z+(z2-z)*v)
        grid(name, n, 1, spin)


for side in [-1, 1]:
    for x in [-1.47, 1.47]:
        wheel_ring('tyre', x, side, [(0, .754), (.42, .754), (.486, .795), (.486, 1.004),
                                      (.47, 1.043), (.42, 1.068), (.347, 1.07), (.345, 1.015)])
        wheel_ring('silver', x, side, [(.347, 1.045), (.35, 1.076), (.32, 1.08), (.305, 1.047)])
        wheel_ring('graphite', x, side, [(.324, 1.049), (0, 1.045)])
        wheel_ring('obsidian', x, side, [(.245, 1.049), (0, 1.051)])
        for k in range(12):
            def spoke(u, v):
                a = tau*(k+.46*u+.3*v)/12
                r = .071+.25*v
                return x+side*r*cos(a), .487+r*sin(a), side*(1.063+.016*cos(pi*u)+.02*(1-v))
            grid('gold', 6, 5, spoke)
        wheel_ring('silver', x, side, [(.117, 1.058), (.102, 1.096), (.071, 1.106)], 36)
        wheel_ring('candy', x, side, [(.076, 1.103), (.067, 1.112), (0, 1.115)], 36)
    ellipsoid('silver', (-2.097, .716, side*.591), (.184, .126, .163))
    ellipsoid('white', (-2.133, .745, side*.591), (.166, .104, .139))
    ellipsoid('candy', (-.494, 1.061, side*.889), (.177, .09, .109))
    ellipsoid('silver', (-.484, 1., side*.789), (.034, .051, .137))
    ellipsoid('obsidian', (.48, .87, side*.82), (.12, .026, .032))
    ellipsoid('silver', (0, .347, side*.812), (1.315, .032, .047))
    ellipsoid('obsidian', (2.368, .746, side*.402), (.091, .089, .25), .57)
    for k in range(3):
        ellipsoid('candy', (2.437, .75, side*(.27+.12*k)), (.043, .039, .049))
ellipsoid('silver', (-2.433, .47, 0), (.082, .134, .478), .68)
ellipsoid('tyre', (-2.453, .47, 0), (.078, .113, .455), .68)
for i in range(15):
    ellipsoid('graphite', (-2.531, .466, (i-7)*.055), (.008, .086, .007))
ellipsoid('obsidian', (-2.25, .263, 0), (.277, .03, .713), .68)
scene('lacquer', '流线车漆', '旋转观察清漆长条高光和底层金属闪片。放大前翼子板，分别改变粗糙度和闪片密度。',
      [dict(name='candy', coat=1, coat_roughness=.106, flakes=.33, flake_density=320)],
      [-.19, .79, .08], -.64, .27, 6.89, [-.56, 1., .41], 5.2, -.57, floor([.058, .063, .078]))
