"""Collects the licences of everything that ends up inside synq.exe.

    python3 tools/licenses.py > licenses.txt
"""
import glob, json, os, re, subprocess, sys
from collections import OrderedDict

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def read(path):
    with open(path, encoding='utf-8', errors='replace') as f:
        return f.read().replace('\r\n', '\n').strip()


def crates():
    meta = json.loads(subprocess.run(
        ['cargo', 'metadata', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-gnu', '--offline'],
        cwd=HERE, check=True, capture_output=True).stdout)
    packages = {p['id']: p for p in meta['packages']}
    nodes = {n['id']: n for n in meta['resolve']['nodes']}
    seen, queue = set(), [meta['resolve']['root']]
    while queue:
        node = queue.pop()
        if node in seen:
            continue
        seen.add(node)
        for dep in nodes[node]['deps']:
            if any(k['kind'] is None for k in dep['dep_kinds']):
                queue.append(dep['pkg'])
    seen.discard(meta['resolve']['root'])
    seen = {i for i in seen if packages[i]['source']}  # not our own
    for package in sorted((packages[i] for i in seen), key=lambda p: (p['name'], p['version'])):
        folder = os.path.dirname(package['manifest_path'])
        found = sorted(f for f in glob.glob(f'{folder}/*')
                       if re.match(r'(licen[cs]e|copying|notice|unlicense)', os.path.basename(f), re.I) and os.path.isfile(f))
        yield f"{package['name']} {package['version']}", package.get('license') or '', [read(f) for f in found]


everything = [('Exo 2 (The Exo 2 Project Authors)', 'OFL-1.1', [read(f'{HERE}/res/OFL.txt')]), ('Rubik (The Rubik Project Authors)', 'OFL-1.1', [read(f'{HERE}/res/OFL-Rubik.txt')])] + list(crates())

texts = OrderedDict()
for name, _, found in everything:
    for text in found:
        key = re.sub(r'\s+', ' ', text)
        texts.setdefault(key, (text, []))[1].append(name)

out = ['SYNQ', '', 'SYNQ includes the open-source components listed here, each under its own licence. Many thanks to their authors.', '', '']
out += [f'{name}  ({licence})' if licence else name for name, licence, _ in everything]
for text, names in texts.values():
    out += ['', '', '=' * 78, ', '.join(names), '=' * 78, '', text]
# Notepad is what opens this
sys.stdout.buffer.write(b'\xef\xbb\xbf' + '\r\n'.join('\n'.join(out).split('\n')).encode() + b'\r\n')
