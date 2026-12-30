"""Original astronomical gallery. Coordinates in metres, axial intensity in cd."""
from math import cos, sin, pi, tau
from random import Random
import json
import struct
from procedural import ROOT, cross, grid, lathe, mesh, palette, sub, unit

rng=Random(508)
palette.update(
    midnight=([.024,.043,.069],.33,.19),
    ink=([.03,.11,.13],.36,.29),
    tide=([.04,.245,.258],.24,.38),
    lapis=([.009,.095,.174],.21,.51),
    brass=([.86,.515,.183],.235,.86),
    gilt=([.94,.56,.164],.34,.65),
    copper=([.71,.215,.064],.3,.67),
    ivory=([.678,.59,.52],.46,.02),
    stone=([.415,.393,.36],.53,.02),
    joint=([.12,.114,.11],.7,0),
    basalt=([.041,.063,.089],.25,.18),
    tile=([.18,.257,.277],.22,.2),
    opal=([1.,.71,.31],.19,0), glass=([.39,.78,1.],.2,0))
lamps=[]
def light(pos,col,cd,radius,spot=None,shadow=False):
    row=dict(id='lamp_%02d'%len(lamps),position=pos,color=col,candela=cd,range_m=radius,shadow=shadow)
    if spot:
        row['spot']=dict(direction=spot[0],inner_deg=spot[1],outer_deg=spot[2])
    lamps.append(row)

def box(mat,x,y,z,w,h,d):
    for k in range(3):
        a,b=(k+1)%3,(k+2)%3
        for f in [-1,1]:
            def face(u,v):
                p=[x,y,z]
                dims=[w,h,d]
                p[k]+=.5*f*dims[k]
                p[a]+=(u-.5)*dims[a]*f
                p[b]+=(v-.5)*dims[b]
                return p
            grid(mat,1,1,face)

def ball(mat,x,y,z,r,n=16):
    def point(u,v):
        a,b=tau*u,(v-.5)*pi
        return x+r*cos(b)*cos(a),y+r*sin(b),z-r*cos(b)*sin(a)
    grid(mat,n,n//2,point)

def tube(mat,curve,r,n=1,sides=8,up=(0,0,1)):
    def fn(u,v):
        t=unit(sub(curve(v+.001),curve(v-.001)))
        a=unit(cross(t,up));b=cross(t,a)
        return tuple(x+r*(y*cos(tau*u)+z*sin(tau*u)) for x,y,z in zip(curve(v),a,b))
    grid(mat,sides,n,fn)

def ring(mat,x,y,z,r,w,angle=0,tilt=0):
    def position(a):
        return (x+r*(cos(a)*cos(angle)-sin(a)*sin(tilt)*sin(angle)),
                y+r*sin(a)*cos(tilt),z+r*(cos(a)*sin(angle)+sin(a)*sin(tilt)*cos(angle)))
    tube(mat,lambda t:position(tau*t),w,96,8,(-sin(angle)*cos(tilt),-sin(tilt),cos(angle)*cos(tilt)))
    return position

# Alternating terrazzo, brass seams and skirting along a barrel-vaulted hall.
box('joint',0,-.11,-4,9,.2,27)
for j in range(-20,10):
    for i in range(-5,5):
        x=(i+.5)*.82
        z=(j+.5)*.82
        grid('basalt' if (i+j)%2 else 'tile',1,1,lambda u,v:(x+.813*(u-.5),0,z-.813*(v-.5)))
for side in [-1,1]:
    for x in [2.04,2.15]:box('brass',side*x,.001,-4,.022,.003,23)
    box('ink',side*4.23,2,-5,.3,5,26)
    for y in [.15,.42,3.3,3.55]:box('gilt',side*4.04,y,-5,.105,.05,26)
grid('midnight',64,1,lambda u,v:(4.11*cos(pi*u),3.4+4.11*sin(pi*u),7-23*v))
for i in range(17):
    a=pi*(i+.5)/17
    tube('brass',lambda t:(4.088*cos(a),3.4+4.088*sin(a),7-23*t),.018,up=(0,1,0))
warm=[1,.44,.154]
blue=[.13,.49,1]
# Key spotlight, fill, and a rim light. Direction vectors point out of fixtures.
light([-1.85,5.6,2.4],[1,.72,.42],310,10,([1.85,-3.9,-2.4],15,29),True)
light([2.62,3.95,2.1],[.3,.68,1],120,8,([-2.6,-2.15,-2.1],16,34),True)
light([-.5,3.7,-2.5],warm,74,6)
light([.1,1.6,4.8],[.95,.62,.42],12,6)
for j in range(7):
    z=4.75-j*3.2
    for side in [-1,1]:
        x=side*3.23
        lathe('stone',x,z,[(.51,0),(.51,.12),(.41,.23),(.41,.33),(.31,.42),(.28,3.12),(.44,3.29),(.45,3.5)],24)
        for k in range(14):
            a=tau*k/14
            tube('ivory',lambda t:(x+(.302-.032*t)*cos(a),.45+2.59*t,z+(.302-.032*t)*sin(a)),.023,sides=5)
        for y,r,h in [(.14,.49,.04),(.34,.39,.045),(.48,.345,.04),(3.05,.331,.062),(3.24,.432,.05),(3.46,.50,.08)]:
            lathe('brass',x,z,[(r-.04,y),(r,y+.018),(r,y+h),(r-.04,y+h+.011)],24)
        box('midnight',x,3.57,z,1,.18,1)
        box('brass',x,3.7,z,1.04,.056,1.04)
        # Chimneys extend inwards from the columns.
        lx=x-side*.72
        box('brass',x-side*.45,1.84,z,.56,.051,.077)
        lathe('brass',lx,z,[(.041,1.78),(.154,1.88),(.126,1.934),(.088,1.967)],16)
        lathe('opal',lx,z,[(.085,1.94),(.124,2.07),(.124,2.35),(.068,2.46),(0,2.48)],16)
        for k in range(5):
            a=tau*k/5
            tube('gilt',lambda t:(lx+.125*cos(a),1.94+.5*t,z+.125*sin(a)),.008,sides=4)
        ball('brass',lx,2.48,z,.055)
        light([lx,2.22,z+.16],warm,8.4,3.75)
        light([side*2.8,.19,z+.32],warm,1.2,1.72)
        light([side*3.55,2.15,z-1.6],blue,7,3.6)
        box('midnight',side*4,1.99,z-1.6,.06,2.57,2.3)
        for dz in [-.82,0,.82]:
            box('ink',side*3.94,2.07,z-1.6+dz,.07,2.4,.71)
    for radius,width,mat in [(3.24,.209,'stone'),(3.055,.05,'gilt'),(3.47,.037,'brass')]:
        tube(mat,lambda t:(radius*cos(pi*t),3.72+radius*sin(pi*t),z),width,52,8)
    light([0,5.54,z],blue,34,5.7)
    light([0,2.22,z-1.15],blue,4.1,3.5)
box('midnight',0,3.7,-15.65,8.4,7.4,.3)
for k in range(17):
    x=(k-8)*.335
    h=4.4-.034*(k-8)**2
    box('glass',x,1+h*.5,-15.46,.25,h,.06)
for x in [-2,2]:
    for z in [-14.9,-8.5]:light([x,1.25,z],warm,6,2.8)
assert len(lamps)==64

# An armillary sphere, three graduated rings and a compass mosaic.
for r,w in [(1.71,.019),(1.61,.009),(1.46,.015),(1.1,.02)]:
    ring('brass',0,.003,0,r,w,tilt=pi/2)
for k in range(48):
    a=k*tau/48
    r=1.68 if k%4==0 else 1.39
    grid('gilt',1,1,lambda u,v:((.98+v*(r-.98))*cos(a+.058*(1-v)*(u-.5)),.006,(.98+v*(r-.98))*sin(a+.058*(1-v)*(u-.5))))
lathe('midnight',0,0,[(1.02,.01),(1.02,.11),(.88,.22),(.83,.28),(.69,.32),(.69,.5),(.82,.564),(.82,.63),(0,.63)],60)
for r,y in [(1.03,.09),(.84,.25),(.704,.348),(.707,.474),(.835,.565)]:
    lathe('brass',0,0,[(r,y),(r,y+.03),(r-.03,y+.04)],60)
lathe('gilt',0,0,[(.48,.6),(.44,.68),(.16,.74),(.076,.87),(.077,1.23)],48)
cy=1.99
for index,(radius,tilt,angle) in enumerate([(1.23,.16,.16),(1.1,1.22,.71),(.98,-.92,-.49),(.82,-.22,1.26)]):
    f=ring('brass' if index!=2 else 'copper',0,cy,0,radius,.036,angle,tilt)
    ring('gilt',0,cy,0,radius-.061,.009,angle,tilt)
    for k in range(72):
        pos=f(k*tau/72)
        tube('gilt',lambda t:(pos[0]*(1-.062*t),cy+(pos[1]-cy)*(1-.062*t),pos[2]*(1-.062*t)),.011 if k%6==0 else .005,sides=4,up=(0,1,0))
    ball(['tide','copper','ivory','gilt'][index],*f([.8,3.66,.35,4.35][index]),.137,32)
ball('lapis',0,cy,0,.504,64)
for k in range(-4,5):
    y=.5*sin(k*.32)
    ring('brass',0,cy+y,0,.506*cos(k*.32),.007,tilt=pi/2)
for k in range(8):ring('gilt',0,cy,0,.506,.006,k*pi/8)
for k in range(88):
    a=rng.random()*tau; b=rng.uniform(-1.28,1.28)
    ball('opal',.505*cos(a)*cos(b),cy+.505*sin(b),.505*sin(a)*cos(b),rng.uniform(.005,.018),8)
tube('brass',lambda t:(0,.62+2.8*t,0),.022)
ball('gilt',0,3.38,0,.106)
mesh('arcade','XD / build-arcade.py')

# Only the cores and the distant windows bypass lighting.
path=ROOT/'arcade.glb'
raw=path.read_bytes()
length=struct.unpack_from('<I',raw,12)[0]
doc=json.loads(raw[20:20+length])
doc['extensionsUsed']=['KHR_materials_unlit']
for mat in doc['materials']:
    if mat['name'] in ('opal','glass'):mat['extensions']={'KHR_materials_unlit':{}}
meta=json.dumps(doc,separators=(',',':')).encode()
meta+=b' '*(-len(meta)%4)
tail=raw[20+length:]
path.write_bytes(struct.pack('<4sIII4s',b'glTF',2,20+len(meta)+len(tail),len(meta),b'JSON')+meta+tail)
scene=dict(version=1,id='arcade',title='星仪长廊',description='逐灯调节展厅的射灯与壁灯。切换全灯、瓦片和分簇，检查天球仪上的反光与投影。灯表视图中红色表示回退到全灯。',model='arcade.glb',physics=False,
    camera=dict(target=[0,1.94,-.65],yaw=.074,pitch=.056,distance=7.28,fov_y_degrees=42),
    lighting=dict(sun=[.6,.9,-.48],intensity=.045,background=[.013,.026,.034],shadow_extent=12,local=lamps),
    geometry=dict(spheres=[],blocks=[]),
    render=dict(path='forward',channel='beauty',width=960,height=600,exposure=-.68,smooth=True,samples=128,
        pipeline=dict(schedule='graph',lights='clustered',tile=16,capacity=32,slices=16,cluster_far_m=36,local_shadows=True,cache_shadows=True,ambient_scale=.052,store='discard',submission='direct')))
(ROOT/'arcade.json').write_text(json.dumps(scene,indent=2,ensure_ascii=False)+'\n')
