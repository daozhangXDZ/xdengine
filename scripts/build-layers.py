"""Generate the M2 fixtures. Requires only the standard library and XD's lacquer.glb."""
from math import cos, sin, tau, pi, exp, sqrt
from random import Random
import json
import struct
import zlib

from procedural import ROOT, palette, grid, lathe, mesh, floor


def scene(key, title, description, finishes):
    obj = json.loads((ROOT / 'lacquer.json').read_text())
    obj.update(id=key, title=title, description=description, model=key+'.glb', finishes=finishes)
    return obj


def write(obj):
    (ROOT / (obj['id'] + '.json')).write_text(json.dumps(obj, indent=2, ensure_ascii=False)+'\n')


def png(rows, n):
    def chunk(kind, data):
        return struct.pack('>I', len(data))+kind+data+struct.pack('>I', zlib.crc32(kind+data))
    return (b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 6, 0, 0, 0))
            +chunk(b'IDAT', zlib.compress(rows, 9))+chunk(b'IEND', b''))


def paint(n=512):
    # Parallel scuffs expose bare metal at the front and rear wheel arches.
    wear = bytearray(n*n)
    rng = Random(25)
    for cx, cy in [(.135, .265), (.24, .04), (.153, .87), (.85, .39)]:
        for _ in range(26):
            x0, y0 = rng.gauss(cx, .014), rng.gauss(cy, .022)
            slope, span = rng.uniform(-.29, -.16), rng.randint(8, 64)
            for j in range(span):
                x = round(x0*n+slope*j)
                y = (round(y0*n)+j) % n
                wear[y*n+x] = max(wear[y*n+x], int(255*sin(pi*j/span)**.45))
    normal, varnish = bytearray(), bytearray()
    for y in range(n):
        v = y/n
        normal.append(0)
        varnish.append(0)
        for x in range(n):
            u = x/n
            # Patterned substrate under a lightly rippled tinted coating.
            gx = .092*cos(tau*(52*u+8*v))+.035*sin(tau*75*v)
            gy = .032*sin(tau*(75*v-10*u))
            normal.extend([round(127.5*(t+1)) for t in (gx, gy, sqrt(1-gx*gx-gy*gy))]+[255])
            dx = .023*sin(tau*(23*u+5*v))+.008*cos(tau*63*v)
            dy = .017*sin(tau*(17*v-7*u))
            side = min(u, 1-u)
            line = abs(side-.223-.046*cos(tau*(v-.17)))
            trim = .0045 < line < .008 or line < .002
            mask = 0 if trim else 255-wear[y*n+x]
            depth = .41+.57*(.5+.5*cos(tau*(u*2-v)))
            varnish.extend([round(127.5*(dx+1)), round(127.5*(dy+1)), mask, round(255*depth)])
    return png(normal, n), png(varnish, n)


def car():
    raw = (ROOT/'lacquer.glb').read_bytes()
    size, = struct.unpack_from('<I', raw, 12)
    doc = json.loads(raw[20:20+size])
    data = bytearray(raw[28+size:])
    doc['asset']['generator'] = 'XD / build-layers.py'
    doc['images'] = []
    for image in paint():
        data.extend(b'\0'*(-len(data) % 4))
        doc['images'].append(dict(mimeType='image/png', bufferView=len(doc['bufferViews'])))
        doc['bufferViews'].append(dict(buffer=0, byteOffset=len(data), byteLength=len(image)))
        data.extend(image)
    doc['textures'] = [dict(source=0)]
    candy = next(m for m in doc['materials'] if m['name'] == 'candy')
    candy.update(normalTexture=dict(index=0),
                 pbrMetallicRoughness=dict(baseColorFactor=[.71, .82, .9, 1],
                                           roughnessFactor=.245, metallicFactor=.88))
    data.extend(b'\0'*(-len(data) % 4))
    doc['buffers'][0]['byteLength'] = len(data)
    desc = json.dumps(doc, separators=(',', ':')).encode()
    desc += b' '*(-len(desc) % 4)
    header = struct.pack('<4sIII4s', b'glTF', 2, 28+len(desc)+len(data), len(desc), b'JSON')
    (ROOT/'patina.glb').write_bytes(header+desc+struct.pack('<I4s', len(data), b'BIN\0')+data)
    coating = dict(texture=1, map_strength=1, thickness_um=136,
                   absorption_per_mm=[25, 6.8, 3.8], normal_scale=.72, rotation=0,
                   base_rotation=1.2, base_scale=.84)
    obj = scene('patina', '釉蓝银翼', '放大前轮上方的银色划痕。把厚度调到零观察无色高光，再把覆盖率归零，比较裸金属。用两组法线通道检查独立旋转。',
                [dict(name='candy', coat=1, coat_roughness=.103, varnish=coating)])
    obj['camera'].update(yaw=-.685, pitch=.385, distance=6.46)
    obj['geometry']['blocks'] = [floor([.03, .037, .049])]
    write(obj)


def ceramics():
    palette.update(terracotta=([.56, .126, .048], .8, 0), chalk=([.86, .762, .618], .9, 0),
                   basalt=([.048, .112, .124], .69, 0))
    # Fluted terracotta bottle, chalk donut vase and low celadon cup.
    def vessel(u, v):
        y = .08+v*2.6
        a = tau*u
        shoulder = 1/(1+exp(18*(v-.646)))
        r = .246+(.52-.245*(v-.35)**2*6)*shoulder
        r += .026*shoulder*cos(32*a+1.6*v)
        return -.16+r*cos(a), y, -.69-r*sin(a)
    grid('terracotta', 256, 96, vessel)
    lathe('terracotta', -.16, -.69, [(.47, 0), (.47, .098), (.64, .098)])
    lathe('terracotta', -.16, -.69, [(.245, 2.6), (.278, 2.674), (.275, 2.739), (.261, 2.75),
                                     (.207, 2.75), (.192, 2.73), (.19, 1.6), (0, 1.6)])
    def ring(u, v):
        a, b = tau*u, tau*v
        r = .577+.344*cos(b)
        return -1.36+r*cos(a), .916+r*sin(a), .39+.365*sin(b)
    grid('chalk', 144, 68, ring)
    lathe('chalk', -1.36, .39, [(.39, 0), (.395, .07), (.31, .155), (0, .155)])
    lathe('chalk', -1.36, .39, [(.187, 1.71), (.18, 1.926), (.16, 1.95),
                                (.104, 1.95), (.098, 1.89), (0, 1.89)])
    profile = [(.452, 0), (.47, .112)]
    for j in range(33):
        a = (j/32)*1.25
        profile.append((.39+.595*sin(a), .104+.83*(1-cos(a))))
    profile.extend([(.958, .699), (.95, .71), (.914, .712)])
    profile.extend((r-.046, y+.035) for r, y in reversed(profile[2:-3]))
    lathe('basalt', 1.25, .67, [*profile, (0, .14)], 144)
    for y in [.21, .264, .318]:
        lathe('terracotta', -.16, -.69, [(.724, y), (.735, y+.013), (.716, y+.027)])
    mesh('clay', 'XD / build-layers.py')
    obj = scene('clay', '素陶与白垩', '对比侧光下的陶土棱线、白垩圆环和深色陶碗。切换材质，单独归零漫反射粗糙度，再旋转到逆光和顺光。',
                [dict(name=name, diffuse_roughness=r, ior=1.12)
                 for name, r in [('terracotta', 1), ('chalk', .93), ('basalt', .78)]])
    obj['camera'].update(target=[-.045, 1.145, 0], yaw=.075, pitch=.234, distance=6.57)
    obj['lighting'].update(sun=[-.53, .79, .91], intensity=5.3)
    obj['render']['exposure'] = -.78
    obj['geometry']['blocks'] = [floor([.134, .099, .071])]
    write(obj)


if __name__ == '__main__':
    car()
    ceramics()
