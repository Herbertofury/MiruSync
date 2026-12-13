'use strict';

// Compare only the flat tracking-preview package, never a directory or ZIP.
// This checks consistency, not signatures, provenance, or the state of the OS.
(() => {
  const panel = document.getElementById('package-check');
  if (!panel || !globalThis.crypto?.subtle || !globalThis.File?.prototype.arrayBuffer) return;
  const input = document.getElementById('package-files');
  const clear = document.getElementById('package-clear');
  const status = document.getElementById('package-status');
  const members = ['BUILD.md', 'LICENSE-GPUI', 'miru-bridge.exe', 'miru-tool.exe',
    'mirusync.exe', 'README.md', 'STATUS.md', 'watchlist-review.json'];
  const expected = [...members, 'SHA256SUMS'];
  let generation = 0;

  const reset = () => {
    generation++;
    input.value = '';
    status.textContent = '';
    delete status.dataset.state;
  };
  clear.onclick = () => { reset(); input.focus(); };
  window.addEventListener('pagehide', reset);

  // Reject ambiguous or unrelated selections before reading any bytes. Never
  // echo arbitrary names, paths, or text from a file into the result.
  input.onchange = async () => {
    const files = Array.from(input.files);
    if (!files.length) return reset();
    const current = ++generation;
    status.textContent = '';
    delete status.dataset.state;
    const show = (text, state = 'error') => {
      if (current !== generation) return;
      status.dataset.state = state;
      status.textContent = text;
    };
    const byName = new Map(files.map(file => [file.name, file]));
    if (files.length !== byName.size || files.some(f => !expected.includes(f.name))) {
      input.value = '';
      return show('Unexpected or duplicate file. Select only the nine original tracking preview files.');
    }
    const missing = expected.filter(name => !byName.has(name));
    if (missing.length) return show('Missing: ' + missing.join(', ') + '. Reselect all nine files.');
    const manifest = byName.get('SHA256SUMS');
    const build = byName.get('BUILD.md');
    if (manifest.size > 4096 || build.size > 4096 || files.some(f => !f.size)) {
      return show('Empty file or unexpected build metadata. Check your original ZIP.');
    }
    try {
      const lines = (await manifest.text()).replace(/\r?\n$/, '').split(/\r?\n/);
      const hashes = new Map();
      for (const line of lines) {
        const entry = /^([a-f0-9]{64})  (.+)$/i.exec(line);
        if (!entry || !members.includes(entry[2]) || hashes.has(entry[2])) {
          return show('Invalid or duplicate entry in SHA256SUMS. Do not mix packages.');
        }
        hashes.set(entry[2], entry[1].toLowerCase());
      }
      if (hashes.size !== members.length) return show('Incomplete SHA256SUMS. Expected eight entries.');
      let commit;
      // Hash serially so only one binary needs to be read at a time.
      for (const [index, name] of members.entries()) {
        if (current !== generation) return;
        show('Checking ' + (index + 1) + ' of 8: ' + name, 'busy');
        const bytes = await byName.get(name).arrayBuffer();
        const digest = await crypto.subtle.digest('SHA-256', bytes);
        const hex = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('');
        if (hex !== hashes.get(name)) return show('Checksum mismatch: ' + name + '. Do not run this copy.');
        if (name === 'BUILD.md') {
          const details = new TextDecoder().decode(bytes).split(/\r?\n/);
          const source = details.filter(line => /^Source commit:/i.test(line));
          commit = source.length === 1 && /^Source commit: ([a-f0-9]{40})$/i.exec(source[0])?.[1];
          if (!commit) return show('Missing or ambiguous source commit in BUILD.md.');
        }
      }
      show('All 8 hashes match SHA256SUMS. BUILD.md lists ' + commit +
        '. Compare it with the trusted source commit. This does not verify the publisher or launch.', 'match');
    } catch {
      show('Could not read the selection. Check the files are fully extracted, then reselect all nine.');
    }
  };
  panel.hidden = false;
})();
