"""Create a feature's two working documents and check their generated index."""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KEY = re.compile(r'[a-z][a-z0-9_]*')
META = re.compile(r'状态 `(\w+)` · 功能族 `([A-Z]\d{2})` · 场景 `([a-z0-9_]+)`'
                  r'(?: · 任务 `([a-z0-9_]+)`)?')
LABELS = {'draft': '草案', 'implementing': '开发中', 'experiment': '实验', 'baseline': '基线'}
PAIR = {'requirements': ('目标与边界', '验收条件', '演示与对照'),
        'design': ('接口与实现', '成本与回退', '验证与交接')}


def create(root, key, title, family, scene, task=None):
    if not KEY.fullmatch(key) or key == 'templates':
        raise ValueError('expected an unused lowercase feature ID')
    if not title.strip() or any(c in title for c in '\n\r|'):
        raise ValueError('expected a single-line title without table separators')
    docs = root / 'docs'
    families = re.findall(r'^\| ([A-Z]\d{2}) ', (docs/'engine-inventory.md').read_text(encoding='utf8'), re.M)
    if family not in families:
        raise ValueError(f'unknown family {family}')
    if not KEY.fullmatch(scene) or not (root/'web'/'scenes'/f'{scene}.json').is_file():
        raise ValueError(f'unknown baseline scene {scene}')
    if task:
        plan = json.loads((root/'web'/'roadmap.json').read_text(encoding='utf8'))
        if task not in {row['id'] for row in plan['tasks']}:
            raise ValueError(f'unknown roadmap task {task}')
    base = docs/'features'
    fields = dict(title=title.strip(), family=family, scene=scene, task=f' · 任务 `{task}`' if task else '')
    files = {name: (base/'templates'/f'{name}.md').read_text(encoding='utf8').format(**fields)
             for name in PAIR}
    folder = base/key
    folder.mkdir(exist_ok=False)
    for name, text in files.items():
        (folder/f'{name}.md').write_text(text, encoding='utf8')
    return folder


def sections(path, required):
    text = path.read_text(encoding='utf8')
    parts = re.split(r'^## (.+)$', text, flags=re.M)
    content = dict(zip(parts[1::2], parts[2::2]))
    for heading in required:
        if not content.get(heading, '').strip() or parts[1::2].count(heading) != 1:
            raise ValueError(f'{path.name} requires one non-empty section "{heading}"')
    return parts[0], content, text


def cases(block):
    ids = re.findall(r'^- (AC-[1-9]\d*)[ \t]+\S', block, re.M)
    if not ids or len(ids) != len(set(ids)):
        raise ValueError('expected unique non-empty AC entries')
    return ids


def inspect_pair(folder, features, tasks, families, bundled):
    key = folder.name
    if not KEY.fullmatch(key):
        raise ValueError('invalid feature directory ID')
    intro, req, requirements = sections(folder/'requirements.md', PAIR['requirements'])
    _, tech, design = sections(folder/'design.md', PAIR['design'])
    header = re.search(r'^# ([^|\n]+)$', intro, re.M)
    meta = META.fullmatch(intro.splitlines()[2]) if len(intro.splitlines()) > 2 else None
    if not meta or not header:
        raise ValueError('invalid heading or metadata, see templates/requirements.md')
    status, family, scene, task = meta.groups()
    if status not in LABELS or family not in families or not bundled(scene):
        raise ValueError(f'unknown status, family or scene ({status}, {family}, {scene})')
    if task and task not in tasks:
        raise ValueError(f'unknown task {task}')
    feature = features.get(key)
    if feature and (status, family, scene) != ('experiment', feature['family'], feature['scene']):
        raise ValueError('status, family or scene disagrees with web/features.json')
    if not feature and status == 'experiment':
        raise ValueError('experiment missing in web/features.json')
    ac = cases(req['验收条件'])
    verified = cases(tech['验证与交接'])
    if set(ac) != set(verified):
        raise ValueError(f'AC mismatch between requirements and design: {sorted(set(ac)^set(verified))}')
    if '](design.md)' not in requirements or '](requirements.md)' not in design:
        raise ValueError('link both documents to each other')
    if f'./xd render {scene} ' not in req['演示与对照'] and f'./xd inspect {scene}' not in req['演示与对照']:
        raise ValueError(f'expected a replay command for {scene}')
    prefix = f'docs/features/{key}/'
    row = dict(id=key, title=header[1], status=status, family=family, scene=scene,
               requirements=prefix+'requirements.md', design=prefix+'design.md', acceptance=ac)
    if task:
        row['task'] = task
    if status in ('experiment', 'baseline'):
        if '待填' in requirements + design:
            raise ValueError('published documents have unfilled template fields')
        evidence = re.search(r'\]\(\.\./\.\./baselines/([a-z0-9_-]+\.md)\)', tech['验证与交接'])
        if not evidence or not re.search(r'\]\(\.\./\.\./\.\./(?:scripts|crates)/', tech['验证与交接']):
            raise ValueError('link a baseline report and verification code in 验证与交接')
        row['evidence'] = 'docs/baselines/'+evidence[1]
    if feature:
        if feature['disable'] not in req['演示与对照']:
            raise ValueError('missing current feature comparison from web/features.json')
        row['disable'] = feature['disable']
    return row


def sync(root, catalog, tasks, families, bundled, write=False):
    base = root/'docs'/'features'
    features = {f['id']: f for f in catalog['features']}
    errors, rows = [], []
    if len(features) != len(catalog['features']):
        errors.append('duplicate web feature IDs')
    folders = {d.name for d in base.iterdir() if d.is_dir() and d.name != 'templates'}
    for key in sorted(features.keys() - folders):
        errors.append(f'{key}: missing feature documents')
    for key in sorted(folders):
        try:
            row = inspect_pair(base/key, features, tasks, families, bundled)
            rows.append(row)
        except (OSError, ValueError) as error:
            errors.append(f'{key}: {error}')
    if errors:
        return errors
    index = base/'README.md'
    intro, start, rest = index.read_text(encoding='utf8').partition('<!-- features:start -->')
    _, end, footer = rest.partition('<!-- features:end -->')
    if not start or not end:
        return ['missing features table markers']
    table = ['| 功能 ID | 功能族 | 状态 | 需求 | 技术设计 | 基准场景 |',
             '| --- | --- | --- | --- | --- | --- |']
    for entry in rows:
        key, scene = entry['id'], entry['scene']
        table.append(f"| `{key}` | {entry['family']} | {LABELS[entry['status']]} "
                     f"| [{entry['title']}]({key}/requirements.md) | [设计]({key}/design.md) "
                     f"| [{scene}](../../web/scenes/{scene}.json) |")
    outputs = {index: intro + start + '\n' + '\n'.join(table) + '\n' + end + footer,
               base/'index.json': json.dumps(dict(version=1, features=rows), indent=2, ensure_ascii=False)+'\n'}
    for path, text in outputs.items():
        if not path.is_file() or path.read_text(encoding='utf8') != text:
            if write:
                path.write_text(text, encoding='utf8')
            else:
                errors.append(f'{path.name}: feature index is stale, run make docs')
    return errors


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    new = parser.add_subparsers(required=True).add_parser('new')
    new.add_argument('id')
    for name in ('title', 'family', 'scene'):
        new.add_argument('--'+name, required=True)
    new.add_argument('--task')
    args = parser.parse_args()
    try:
        folder = create(ROOT, args.id, args.title, args.family, args.scene, args.task)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    print(json.dumps({'id': args.id, 'files': [str((folder/f'{name}.md').relative_to(ROOT))
                                               for name in PAIR]}, ensure_ascii=False))
