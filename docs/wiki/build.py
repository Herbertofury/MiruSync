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

if __package__:
    from . import compatibility
else:
    import compatibility

ROOT = Path(__file__).resolve().parents[2]
WIKI = ROOT / 'wiki'
SITE = ROOT / 'site' / 'wiki'
REPO = 'https://github.com/Herbertofury/MiruSync'
NAV = {
    'Explore': {'Home': 'Field guide', 'Windows-Preview': 'Windows preview',
                'Getting-Started': 'Build from source',
                'Coverage': 'Viewing credit', 'Connect': 'Browser video', 'Support-Matrix': 'Compatibility',
                'Compatibility': 'Evidence lookup'},
    'Manage': {'SIMKL': 'SIMKL sync', 'Privacy': 'Privacy and data',
               'Troubleshooting': 'Troubleshooting'},
    'Build': {'Architecture': 'Architecture', 'Benchmarks': 'Benchmarks',
              'Readiness': 'Readiness'},
}
PAGES = {slug: name for group in NAV.values() for slug, name in group.items()}
SLUGS = list(PAGES)
TEMPLATE = Template(Path(__file__).with_name('template.html').read_text(encoding='utf-8'))
REFERENCE = Template(Path(__file__).with_name('reference.html').read_text(encoding='utf-8'))
LINK = re.compile(r'\]\(([^()\s]+)\)')
HEAD = re.compile(r'<h([12]) id="([^"]+)">([^<]+)</h\1>')
PROJECT_DOCS = {
    '../project/BRIEF.md': ('Scope', 'Readiness'),
    '../project/STATUS.md': ('Evidence', 'Readiness'),
    '../project/COMPETITORS.md': ('Comparisons', 'Benchmarks'),
    '../crates/miru-bridge/README.md': ('MiruBridge', 'SIMKL'),
    '../crates/miru-detection/README.md': ('Detection', 'Support-Matrix'),
    '../scripts/profile/README.md': ('Profiling', 'Benchmarks'),
    '../scripts/profile/Windows-Pair.md': ('Windows-Pair', 'Benchmarks'),
    '../crates/miru-core/README.md': ('MiruCore', 'Architecture'),
    '../extensions/mirusync-connect/README.md': ('Connect', 'Connect'),
}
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


def destination(url, git_ref, native, nested=False):
    if not native:
        return ('' if nested else 'sources/') + PROJECT_DOCS[url][0] + '.html'
    if git_ref:
        return f'{REPO}/blob/{git_ref}/{url[3:]}'
    return REPO + '/wiki/Reference-' + PROJECT_DOCS[url][0]


def rewrite(text, git_ref, *, native):
    def replace(match):
        url = match.group(1)
        if url.startswith('https://'):
            return match.group(0)
        if url in PROJECT_DOCS:
            return f']({destination(url, git_ref, native)})'
        path, sep, anchor = url.partition('#')
        name = path[:-3]
        dest = f'{REPO}/wiki/{name}' if native else route(name)
        return f']({dest}{sep}{anchor})'
    return LINK.sub(replace, text)


def scope_requirements(text, rendered, index):
    """Attach permanent, read-only links to requirements, not status checkboxes."""
    requested = re.findall(r'^- \[[ xX]\] ([TG]\d{3}): (.+)$', text, flags=re.M)
    found = []

    def tag(match):
        paragraph, task, description = match.groups()
        found.append(task)
        return (f'<li class="requirement" id="{task}" tabindex="-1">{paragraph or ""}'
                f'<span class="task">{task}</span> {description}')

    rendered = re.sub(r'<li>(<p>)?<label><input [^>]*>([TG]\d{3}): (.*?)</label>',
                      tag, rendered)
    require(found == [uid for uid, _ in requested], 'Missing task anchor in source preview')
    for uid, title in requested:
        index.append(['sources/Scope.html#' + uid, 'Requested scope', uid, title])
    return ('<p class="source-note">Requirements, not a list of shipped features. '
            '<a href="Evidence.html">Read the verification ledger.</a></p>' + rendered)


def reference(url, *, native, index=None):
    # Only whitelisted project sources can be embedded. Resolve source-to-source
    # links explicitly, never by following Markdown paths outside this set.
    def resolve(match):
        href = match.group(1)
        if href.startswith('https://'):
            return match.group(0)
        path, sep, anchor = href.partition('#')
        if not path:
            return match.group(0)
        target = (WIKI / url).parent / path
        if target.resolve() == ROOT / 'crates/miru-tool':
            guide = REPO + '/wiki/Getting-Started' if native else '../Getting-Started.html'
            return f']({guide}{sep}{anchor})'
        if target.resolve() == ROOT / 'crates/miru-core':
            target = target / 'README.md'
        candidates = [p for p in PROJECT_DOCS if (WIKI / p).resolve() == target.resolve()]
        require(len(candidates) == 1, f'{url}: unknown reference {href}')
        return f']({destination(candidates[0], None, native, True)}{sep}{anchor})'

    source_file = WIKI / url
    require(source_file.resolve().is_relative_to(ROOT), f'Invalid document path: {url}')
    text = LINK.sub(resolve, source_file.read_text(encoding='utf-8'))
    if native:
        return text
    rendered = markdown(text)
    require('<img ' not in rendered, f'Unexpected external image in {url}')
    for href in re.findall(r'<a href="([^"]*)"', rendered):
        require(href.startswith(('https://', '#')) or href == '../Getting-Started.html' or href.split('#')[0] in {
            title + '.html' for title, _ in PROJECT_DOCS.values()}, f'{url}: invalid URL {href}')
    title, parent = PROJECT_DOCS[url]
    if title == 'Scope':
        rendered = scope_requirements(text, rendered, index)
    return REFERENCE.substitute(title=title, filename=url[3:], content=tables(rendered),
                                return_url=route(parent), return_name=PAGES[parent])


def nav(current):
    html = ''
    for group, items in NAV.items():
        html += f'<p class="label">{group}</p>'
        for slug, name in items.items():
            active = ' aria-current="page"' if slug == current else ''
            html += f'<a href="{route(slug)}"{active}>{name}</a>'
    return html


def tables(result):
    result = re.sub(r' style="text-align: (right|left|center);"', r' class="align-\1"', result)
    require(' style="' not in result, 'Inline styles violate the guide content policy')
    return result.replace('<table>', '<div class="table" tabindex="0" role="region" aria-label="Scrollable table"><table>').replace('</table>', '</table></div>')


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
    result = tables(result)
    if slug == 'Windows-Preview':
        marker = '<h2 id="check-package">Check package</h2>'
        require(marker in result, 'Windows package checker anchor missing')
        section = result.index('</p>', result.index(marker)) + len('</p>')
        result = result[:section] + """
<section id="package-check" aria-labelledby="package-label" hidden>
  <label id="package-label" for="package-files">Compare the nine extracted files</label>
  <p id="package-help">Select all nine at once. No ZIP, database or personal files. This check runs here, without uploading or running the files.</p>
  <input type="file" id="package-files" aria-describedby="package-help" multiple>
  <button type="button" id="package-clear">Reset check</button>
  <output id="package-status" for="package-files" aria-live="polite" aria-atomic="true"></output>
</section>
<script src="check-package.js" defer></script>""" + result[section:]
    if slug == 'Getting-Started':
        marker = '<h2 id="open-the-native-app">Open the native app</h2>'
        require(marker in result, 'Desktop capture anchor missing')
        result = result.replace(marker, marker + """
<figure><a href="../native-library.png"><img src="../native-library.png" width="2360" height="1532"
alt="MiruSync desktop with a selected episode, separate bookmark and viewing credit, and local editing controls."></a>
<figcaption>Native GPUI capture with sample data. The selected episode shows 16:48 viewed out of 42 minutes. Open the full image for details.</figcaption></figure>""")
    if slug == 'Compatibility':
        result = result.replace('<h2 ', '''<div class="filters" id="filters" role="search" aria-label="Filter compatibility" hidden>
<label>Player, service or browser<input id="target" type="search" placeholder="Try MPV or SIMKL" autocomplete="off" spellcheck="false"></label>
<label>Evidence<select id="evidence"><option value="">All levels</option></select></label>
<button type="button" id="clear">Reset</button>
<output id="matches" for="target evidence"></output>
</div>
<h2 ''', 1)
        result = result.replace('Machine-readable source: <code>project/COMPATIBILITY.json</code>',
                                '<a href="sources/compatibility.json" class="registry">Open the JSON register</a>')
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
    require(not args.ref or re.fullmatch(r'[A-Za-z0-9][\w./-]*', args.ref) and '..' not in args.ref,
            'Use a plain Git ref, not a URL')
    if args.export_wiki:
        destination = args.export_wiki
        # Never write into an existing Wiki checkout, including an empty one.
        destination.mkdir(parents=False, exist_ok=False)
        for slug, text in files.items():
            (destination / (slug + '.md')).write_bytes(rewrite(text, args.ref, native=True).encode())
        if not args.ref:
            for url, (slug, _) in PROJECT_DOCS.items():
                (destination / f'Reference-{slug}.md').write_bytes(reference(url, native=True).encode())
        print('Staged review copies only; no network or publication performed.')
        return
    index = []
    outputs = {route(slug): sheet(slug, rewrite(files[slug], args.ref, native=False), index)
               for slug in PAGES}
    sections = len(index)
    for url, (slug, _) in PROJECT_DOCS.items():
        outputs[f'sources/{slug}.html'] = reference(url, native=False, index=index)
    outputs['sources/compatibility.json'] = compatibility.REGISTRY.read_text(encoding='utf-8')
    outputs['index.js'] = 'window.miruGuide = ' + json.dumps(index, ensure_ascii=False, indent=2) + ';\n'
    stale = []
    for name, content in outputs.items():
        file = SITE / name
        if args.check:
            if not file.is_file() or file.read_text(encoding='utf-8') != content:
                stale.append(name)
        else:
            file.parent.mkdir(exist_ok=True)
            file.write_bytes(content.encode())
    require(not stale, f'Stale wiki output: {stale}')
    require(set(p.relative_to(SITE).as_posix() for p in SITE.rglob('*.html')) == {n for n in outputs if n.endswith('.html')},
            'Unindexed or stale Wiki HTML file')
    if args.with_hub:
        hub = (SITE.parent / 'index.html').read_text(encoding='utf-8')
        require('id="lab"' in hub, 'Missing hub calculator')
        for asset in ['miru.svg', 'theme.js', 'native-library.png']:
            require((SITE.parent / asset).is_file(), f'Missing hub asset {asset}')
    print(f'OK: {sections} sections + {len(index) - sections} requirements, {len(PAGES)} guides + {len(PROJECT_DOCS)} offline sources')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ref', help='Optional published Git ref for native Wiki source links only')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true', help='Fail on stale output; write nothing')
    mode.add_argument('--export-wiki', type=Path, help='Stage GitHub Wiki pages in a NEW directory')
    parser.add_argument('--with-hub', action='store_true', help='Also verify hub inputs')
    try:
        args = parser.parse_args()
        compatibility.sync(check_only=args.check or bool(args.export_wiki))
        build(source(), args)
    except (ValueError, OSError, subprocess.CalledProcessError, KeyError, TypeError) as exc:
        sys.exit(str(exc))
