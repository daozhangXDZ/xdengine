"""Layered cut-paper mobile. Generates an embedded alpha texture, no image dependencies."""
from math import atan2, cos, hypot, sin, tau
from pathlib import Path
import json
import struct
import zlib
from procedural import ROOT, grid, lathe, palette, mesh, floor

palette.update({'screen':([.69,.39,.092],.28,.84),'saffron':([.93,.18,.028],.7,.0),
                'lagoon':([.01,.45,.55],.7,.0),'enamel':([.016,.038,.044],.32,.37)})


def chunk(tag,payload):
    return struct.pack('>I',len(payload))+tag+payload+struct.pack('>I',zlib.crc32(tag+payload))


def cutout(size):
    raw=bytearray()
    for j in range(size):
        raw.append(0)
        for i in range(size):
            x,y=(2*i+1)/size-1,(2*j+1)/size-1
            r,a=hypot(x,y),atan2(y,x)
            # A continuous brass fret, interlocking rosettes and a dotted rim.
            petal=abs(r-.695-.206*cos(12*a))<.014
            second=abs(r-.735+.159*cos(12*a))<.011
            bead=hypot((a*72/tau+.5)%1-.5,(r-.928)*11)<.18
            rim=.952<r<.984 or .88<r<.90 or .48<r<.495 or .446<r<.456
            raw.extend((255,255,255,255 if rim or bead or petal or second else 0))
    return (b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',size,size,8,6,0,0,0))+
            chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b''))


def build():
    grid('screen',1,1,lambda u,v:((2*u-1)*1.38,1.65+(2*v-1)*1.38,-.45))
    for sign,key in [(1,'lagoon'),(-1,'saffron')]:
        def disk(u,v):
            r=.74*(1-v)
            return sign*.35+r*cos(tau*u),1.65+r*sin(tau*u),sign*.22
        grid(key,128,1,disk)
        for radius in [.751,.785]:
            grid('gold',128,8,lambda u,v:(sign*.35+(radius+.008*cos(v*tau))*cos(u*tau),
                 1.65+(radius+.008*cos(v*tau))*sin(u*tau),sign*.22+.008*sin(v*tau)))
        lathe('gold',sign*.35,sign*.22,[(.017,.14),(.017,.89),(.049,.9),(.045,.94)],20)
        lathe('enamel',sign*.35,sign*.22,[(.37,.06),(.37,.15),(.33,.21),(.015,.21)],64)
    lathe('enamel',0,-.45,[(.67,0),(.67,.13),(.53,.19),(.016,.19)],64)
    lathe('gold',0,-.45,[(.04,.18),(.04,.34)],20)
    mesh('vitrail','XD / build-vitrail.py')
    path=ROOT/'vitrail.glb'
    raw=path.read_bytes()
    n=struct.unpack_from('<I',raw,12)[0]
    doc=json.loads(raw[20:20+n])
    buf=bytearray(raw[28+n:])
    img=cutout(768)
    doc['bufferViews'].append(dict(buffer=0,byteLength=len(img),byteOffset=len(buf)))
    buf.extend(img)
    buf.extend(bytes(-len(buf)%4))
    doc['images']=[dict(bufferView=len(doc['bufferViews'])-1,mimeType='image/png')]
    doc['textures']=[dict(source=0)]
    doc['buffers'][0]['byteLength']=len(buf)
    for item in doc['materials']:
        key=item['name']
        if key=='screen':
            item.update(alphaMode='MASK',alphaCutoff=.45)
            item['pbrMetallicRoughness']['baseColorTexture']=dict(index=0)
        if key in ('saffron','lagoon'):
            item.update(alphaMode='BLEND')
            item['pbrMetallicRoughness']['baseColorFactor'][3]=.52 if key=='lagoon' else .69
    desc=json.dumps(doc,separators=(',',':')).encode()
    desc+=b' '*(-len(desc)%4)
    path.write_bytes(struct.pack('<4sIII4s',b'glTF',2,28+len(desc)+len(buf),len(desc),b'JSON')+desc+
                     struct.pack('<I4s',len(buf),b'BIN\0')+buf)
    scene=dict(version=1,id='vitrail',title='镂金叠色',model='vitrail.glb',physics=False,
          description='旋转到背面看青、橙两片在交叠处改变层次。关闭透明度，观察后方镂空花纹和地面阴影。这里只模拟覆盖率，玻璃折射可在晶潮标本中查看。',
          camera=dict(target=[0,1.65,0],distance=5.65,yaw=-.29,pitch=.21,fov_y_degrees=35),
          lighting=dict(sun=[.7,1.,.6],intensity=4.8,shadow_extent=3.8,background=[.042,.067,.089]),
          render=dict(path='forward',alpha_layers=True,channel='beauty',width=960,height=600,exposure=-.5,samples=128,smooth=True),
          geometry=dict(spheres=[],blocks=[floor([.07,.096,.11])]))
    (ROOT/'vitrail.json').write_text(json.dumps(scene,ensure_ascii=False,indent=2)+'\n')


if __name__=='__main__':
    build()
