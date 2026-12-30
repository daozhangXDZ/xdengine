"""Interleave off/on orbit tracks. Optionally include a saved pre-change studio binary."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--baseline-bin', type=Path, help='optional previous release executable for studio')
parser.add_argument('--scenes', nargs='+', help='optional subset of feature scenes, always includes studio')
parser.add_argument('--compare', action='append', metavar='SCENE=PRESET',
                    help='for this scene use a matched preset as the off state')
parser.add_argument('--size', nargs=2, type=int, metavar=('WIDTH', 'HEIGHT'),
                    help='render dimensions, default is the authored scene size')
parser.add_argument('--out', type=Path, default=root / 'artifacts' / 'materials-bench')
args = parser.parse_args()
args.out.mkdir(exist_ok=True, parents=True)
groups = {}
manifest = json.loads(subprocess.check_output([str(root/'xd'), 'features'], cwd=root))['data']
scenes = sorted({row['scene'] for row in manifest['features']})
if args.scenes:
    if not set(args.scenes) <= set(scenes):
        parser.error('unknown feature scene')
    scenes = args.scenes
comparisons = {}
for pair in args.compare or []:
    scene, _, preset = pair.partition('=')
    if scene not in scenes or not any(p['id'] == preset for p in manifest['presets'].get(scene, [])):
        parser.error('expected a selected scene and its preset')
    comparisons[scene] = preset
for run in range(1, 4):
    for scene in ['studio', *scenes]:
        states = (['before', 'base'] if args.baseline_bin else ['base']) if scene == 'studio' else ['off', 'on']
        for state in states if run % 2 else reversed(states):
            exe = args.baseline_bin.resolve() if state == 'before' else root/'xd'
            cmd = [str(exe), 'bench', scene, '--mode', 'orbit', '--warmup', '300', '--frames', '1800']
            if args.size:
                cmd += ['--set', f'/render/width={args.size[0]}', '--set', f'/render/height={args.size[1]}']
            if state == 'off':
                if scene in comparisons:
                    state = comparisons[scene]
                    cmd += ['--preset', state]
                else:
                    cmd += ['--set', manifest['disable_by_scene'].get(scene, manifest['disable_all'])]
            key = f'{scene}-{state}'
            record = subprocess.check_output(cmd, cwd=root)
            data = json.loads(record)['data']
            assert len(data['frame_ms']) == 1800
            (args.out / f'{key}-{run}.json').write_bytes(record)
            groups.setdefault(key, []).append(data['bench'])
            print(key, run, data['bench']['p95'], flush=True)
summary = {key: {metric: statistics.median(v[metric] for v in values)
                 for metric in ('p50', 'p95', 'p99')} for key, values in groups.items()}
(args.out / 'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
