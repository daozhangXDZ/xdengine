"""Read back actual Forward outputs, light lists and replay tracks on one adapter."""
from array import array
from copy import deepcopy
import json
import math
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SCENES = ROOT/'web'/'scenes'
OUT = ROOT/'artifacts'/'pipeline'
OUT.mkdir(parents=True, exist_ok=True)
XD = ROOT/os.environ.get('XD_BIN','target/release/xd')
RESULT = {}


def call(*args, error=None):
    proc = subprocess.run([str(XD),*map(str,args)],capture_output=True,text=True,cwd=ROOT)
    if bool(proc.returncode) != bool(error):
        raise AssertionError((args,proc.stdout[:450],proc.stderr[:600]))
    result = json.loads(proc.stdout)
    if error:
        assert error in result['error']['message'], result
    else:
        return result['data']


def scene(name, width=192, height=120):
    data = json.loads((SCENES/(name+'.json')).read_text())
    data['render'].update(width=width,height=height)
    data['render'].setdefault('pipeline',{})
    if data.get('model'):
        shutil.copyfile(SCENES/data['model'],OUT/data['model'])
    return data


def source(tag, data):
    path = OUT/(tag+'.json')
    path.write_text(json.dumps(data,ensure_ascii=False,indent=2)+'\n')
    return path


def pfm(path):
    fmt, size, order, raw = path.read_bytes().split(b'\n',3)
    values = array('f')
    values.frombytes(raw)
    if sys.byteorder == 'big':
        values.byteswap()
    assert fmt==b'PF' and order==b'-1.0'
    assert len(values)==math.prod(map(int,size.split()))*3 and all(map(math.isfinite,values))
    return values


def render(tag,data,channel='beauty',audit=False,**policy):
    data=deepcopy(data)
    data['render']['channel']=channel
    data['render']['pipeline'].update(policy)
    path=OUT/(tag+'.pfm')
    report=call('render',source(tag,data),'--out',OUT/(tag+'.png'),'--linear',path,
                '--audit','on' if audit else 'off')
    if audit:
        assert report['audit']['missing']==0, (tag,report['audit'])
    return pfm(path),report


def adjacent_hdr(x,y):
    # Only the observed binary16 interval at 2..4, never arbitrary close f32s.
    if min(x,y)<2 or max(x,y)>4:
        return False
    pair=struct.pack('<ee',x,y)
    left,right=struct.unpack('<HH',pair)
    return abs(left-right)==1 and struct.unpack('<ee',pair)==(x,y)


def compare(a,b,label,*,light_grid=False):
    assert len(a)==len(b)
    total=maximum=0
    adjacent=0
    for x,y in zip(a,b):
        delta=abs(x-y)
        if delta>0.001:
            assert light_grid and adjacent_hdr(x,y), (label,x,y,delta)
            adjacent+=1
        maximum=max(maximum,delta)
        total+=delta
    assert total/len(a)<1e-5, (label,maximum,total/len(a))
    result=dict(max_abs=maximum,mae=total/len(a))
    if light_grid:
        result['adjacent_hdr_channels']=adjacent
    return result


def compare_scene(a, b, label, data, channel):
    # Replaying the same clustered draw can round one HDR component to either
    # adjacent binary16 value. Keep non-color AOVs and non-grid draws strict.
    grid = (channel == 'beauty' and bool(data['lighting'].get('local'))
            and data['render']['pipeline'].get('lights') in ('tiled', 'clustered'))
    return compare(a, b, label, light_grid=grid)


def sequence(tag,data,**policy):
    data=deepcopy(data)
    data['render']['pipeline'].update(policy)
    report=call('sequence',source(tag,data),'--out',OUT/tag,'--frames',3,'--fps',30,'--orbit',.21)
    frames=json.loads(Path(report['manifest']).read_text())['tracks'][0]['frames']
    return frames,[pfm(OUT/tag/(frame['stem']+'.pfm')) for frame in frames]


def driver():
    cases={}
    for name in ['studio','arcade','passage','crossing']:
        args=['--tick',196] if name=='crossing' else []
        report=call('recover',name,*args)
        old,new=report['before'],report['stats']
        assert old['scene_submitted'] and new['scene_submitted'] and report['stale_rejected']
        assert old['device_generation']!=new['device_generation']==report['device']['generation']
        assert not new['raster']['history_valid'] and new['submitted_frames']==1
        assert report['max_linear_error']<.001 and not report['device']['timestamps']['enabled']
        if name=='crossing':
            assert old['motion']==new['motion'] and new['motion']['tick']==196
        cases[name]=dict(max_abs=report['max_linear_error'],stale_rejected=True,physics_ticks=new['physics_ticks'])
    call('render','studio','--max-dimension',512,error='dimension requires')
    call('render','arcade','--max-bindings',15,error='bindings requires')
    for name in ['studio','orbis']:
        args=['render',name,'--set','/render/path="reference"','--set','/render/samples=1',
              '--set','/render/width=32','--set','/render/height=32','--out',OUT/(name+'-budget.png')]
        call(*args,'--max-bindings',1,error='bindings requires 2')
        call(*args,'--max-bindings',2)
    call('render','studio','--audit','on',error='requires tiled')
    call('validate','arcade','--set','/render/pipeline/tile=7',error='pipeline')
    call('validate','arcade','--set','/render/pipeline/tile=8','--set','/render/pipeline/capacity=128',
         '--set','/render/pipeline/slices=32',error='64 MiB')
    for edit in ['/lighting/local/1/id="lamp_00"','/lighting/local/0/candela=-1',
                 '/lighting/local/0/spot/outer_deg=7','/lighting/local/0/spot/direction=[0,0,0]']:
        call('validate','arcade','--set',edit,error='/lighting/local')
    profile=call('bench','arcade','--timestamps','on','--frames',90,'--warmup',20)
    assert len(profile['host_wait_ms'])==len(profile['host_submit_ms'])==90
    for a,b,c in zip(profile['host_wait_ms'],profile['host_submit_ms'],profile['frame_ms']):
        assert abs(a+b-c)<1e-6
    gpu=profile['gpu_main_ms']
    if gpu:
        assert gpu['valid']+gpu['rejected']==90 and gpu['p95']>=gpu['p50']>0
    assert profile['stats']['pipeline']['compiled']=={'render':3,'compute':2}
    RESULT['short_profile']=dict(startup_ms=profile['startup_ms'],gpu_valid=gpu['valid'] if gpu else 0,
                           **{k:sorted(profile[k])[85] for k in ['host_wait_ms','host_submit_ms','frame_ms']})
    RESULT['device']=report['device']
    RESULT['recovery']=cases


def graph():
    result={}
    for name in ['studio','mirror','wax','ink','passage','headland','arcade']:
        data=scene(name)
        row=result[name]={}
        for channel in ['beauty','depth_meters']:
            ref,base=render(name+'-'+channel,data,channel,schedule='fixed',store='discard')
            scheduled,sg=render(name+'-'+channel+'-graph',data,channel,schedule='graph',store='discard')
            stored,st=render(name+'-'+channel+'-store',data,channel,schedule='graph',store='retain')
            g=sg['stats']['pipeline']['graph']
            assert g['schedule']=='graph' and g['discardable_bytes']>0
            assert g['external_memory_traffic_bytes'] is None
            assert st['stats']['pipeline']['graph']['discardable_bytes']==0
            assert base['stats']['pipeline']['graph']['schedule']=='fixed'
            assert all(0<=r['first']<=r['last']<=len(g['passes']) for r in g['resources'])
            assert 'Display' in g['passes'] and any(r['name']=='linear_hdr' for r in g['resources'])
            if name=='wax':
                assert 'Horizontal' in g['passes'] and 'Vertical' in g['passes']
                assert next(r for r in g['resources'] if r['name']=='msaa')['last_use']=='Vertical'
            row[channel]={'graph':compare_scene(ref,scheduled,name,data,channel),
                          'retain':compare_scene(scheduled,stored,name,data,channel)}
        row.update(passes=g['passes'],discardable_bytes=g['discardable_bytes'],peak_live_bytes=g['peak_live_bytes'])
    a,x=sequence('history-fixed',scene('passage'),schedule='fixed',store='retain')
    b,y=sequence('history-graph',scene('passage'),schedule='graph')
    for stamps in (a,b):
        assert [f['history_valid'] for f in stamps]==[False,True,True]
    result['history']=[compare(u,v,'history') for u,v in zip(x,y)]
    RESULT['schedules']=result


def mirror_model(data):
    model=OUT/data['model']
    raw=model.read_bytes()
    n=struct.unpack_from('<I',raw,12)[0]
    doc=json.loads(raw[20:20+n])
    roots=doc['scenes'][doc.get('scene',0)]
    doc['nodes'].append(dict(scale=[-1,1,1],children=roots['nodes']))
    roots['nodes']=[len(doc['nodes'])-1]
    chunk=json.dumps(doc,separators=(',',':')).encode()
    chunk+=b' '*(-len(chunk)%4)
    tail=raw[20+n:]
    data['model']='reflected.glb'
    (OUT/data['model']).write_bytes(struct.pack('<4sIII4s',b'glTF',2,20+len(chunk)+len(tail),
                                               len(chunk),b'JSON')+chunk+tail)


def indirect():
    cases={}
    for name in ['sweep','camera','arcade','wax','vitrail']:
        row=cases[name]={}
        data=scene(name)
        if name=='camera':
            mirror_model(data)
        for channel in ['beauty','depth_meters','normal','object_id','albedo','roughness']:
            tag=name+'-gpu-'+channel
            ref,a=render(tag+'-direct',data,channel)
            n=a['stats']['pipeline']['candidates']
            buf,b=render(tag,data,channel,submission='indirect',indirect_capacity=n,schedule='graph')
            p=b['stats']['pipeline']
            assert p['submitted_instances']==n and n>0 and max(ref)>0
            if name=='vitrail':
                assert p['direct_fallback']=='transparent sorting' and p['submission']=='direct'
            else:
                assert p['submission']=='indirect' and p['indirect_bytes']>0
            row[channel]=compare_scene(ref,buf,tag,data,channel)
        row.update(instances=n,bytes=p['indirect_bytes'],fallback=p['direct_fallback'])
    data=scene('sweep')
    ref,_=render('sweep-id',data,'object_id')
    assert set(range(1,36))<=set(ref[0::3])
    back,r=render('sweep-capacity',data,'object_id',submission='indirect',indirect_capacity=34)
    assert r['stats']['pipeline']['direct_fallback']=='capacity'
    compare(ref,back,'fallback')
    for mode in ['indirect','direct']:
        empty,r=render('blank-'+mode,data,'object_id',submission=mode,hide_instances=True)
        assert max(empty)==0 and r['stats']['pipeline']['submitted_instances']==0
        assert r['stats']['pipeline']['candidates']>0 and r['stats']['raster']['triangles']==0
    a,x=sequence('crossing-cpu',scene('crossing'),submission='direct')
    b,y=sequence('crossing-gpu',scene('crossing'),submission='indirect',schedule='graph')
    assert all('Prepare' in f['passes'] for f in b)
    cases['motion']=[compare(u,v,'crossing') for u,v in zip(x,y)]
    RESULT['submission']=cases


def lamp(id='lamp',position=(0,0,1),cd=2.0):
    return dict(id=id,position=list(position),color=[1,1,1],candela=cd,range_m=8)


def photometry():
    data=scene('studio',65,65)
    data.update(physics=False,camera=dict(target=[0,0,0],yaw=0,pitch=0,distance=6,fov_y_degrees=42))
    data['lighting'].update(intensity=0,background=[0,0,0])
    mat=dict(base_color=[.53,.53,.53],roughness=.75,metallic=0)
    data['geometry']=dict(spheres=[],blocks=[dict(center=[0,0,-.05],half_size=[3,3,.05],material=mat)])
    def center(tag,emitters,channel='direct',**options):
        data['lighting']['local']=emitters
        pixels,stats=render('meter-'+tag,data,channel,**options)
        return pixels[len(pixels)//2],stats['stats']['pipeline']
    def measure(tag,*lights):
        return center(tag,lights)[0]
    zero=measure('off',lamp(cd=0))
    assert zero==0
    curve=[measure(f'{r}m',lamp(position=[0,0,r])) for r in [1,2,3,5,8,9]]
    assert curve[0]>.05 and max(abs(curve[i]*d*d/curve[0]-1) for i,d in enumerate([1,2,3,5]))<.005,curve
    expected=2*(.04/(4*.75**4)+.96*.53)/math.pi
    assert abs(curve[0]-expected)<.001,(curve[0],expected)
    assert curve[-2:]==[0,0]
    other=lamp('low',cd=.72)
    single=measure('low',other)
    total=measure('sum',lamp(),other)
    assert abs(total-curve[0]-single)<.001
    assert abs(total-measure('reverse',other,lamp()))<.001
    assert abs(measure('mixed',lamp(),lamp('black',cd=0))-curve[0])<.001
    cone=[]
    for deg in [0,8,16,23,40]:
        a=math.radians(deg)
        spot=lamp()
        spot['spot']=dict(direction=[math.sin(a),0,-math.cos(a)],inner_deg=10,outer_deg=22)
        cone.append(measure(f'cone-{deg}',spot))
    assert cone[0]==cone[1]>cone[2]>cone[3]==cone[4]==0,cone
    lux={}
    for mode in ['all','tiled','clustered']:
        samples=[]
        for tag,key in [('white',lamp()),('far',lamp(position=[0,0,2])),
                        ('oblique',lamp(position=[math.sqrt(.75),0,.5])),('off',lamp(cd=0))]:
            v,_=center('lux-'+mode+'-'+tag,[key],'local_lux',lights=mode)
            samples.append(v)
        assert all(abs(a-b)<.002 for a,b in zip(samples,[2,.5,1,0])),samples
        lux[mode]=samples
    mat.update(base_color=[0,0,0],metallic=1,roughness=.1)
    black,_=center('lux-black',[lamp()],'local_lux')
    mat.update(base_color=[.53,.53,.53],metallic=0,roughness=.75)
    assert abs(black-2)<.002
    red,_=center('lux-red',[dict(lamp(),color=[1,0,0])],'local_lux')
    assert abs(red-.4252)<.001
    cutoff,_=center('lux-cutoff',[lamp(position=[0,0,8])],'local_lux')
    assert cutoff==0
    RESULT['lux']=dict(paths=lux,black_metal=black,red=red,cutoff=cutoff)
    blocker=dict(center=[.55,0,1],half_size=[.17,.22,.15],material=mat)
    samples={}
    for kind in ['point','spot']:
        light=lamp('key',[1.1,0,2])
        light['shadow']=True
        if kind=='spot':
            light['spot']=dict(direction=[-1.1,0,-2],inner_deg=12,outer_deg=28)
        clear,p=center(kind+'-visible',[light],'local_visibility')
        assert p['updated_views']==p['shadow_views']==(6 if kind=='point' else 1)
        data['geometry']['blocks'].append(blocker)
        blocked,_=center(kind+'-blocked',[light],'local_visibility')
        shadow_lux,_=center(kind+'-shade-lux',[light],'local_lux')
        assert shadow_lux<.01
        dark=measure(kind+'-dark',light)
        bright,_=center(kind+'-disabled',[light],local_shadows=False)
        assert clear>.98 and blocked<.02 and bright>.01 and dark<bright*.02,(kind,clear,blocked,dark,bright)
        samples[kind]=dict(visibility=[clear,blocked],direct=[dark,bright])
        data['geometry']['blocks'].pop()
    too_many=[dict(lamp(str(i)),shadow=True) for i in range(5)]
    data['lighting']['local']=too_many
    call('validate',source('too-many-views',data),error='24 shadow views')
    call('validate',source('no-shadows',data),'--set','/render/pipeline/local_shadows=false')
    hall=scene('arcade')
    a,cache=sequence('reuse',hall)
    b,forced=sequence('refresh',hall,cache_shadows=False)
    assert [r['updated_views'] for r in a]==[2,0,0] and [r['updated_views'] for r in b]==[2,2,2]
    assert 'Local' not in a[1]['passes'] and 'Local' in b[1]['passes']
    diffs=[compare_scene(u,v,'shadow cache',hall,'beauty') for u,v in zip(cache,forced)]
    moving=scene('kinetic')
    moving['lighting']['local']=[dict(lamp('moving',[0,4,1]),shadow=True)]
    motion,_=sequence('casters',moving,schedule='graph')
    assert [r['updated_views'] for r in motion]==[6,6,6]
    RESULT['photometry']=dict(distances_m=[1,2,3,5,8,9],linear=curve,expected_1m=expected,sum_residual=abs(total-curve[0]-single),
                             angles_deg=[0,8,16,23,40],spot=cone,shadows=samples,cache=diffs)


def grid():
    rows={}
    rng=random.Random(513)
    points=[]
    for i in range(1025):
        l=lamp(f'p{i}',[rng.uniform(-4,4),rng.uniform(.05,5.8),rng.uniform(-14,6.5)],rng.uniform(.12,2.0))
        l.update(range_m=rng.uniform(.45,2.15),color=[rng.random() for _ in range(3)])
        if i%5==0:
            l.update(spot=dict(direction=[.1,-1,.3],inner_deg=24,outer_deg=63))
        points.append(l)
    # Include eye-plane, far tail, oblique, non-integral edge tiles and transparent surfaces.
    for count in [0,1,64,256,1024,'sparse','glass','near','overflow','packed']:
        tag=str(count)
        data=scene('vitrail' if count=='glass' else 'arcade',241,151)
        if count=='packed':
            data['lighting']['local']=[dict(lamp(str(i),[0,2,1],cd=.0005),range_m=1.42) for i in range(1024)]
        elif count=='sparse':
            data['lighting']['local']=[dict(l,range_m=.43) for l in points[:1024]]
        elif count=='glass':
            data['lighting']['local']=points[:64]+[lamp('front',[0,2,2])]
        elif count=='near':
            data['render']['eye_offset_m']=.032
            data['lighting']['local']=[lamp('eye',[.55,2.35,6.65]),*points[:24]]
        elif count not in (64,'overflow'):
            data['lighting']['local']=points[:count] if count!=1 else [lamp('solo',[1,2,1])]
        full,_=render(tag+'-full',data,lights='all')
        for mode in ['tiled','clustered']:
            label=tag+'-'+mode
            params=dict(lights=mode,tile=8 if count in ('glass','sparse') else 16,capacity=1 if count=='overflow' else 128,
                        slices=16,cluster_far_m=1 if count=='near' else 36)
            actual,report=render(label,data,audit=True,**params)
            audit=report['audit']
            assert audit['compared'] or audit['fallback_pairs'] or count==0
            if count=='packed':
                assert audit['max']==1024 and audit['overflow_cells']>0
            if count in (0,1,64,'sparse'):
                assert audit['overflow_cells']==0
            row=rows[label]=dict(**compare(full,actual,label,light_grid=True),**audit,list_bytes=report['stats']['pipeline']['list_bytes'])
            if count in ('overflow',1024,64):
                pixels,_=render(label+'-list',data,'light_count',**params)
                row['overflow_pixels']=sum(v>0 for v in pixels[1::3])
                if count=='overflow':
                    assert row['overflow_cells']>0 and row['overflow_pixels']>100
                if count==64:
                    assert row['overflow_pixels']==0
    data['lighting']['local']=points
    call('validate',source('too-many-lamps',data),error='1024 lamps')
    data=scene('arcade',960,600)
    full,_=render('arcade-all',data,lights='all')
    actual,report=render('arcade',data,audit=True)
    rows['native']=dict(**compare(full,actual,'arcade',light_grid=True),**report['audit'],list_bytes=report['stats']['pipeline']['list_bytes'])
    RESULT['lists']=rows


if __name__=='__main__':
    for check in [driver,graph,indirect,photometry,grid]:
        check()
        print(check.__name__,'passed',flush=True)
        (OUT/'checks.json').write_text(json.dumps(RESULT,indent=2)+'\n')
