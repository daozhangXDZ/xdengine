"""Extract the shot's recorded markers and 2D trace without distributing full frame buffers."""
from pathlib import Path
import json
take=json.loads(Path('artifacts/film/crossing/take.json').read_text())
a,b=take['tracks']
assert take['fps']==30 and take['ipd_mm']==64 and a['eye']=='L' and b['eye']=='R'
frames=a['frames']
assert len(frames)==len(b['frames'])
assert all(x['tick']==y['tick'] and x['motion']==y['motion'] for x,y in zip(frames,b['frames']))
events=[e for f in frames for e in f['motion']['events'] if e['objects'][1].startswith('foot:')]
data={'tick':[f['tick'] for f in frames],'ball':[[round(v,4) for v in f['motion']['ball'][:2]] for f in frames],
      'markers':[['触球',events[0]['tick']],['破板',frames[-1]['motion']['fracture_tick']]]}
Path('web/preview/motion.json').write_text(json.dumps(data,ensure_ascii=False)+'\n')
