"""Generate the original metal chess study and bathyscaphe. No external assets."""
import json
from math import cos, sin, pi, tau
from procedural import ROOT, palette, grid, lathe, mesh, floor


def scene(key, title, desc, shading, target, camera, bg, ev, blocks=None, model=None, sun=(-.64,1.,.48)):
    if not model:
        mesh(key, 'XD / build-shading.py')
    yaw, pitch, distance = camera
    doc = dict(version=1, id=key, title=title, description=desc, physics=False,
               model=(model or key)+'.glb',
               camera=dict(target=target, yaw=yaw, pitch=pitch, distance=distance, fov_y_degrees=32),
               lighting=dict(sun=sun, intensity=4.55, background=bg, shadow_extent=4.2),
               render=dict(path='forward', channel='beauty', width=960, height=600, shading=shading,
                           exposure=ev, samples=128, smooth=True),
               geometry=dict(spheres=[], blocks=blocks or []))
    (ROOT / (key+'.json')).write_text(json.dumps(doc, indent=2, ensure_ascii=False)+'\n')


def ellipsoid(name, center, size, segments=32, angle=0):
    def point(u, v):
        a, b = tau*u, pi*(.99998*v-.49999)
        x, y, z = size[0]*cos(b)*cos(a), size[1]*sin(b), -size[2]*cos(b)*sin(a)
        return center[0]+x*cos(angle)-y*sin(angle), center[1]+y*cos(angle)+x*sin(angle), center[2]+z
    grid(name, segments, segments//2, point)


# Two ranks with the same roughness sequence. Front copper, back ideal white.
for row, (color, scale, z) in enumerate([([1., 1., 1.], 1.1, -.62), ([.99, .44, .22], .76, .57)]):
    for column, roughness in enumerate([.16, .4, .6, .8, 1.]):
        x = (column - 2 + .27*(row-.5)*2)*.91
        name = f'rank_{row}_{column}'
        palette[name] = color, roughness, 1
        profile = [(.001, 0), (.285, 0), (.31, .02), (.318, .044), (.318, .10), (.308, .114),
                   (.281, .12), (.281, .132), (.29, .138), (.29, .156), (.28, .18), (.25, .2)]
        grid(name, 48, 22, lambda u,v: (
            x+scale*(.105+.145*(1-v)**3)*cos(tau*u), scale*(.2+.53*v),
            z-scale*(.105+.145*(1-v)**3)*sin(tau*u)))
        lathe(name, x, z, [(r*scale, y*scale) for r, y in profile], 48)
        profile = [(.105,.73)]
        profile += [(.12, .745), (.158, .75), (.168, .768), (.17, .791), (.162, .81),
                    (.105, .825), (.09, .84), (.09, .88)]
        lathe(name, x, z, [(r*scale, y*scale) for r, y in profile], 48)
        ellipsoid(name, [x, 1.034*scale, z], [.208*scale]*3, 48)
board = [floor([.009,.015,.022], -.11)]
for x in range(-5,6):
    for z in range(-3, 3):
        c = [.021, .035, .054] if (x+z)%2 else [.056,.083,.121]
        board.append(dict(center=[.91*x,-.05,.91*(z+.5)], half_size=[.452,.05,.452],
                          material=dict(base_color=c, roughness=.45, metallic=.2)))
scene('alloy', '白炉棋局', '两排棋子从左到右逐渐粗糙。开启白炉再切换多次散射，比较后排白金属和前排铜色的明暗。',
      dict(model='ggx', multiple_scattering=True, furnace=False), [.13, .57, 0], [.09, .42, 6.25],
      [.03, .03, .03], -.83, board)

# Body of revolution along X or Z.
def drum(name, axis, center, profile, segments=40):
    for (s, r), (t, q) in zip(profile, profile[1:]):
        def point(u, v):
            a, b = s+(t-s)*v, r+(q-r)*v
            h, k = b*cos(tau*u), b*sin(tau*u)
            x, y, z = center
            if axis == 'x':
                return x+a, y+h, z+k
            return x+h, y+k, z+a
        grid(name, segments, 1, point)


palette.update(
    saffron=([.95, .265, .013], .49, .37), ivory=([.91, .829, .61], .52, .1),
    rim=([.046, .079, .108], .63, .6), brass=([.91, .42, .035], .29, .85),
    enamel=([.72, .041, .012], .38, .45), sea=([.013, .245, .32], .34, .75),
    glass=([.004, .049, .112], .21, .79), sky=([.55, .89, .94], .44, .14))
ellipsoid('saffron', [0, 0, 0], [1.65, .79, .83], 80)
# Nose lamp and tail drive.
drum('rim', 'x', [0, 0, 0], [(-1.79, .001), (-1.79, .34), (-1.73, .387), (-1.37, .387)])
drum('brass', 'x', [0, 0, 0], [(-1.795, .27), (-1.815, .284), (-1.815, .336), (-1.76, .35)])
ellipsoid('sky', [-1.77, 0, 0], [.13, .295, .295])
drum('rim', 'x', [0, 0, 0], [(1.34, .37), (1.83, .21), (1.88, .14), (2.26, .1), (2.32, .002)])
for a in [0, 2*pi/3, 4*pi/3]:
    grid('brass', 24, 14, lambda u, v: (
        2.12+.048*cos(u*tau)*sin(pi*v),
        (.31+.33*cos(pi*v))*cos(a)+.134*sin(u*tau)*sin(pi*v)*sin(a),
        (.31+.33*cos(pi*v))*sin(a)-.134*sin(u*tau)*sin(pi*v)*cos(a)))
for side in (-1, 1):
    ellipsoid('enamel', [1.45, side*.46, 0], [.49, .173, .077], 28, side*.95)
    ellipsoid('enamel', [1.32, -.11, side*.56], [.5, .073, .38], 28)
    # Ballast tanks, end caps, grab handles.
    ellipsoid('rim', [.02, -.61, side*.508], [1.22, .145, .16])
    for x in [-.8, .77]:
        drum('brass', 'x', [x, -.61, side*.508], [(-.064, .096), (-.064, .133), (.064, .133), (.064, .096)])
    for x in [-.73, 0., .73]:
        z = side*(.815-.161*x*x)
        def porthole(name, profile):
            drum(name, 'z', [x, .017, z], [(s*side, r) for s, r in profile])
        porthole('rim', [(-.21, .306), (.05, .306), (.091, .277), (.092, .201)])
        porthole('brass', [(.083, .263), (.115, .26), (.122, .239), (.114, .208), (.06, .199)])
        ellipsoid('glass', [x, .017, z+side*.092], [.211, .211, .093])
        ellipsoid('sea', [x+.015, -.005, z+side*.108], [.179, .167, .086])
        ellipsoid('sky', [x-.054, .076, z+side*.183], [.068, .026, .012], 16, .64)
        for j in range(8):
            a = tau*j/8
            ellipsoid('ivory', [x+.285*cos(a), .017+.285*sin(a), z+side*.087], [.016]*3, 8)
# Conning tower and raised scope.
lathe('rim', -.25, 0, [(.44, .605), (.44, .797), (.407, .84), (.05, .84)], 48)
lathe('enamel', -.25, 0, [(.358, .781), (.346, 1.025), (.31, 1.072), (.005, 1.072)], 48)
lathe('ivory', -.25, 0, [(.367, .865), (.361, .94)], 48)
lathe('rim', -.25, 0, [(.13, 1.04), (.13, 1.16), (.087, 1.17), (.087, 1.53)])
ellipsoid('rim', [-.25, 1.53, 0], [.087]*3)
drum('rim', 'x', [-.25, 1.53, 0], [(-.38,.146), (-.23,.146), (-.183,.087), (0,.087)])
drum('brass', 'x', [-.25, 1.53, 0], [(-.419,.005),(-.419,.149),(-.34,.149)])
ellipsoid('sea', [-.68, 1.53, 0], [.035,.12,.12])
lathe('rim', .54, .01, [(.08,.69),(.08,.85),(.018,.91),(.018,1.34)], 16)
ellipsoid('enamel', [.54, 1.34, .01], [.07]*3, 16)
# Scattered bubbles and distant school of small fish.
for x,y,z,r in [(-2.26,.53,.13,.091), (-2.16,.83,.06,.136),(-1.88,1.17,.1,.064),
                (-2.23,1.42,.07,.14), (2.31,.92,-.08,.126),(2.68,1.18,.05,.065)]:
    ellipsoid('sky', [x,y,z], [r]*3, 20)
for x,y,z,r in [(1.98,1.06,-.64,.12), (1.51,1.27,-.77,.18), (1.4,.94,-.72,.095),
                (-1.78,-.72,.25,.165),(-2.16,-.45,.38,.105)]:
    ellipsoid('sea', [x,y,z], [r,r*.5,r*.36], 20)
    ellipsoid('rim', [x-r*.48,y+r*.07,z+r*.31], [r*.11]*3, 8)
    for j in (-1,1):
        ellipsoid('enamel', [x+r*1.02,y+j*r*.19,z], [r*.46,r*.16,r*.09], 12, j*.74)
style = dict(model='illustration', tone='cel', bands=3, ink_width=1.25, hatch=.59, hatch_scale=24,
             cool=[.005,.013,.043], warm=[.067,.036,.001], ink=[.003,.006,.017])
scene('ink','深海小艇','切换色阶和冷暖，检查舷窗、尾桨与鱼群的细线。拖动镜头，观察交叉排线随艇身旋转。',
      style, [0,.31,0], [-.44,.2,6.48], [.37,.765,.81], -.28)
style.update(tone='gooch', hatch=.59, hatch_scale=32, cool=[.005,.048,.174],
             warm=[.26,.147,.024], ink_width=.98)
scene('draft','冷暖制图','用冷暖色读出暗部结构。将轮廓和排线分别调至零，检查镜组与拨盘的几何边界。',
      style, [0,1.18,.16], [-.54,.4,6.22], [.89,.817,.676], .06, model='camera', sun=[1.3, .84, .1])
