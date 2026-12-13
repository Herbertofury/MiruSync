'use strict';

// Offline and file:// friendly. Search never sends the query or records recent terms.
(() => {
  const byId = id => document.getElementById(id);
  const theme = byId('theme');
  const root = document.documentElement;
  const labelTheme = () => {
    const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
    theme.setAttribute('aria-label', 'Use ' + next + ' theme');
    theme.title = theme.getAttribute('aria-label');
  };
  theme.hidden = false;
  labelTheme();
  theme.onclick = () => {
    root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
    try { localStorage.setItem('mirusync-theme', root.dataset.theme); } catch { /* session only */ }
    labelTheme();
  };
  addEventListener('storage', event => {
    if (event.key === 'mirusync-theme') {
      root.dataset.theme = event.newValue === 'light' ? 'light' : 'dark';
      labelTheme();
    }
  });

  for (const code of document.querySelectorAll('pre > code')) {
    const copy = document.createElement('button');
    copy.className = 'copy';
    copy.type = 'button';
    copy.textContent = 'Copy';
    copy.setAttribute('aria-live', 'polite');
    let reset;
    copy.onclick = async () => {
      try {
        await navigator.clipboard.writeText(code.textContent);
        copy.textContent = 'Copied';
      } catch {
        const range = document.createRange();
        range.selectNodeContents(code);
        const selection = getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
        copy.textContent = 'Selected · use Copy';
      }
      clearTimeout(reset);
      reset = setTimeout(() => { copy.textContent = 'Copy'; }, 2400);
    };
    code.before(copy);
  }

  const trigger = byId('search');
  const finder = byId('finder');
  const input = byId('terms');
  const results = byId('results');
  if (!finder.showModal || !Array.isArray(window.miruGuide)) return;
  const lower = s => s.normalize('NFKC').toLowerCase();
  const pages = window.miruGuide.map(([url, title, section, body]) => {
    // Make interior task IDs (e.g. T067 in T063–T072) searchable.
    const ranges = body.replace(/T(\d{3})–T(\d{3})/g, (_, a, b) =>
      Array.from({length: +b - +a + 1}, (__, i) => 'T' + String(+a + i).padStart(3, '0')).join(' '));
    return {url, title, section, body, words: lower([title, section, body, ranges].join(' '))};
  });
  const render = () => {
    const terms = lower(input.value.trim()).split(/\s+/).filter(Boolean);
    const matches = pages.filter(p => terms.length
      ? terms.every(term => p.words.includes(term))
      : !p.url.includes('#'));
    const score = p => terms.reduce((n, t) => n + Number(lower(p.section).includes(t)), 0);
    matches.sort((a, b) => score(b) - score(a));
    const fragment = document.createDocumentFragment();
    for (const page of matches) {
      const link = document.createElement('a');
      const snippet = document.createElement('small');
      const pos = terms.map(t => lower(page.body).indexOf(t)).find(i => i >= 0) ?? 0;
      const start = Math.max(0, pos - 38);
      const end = start + 145;
      link.href = page.url;
      link.textContent = page.url.includes('#') ? page.title + ' / ' + page.section : page.section;
      snippet.textContent = (start ? '…' : '') + page.body.slice(start, end) + (end < page.body.length ? '…' : '');
      link.append(snippet);
      link.addEventListener('click', () => finder.close());
      fragment.append(link);
    }
    byId('count').textContent = matches.length
      ? matches.length + (terms.length ? ' matching sections' : ' guides') + ' · Enter opens the first result'
      : 'Nothing found. Try “seek”, “player” or “SIMKL”.';
    results.replaceChildren(fragment);
    finder.scrollTop = 0;
  };
  trigger.hidden = false;
  trigger.onclick = () => {
    input.value = '';
    render();
    finder.showModal();
    input.focus();
  };
  input.addEventListener('input', render);
  byId('close').onclick = () => finder.close();
  document.addEventListener('keydown', e => {
    if (e.isComposing || e.altKey || e.defaultPrevented) return;
    if (!finder.open) {
      if ((e.key === '/' && !e.ctrlKey && !e.metaKey) || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k')) {
        e.preventDefault();
        trigger.click();
      }
      return;
    }
    if (e.target === input && e.key === 'Enter') {
      e.preventDefault();
      results.firstElementChild?.click();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      finder.close();
    } else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') &&
               (e.target === input || results.contains(e.target))) {
      e.preventDefault();
      const dest = e.target === input
        ? (e.key === 'ArrowDown' ? results.firstElementChild : results.lastElementChild)
        : (e.key === 'ArrowDown' ? e.target.nextElementSibling : e.target.previousElementSibling);
      (dest || input).focus();
    }
  });
})();
