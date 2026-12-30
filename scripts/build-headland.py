"""Original coastal station, generated locally, in metres."""
from math import sin, cos, exp, tau, pi, sqrt
import json
import random
from procedural import ROOT, grid, lathe, mesh, palette, unit, sub, cross

rng = random.Random(183)
palette.update({
    'lime': ([.86,.79,.61],.69,.01), 'vermillion': ([.56,.036,.008],.58,.05),
    'iron': ([.018,.027,.041],.38,.42), 'glazing': ([.99,.55,.15],.25,.07),
    'gneiss': ([.13,.108,.124],.83,.03), 'wet': ([.045,.049,.064],.35,.1),
    'pine': ([.029,.089,.054],.94,.02), 'distant': ([.082,.105,.155],.92,0),
    'frost': ([.63,.73,.84],.89,0), 'saffron': ([.94,.44,.045],.75,0)
})


def tube(name,a,b,r,segments=7):
    z=unit(sub(b,a))
    x=unit(cross(z,(0,1,0) if abs(z[1])<.9 else (1,0,0)))
    y=cross(z,x)
    grid(name,segments,1,lambda u,v: tuple(a[j]+v*(b[j]-a[j])+r*(x[j]*cos(tau*u)+y[j]*sin(tau*u)) for j in range(3)))


def station(x,z):
    for name, profile in [
        ('gneiss',[(1.42,.4),(1.33,1.96),(1.22,2.11)]),
        ('lime',[(1.05,2.09),(.96,2.5),(.878,3.65)]),
        ('vermillion',[(.88,3.65),(.79,4.96)]),
        ('lime',[(.79,4.96),(.71,6.05)]),
        ('vermillion',[(.71,6.05),(.659,6.8)]),
        ('iron',[(.68,6.8),(.74,6.91),(1.01,7.1),(1.01,7.22),(.55,7.22)]),
        ('glazing',[(.546,7.22),(.546,8.12)]),
        ('iron',[(.56,8.12),(.68,8.15),(.68,8.21)]),
        ('vermillion',[(.75,8.21),(.64,8.27),(.44,8.53),(.08,8.72),(.06,8.95)]),
        ('gold',[(.07,8.95),(.07,9.1),(.005,9.16)])]:
        lathe(name,x,z,profile,60)
    for a in range(16):
        u=tau*a/16
        for r,y,h in [(.95,7.2,.49),(.56,7.22,.92)]:
            p=x+r*cos(u),y,z+r*sin(u)
            tube('iron',p,(p[0],y+h,p[2]),.019)
    for y in [7.4,7.68]:
        lathe('iron',x,z,[(.964,y),(.964,y+.034)],64)
    for y,a in [(2.3,.81),(3.31,2.1),(4.49,1.63),(5.57,1.16),(6.45,.6)]:
        r=.96-(y-2.54)*.071
        dx,dz=cos(a),sin(a)
        tube('iron',(x+.55*dx,y,z+.55*dz),(x+r*dx,y,z+r*dz),.134,18)
        tube('glazing',(x+r*dx,y,z+r*dz),(x+(r+.02)*dx,y,z+(r+.02)*dz),.094,18)


def rock(x,y,z,w,h,d):
    phase=rng.random()*tau
    def point(u,v):
        t=u*tau
        f=1+.15*sin(3*t+phase)+.069*sin(7*t+v)+.035*sin(13*t)
        r=cos(v*pi*.5)*f
        return x+w*r*cos(t)+v*.2*w, y+h*(sin(v*pi*.5)+.28*r*cos(t+phase)),z-d*r*sin(t)
    grid('wet' if h<.62 else 'gneiss',24,6,point)


def hills(r,offset,scale):
    def peak(u,v):
        a=(u-.5)*tau
        ridge=sin(7*a+offset)*.3+sin(12*a+offset)*.18+.11*sin(29*a)+.05*sin(58*a)+.035*sin(139*a)+.026*sin(256*a)
        height=r*max(.001,.081+ridge*.15)*scale
        reach=r*(.77+.23*v+.025*sin(a*13+v*4))
        return reach*sin(a),v*(height+2)-2,-reach*cos(a)
    grid('distant',640,7,peak)


for i in range(36):
    a=i*2.3999
    r=sqrt(i/36)
    rock(-3+4.1*r*cos(a),-.41,-1.5+r*3.3*sin(a),1.24,rng.uniform(1.9,2.57)*(1-r*.51),1.14)
for i in range(39):
    a=rng.random()*tau
    r=rng.uniform(4.2,8)
    rock(-3+r*cos(a),-.26,-1.5+r*sin(a),rng.uniform(.25,1.),rng.uniform(.34,.82),.59)
for i in range(17):
    x=rng.uniform(-6.1,-4.44)
    z=rng.uniform(-2.4,-.75)
    y=1.12
    h=rng.uniform(1.2,2.4)
    for j in range(4):
        base=y+h*(j*.16)
        lathe('pine',x,z,[(.26*h*(1-j*.16),base),(.003,base+h*(.53-j*.039))],10)
station(-2.74,-1.45)
hills(112,.3,1.4)
hills(68,1.84,.63)
for x,z,s in [(4.9,-5.9,1.),(9.,-14.,.67),(-13.,-16.,.66)]:
    grid('iron',30,3,lambda u,v:(x+cos(tau*u)*s*(.7+.4*v),.09+s*v*.33,z-.34*s*sin(tau*u)*v))
    tube('iron',(x,.2,z),(x,3.24*s,z),.023)
    for side,dy,dx in [(-1,3.14,1.05),(1,2.6,.73)]:
        grid('lime' if side<0 else 'saffron',10,7,lambda u,v:(x+s*side*(.04+u*dx*(1-v)),s*(.64+v*(dy-.64)),z+s*(.23*sin(pi*u)*(1-v)+.2*side*u)))
for i in range(8):
    x=rng.uniform(-.66,6)
    y=rng.uniform(4.5,7.65)+.45*x
    z=rng.uniform(-6,-1)
    for side in (-1,1):
        grid('iron',9,1,lambda u,v:(x+side*.37*u,y+.13*sin(2.72*u)+.03*v*(1.-u),z+.09*v+.1*side*u))
mesh('headland','XD / build-headland.py')
file=dict(version=1,id='headland',title='岬角晨光',description='切换日照，观察塔身、云和水面的光色。拖动时间比较波峰和云层位置。关闭雾、云或波浪可单独对照。',physics=False,model='headland.glb',
          camera=dict(target=[.15,3.53,-1.4],yaw=.032,pitch=.048,distance=17.8,fov_y_degrees=39),
          lighting=dict(sun=[.294,.133,-.96],intensity=5.6,background=[.37,.6,.81],shadow_extent=15),
          render=dict(path='forward',channel='beauty',width=960,height=600,exposure=-.95,samples=128,smooth=True,
                      environment=dict(time_s=3.25,cloud_cover=.64,cloud_steps=16,sea_level_m=0.,wave_strength=.88,
                                       water=True,fog_per_m=.008,absorption_per_m=[.34,.0565,.00922])),
          geometry=dict(spheres=[],blocks=[]))
(ROOT/'headland.json').write_text(json.dumps(file,indent=2,ensure_ascii=False)+'\n')
