"""Interleaved release runs. Keep wall times separate from optional device timestamps."""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--baseline-bin', type=Path, help='saved release build of the previous renderer')
parser.add_argument('--scenes',nargs='+',choices=['studio','wax','ink','sweep','arcade'],
                    help='select cases for a follow-up run, always profile arcade separately')
parser.add_argument('--out', type=Path, default=root/'artifacts'/'pipeline-bench')
args = parser.parse_args()
args.out.mkdir(exist_ok=True, parents=True)
xd = root/os.environ.get('XD_BIN','target/release/xd')
tracks = []
if args.baseline_bin:
    tracks.append(('studio-before',args.baseline_bin.resolve(),'studio',{}))
tracks.append(('studio',xd,'studio',{}))
for scene,key,values in [('wax','schedule',['fixed','graph']), ('ink','store',['retain','discard']),
                         ('sweep','submission',['direct','indirect']),('arcade','lights',['all','tiled','clustered'])]:
    tracks += [(scene+'-'+value,xd,scene,{key:value}) for value in values]
tracks.append(('arcade-uncached',xd,'arcade',{'cache_shadows':False}))
if args.scenes:
    tracks = [track for track in tracks if track[2] in args.scenes]
rows = {k:[] for k,*_ in tracks}
frames = {tag:[] for tag in rows}
for rep in range(3):
    for tag,binary,scene,policy in tracks[::1 if rep%2==0 else -1]:
        cmd = [str(binary),'bench',scene,'--mode','orbit','--frames','1800','--warmup','300',
               '--set','/render/width=960','--set','/render/height=600']
        for k,v in policy.items():
            cmd.extend(['--set','/render/pipeline/'+k+'='+json.dumps(v)])
        data=json.loads(subprocess.check_output(cmd,cwd=root))['data']
        raw=args.out/f'{tag}-{rep+1}.json'
        raw.write_text(json.dumps(data,separators=(',',':'))+'\n')
        time=data['frame_ms']
        frames[tag].append(time)
        stat=data['bench']
        assert len(time)==1800 and data['stats']['width']==960
        rows[tag].append({k:round(stat[k],5) for k in ['p50','p95','p99']} |
                         {'worst_ms':max(time),'worst_index':time.index(max(time))})
        print(rep+1,tag,rows[tag][-1],flush=True)
        (args.out/'progress.json').write_text(json.dumps(rows,indent=2)+'\n')
# Separate instrumented run, to avoid adding query/resolve cost to either side of any pair.
sample=json.loads(subprocess.check_output([str(xd),'bench','arcade','--mode','orbit',
                 '--frames','1800','--warmup','300','--timestamps','on'],cwd=root))['data']
(args.out/'timestamps.json').write_text(json.dumps(sample)+'\n')
timing=sample['gpu_main_ms']
report={'device':sample['device'],'mode':'orbit','width':960,'height':600,'warmup':300,'frames':1800,
        'gpu_main_ms':{k:v for k,v in timing.items() if k!='sorted'} if timing else None,
        'host_frame_wait_ms':{k:dict(median_p95=median(r['p95'] for r in runs),runs=runs) for k,runs in rows.items()}}
report['timed_track']={key:sample[key] for key in ['bench','device','startup_ms']}
for key in ['host_wait_ms','host_submit_ms']:
    v=sorted(sample[key])
    report['timed_track'][key]={'p50':v[899],'p95':v[1709],'p99':v[1781]}
frames['timed_track']={k:sample[k] for k in ['frame_ms','host_wait_ms','host_submit_ms','gpu_main_ms']}
(args.out/'frames.json').write_text(json.dumps(frames,separators=(',',':'))+'\n')
(args.out/'summary.json').write_text(json.dumps(report,indent=2)+'\n')
