'use strict';

(() => {
  const id = name => document.getElementById(name);
  const theme = id('theme');
  const editor = id('editor');
  const search = id('search');
  const topics = [...document.querySelectorAll('.topics a')];
  const results = id('results');
  const threshold = id('threshold');
  const examples = [...document.querySelectorAll('[data-example]')];
  const patterns = {
    half: [[0, 9], [15, 18]],
    skip: [[0, 3], [23, 24]],
    repeat: [[0, 8], [0, 8]]
  };
  let state;

  function applyTheme(name) {
    const light = name === 'light';
    document.documentElement.dataset.theme = name;
    theme.querySelector('use').setAttribute('href', light ? '#i-moon' : '#i-sun');
    theme.setAttribute('aria-label', light ? 'Switch to dark theme' : 'Switch to light theme');
  }

  applyTheme(document.documentElement.dataset.theme);
  theme.hidden = false;
  theme.addEventListener('click', () => {
    const name = document.documentElement.dataset.theme === 'light' ? 'dark' : 'light';
    applyTheme(name);
    try { localStorage.setItem('mirusync-theme', name); } catch { /* Optional. */ }
  });
  window.addEventListener('storage', e => {
    if (e.key === 'mirusync-theme') applyTheme(e.newValue === 'light' ? 'light' : 'dark');
  });

  const commands = {
    desktop: [id('command').textContent, id('command-note').textContent],
    help: ['cargo run --locked -p miru-tool -- --help', 'Show offline commands without opening a library or signing in.'],
    connect: [
      [
        '$events = Read-Host "Path to the downloaded JSONL file"',
        '$db = Join-Path $env:TEMP ("connect-" + [guid]::NewGuid() + ".sqlite3")',
        'cargo run --locked -p miru-tool -- replay "$db" "$events"',
        'cargo run --locked -p miru-tool -- list "$db"'
      ].join('\n'),
      'PowerShell: enter the path to a trusted Connect export without quotes. This creates a temporary test library.'
    ]
  };
  const tasks = [...document.querySelectorAll('[data-task]')];
  id('commands').hidden = false;
  for (const button of tasks) {
    button.addEventListener('click', () => {
      const [code, note] = commands[button.dataset.task];
      id('command').textContent = code;
      id('command-note').textContent = note;
      id('copy-state').textContent = '';
      for (const task of tasks) task.setAttribute('aria-pressed', String(task === button));
    });
  }

  // A late clipboard reply must not select an old command over the latest one.
  let lastCopy = 0;
  async function copyCommand(name) {
    const attempt = ++lastCopy;
    for (const status of document.querySelectorAll('.terminal [role="status"]')) {
      status.textContent = '';
    }
    const command = id(name);
    const value = command.textContent;
    const fromSource = name === 'command';
    const live = id(fromSource ? 'copy-state' : name + '-state');
    try {
      await navigator.clipboard.writeText(value);
      if (attempt !== lastCopy || command.textContent !== value) return;
      live.textContent = name === 'hash-command' ? 'Copied. Paste it in PowerShell to check a file.' :
        fromSource ? 'Copied. Run it in the project root.' :
        'Copied. Run it in the extracted folder.';
    } catch {
      if (attempt !== lastCopy || command.textContent !== value) return;
      const range = document.createRange();
      range.selectNodeContents(command);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      live.textContent = 'Command selected. Use Ctrl+C or ⌘C to copy it.';
    }
  }
  for (const button of document.querySelectorAll('[data-copy]')) {
    button.hidden = false;
    button.addEventListener('click', () => copyCommand(button.dataset.copy));
  }

  function filter() {
    const words = search.value.trim().toLowerCase().split(/\s+/);
    let count = 0;
    for (const topic of topics) {
      const text = (topic.textContent + ' ' + topic.dataset.keywords).toLowerCase();
      topic.hidden = !words.every(word => text.includes(word));
      if (!topic.hidden) count++;
    }
    results.hidden = !words[0];
    results.textContent = count ? count + (count === 1 ? ' guide' : ' guides') :
      'No matching guides. Try “players” or “setup”, or browse the full wiki below.';
  }

  search.closest('label').hidden = false;
  search.addEventListener('input', filter);
  document.addEventListener('keydown', e => {
    if (editor.open || e.isComposing || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === '/' && !e.target.closest('input,textarea,[contenteditable]')) {
      e.preventDefault();
      search.focus();
      search.select();
    }
    if (e.key === 'Escape' && e.target === search && search.value) {
      e.preventDefault();
      search.value = '';
      filter();
    }
  });
  // History navigation can restore form controls after deferred scripts run.
  // Reconcile once after restoration without saving any playback data.
  window.addEventListener('pageshow', () => requestAnimationFrame(() => {
    filter();
    if (id('rule').textContent !== threshold.value + '%') display();
    else reviewEpisode();
  }));

  function clock(ms) {
    const seconds = Math.ceil(ms / 1000);
    const two = value => String(value).padStart(2, '0');
    const prefix = seconds >= 3600 ? Math.floor(seconds / 3600) + ':' : '';
    return prefix + two(Math.floor(seconds / 60) % 60) + ':' + two(seconds % 60);
  }

  function parse(text) {
    const value = text.trim();
    if (!/^(?:\d+:[0-5]\d:|\d+:)[0-5]\d$/.test(value)) return null;
    const ms = value.split(':').reduce((total, part) => total * 60 + Number(part), 0) * 1000;
    return Number.isSafeInteger(ms) ? ms : null;
  }

  // The fictional episode uses the calculator's decision, not a rounded percentage
  // or a playhead. It never constructs an event, account or provider request.
  const cases = id('anime-cases');
  const held = [id('anime-result').textContent, id('anime-reason').textContent];
  const matches = {
    split: held,
    remake: [held[0], 'The original and the remake both have an episode 13. Check the year and the exact SIMKL anime ID, not just the title.'],
    incomplete: ['Still in progress', 'The SIMKL anime ID and episode 13 match, but playback hasn’t reached your local threshold.'],
    exact: ['Episode identified', 'The SIMKL anime ID and episode 13 match. That identifies one episode, not a whole season. It doesn’t grant permission to send.']
  };

  function reviewEpisode() {
    const choice = cases.querySelector(':checked').value;
    const key = choice === 'exact' && !state.watched ? 'incomplete' : choice;
    const outcome = id('anime-result');
    const reason = id('anime-reason');
    const [heading, detail] = matches[key];
    if (reason.textContent === detail) return;
    outcome.textContent = heading;
    outcome.parentElement.querySelector('use').setAttribute('href', key === 'exact' ? '#i-check' : '#i-shield');
    reason.textContent = detail;
  }
  cases.addEventListener('change', reviewEpisode);

  function display() {
    const {duration, intervals} = state;
    const position = intervals.length ? intervals[intervals.length - 1][1] : 0;
    const {spans, milliseconds, remaining, watched} =
      window.miruCoverage(duration, intervals, threshold.valueAsNumber);
    const arcs = document.createDocumentFragment();
    for (const [from, to] of spans) {
      const circle = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
      circle.setAttribute('cx', '120');
      circle.setAttribute('cy', '120');
      circle.setAttribute('r', '96');
      circle.setAttribute('pathLength', '1');
      circle.setAttribute('stroke-dasharray', ((to - from) / duration) + ' 1');
      circle.setAttribute('stroke-dashoffset', String(-from / duration));
      arcs.appendChild(circle);
    }
    id('arcs').replaceChildren(arcs);
    id('needle').setAttribute('transform', 'rotate(' + (360 * position / duration) + ' 120 120)');
    const tenths = Number((BigInt(milliseconds) * 1000n) / BigInt(duration));
    id('percent').textContent = (tenths / 10) + '%';
    id('decision').textContent = watched ? 'Watched' : 'In progress';
    id('decision').classList.toggle('wait', !watched);
    id('reason').textContent = watched ? 'Threshold reached' : clock(remaining) + ' more needed';
    id('viewed').textContent = clock(milliseconds);
    id('position').textContent = clock(position);
    id('duration').textContent = clock(duration);
    id('pattern').textContent = intervals.map(([a, b]) => clock(a) + ' → ' + clock(b)).join('   ·   ');
    id('rule').textContent = threshold.value + '%';
    state.watched = watched;
    id('anime-local').textContent = id('decision').textContent;
    id('anime-coverage').textContent = id('percent').textContent + ' viewed · ' + threshold.value + '% rule';
    reviewEpisode();
    id('reset').hidden = threshold.value === '50';
    threshold.setAttribute('aria-valuetext', threshold.value + ' percent');
    for (const button of examples) {
      button.setAttribute('aria-pressed', String(button.dataset.example === state.example));
    }
  }

  function choose(example) {
    state = {
      example, duration: 24 * 60_000,
      intervals: patterns[example].map(span => span.map(time => time * 60_000))
    };
    display();
  }

  examples.forEach(button => button.addEventListener('click', () => choose(button.dataset.example)));
  threshold.addEventListener('input', display);
  id('reset').addEventListener('click', () => {
    threshold.value = '50';
    display();
    threshold.focus();
  });

  const fields = id('spans');
  function labelRows() {
    [...fields.children].forEach((row, i) => {
      row.children[0].setAttribute('aria-label', 'Interval ' + (i + 1) + ' start');
      row.children[1].setAttribute('aria-label', 'Interval ' + (i + 1) + ' end');
      row.children[2].setAttribute('aria-label', 'Remove interval ' + (i + 1));
      row.children[2].hidden = fields.childElementCount < 2;
    });
  }

  function addRow([start, end] = []) {
    const row = id('interval').content.firstElementChild.cloneNode(true);
    row.children[0].value = start == null ? '' : clock(start);
    row.children[1].value = end == null ? '' : clock(end);
    row.children[2].addEventListener('click', () => {
      const focus = row.nextElementSibling || row.previousElementSibling;
      row.remove();
      labelRows();
      id('error').hidden = true;
      focus.firstElementChild.focus();
    });
    fields.appendChild(row);
    return row.firstElementChild;
  }

  id('edit').addEventListener('click', () => {
    fields.replaceChildren();
    state.intervals.forEach(addRow);
    labelRows();
    id('length').value = clock(state.duration);
    id('length').removeAttribute('aria-invalid');
    id('error').hidden = true;
    editor.showModal();
    id('length').focus();
  });
  id('cancel').addEventListener('click', () => editor.close());
  id('discard').addEventListener('click', () => editor.close());
  id('append').addEventListener('click', () => {
    const target = addRow();
    labelRows();
    target.focus();
  });

  function invalid(input, text) {
    input.setAttribute('aria-invalid', 'true');
    id('error').hidden = false;
    id('error').textContent = text;
    input.focus();
  }

  id('interval-form').addEventListener('submit', e => {
    e.preventDefault();
    editor.querySelectorAll('[aria-invalid]').forEach(field => field.removeAttribute('aria-invalid'));
    const duration = parse(id('length').value);
    if (!duration) return invalid(id('length'), 'Enter a positive duration, for example 24:00.');
    const intervals = [];
    for (const row of fields.children) {
      const [from, to] = row.children;
      const start = parse(from.value);
      const end = parse(to.value);
      const prefix = 'Interval ' + (intervals.length + 1) + ': ';
      if (start == null || start >= duration) {
        return invalid(from, prefix + 'enter a start time before ' + clock(duration) + '.');
      }
      if (end == null || end > duration || end <= start) {
        return invalid(to, prefix + 'enter an end after ' + clock(start) + ', up to ' + clock(duration) + '.');
      }
      intervals.push([start, end]);
    }
    state = {duration, intervals};
    display();
    editor.close();
  });

  choose('half');
  id('lab').hidden = false;
  cases.hidden = false;
  document.querySelector('.anime-time').hidden = false;
  if (location.hash === '#lab') id('lab').scrollIntoView({behavior: 'instant'});
})();
