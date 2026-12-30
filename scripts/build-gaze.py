"""Build the original macro eye. All geometry below is in mm until GLB export."""
from math import atan2, cos, exp, floor, hypot, log1p, pi, sin, sqrt, tau
from random import Random
import json
import struct
import zlib
from procedural import ROOT, cross, sub, unit

rng = Random(7729)
palette = {
    'eyelids': ([1, 1, 1], .54),
    'sclera': ([1, 1, 1], .24),
    'iris': ([1, 1, 1], .135),
    'rim': ([.45, .16, .12], .35),
    'tear': ([.29, .095, .075], .24),
    'socket': ([.19, .058, .046], .44),
    'lashes': ([.048, .021, .009], .28),
}
parts = {name: ([], []) for name in palette}
table = [rng.uniform(-1, 1) for i in range(65536)]


def sat(x):
    return max(0., min(1., x))


def bell(x):
    return exp(-x*x)


def mix(a, b, t):
    return a + (b-a)*t


def noise(x, y):
    i, j = floor(x), floor(y)
    a, b = x-i, y-j
    a, b = a*a*(3-2*a), b*b*(3-2*b)
    k = (i + 257*j) & 65535
    return mix(mix(table[k], table[(k+1) & 65535], a),
               mix(table[(k+257) & 65535], table[(k+258) & 65535], a), b)


def lid_line(x, sign):
    t = max(-1., min(1., x/13.25))
    width = max(0, 1-t*t)**.80
    return 1.04*t-.46+sign*width*(4.87-.35*sign-.48*t*sign+.15*sin(3.5*t+.14))


def globe(r):
    if r <= 5.8:
        return sqrt(7.7**2-r*r)-7.7
    # Scaled temporal corners meet the eyelid slit without an open seam.
    return sqrt(7.7**2-5.8**2)-7.7+sqrt(16.2**2-min(15.8, r)**2)-sqrt(16.2**2-5.8**2)


def brow_height(x):
    return 11.1+1.35*sin(.153*x+.17)-.0085*x*x


def crease(x):
    return 3.25+.64*bell(x/9)+.15*sin(.45*x)


def skin(x, sign, d):
    edge = lid_line(x, sign)
    y = edge+d*sign
    orbit = sat((13.25-abs(x))/4.2)
    orbit = orbit*orbit*(3-2*orbit)
    bridge = 4.4*bell((x+23)/5.8)
    outer = -4.3-.007*x*x+bridge
    r = hypot(x, edge)
    # Round the orbit smoothly into the temple, avoiding a vertical seam.
    rounded = r-1.1*log1p(exp((r-12.85)/1.1))
    inset = globe(5.8)+sqrt(16.2**2-rounded**2)-sqrt(16.2**2-5.8**2)
    socket_depth = exp(-(x/15.35)**8)
    start = mix(outer, max(inset+.79, globe(rounded)+.61), socket_depth)
    z = outer + (start-outer)*bell(d/6.7)
    z += orbit*(1-exp(-d/.44))*exp(-d/4.4)*(1.08 if sign > 0 else .58)
    if sign > 0:
        z -= .48*orbit*bell((d-crease(x))/.42)
        z += 2.2*bell((y-brow_height(x)+.7)/4.8)*bell(x/19)*(1-bell(d/3))
    else:
        z -= .072*orbit*bell((d-1.45-.18*sin(.5*x))/.25)
        z -= .046*orbit*bell((d-.78-.13*sin(.77*x))/.15)
        z -= .12*orbit*bell((d-2.68-.42*sin(.34*x))/.64)
        z += 1.5*bell((y+12)/6.8)*bell((x-9)/11)*(1-bell(d/3))
    # Short lateral folds get shallower towards the temple.
    z -= .13*bell((x-14.5)/4.8)*bell((y+.5+.32*(x-14.5))/.32)
    z -= .06*bell((x-14)/5)*bell((y-.35+.19*(x-14))/.19)
    return x, y, z


def patch(name, nu, nv, position, mapping, reverse=False):
    verts, faces = parts[name]
    dx = 1e-5
    for j in range(nv+1):
        v = j/nv
        for i in range(nu+1):
            u = i/nu
            p = position(u, v)
            tangent = sub(position(u+dx, v), position(u-dx, v))
            side = sub(position(u, v+dx), position(u, v-dx))
            n = unit(cross(side, tangent) if reverse else cross(tangent, side))
            k = len(verts)
            verts.append((*p, *n, *mapping(u, v, p)))
            if i and j:
                a, b, c = k-nu-2, k-nu-1, k-1
                if reverse:
                    b, c = c, b
                faces.extend((a, b, k, a, k, c))


def eye():
    # Concentric strip vertices are shared across the angular seam and centre.
    for name, start, stop, count in [('iris', 0, 5.8, 36), ('sclera', 5.8, 15.55, 28)]:
        verts, faces = parts[name]
        segments = 112
        for j in range(count+1):
            r = mix(start, stop, j/count)
            rad = 7.7 if name == 'iris' else 16.2
            for i in range(1 if r == 0 else segments):
                a = tau*i/segments
                x, y = r*cos(a), r*sin(a)
                n = (x/rad, y/rad, sqrt(1-(r/rad)**2))
                if name == 'iris':
                    t = unit(sub((1, 0, 0), [n[0]*v for v in n]))
                    uv = (.5+x/12, .5+y/12, *t, 1)
                else:
                    uv = (.5+x/32, .5+y/18)
                k = len(verts)
                verts.append((x, y, globe(r), *n, *uv))
                if j:
                    future = k+1 if i+1 < segments else k-i
                    if name == 'iris' and j == 1:
                        faces.extend((0, k, future))
                    else:
                        faces.extend((k-segments, k, future, k-segments, future, future-segments))


def eyelids():
    for sign in (1, -1):
        patch('eyelids', 168, 50,
              lambda u, v: skin((u-.5)*56, sign, 20*(.25*v+.75*v*v)),
              lambda u, v, p: (u, .5+sign*.5*(.25*v+.75*v*v)), sign < 0)

        def socket(u, v):
            x = 26.5*(u-.5)
            _, y, z = skin(x, sign, 0)
            return x*(1-.24*v), y-.3*sign*sin(pi*u)*v, z-.04-10*v

        patch('socket', 108, 6, socket, lambda u, v, p: (u, v), sign > 0)
        for name, width in [('rim', .33), ('tear', .106)]:
            def margin(u, v):
                x = 26.5*(u-.5)
                _, y, z = skin(x, sign, 0)
                a = v*pi
                strength = sin(pi*u)**2
                inset = (width*sin(a)+(.27 if name == 'tear' else 0))*strength
                return x, y-sign*inset, z+strength*(.36*cos(a)-.32)
            patch(name, 108, 8, margin, lambda u, v, p: (u, v), sign > 0)

    def corner(u, v):
        a, b = tau*u, (v-.5)*pi
        x, y = -12.44+1.58*cos(a)*cos(b), -1.23+.91*sin(b)+.05*cos(a)
        y += .12*sin(3*a)*cos(b)**2
        _, _, z = skin(x, -1, 0)
        return x, y, z-1.11-.56*sin(a)*cos(b)-.18*sin(5*b)*cos(b)
    patch('tear', 36, 14, corner, lambda u, v, p: (u, v))


def strand(path, segments, radius):
    verts, faces = parts['lashes']
    # Triangular cross sections, with an explicit root-to-tip direction.
    for j in range(segments+1):
        u = j/segments
        p = path(u)
        tangent = unit(sub(path(u+.0001), path(u-.0001)))
        side = unit(cross(tangent, (0, 0, 1)))
        up = cross(tangent, side)
        r = radius*(1-.96*u**2.2)
        for i in range(3):
            a = tau*i/3
            n = [cos(a)*x+sin(a)*y for x, y in zip(side, up)]
            pos = [x+r*y for x, y in zip(p, n)]
            k = len(verts)
            verts.append((*pos, *n, u, i/3, *tangent, -1))
            if j:
                b = k+1 if i < 2 else k-2
                faces.extend((k-3, b-3, b, k-3, b, k))


def groom():
    rand = rng.uniform
    for sign, clusters in [(1, 47), (-1, 33)]:
        for group in range(clusters):
            x0 = -10.5+22.5*(group+rand(.1, .9))/clusters
            fan = .64*x0/12+.31+rand(-.18, .13)
            for k in range(rng.randrange(2, 6 if sign > 0 else 4)):
                x = x0+rand(-.44, .44)
                _, y, z = skin(x, sign, rand(.065, .28))
                length = (5.53 if sign > 0 else 2.5)*rand(.41, 1.04)*(.54+.46*bell((x-4)/9))
                dx = length*(fan+rand(-.22, .22))+(x0-x)*.79
                curl = rand(.48, 1.11) if sign > 0 else rand(.68, 1.04)
                bend = rand(-.13, .14) if sign > 0 else rand(.24, .51)

                def point(u):
                    arc = u*(bend+curl*u*.72)
                    return (x+dx*(.3*u+.7*u*u), y+sign*length*arc,
                            z-.02+length*u*(1.56-.78*u))
                strand(point, 10, rand(.033, .065) if sign > 0 else rand(.022, .038))

    for k in range(590):
        x = rand(-17.6, 17)+rng.gauss(0, .84)
        shape = .66+.48*bell((x+3)/17)
        y = brow_height(x)+max(-1.87, min(2.08, rng.gauss(0, .88)))*shape
        slope = rand(.35, 1.55)*bell((x+15)/6)
        dx = rand(1.9, 4.9)*(1-.41*slope)
        delta = rand(-.62, .49)+1.8*slope
        lift = rand(.16, .44)

        def point(u):
            a = x+dx*u
            b = y+delta*u+brow_height(a)-brow_height(x)+.32*sin(pi*u)
            z = skin(a, 1, b-lid_line(a, 1))[2]
            return a, b, z-.06+lift*sin(u*2.9)
        strand(point, 5, rand(.028, .055))


def iris(x, y):
    r, a = hypot(x, y), atan2(y, x)
    if r < 1.8:
        return 3, 5, 6
    if r > 5.8:
        return 9, 14, 18
    # A wrinkled collarette and branching radial strands with a fixed limbus.
    u = a+.014*noise(x*1.85, y*1.85)+.016*sin(2.2*r+6*a)+.006*noise(4*x, 4*y)
    angular = lambda f, v: noise(cos(u)*f+v, sin(u)*f+v*.28)
    ring = 2.96+.33*angular(5, 12)+.29*angular(12, 31)+.11*angular(39, 65)
    inner = sat(.21+1.24*(ring-r))
    fibres = .48*angular(69, 1.16*r)+.47*angular(98, 1.36*r)+.24*angular(171, 1.57*r)
    depths = .29*noise(6*x, 6*y)+.22*angular(25, 2.19*r)
    filaments = .6*bell(3.6*angular(51, .6*r))+.4*bell(4*angular(32, 1.37*r))
    crypt = sat(4*(angular(18, r*3)-.31))*bell((r-ring)/.57)
    ringlet = bell((r-ring)/.09)
    freckle = sat((noise(x*9, y*9)-.61)*4)
    waves = (.5+.5*sin(35*r+5*angular(5, 1.3*r)))*sat((r-4)/.9)
    value = .77+.59*fibres+.26*angular(9, .48*r)+.18*noise(x*32, y*32)+.45*depths+.31*filaments
    value += .24*ringlet-.67*crypt-.17*waves-.21*freckle
    value *= (.3+.7*sat((5.73-r)/.65))*(.52+.48*sat((r-1.8)/.24))
    amber = sat(inner*.56+.42*angular(19, 1.4*r)+.24*ringlet+.15*depths)
    value *= .67+.33*sat(.79-.19*y)
    return ((84+82*amber)*value, (120+2*amber)*value, (119-48*amber)*value)


def skin_tex(x, h):
    d, sign = abs(h), (1 if h > 0 else -1)
    y = lid_line(x, sign)+h
    # Pigment islands: distinct elongated shapes, with a soft halo and a
    # randomised centre at least three radii away from each tile edge.
    fx, fy = x*.89+y*.13, y*.98-.19*x
    ix, iy = floor(fx), floor(fy)
    at = (ix+iy*257) & 65535
    a = fx-ix-.5+.22*table[at]
    b = fy-iy-.5+.21*table[(at+1234) & 65535]
    spot = bell(a*7.8)*bell(b*11.6)*sat(2*table[(at+123) & 65535])
    spot += .44*bell(a*6.2)*bell(b*8.5)*sat(2*table[(at+123) & 65535])
    orbit = sat((14-abs(x))/4)
    darkness = .39*exp(-d/.6)+.12*bell((d-crease(x))/.66) if sign > 0 else .13*bell((d-1.9)/1.3)
    dark = darkness*orbit+.42*bell((y-brow_height(x))/1.57)*bell(x/19)
    grain = noise(3.2*x, 3.6*y)+.57*noise(17*x, 17*y)
    blotch = noise(.49*x, .43*y)
    red = .111*bell(d/2.4)*orbit+.046*blotch
    spot *= sat(2*(noise(x*.34, y*.44)+.14))
    value = 1-dark+.048*grain+.046*blotch-.229*spot
    return 207*value, 157*value*(1-red), 151*value*(1-red-.036*grain)


def pores(x, h):
    # Two distinct spatial scales keep the skin texture independent of light.
    def height(a, b):
        pore = noise(a*4.3, b*4.3)
        return (.6*pore+.5*noise(a*12, b*12)-1.7*sat(-2*pore-1)
                +.76*noise(a*1.9, b*2.4)+.34*noise(a*5, b*19))
    mid = height(x, h)
    return 128+21*(mid-height(x+.06, h)), 128+21*(mid-height(x, h+.06)), 253


def sclera(x, y):
    r = hypot(x, y)
    edge = min(lid_line(x, 1)-y, y-lid_line(x, -1))
    pink = .19*bell((r-11)/3.3)
    shade = .94-.29*bell((r-5.8)/.63)-.16*bell((r-5.8)/1.7)
    shade *= .5+.5*sat(edge/3.8)
    shade *= 1-.15*sat(.5+.25*y)
    shade += .027*noise(1.25*x, 1.25*y)+.018*noise(4*x, 4*y)
    return 225*shade, (223-196*pink)*shade, (219-140*pink)*shade


def vessels(buf, width, height):
    def branch(x, y, slope, length, opacity, depth):
        for step in range(length):
            slope = .88*slope+rng.uniform(-.19, .19)
            x += (-1 if x > 0 else 1)*.027
            y += slope*.045
            if hypot(x, y) < 5.96:
                break
            ix, iy = (.5+x/32)*width, (.5+y/18)*height
            for a in (int(ix), int(ix)+1):
                for b in (int(iy), int(iy)+1):
                    if 0 <= a < width and 0 <= b < height:
                        idx = (b*width+a)*3
                        strength = (1-step/length)*opacity*(1-abs(ix-a))*(1-abs(iy-b))
                        for c, dye in enumerate((.94, .45, .51)):
                            buf[idx+c] = int(buf[idx+c]*(1-(1-dye)*strength))
            if depth and step == int(length*.4):
                branch(x, y, slope+rng.choice((-1, 1)), length//2, opacity*.59, depth-1)
    for sign in (-1, 1):
        for i in range(64):
            branch(sign*rng.uniform(8.2, 12.9), rng.uniform(-5, 5), rng.uniform(-1, 1),
                   rng.randint(45, 163), rng.uniform(.12, .32), 2)


def texture(fn, w, h, sx, sy):
    raw = bytearray()
    for j in range(h):
        y = ((j+.5)/h-.5)*sy
        for i in range(w):
            x = ((i+.5)/w-.5)*sx
            raw.extend(max(0, min(255, round(v))) for v in fn(x, y))
    if fn is sclera:
        vessels(raw, w, h)
    # PNG with a Sub filter, encoded entirely from the procedural fields.
    pixels = bytearray()
    for j in range(h):
        pixels.append(1)
        row = raw[j*3*w:(j+1)*3*w]
        pixels.extend(row[:3])
        pixels.extend((a-b) & 255 for a, b in zip(row[3:], row))

    def chunk(tag, data):
        return struct.pack('>I', len(data))+tag+data+struct.pack('>I', zlib.crc32(tag+data))
    return (b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))+
            chunk(b'IDAT', zlib.compress(pixels, 8))+chunk(b'IEND', b''))


def write():
    blob = bytearray()
    scene = dict(asset=dict(version='2.0', generator='XD / build-gaze.py'), scene=0,
                 scenes=[dict(nodes=[0])], nodes=[dict(mesh=0)], meshes=[dict(primitives=[])],
                 materials=[], images=[], textures=[], bufferViews=[], accessors=[])

    def view(data, **other):
        blob.extend(b'\0'*(-len(blob) % 4))
        scene['bufferViews'].append(dict(buffer=0, byteOffset=len(blob), byteLength=len(data), **other))
        blob.extend(data)
        return len(scene['bufferViews'])-1

    def attr(index, count, offset, kind, ty=5126, **more):
        scene['accessors'].append(dict(bufferView=index, byteOffset=offset, count=count,
                                       componentType=ty, type=kind, **more))
        return len(scene['accessors'])-1

    def image(*args):
        i = len(scene['images'])
        scene['images'].append(dict(bufferView=view(texture(*args)), mimeType='image/png'))
        scene['textures'].append(dict(source=i))
        return dict(index=i)

    for name, (verts, indices) in parts.items():
        color, rough = palette[name]
        pbr = dict(baseColorFactor=[*color, 1], roughnessFactor=rough, metallicFactor=0)
        mat = dict(name=name, pbrMetallicRoughness=pbr, doubleSided=name in ('rim', 'tear'))
        if name == 'iris':
            pbr['baseColorTexture'] = image(iris, 512, 512, 12, 12)
        elif name == 'eyelids':
            pbr['baseColorTexture'] = image(skin_tex, 864, 640, 56, 40)
            mat['normalTexture'] = dict(**image(pores, 864, 640, 56, 40), scale=.72)
        elif name == 'sclera':
            pbr['baseColorTexture'] = image(sclera, 640, 384, 32, 18)
        scene['materials'].append(mat)
        count, fields = len(verts), len(verts[0])
        pack = struct.Struct('<'+str(fields)+'f').pack
        data = b''.join(pack(*(v*.001 for v in p[:3]), *p[3:]) for p in verts)
        v = view(data, byteStride=fields*4)
        bounds = {f.__name__: [.001*f(p[c] for p in verts) for c in range(3)] for f in (min, max)}
        attrs = dict(POSITION=attr(v, count, 0, 'VEC3', **bounds), NORMAL=attr(v, count, 12, 'VEC3'),
                     TEXCOORD_0=attr(v, count, 24, 'VEC2'))
        if fields == 12:
            attrs['TANGENT'] = attr(v, count, 32, 'VEC4')
        assert count < 65536
        idx = view(struct.pack(f'<{len(indices)}H', *indices))
        prim = dict(attributes=attrs, indices=attr(idx, len(indices), 0, 'SCALAR', 5123),
                    material=len(scene['materials'])-1)
        scene['meshes'][0]['primitives'].append(prim)
    blob.extend(b'\0'*(-len(blob) % 4))
    scene['buffers'] = [dict(byteLength=len(blob))]
    header = json.dumps(scene, separators=(',', ':')).encode()
    header += b' '*(-len(header) % 4)
    raw = struct.pack('<4sIII4s', b'glTF', 2, 28+len(header)+len(blob), len(header), b'JSON')
    (ROOT/'gaze.glb').write_bytes(raw+header+struct.pack('<I4s', len(blob), b'BIN\0')+blob)


eye()
eyelids()
groom()
write()
