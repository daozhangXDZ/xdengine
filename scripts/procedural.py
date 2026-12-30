"""Small deterministic GLB writer and surface helpers for XD demonstration assets."""
import json
import struct
from math import cos, sin, tau, dist
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / 'web' / 'scenes'
parts = {}
palette = {
    'obsidian': ([.014, .017, .026], .24, .5),
    'gold': ([.87, .47, .16], .24, .95),
    'silver': ([.72, .78, .81], .19, .92),
}


def sub(a, b):
    return tuple(x-y for x, y in zip(a, b))


def unit(a):
    return [v / max(1e-14, dist(a, (0, 0, 0))) for v in a]


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def grid(name, nu, nv, fn, uv=(1, 1)):
    """Parameterization uses outward dP/du × dP/dv."""
    vertices, indices = parts.setdefault(name, ([], []))
    eps = .00001
    for j in range(nv+1):
        v = j/nv
        for i in range(nu+1):
            u = i/nu
            p = fn(u, v)
            du = sub(fn(u+eps, v), fn(u-eps, v))
            dv = sub(fn(u, v+eps), fn(u, v-eps))
            n = unit(cross(du, dv))
            k = len(vertices)
            vertices.append((*p, *n, u*uv[0], v*uv[1]))
            if i and j:
                indices.extend((k-nu-2, k-nu-1, k, k-nu-2, k, k-1))


def lathe(name, x, z, profile, segments=96):
    for (r, y), (r2, y2) in zip(profile, profile[1:]):
        def point(u, v):
            rad = r + (r2-r)*v
            return x+cos(tau*u)*rad, y+v*(y2-y), z-sin(tau*u)*rad
        grid(name, segments, 1, point)


def mesh(key, generator='XD / build-materials.py'):
    data = bytearray()
    doc = dict(asset=dict(version='2.0', generator=generator), scene=0,
               scenes=[dict(nodes=[0])], nodes=[dict(mesh=0)], meshes=[dict(primitives=[])],
               materials=[], bufferViews=[], accessors=[])

    def view(raw, **extra):
        data.extend(b'\x00' * (-len(data) % 4))
        doc['bufferViews'].append(dict(buffer=0, byteOffset=len(data), byteLength=len(raw), **extra))
        data.extend(raw)
        return len(doc['bufferViews']) - 1

    def attr(v, offset, count, kind, ty=5126, **more):
        doc['accessors'].append(dict(bufferView=v, byteOffset=offset, count=count,
                                     type=kind, componentType=ty, **more))
        return len(doc['accessors']) - 1

    for name, (verts, idx) in parts.items():
        color, r, metal = palette[name]
        pbr = dict(baseColorFactor=[*color, 1], metallicFactor=metal, roughnessFactor=r)
        doc['materials'].append(dict(name=name, pbrMetallicRoughness=pbr, doubleSided=True))
        count = len(verts)
        v = view(b''.join(struct.pack('<8f', *p) for p in verts), byteStride=32)
        limits = {f.__name__: [f(p[i] for p in verts) for i in range(3)] for f in (min, max)}
        attrs = dict(POSITION=attr(v, 0, count, 'VEC3', **limits),
                     NORMAL=attr(v, 12, count, 'VEC3'), TEXCOORD_0=attr(v, 24, count, 'VEC2'))
        wide = count > 65535
        indices = view(struct.pack(f'<{len(idx)}' + ('I' if wide else 'H'), *idx))
        prim = dict(attributes=attrs, indices=attr(indices, 0, len(idx), 'SCALAR', 5125 if wide else 5123),
                    material=len(doc['materials'])-1)
        doc['meshes'][0]['primitives'].append(prim)
    data.extend(b'\x00' * (-len(data) % 4))
    doc['buffers'] = [dict(byteLength=len(data))]
    desc = json.dumps(doc, separators=(',', ':')).encode()
    desc += b' ' * (-len(desc) % 4)
    header = struct.pack('<4sIII4s', b'glTF', 2, 28+len(desc)+len(data), len(desc), b'JSON')
    (ROOT / (key+'.glb')).write_bytes(header+desc+struct.pack('<I4s', len(data), b'BIN\0')+data)
    parts.clear()


def floor(color, top=0, **extra):
    return dict(center=[0, top-.12, 0], half_size=[50, .12, 50],
                material=dict(base_color=color, roughness=.54, metallic=.15, **extra))
