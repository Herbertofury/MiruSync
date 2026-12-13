"""Render offline docs from repository Markdown, or prepare a separate Wiki candidate."""
import argparse
from collections import Counter
from html import escape, unescape
import json
from pathlib import Path
import re
from string import Template
import subprocess
import sys
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
WIKI = ROOT / 'wiki'
SITE = ROOT / 'site' / 'wiki'
REPO = 'https://github.com/Herbertofury/MiruSync'
NAV = {
    'Explore': {'Home': 'Field guide', 'Getting-Started': 'Getting started',
                'Coverage': 'Viewing credit', 'Support-Matrix': 'Compatibility'},
    'Manage': {'SIMKL': 'SIMKL sync', 'Privacy': 'Privacy and data',
               'Troubleshooting': 'Troubleshooting'},
    'Build': {'Architecture': 'Architecture', 'Benchmarks': 'Benchmarks',
              'Readiness': 'Readiness'},
}
PAGES = {slug: name for group in NAV.values() for slug, name in group.items()}
SLUGS = list(PAGES)
TEMPLATE = Template(Path(__file__).with_name('template.html').read_text(encoding='utf-8'))
LINK = re.compile(r'\]\(([^()\s]+)\)')
HEAD = re.compile(r'<h([12]) id="([^"]+)">([^<]+)</h\1>')
PROJECT_DOCS = {'../project/BRIEF.md', '../project/STATUS.md', '../project/COMPETITORS.md',
                '../crates/miru-bridge/README.md'}
CHROME = {'_Footer', '_Sidebar'}


def require(ok, warning):
    if not ok:
        raise ValueError(warning)


def route(slug):
    return 'index.html' if slug == 'Home' else slug + '.html'


def markdown(text):
    return subprocess.run(
        ['pandoc', '--from=gfm-raw_html', '--to=html5', '--wrap=none', '--no-highlight'],
        input=text, text=True, encoding='utf-8', check=True, capture_output=True,
    ).stdout


def check_ledger(text, brief):
    ids = re.findall(r'^- \[[ xX]\] ([TG]\d{3}):', brief, flags=re.M)
    covered = []
    for start, end in re.findall(r'\b(T\d{3})(?:–T(\d{3}))?\b', text):
        first = int(start[1:])
        last = int(end) if end else first
        require(first <= last, f'Inverted ID range: {start}')
        covered.extend(f'T{n:03}' for n in range(first, last + 1))
    covered += re.findall(r'\bG\d{3}\b', text)
    require(len(ids) == len(set(ids)) and 'G001' in ids, 'Duplicate or missing brief IDs')
    require(Counter(ids) == Counter(covered), 'Readiness must cover each task and gate once')


def source():
    files = {p.stem: p.read_text(encoding='utf-8') for p in WIKI.glob('*.md')}
    require(set(files) == set(PAGES) | CHROME, 'Page missing from Wiki navigation')
    check_ledger(files['Readiness'], (ROOT / 'project/BRIEF.md').read_text(encoding='utf-8'))
    anchors = {}
    count = 0
    for slug, text in files.items():
        rendered = markdown(text)
        heads = HEAD.findall(rendered)
        if slug in PAGES:
            require([h[0] for h in heads].count('1') == 1 and heads[0][0] == '1',
                    f'{slug}: use one plain page title')
            require(len(heads) == rendered.count('<h1 ') + rendered.count('<h2 '),
                    f'{slug}: section names must be plain text')
        anchors[slug] = {h[1] for h in heads}
        require(len(anchors[slug]) == len(heads), f'{slug}: duplicate anchors')
        actual = re.findall(r'<a href="([^"]*)"', rendered)
        require([unescape(a) for a in actual] == LINK.findall(text),
                f'{slug}: use simple inline Markdown links only')
    links = set()
    for slug, text in files.items():
        for url in LINK.findall(text):
            url_parts = urlsplit(url)
            if url_parts.scheme == 'https' and url_parts.hostname and not url_parts.username:
                continue
            count += 1
            if url in PROJECT_DOCS:
                require((WIKI / url).is_file(), f'{slug}: missing {url}')
                continue
            target, _, anchor = url.partition('#')
            require(target.endswith('.md') and target[:-3] in PAGES,
                    f'{slug}: unexpected link {url}')
            require(not anchor or anchor in anchors[target[:-3]], f'{slug}: bad anchor {url}')
            if slug == '_Sidebar':
                links.add(target[:-3])
    require(links == set(PAGES), 'Wiki sidebar is incomplete')
    print(f'OK: {len(PAGES)} pages, sidebar and footer, {count} local links, brief coverage')
    return files


def rewrite(text, git_ref, *, native):
    def replace(match):
        url = match.group(1)
        if url.startswith('https://'):
            return match.group(0)
        if url in PROJECT_DOCS:
            return f']({REPO}/blob/{git_ref}/{url[3:]})'
        path, sep, anchor = url.partition('#')
        name = path[:-3]
        dest = f'{REPO}/wiki/{name}' if native else route(name)
        return f']({dest}{sep}{anchor})'
    return LINK.sub(replace, text)


def nav(current):
    html = ''
    for group, items in NAV.items():
        html += f'<p class="label">{group}</p>'
        for slug, name in items.items():
            active = ' aria-current="page"' if slug == current else ''
            html += f'<a href="{route(slug)}"{active}>{name}</a>'
    return html


def sheet(slug, text, index):
    result = markdown(text)
    heads = list(HEAD.finditer(result))
    title = heads[0][3]
    toc = ''
    for i, h in enumerate(heads):
        end = len(result) if i + 1 == len(heads) else heads[i + 1].start()
        raw = result[h.end():end]
        snippet = ' '.join(unescape(re.sub(r'<[^>]*>', ' ', raw)).split())
        target = route(slug) + ('#' + h[2] if i else '')
        index.append([target, PAGES[slug], unescape(h[3]), snippet])
        if i:
            toc += f'<a href="#{h[2]}">{h[3]}</a>'
    result = result.replace('<table>', '<div class="table" tabindex="0" role="region" aria-label="Scrollable table"><table>').replace('</table>', '</table></div>')
    if slug == 'Coverage':
        result = result.replace('<h2 ', '<p><a class="try" href="../index.html#lab">Try your own intervals in the calculator →</a></p>\n<h2 ', 1)
    if slug == 'Home':
        result = result.replace('<ul>', '<ul class="paths">', 1)
    i = SLUGS.index(slug)
    prev = SLUGS[i - 1]
    nxt = SLUGS[(i + 1) % len(SLUGS)]
    group = next(k for k, v in NAV.items() if slug in v)
    return TEMPLATE.substitute(
        title=title, current=slug, category=group, label=PAGES[slug], nav=nav(slug),
        toc=toc, content=result, prev=route(prev), prev_name=PAGES[prev],
        next=route(nxt), next_name=PAGES[nxt], desc=escape(index[-len(heads)][3]),
    )


def build(files, args):
    require(re.fullmatch(r'[A-Za-z0-9][\w./-]*', args.ref) and '..' not in args.ref,
            'Use a plain Git ref, not a URL')
    if args.export_wiki:
        destination = args.export_wiki
        # Never write into an existing Wiki checkout, including an empty one.
        destination.mkdir(parents=False, exist_ok=False)
        for slug, text in files.items():
            (destination / (slug + '.md')).write_bytes(rewrite(text, args.ref, native=True).encode())
        print('Staged review copies only; no network or publication performed.')
        return
    index = []
    outputs = {route(slug): sheet(slug, rewrite(files[slug], args.ref, native=False), index)
               for slug in PAGES}
    outputs['index.js'] = 'window.miruGuide = ' + json.dumps(index, ensure_ascii=False, indent=2) + ';\n'
    stale = []
    for name, content in outputs.items():
        file = SITE / name
        if args.check:
            if not file.is_file() or file.read_text(encoding='utf-8') != content:
                stale.append(name)
        else:
            file.write_bytes(content.encode())
    require(not stale, f'Stale wiki output: {stale}')
    require(set(p.name for p in SITE.glob('*.html')) == set(outputs) - {'index.js'},
            'Unindexed or stale Wiki HTML file')
    if args.with_hub:
        hub = (SITE.parent / 'index.html').read_text(encoding='utf-8')
        require('id="lab"' in hub, 'Missing hub calculator')
        for asset in ['miru.svg', 'theme.js']:
            require((SITE.parent / asset).is_file(), f'Missing hub asset {asset}')
    print(f'OK: {len(index)} searchable sections, {len(outputs) - 1} offline guides')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ref', default='review/mirusync-first-build', help='Ref for project source links')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true', help='Fail on stale output; write nothing')
    mode.add_argument('--export-wiki', type=Path, help='Stage GitHub Wiki pages in a NEW directory')
    parser.add_argument('--with-hub', action='store_true', help='Also verify hub inputs')
    try:
        build(source(), parser.parse_args())
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
