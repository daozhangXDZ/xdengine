"""Generate the original XD-35 GLB fixture using only Python's standard library."""
import json
import math as m
import struct
import zlib
from pathlib import Path

TAU = m.tau
parts = {}
palette = {
    "enamel": ([0.92, 0.305, 0.029], .33, .07),
    "nickel": ([.72, .68, .57], .28, .87),
    "chrome": ([.89, .91, .9], .16, .98),
    "black": ([.019, .024, .028], .4, .24),
    "rubber": ([.007, .009, .011], .65, 0),
    "gunmetal": ([.072, .084, .089], .27, .72),
    "bronze": ([.83, .39, .07], .27, .84),
    "red": ([.78, .033, .009], .25, .18),
    "lens": ([.006, .066, .084], .12, .91),
    "violet": ([.038, .023, .06], .13, .86),
    "ink": ([.94, .88, .71], .46, 0),
}

def surface(material, rows):
    verts, indices = parts.setdefault(material, ([], []))
    start = len(verts)
    w = len(rows[0])
    for j, row in enumerate(rows):
        for i, (pos, normal) in enumerate(row):
            verts.append((*pos, *normal, i / (w - 1), 1 - j / (len(rows) - 1)))
            if i and j:
                k = start + w * j + i
                indices.extend([k-w-1, k-w, k, k-w-1, k, k-1])

def box(material, center, size, bevel=.02):
    half = [x/2 for x in size]
    r = min(bevel, min(half)*.95)
    for d in range(3):
        a, b = (d+1)%3, (d+2)%3
        def axis(h):
            return [-h,-h+r*.5,-h+r,h-r,h-r*.5,h] if r else [-h,h]
        for sign in [-1, 1]:
            rows = []
            for y in axis(half[b]):
                row = []
                for x in axis(half[a]):
                    p = [0.]*3
                    p[d],p[a],p[b] = sign*half[d],sign*x,y
                    q = [max(-h+r,min(h-r,v)) for v,h in zip(p,half)]
                    n = [(v-t)/max(m.dist(p,q),1e-9) for v,t in zip(p,q)]
                    if not r:
                        n[d] = sign
                    row.append(([v+r*u+t for v,u,t in zip(q,n,center)],n))
                rows.append(row)
            surface(material,rows)

def turn(material, center, profile, up=False, teeth=0, segments=96):
    """Profile points are (radius, axial distance)."""
    def vec(x,y,z):
        return (x,z,-y) if up else (x,y,z)
    if teeth:
        segments = teeth*2
    for (r0,z0),(r1,z1) in zip(profile,profile[1:]):
        length = m.hypot(z1-z0,r1-r0)
        nr,nz = (z1-z0)/length,(r0-r1)/length
        rows = []
        for r,z in [(r0,z0),(r1,z1)]:
            row = []
            for i in range(segments+1):
                t = i*TAU/segments
                s,c = m.sin(t),m.cos(t)
                rr = r + (.008 if teeth and i%2 else 0)
                pos = tuple(x+y for x,y in zip(center,vec(rr*c,rr*s,z)))
                a = t + ((.52 if i%2 else -.52) if teeth else 0)
                row.append((pos,vec(nr*m.cos(a),nr*m.sin(a),nz)))
            rows.append(row)
        surface(material,rows)

def dial(material, x, z, y, radius, h, teeth=0):
    turn(material,(x,y,z),[(radius,0),(radius,h-.009),(radius-.01,h),(0,h)],True,teeth,48)

# Body, film door and front grip.
box("black",(0,1.045,0),(3.12,1.74,1.07),.125)
box("enamel",(0,1.00,.006),(3.15,1.235,1.09),.104)
box("nickel",(0,.276,0),(3.145,.212,1.098),.074)
box("nickel",(0,1.798,0),(3.15,.353,1.102),.085)
box("rubber",(-1.184,.999,.522),(.636,1.247,.322),.116)
for i in range(14):
    box("black",(-1.414+i*.035,1.0,.682),(.016,1.15,.022),0)
box("black",(0,1.,-.545),(2.76,1.10,.05))
box("gunmetal",(0,1.,-.582),(1.32,.8,.056))
box("rubber",(0,1.,-.616),(1.25,.73,.02))
for x in [-1.592,1.592]:
    box("chrome",(x,1.63,.03),(.105,.145,.222))
    box("black",(x,1.63,.145),(.054,.083,.015))
# Raised viewfinder assembly and accessory rail.
box("black",(.15,2.033,0),(.985,.19,.935),.056)
box("nickel",(.15,2.138,.012),(.913,.432,.955),.076)
box("gunmetal",(.15,2.353,.02),(.52,.029,.52))
for x in [-.064,.364]:
    box("chrome",(x,2.378,.02),(.072,.04,.52))
box("rubber",(.15,2.116,-.48),(.58,.3,.1))
box("lens",(.15,2.116,-.535),(.45,.186,.019))
# Raised geometric XD monogram and model number.
letters = ["10001011110000001111011111","01010010001000000001010000","00100010001011100111011110",
           "01010010001000000001000001","10001011110000001111011110"]
for j,line in enumerate(letters):
    for i,bit in enumerate(line):
        if bit=="1":
            box("black",(.15+(i-12.5)*.024,2.123-j*.029,.492),(.024,.029,.012),0)
for x,z,r in [(-1.117,-.08,.293),(.998,-.05,.296)]:
    dial("black",x,z,1.963,r+.01,.065)
    dial("gunmetal",x,z,2.022,r,.135,48)
    dial("chrome",x,z,2.152,r-.02,.026)
    dial("black",x,z,2.178,r-.055,.016)
    for i in range(18):
        a=i*TAU/18
        dial("ink",x+.19*m.cos(a),z+.19*m.sin(a),2.194,.013,.011)
dial("chrome",-.697,.283,1.97,.149,.08)
dial("red",-.697,.283,2.05,.111,.055)
# Rangefinder window, lamp, badge and fastening screws.
box("gunmetal",(1.034,1.803,.551),(.57,.217,.04))
box("lens",(1.034,1.803,.578),(.49,.154,.021))
for x in [-1.35,1.384]:
    turn("gunmetal",(x,1.788,.554),[(.041,0),(.041,.012),(0,.012)],segments=16)
turn("chrome",(-.735,1.787,.55),[(.108,0),(.105,.03),(.075,.04)],segments=40)
turn("red",(-.735,1.787,.55),[(.075,.04),(0,.047)],segments=40)
box("black",(1.239,.754,.555),(.31,.333,.036))
for i,w in enumerate([.087,.137,.178]):
    box("ink",(1.239,.812-.059*i,.578),(w,.026,.012),0)
# Nested lens barrel, machined grooves, focus ticks, colored coating and aperture.
o=(.158,1.043,.54)
turn("chrome",o,[(.759,0),(.759,.074),(.732,.095),(.68,.095)])
turn("black",o,[(.691,.091),(.691,.21),(.653,.233),(.653,.848),(.575,.866)])
turn("gunmetal",o,[(.689,.146),(.701,.17),(.701,.245),(.66,.26)],teeth=100)
turn("bronze",o,[(.67,.263),(.67,.292),(.65,.299)])
turn("rubber",o,[(.662,.341),(.684,.358),(.684,.606),(.66,.62)],teeth=128)
turn("gunmetal",o,[(.659,.626),(.67,.641),(.67,.762),(.655,.772)])
turn("red",o,[(.664,.777),(.664,.801),(.651,.806)])
turn("gunmetal",o,[(.651,.81),(.655,.868),(.635,.89),(.585,.89)])
turn("rubber",o,[(.585,.89),(.581,.87),(.464,.87),(.437,.836)])
for i in range(56):
    a=i*TAU/56
    turn("ink" if i%7 else "bronze",(.158+.522*m.cos(a),1.043+.522*m.sin(a),1.412),
         [(.007 if i%7 else .018,0),(0,.001)],segments=8)
turn("chrome",o,[(.444,.834),(.413,.835),(.394,.81)])
turn("lens",o,[(.395,.81),(.343,.785),(.29,.779),(.226,.783)])
turn("violet",o,[(.226,.783),(.19,.798),(.15,.805)])
turn("rubber",o,[(.15,.805),(0,.805)])

blob=bytearray()
doc=dict(asset=dict(version="2.0",generator="XD Engine / build-camera.py"),scene=0,
         scenes=[dict(nodes=[0])],nodes=[dict(name="XD-35",children=[1]),dict(name="Body",mesh=0)],
         meshes=[dict(primitives=[])],materials=[],bufferViews=[],accessors=[],textures=[],images=[])
def view(data,stride=None):
    while len(blob)%4:blob.append(0)
    v=dict(buffer=0,byteOffset=len(blob),byteLength=len(data))
    if stride:v["byteStride"]=stride
    doc["bufferViews"].append(v)
    blob.extend(data)
    return len(doc["bufferViews"])-1
def accessor(v,offset,count,kind,ty=5126,**extra):
    doc["accessors"].append(dict(bufferView=v,byteOffset=offset,count=count,type=kind,componentType=ty,**extra))
    return len(doc["accessors"])-1

# Three small embedded material maps exercise independent color spaces.
def chunk(kind,raw):
    return struct.pack(">I",len(raw))+kind+raw+struct.pack(">I",zlib.crc32(kind+raw))
for layer in range(3):
    raw=bytearray()
    for y in range(128):
        raw.append(0)
        for x in range(128):
            h=((x*331+y*101+x*y*91) % 41)
            raw.extend(([255-h//3]*3,[255,204+h,255],[120+h%16,120+(h*7)%16,254])[layer])
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack(">IIBBBBB",128,128,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b'')
    doc['images'].append(dict(mimeType='image/png',bufferView=view(png)))
    doc['textures'].append(dict(source=layer))
for name,(verts,idx) in parts.items():
    c,r,metal=palette[name]
    pbr=dict(baseColorFactor=[*c,1],metallicFactor=metal,roughnessFactor=r)
    mat=dict(name=name,pbrMetallicRoughness=pbr)
    if name=="enamel":
        pbr.update(baseColorTexture=dict(index=0),metallicRoughnessTexture=dict(index=1))
        mat["normalTexture"]=dict(index=2,scale=.32)
    v=view(b"".join(struct.pack("<8f",*p) for p in verts),32)
    size=len(verts)
    lo=[min(p[i] for p in verts) for i in range(3)]
    hi=[max(p[i] for p in verts) for i in range(3)]
    attrs=dict(POSITION=accessor(v,0,size,"VEC3",min=lo,max=hi),
               NORMAL=accessor(v,12,size,"VEC3"),TEXCOORD_0=accessor(v,24,size,"VEC2"))
    wide=name=="gunmetal" or size>65535
    iv=view(struct.pack("<"+("I" if wide else "H")*len(idx),*idx))
    prim=dict(attributes=attrs,indices=accessor(iv,0,len(idx),"SCALAR",5125 if wide else 5123),material=len(doc['materials']))
    doc["materials"].append(mat)
    doc["meshes"][0]["primitives"].append(prim)
while len(blob)%4:blob.append(0)
doc["buffers"]=[dict(byteLength=len(blob))]
data=json.dumps(doc,separators=(",",":")).encode()
data+=b" "*(-len(data)%4)
glb=struct.pack("<4sIII4s",b"glTF",2,28+len(data)+len(blob),len(data),b"JSON")+data+struct.pack("<I4s",len(blob),b"BIN\0")+blob
Path(__file__).resolve().parents[1].joinpath("web/scenes/camera.glb").write_bytes(glb)
