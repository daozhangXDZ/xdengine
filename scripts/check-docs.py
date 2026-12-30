"""Check internal file references and the roadmap against the feature catalog."""
import argparse
import json
import re
from pathlib import Path

import feature_docs

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--write-roadmap', action='store_true', help='sync the generated stage table')
parser.add_argument('--write-features', action='store_true', help='sync the feature documentation index')
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
docs = root / 'docs'
web = root / 'web'
roadmap = docs / 'roadmap.md'
data = json.loads((web / 'roadmap.json').read_text(encoding='utf-8'))
stages = data['stages']
labels = {'baseline': '已有基线', 'focus': '当前重点', 'planned': '规划'}
table = ['| 阶段 | 主责编号 | 工作范围 | 通过条件 |', '| --- | --- | --- | --- |']
for stage in stages:
    title = f"{stage['id']} · {stage['title']}（{labels[stage['status']]}）"
    table.append(f"| {title} | {' '.join(stage['families']) or '参照实验'} "
                 f"| {stage['scope']} | {stage['acceptance']} |")
before, start, rest = roadmap.read_text(encoding='utf-8').partition('<!-- stages:start -->')
_, end, after = rest.partition('<!-- stages:end -->')
if not start or not end:
    raise SystemExit('Missing roadmap table markers')
expected = before + start + '\n' + '\n'.join(table) + '\n' + end + after
if args.write_roadmap:
    roadmap.write_text(expected, encoding='utf-8')

files = [root / 'README.md', root / 'AGENTS.md', *docs.rglob('*.md')]
errors = []
inventory = (docs / 'engine-inventory.md').read_text(encoding='utf-8')
if roadmap.read_text(encoding='utf-8') != expected:
    errors.append('Roadmap table is stale. Run make roadmap.')
ids = re.findall(r'^\| ([A-Z]\d{2}) ', inventory, re.MULTILINE)
scheduled = [family for stage in stages for family in stage['families']]
if not ids or len(ids) != len(set(ids)):
    errors.append('Empty or duplicate feature IDs')
if sorted(ids) != sorted(scheduled):
    errors.append(f'Schedule each feature once. Missing {set(ids) - set(scheduled)}, '
                  f'unknown {set(scheduled) - set(ids)}. Check for duplicates.')

# A published material feature requires an actual scene, preview and test.
catalog = json.loads((web / 'features.json').read_text(encoding='utf-8'))
nav = (web / 'index.html').read_text(encoding='utf-8')


def bundled(scene):
    return (f'data-demo="{scene}"' in nav
            and (web / 'scenes' / f'{scene}.json').is_file()
            and (web / 'preview' / f'{scene}.png').is_file())


for feature in catalog['features']:
    if feature['family'] not in ids:
        errors.append(f"Unknown family for {feature['id']}")
    if not bundled(feature['scene']):
        errors.append(f"Incomplete demo for {feature['id']}")
for test in catalog['tests']:
    if not (root / test).is_file():
        errors.append(f'Missing verification script {test}')

# Planning records refer to runnable baselines. Dependencies point backwards,
# so no cycles or dependencies on later stages can pass this check.
stage_index = {s['id']: i for i, s in enumerate(stages)}
if len(stage_index) != len(stages):
    errors.append('Duplicate roadmap stage')
if data['scope'] != 'planning' or data['version'] != 1:
    errors.append('Invalid roadmap metadata')
tasks = {}
for task in data['tasks']:
    key = task['id']
    stage = task['stage']
    if not re.fullmatch(r'[a-z][a-z0-9_]*', key) or key in tasks:
        errors.append(f'Invalid or repeated roadmap task {key}')
    if stage not in stage_index or not all(task[k].strip() for k in ('title','demo','acceptance','fallback')):
        errors.append(f'Invalid roadmap record {key}')
    for dep in task['depends_on']:
        if dep not in tasks or stage_index.get(tasks[dep], -1) > stage_index.get(stage, -1):
            errors.append(f'Unknown or later dependency {key} -> {dep}')
    if not bundled(task['baseline']):
        errors.append(f'Unknown baseline for {key}')
    tasks[key] = stage
focus = [s['id'] for s in stages if s['status'] == 'focus']
if focus != [tasks.get(data['focus'])]:
    errors.append('Expected one focus stage containing the focus task')
for stage in stages:
    if stage['status'] != 'baseline' and stage['id'] not in tasks.values():
        errors.append(f"Missing planned experiment for {stage['id']}")
# When regenerating, check the updated index links after replacing the table.
errors.extend(feature_docs.sync(root, catalog, tasks, ids, bundled, write=args.write_features))
# A task can have several scenes. Accept only delivered cases from that task,
# with a bundled demo and a baseline report. Keep the original reference scene.
if not errors:
    index = json.loads((docs/'features/index.json').read_text(encoding='utf8'))
    delivered = {f['id']:f for f in index['features'] if f['status'] in ('baseline','experiment')}
    for task in data['tasks']:
        entries = task.get('evidence', [])
        for feature in entries:
            row = delivered.get(feature)
            if not row or row.get('task') != task['id'] or not bundled(row['scene']) or not (root/row['evidence']).is_file():
                errors.append(f"Unknown or unverified evidence {feature} on {task['id']}")
        if entries and not any(delivered.get(key,{}).get('scene') == task['baseline'] for key in entries):
            errors.append(f"No evidence for baseline of {task['id']}")

for path in files:
    for link in re.findall(r'\]\(([^)]+)\)', path.read_text(encoding='utf-8')):
        if link.startswith(('http://', 'https://', '#')):
            continue
        if not (path.parent / link.split('#')[0]).exists():
            errors.append(f'{path.relative_to(root)}: missing file {link}')

if errors:
    raise SystemExit('\n'.join(errors))
print(f'{len(files)} markdown files, {len(ids)} scheduled feature families, {len(tasks)} roadmap tasks')
