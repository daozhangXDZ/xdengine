"""Check unexposed sensor values and multi-frame motion with only the standard library."""
from array import array
from pathlib import Path
from statistics import mean, median, pstdev
import json
import math
import os
import struct
import subprocess
import sys
import zlib

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT/'artifacts'/'imaging'
OUT.mkdir(exist_ok=True,parents=True)
XD = (ROOT/os.environ.get('XD_BIN','target/release/xd')).resolve()
RESULT = {}


def call(*args,ok=True):
    proc = subprocess.run([str(XD),*map(str,args)],capture_output=True,text=True,cwd=ROOT)
    if (proc.returncode==0)!=ok:
        raise AssertionError((args,proc.stdout[:900],proc.stderr[:900]))
    return json.loads(proc.stdout)['data' if ok else 'error']


def load(path):
    header,size,order,raw = path.read_bytes().split(b'\n',3)
    data=array('f')
    data.frombytes(raw)
    if sys.byteorder=='big':
        data.byteswap()
    w,h=map(int,size.split())
    assert header==b'PF' and order==b'-1.0' and len(data)==w*h*3 and all(map(math.isfinite,data))
    return data


def render(tag,scene,*args):
    path=OUT/(tag+'.pfm')
    data=call('render',scene,'--linear',path,'--out',OUT/(tag+'.png'),
              *[arg for edit in args for arg in ['--set',edit]])
    return load(path),data['stats']


def diff(x,y):
    assert len(x)==len(y)
    return sum(abs(a-b) for a,b in zip(x,y))/len(x)


def record(tag,scene,frames=2,channels='beauty',*args):
    path=OUT/tag
    r=call('sequence',scene,'--frames',frames,'--aovs',channels,'--out',path,*args)
    manifest=json.loads(Path(r['manifest']).read_text())
    assert manifest['frames']==frames and len(manifest['tracks'])==r['tracks']
    return manifest


def frame(tag,channel,index,eye='C'):
    return load(OUT/tag/f'{eye}-{channel}-{index:05}.pfm')


def save(name,source):
    path=OUT/(name+'.json')
    path.write_text(json.dumps(source))
    return path


def gray_reference():
    a=['/render/path="reference"','/render/samples=8','/render/width=160','/render/height=100']
    low,_=render('reference-a','studio',*a,'/render/exposure=-2')
    high,_=render('reference-b','studio',*a,'/render/exposure=2')
    mae=diff(low,high)
    assert max(high)>1. and mae<1e-5
    RESULT['linear_reference']={'exposure_mae':mae,'peak':max(high)}


def png_chunk(kind,data):
    return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))


def test_mesh(count,wrap,nearest=True):
    # Last vertex uses index 65536 on the wide path. Same UV at all vertices.
    index=count-1
    points=struct.pack('<5f',-2,-2,0,1.25,.5)+struct.pack('<5f',2,-2,0,1.25,.5)
    points+=bytes((count-3)*20)+struct.pack('<5f',0,2,0,1.25,.5)
    wide=count>65536
    indices=struct.pack('<III' if wide else '<HHH',0,1,index)
    img=b'\x89PNG\r\n\x1a\n'+png_chunk(b'IHDR',struct.pack('>IIBBBBB',2,1,8,2,0,0,0))
    img+=png_chunk(b'IDAT',zlib.compress(bytes([0,128,0,0,0,255,0])))+png_chunk(b'IEND',b'')
    data=points+indices
    data+=bytes(-len(data)%4)
    offset=len(data)
    data+=img
    data+=bytes(-len(data)%4)
    doc=dict(asset=dict(version='2.0'),scene=0,scenes=[dict(nodes=[0])],nodes=[dict(mesh=0)],
        meshes=[dict(primitives=[dict(attributes=dict(POSITION=0,TEXCOORD_0=1),indices=2,material=0)])],
        buffers=[dict(byteLength=len(data))],bufferViews=[
            dict(buffer=0,byteOffset=0,byteLength=len(points),byteStride=20),
            dict(buffer=0,byteOffset=len(points),byteLength=len(indices)),
            dict(buffer=0,byteOffset=offset,byteLength=len(img))],
        accessors=[
          dict(bufferView=0,componentType=5126,type='VEC3',count=count,min=[-2,-2,0],max=[2,2,0]),
          dict(bufferView=0,byteOffset=12,componentType=5126,type='VEC2',count=count),
          dict(bufferView=1,componentType=5125 if wide else 5123,type='SCALAR',count=3)],
        images=[dict(bufferView=2,mimeType='image/png')],textures=[dict(sampler=0,source=0)],
        samplers=[dict(wrapS=wrap,wrapT=33071,minFilter=9728,magFilter=9728 if nearest else 9729)],
        materials=[dict(pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))])
    raw=json.dumps(doc).encode()
    raw+=b' '*(-len(raw)%4)
    header=struct.pack('<4sIII4s',b'glTF',2,28+len(raw)+len(data),len(raw),b'JSON')
    (OUT/'fixture.glb').write_bytes(header+raw+struct.pack('<I4s',len(data),b'BIN\0')+data)


def chart():
    scene=call('inspect','studio')['scene']
    scene.update(physics=False,geometry=dict(spheres=[],blocks=[]),model='fixture.glb')
    scene['camera'].update(target=[0,0,0],yaw=0,pitch=0,distance=3,fov_y_degrees=45)
    scene['lighting']['background']=[.18]*3
    scene['render'].update(width=320,height=200,channel='albedo',exposure=0)
    config=save('fixture',scene)
    results=[]
    for i,(count,wrap) in enumerate([(3,10497),(65537,10497),(3,33071),(3,33648)]):
        test_mesh(count,wrap)
        pixels,stats=render('texture'+str(i),config)
        assert stats['raster']['u32_batches']==int(count>65536)
        j=(100*320+160)*3
        results.append(list(pixels[j:j+3]))
    red=((128/255+.055)/1.055)**2.4
    assert abs(results[0][0]-red)<.002 and diff(results[0],results[1])<1e-6
    assert all(rgb[1]>.999 and rgb[0]<.001 for rgb in results[2:])
    RESULT['glb']={'u16_u32_clamp_mirror':results,'red_reference':red}
    # Parallel cameras on two sides of a central plane at z=0.
    scene['model']=None
    scene['render']['channel']='beauty'
    scene['geometry']['blocks']=[dict(center=[x,0,z],half_size=[.16,.16,.01],
        material=dict(base_color=[.72,.41,.15],metallic=0,roughness=.72)) for x,z in [(-.65,1),(0,0),(.95,-1)]]
    config=save('targets',scene)
    record('eyes',config,1,'beauty,object_id,depth_meters','--ipd-mm',64,'--pq-white',203)
    eye_data=[]
    for side in ['L','R']:
        pixels=frame('eyes','object_id',0,side)
        depth=frame('eyes','depth_meters',0,side)
        paths=OUT/'eyes'/f'{side}-beauty-00000-pq.png'
        data=paths.read_bytes()
        assert data[24:26]==bytes([16,2]) and b'cICP\x09\x10\x00\x01' in data
        i=data.index(b'IDAT')-4
        body=b''
        while data[i+4:i+8]==b'IDAT':
            size=struct.unpack('>I',data[i:i+4])[0]
            body+=data[i+8:i+8+size]
            i+=size+12
        rgb=struct.unpack('>HHH',zlib.decompress(body)[1:7])
        gray=frame('eyes','beauty',0,side)[0]
        # Independent inverse PQ. Recover nits from the first (background) code.
        m=(rgb[0]/65535)**(32/2523)
        decoded=10000*(max(m-3424/4096,0)/(2413/128-m*2392/128))**(16384/2610)
        assert abs(decoded-203*gray)<.03 and abs(gray-.18)<.001 and max(rgb)==min(rgb)
        centers=[]
        for uid in (1,2,3):
            # Separate silhouettes have no inter-object MSAA mixtures.
            weights=[(i,pixels[i+2]) for i in range(0,len(pixels),3)
                     if pixels[i+2]>0 and pixels[i]==uid*pixels[i+2]]
            n=sum(w for _,w in weights)
            centers.append([sum(w*(i//3%320+.5) for i,w in weights)/n,
                            sum(w*(i//3//320+.5) for i,w in weights)/n])
            d=median(depth[i] for i,w in weights if w==1)
            assert abs(d-(uid+.99))<.004
        eye_data.append(centers)
    disparity=[a[0]-b[0] for a,b in zip(*eye_data)]
    dy=max(abs(a[1]-b[1]) for a,b in zip(*eye_data))
    expected=[100/math.tan(math.pi/8)*.064*(1/d-1/3) for d in (1.99,2.99,3.99)]
    assert disparity[0]>0>disparity[2] and dy<.5 and max(abs(a-b) for a,b in zip(disparity,expected))<.5
    RESULT['stereo']={'disparity_px':disparity,'expected_px':expected,'vertical_max_px':dy,
                      'pq_code':rgb[0],'pq_nits':decoded,'linear_gray':gray}


def stroke_offsets(w,h,current,previous,ids,before,speed,hist):
    """Compare the centroid of visible hatch marks with the previous image
    pulled into this frame. Work in PFM (positive y is up)."""
    warped={}
    for j in range(0,len(current),3):
        if ids[j]<=12 or hist[j]<.99 or ids[j]%1:
            continue
        x=j//3%w-speed[j]
        y=j//3//w+speed[j+1]
        if not (0<=x<w-1 and 0<=y<h-1):
            continue
        k=(int(y)*w+int(x))*3
        corners=(k,k+3,k+w*3,k+w*3+3)
        if any(before[t]!=ids[j] or before[t+2]!=1 for t in corners):
            continue
        a,b=x-int(x),y-int(y)
        warped[j]=sum(previous[t]*wt for t,wt in zip(corners,((1-a)*(1-b),a*(1-b),(1-a)*b,a*b)))
    samples=[]
    for j in warped:
        if current[j]<.016 or not 2<=j//3%w<w-2 or not 2<=j//3//w<h-2:
            continue
        for axis in (3,3*w):
            # Require a visible local maximum and a five-pixel same-object strip.
            if current[j]<=current[j-axis] or current[j]<=current[j+axis]:
                continue
            strip=[j+axis*delta for delta in range(-2,3)]
            if any(t not in warped or ids[t]!=ids[j] for t in strip):
                continue
            def center(values):
                return sum(k*values[t] for k,t in enumerate(strip,-2))/sum(values[t] for t in strip)
            # A disappearing stroke is a failed match, not a zero displacement.
            samples.append(abs(center(current)-center(warped)) if sum(warped[t] for t in strip)>.001 else 4.)
    samples.sort()
    assert len(samples)>25, len(samples)
    return dict(count=len(samples),median_px=median(samples),p95_px=samples[int(.95*len(samples))],
                over_one_px=sum(x>1 for x in samples))


def ink():
    w,h=480,300
    size=['--set',f'/render/width={w}','--set',f'/render/height={h}']
    record('static','passage',2,'reprojection',*size)
    first=frame('static','reprojection',0)
    last=frame('static','reprojection',1)
    assert not max(first[0::3])
    valid=sum(last[0::3])/sum(last[1::3])
    assert valid>.95
    camera=['--orbit',.62,'--pan',.56,'--zoom',-1.1,'--fps',30]
    record('track','passage',5,'beauty,reprojection,motion,object_id,depth_meters',*size,*camera)
    record('single','passage',5,'beauty',*size,*camera,'--set','/render/stroke_history=0')
    record('outline','passage',5,'beauty',*size,*camera,'--set','/render/stroke_history=0','--set','/render/shading/ink_width=0')
    record('plain','passage',5,'beauty',*size,*camera,'--set','/render/shading/hatch=0')
    record('cut','passage',2,'reprojection',*size,'--orbit',30)
    assert not max(frame('cut','reprojection',1)[::3])
    metrics=[]
    for i in range(5):
        hist=frame('track','reprojection',i)
        beauty=frame('track','beauty',i)
        plain=frame('plain','beauty',i)
        hatch=[sum(abs(a-b) for a,b in zip(beauty[j:j+3],plain[j:j+3])) if j%3==0 else 0 for j in range(len(beauty))]
        now=frame('single','beauty',i)
        off=frame('outline','beauty',i)
        ids=frame('track','object_id',i)
        speed=frame('track','motion',i)
        depth=frame('track','depth_meters',i)
        widths=[]
        # Apparent width across the first upright bar, away from the rivets.
        for y in range(h*3//4,h*9//10):
            stripe=range(y*w*3,(y+1)*w*3,3)
            samples=[j for j in stripe if ids[j]>0 and ids[j]==ids[j+2] and ids[j+2]==1]
            if samples:
                edge=min(samples)
                if edge>y*w*3+12:
                    widths.append(sum(abs(now[j+2]-off[j+2])>.01 for j in range(edge-12,edge+12,3)))
        row=dict(valid=sum(hist[::3])/sum(hist[1::3]),coverage=mean(hist[2::3]),width_px=median(widths),mae=diff(now,beauty))
        if i:
            before=frame('track','object_id',i-1)
            row['hatch']=stroke_offsets(w,h,hatch,last_hatch,ids,before,speed,hist)
            assert row['hatch']['p95_px']<1, row['hatch']
            rejected=accepted=0
            offsets=[]
            # Project the current visible static surface into the previous
            # camera independently from the submitted transforms, top-left origin.
            focal=h*.5/math.tan(math.radians(16))
            yaw=-.44+.62*i/30
            old_yaw=yaw-.62/30
            pitch=.2
            sn,cs=math.sin(pitch),math.cos(pitch)
            for j in range(0,len(ids),3):
                if hist[j+1]!=1:
                    continue
                x=j//3%w+.5
                y=h-j//3//w-.5
                z=depth[j]
                if ids[j]>12:
                    ox,oy=round(x-speed[j]-.5),round(y-speed[j+1]-.5)
                    if 1<=ox<w-1 and 1<=oy<h-1:
                        k=((h-1-oy)*w+ox)*3
                        if all(0<before[k+dk]<=12 and before[k+dk+2]==1 for dk in (0,-3,3,-w*3,w*3)):
                            rejected+=1
                            accepted+=int(hist[j]>.25)
                if j%21 or hist[j]<.99 or ids[j]%1:
                    continue
                ax=(x-w*.5)*z/focal
                ay=(h*.5-y)*z/focal
                az=6.48-1.1*i/30-z
                bz=az*cs-ay*sn
                bx=ax*math.cos(yaw)+bz*math.sin(yaw)+.56/30
                by=ay*cs+az*sn
                wz=-ax*math.sin(yaw)+bz*math.cos(yaw)
                rx=bx*math.cos(old_yaw)-wz*math.sin(old_yaw)
                rz=bx*math.sin(old_yaw)+wz*math.cos(old_yaw)
                d=6.48-1.1*(i-1)/30-by*sn-rz*cs
                px=w*.5+focal*rx/d
                py=h*.5-focal*(by*cs-rz*sn)/d
                offsets.append(math.hypot(px-x+speed[j],py-y+speed[j+1]))
            row.update(revealed=rejected,leaked=accepted,p95_reprojection_px=sorted(offsets)[int(.95*len(offsets))])
            assert row['p95_reprojection_px']<.5 and not accepted
        last_hatch=hatch
        metrics.append(row)
    assert sum(r.get('revealed',0) for r in metrics)>0 and metrics[1]['mae']>1e-6
    assert max(abs(a['width_px']-b['width_px']) for a,b in zip(metrics,metrics[1:]))<=2
    RESULT['ink']={'static':valid,'track':metrics,'cut':0,
                   'width_jump_px':max(abs(a['width_px']-b['width_px']) for a,b in zip(metrics,metrics[1:]))}


def sea_interface():
    # A still sea, no directional light and no aerial extinction isolate the
    # refracted bulk term and unpolarized Fresnel against a known dim sky.
    scene=call('inspect','headland')['scene']
    scene['model']=None
    scene['geometry']=dict(blocks=[],spheres=[dict(center=[50,5,0],radius=.4,
        material=dict(base_color=[1]*3,metallic=0,roughness=.4))])
    scene['lighting']['intensity']=0
    scene['render'].update(width=65,height=65)
    env=scene['render']['environment']
    env.update(cloud_steps=0,wave_strength=0,fog_per_m=0)
    scene['camera'].update(target=[0,0,0],distance=10,yaw=0)
    tests=[]
    for incidence in (5,45,80):
        theta=math.radians(incidence)
        scene['camera']['pitch']=math.pi/2-theta
        pixels,_=render('sea-'+str(incidence),save('flat-sea',scene))
        index=3*(32*65+32)
        got=list(pixels[index:index+3])
        transmitted=math.asin(math.sin(theta)/1.333)
        # Equivalent trigonometric form, independent of the shader's ratios.
        rs=math.sin(theta-transmitted)/math.sin(theta+transmitted)
        rp=math.tan(theta-transmitted)/math.tan(theta+transmitted)
        fresnel=(rs**2+rp**2)*.5
        path=4.5/math.cos(transmitted)
        rgb=[(1-fresnel)*body*.2*math.exp(-k*path)+fresnel*air
             for air,body,k in zip((.006,.012,.031),(.13,.26,.28),env['absorption_per_m'])]
        error=max(abs(x-y) for x,y in zip(got,rgb))
        assert error<.00006,(incidence,got,rgb)
        tests.append(dict(deg=incidence,reflectance=fresnel,path_m=path,rgb=got,expected=rgb,max_error=error))
    RESULT['sea_interface']=tests


def cloud_continuity():
    # Sky only, above the left ridge. Interchanging the Y/Z lattice
    # interpolation weights creates bands, even at high step counts.
    data,_=render('clouds','headland')
    def green(x,y):
        return data[((599-y)*960+x)*3+1]
    rms=pstdev(green(x,y-1)-2*green(x,y)+green(x,y+1) for y in range(1,125) for x in range(140))
    variation=pstdev(green(x,y) for y in range(126) for x in range(140))
    assert rms<.003 and variation>.02,(rms,variation)
    RESULT['clouds']=dict(green_sd=variation,second_difference_sd=rms)


def coast():
    size=['/render/width=384','/render/height=240']
    a,stats=render('coast','headland',*size)
    b,_=render('coast-replay','headland',*size)
    assert diff(a,b)<1e-6
    table={}
    for key,value in [('wave_strength',0),('cloud_steps',0),('cloud_cover',0),('fog_per_m',0),('time_s',25),('water','false'),('sun','[0.3,1,-0.2]')]:
        field='/lighting/sun' if key=='sun' else '/render/environment/'+key
        alt,_=render(key,'headland',*size,field+'='+str(value))
        table[key]=diff(a,alt)
        assert table[key]>1e-4,key
    # Ridge silhouette, excluding the tower, foreground rocks and wave glints.
    # PFM stores the bottom row first. Use RMS contrast in scene-linear light.
    def contrast(image):
        def luminance(x,y):
            j=((239-y)*384+x)*3
            return sum(c*w for c,w in zip(image[j:j+3],(.2126,.7152,.0722)))
        return pstdev(luminance(x,y) for y in range(82,121) for x in range(175,223))
    clear=contrast(load(OUT/'fog_per_m.pfm'))
    mist=contrast(a)
    assert 0 < mist < .85*clear, (mist,clear)
    table['ridge_rms']=dict(clear=clear,fog=mist)
    table['height']=stats['environment']['height_at_origin_m']
    assert abs(table['height']+.110564)<.0001
    RESULT['environment']=table


def layers():
    # Reverse the physical order via the viewpoint and the draw order via the asset.
    path=ROOT/'web/scenes/vitrail.glb'
    raw=path.read_bytes()
    n=struct.unpack_from('<I',raw,12)[0]
    doc=json.loads(raw[20:20+n])
    prim=doc['meshes'][0]['primitives']
    prim.reverse()
    encoded=json.dumps(doc,separators=(',',':')).encode()
    encoded+=b' '*(-len(encoded)%4)
    assert len(encoded)==n
    (OUT/'reverse.glb').write_bytes(raw[:20]+encoded+raw[20+n:])
    scene=call('inspect','vitrail')['scene']
    scene['model']='reverse.glb'
    rev=save('reverse',scene)
    sz=['/render/width=320','/render/height=200']
    edit=[*sz,'/camera/pitch=0','/render/channel="albedo"']
    front,stats=render('blend','vitrail',*edit,'/camera/yaw=0')
    reversed_order,_=render('blend-order',rev,*edit,'/camera/yaw=0')
    back,_=render('blend-back','vitrail',*edit,'/camera/yaw=3.14159265')
    orange=([.93,.18,.028],.69)
    teal=([.01,.45,.55],.52)
    errors=[]
    for image,pair in [(front,[orange,teal]),(back,[teal,orange])]:
        rgb=scene['lighting']['background']
        for dye,alpha in pair:
            rgb=[x*alpha+(1-alpha)*y for x,y in zip(dye,rgb)]
        k=3*(100*320+160)
        errors.append(max(abs(x-y) for x,y in zip(rgb,image[k:k+3])))
    assert max(errors)<.002 and stats['raster']['blended_draws']==2,errors
    assert diff(front,reversed_order)<1e-6
    light,_=render('cutout','vitrail',*sz,'/render/channel="direct"')
    solid,stats=render('solid','vitrail',*sz,'/render/channel="direct"','/render/alpha_layers=false')
    # Floor to the left of the fixture in the lower part of the image.
    opened=sum(light[j]>solid[j]+.01 for y in range(11,51) for j in range(y*960+30,y*960+276,3))
    assert opened>30 and stats['raster']['blended_draws']==0,opened
    call('validate','vitrail','--set','/render/shading={"model":"ggx","furnace":false,"multiple_scattering":true}',ok=False)
    RESULT['alpha']={'worst_rgb_error':errors,'order_mae':diff(front,reversed_order),'shadow_floor_pixels':opened}


def water():
    # Pure-water absorption at 650, 550 and 450 nm, Sea-Bird ac Meter protocol p.39.
    # Equal IOR isolates bulk absorption from the interface transmission factor.
    scene=call('inspect','orbis')['scene']
    scene['render'].update(width=65,height=65,samples=16,smooth=False)
    scene['camera'].update(yaw=0,pitch=0,distance=7,fov_y_degrees=10,target=[0,0,0])
    sigma=[.340,.0565,.00922]
    slab=dict(center=[0,0,0],half_size=[2,2,1],material=dict(base_color=[.1]*3,metallic=0,roughness=.4))
    scene['geometry']=dict(spheres=[],blocks=[slab])
    scene['optics'].update(media=[dict(target=dict(block=0),ior=1,absorption_per_m=sigma)],decals=[],
        constant_environment=[1]*3,probe='transmittance',radiance_clamp=0)
    readings=[]
    for length in [1,5,10]:
        slab['half_size'][2]=length/2
        data,_=render('water-'+str(length),save('water-slab',scene))
        j=(32*65+32)*3
        got=list(data[j:j+3])
        expected=[math.exp(-val*length) for val in sigma]
        error=max(abs(a-b) for a,b in zip(got,expected))
        assert error<.0001,(got,expected)
        readings.append(dict(m=length,transmission=got,expected=expected,max_error=error))
    RESULT['water']=readings


if __name__=='__main__':
    for fn in [layers,water,gray_reference,chart,ink,coast,sea_interface,cloud_continuity]:
        fn()
        print(fn.__name__,'passed',flush=True)
    call('validate','passage','--set','/render/stroke_history=1',ok=False)
    call('validate','headland','--set','/render/environment/fog_per_m=-1',ok=False)
    call('sequence','kinetic','--fps',47,ok=False)
    call('sequence','kinetic','--frames',2,'--tick',3600,ok=False)
    (OUT/'checks.json').write_text(json.dumps(RESULT,indent=2)+'\n')
