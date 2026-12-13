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

  const lower = s => s.normalize('NFKC').toLowerCase();
  const filters = byId('filters');
  if (filters) {
    // Enhance the actual tables. The full register and proof links work without JS.
    const target = byId('target');
    const level = byId('evidence');
    const sections = [...document.querySelectorAll('article .table')].map(table => {
      const heading = table.previousElementSibling;
      table.setAttribute('aria-labelledby', heading.id);
      const elements = [heading, table, document.querySelector('.toc a[href="#' + heading.id + '"]')];
      for (let p = table.nextElementSibling; p?.tagName === 'P'; p = p.nextElementSibling) {
        elements.push(p);
      }
      const rows = [...table.querySelectorAll('tbody tr')].map(row => {
        const status = row.cells[2].textContent.trim();
        row.dataset.status = status;
        return { row, status, words: lower(row.cells[0].textContent + ' ' + row.cells[1].textContent) };
      });
      return { rows, elements };
    });
    const all = sections.flatMap(section => section.rows);
    for (const key of new Set(all.map(r => r.status))) {
      level.add(new Option(key, key));
    }
    const apply = () => {
      const terms = lower(target.value.trim()).split(/\s+/).filter(Boolean);
      let count = 0;
      for (const { rows, elements } of sections) {
        const previous = count;
        for (const { row, status, words } of rows) {
          row.hidden = (level.value && level.value !== status) || !terms.every(t => words.includes(t));
          if (!row.hidden) count++;
        }
        for (const el of elements) if (el) el.hidden = previous === count;
      }
      byId('matches').textContent = count
        ? count + ' of ' + all.length + ' combinations'
        : 'No matching combinations. Try a different name or reset the filters.';
    };
    const clear = () => {
      target.value = '';
      level.value = '';
      apply();
    };
    byId('clear').onclick = () => { clear(); target.focus(); };
    target.addEventListener('input', apply);
    level.addEventListener('change', apply);
    window.addEventListener('hashchange', () => {
      const section = byId(location.hash.slice(1));
      if (!section?.hidden) return;
      clear();
      section.scrollIntoView();
    });
    window.addEventListener('pageshow', apply);
    filters.hidden = false;
    apply();
  }

  const trigger = byId('search');
  const finder = byId('finder');
  const input = byId('terms');
  const results = byId('results');
  if (!finder.showModal || !Array.isArray(window.miruGuide)) return;
  const pages = window.miruGuide.map(([url, title, section, body]) => ({
    url, title, section, body, words: lower([title, section, body].join(' ')),
    scope: url.startsWith('sources/Scope.html#')
  }));
  const render = () => {
    const terms = lower(input.value.trim()).split(/\s+/).filter(Boolean);
    const exact = terms.length === 1 && /^[gt]\d{3}$/.test(terms[0]);
    const matches = pages.filter(p => {
      if (!terms.length) return !p.url.includes('#');
      if (exact) return p.scope && lower(p.section) === terms[0];
      return terms.every(term => p.words.includes(term));
    });
    const score = p => terms.reduce((n, t) => n + Number(lower(p.section).includes(t)), 0);
    matches.sort((a, b) => Number(a.scope) - Number(b.scope) || score(b) - score(a));
    const fragment = document.createDocumentFragment();
    for (const page of matches) {
      const link = document.createElement('a');
      const snippet = document.createElement('small');
      const pos = terms.map(t => lower(page.body).indexOf(t)).find(i => i >= 0) ?? 0;
      const start = Math.max(0, pos - 38);
      const end = start + 145;
      link.href = page.url;
      if (page.scope) link.className = 'scope-hit';
      link.textContent = page.url.includes('#') ? page.title + ' / ' + page.section : page.section;
      snippet.textContent = (start ? '…' : '') + page.body.slice(start, end) + (end < page.body.length ? '…' : '');
      link.append(snippet);
      link.addEventListener('click', () => finder.close());
      fragment.append(link);
    }
    byId('count').textContent = matches.length
      ? matches.length + (terms.length ? (matches.length === 1 ? ' result' : ' results') : ' guides') + ' · Enter opens the first result'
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
      if (e.key === '/' && (e.target.isContentEditable || e.target.matches('input, textarea, select'))) return;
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
