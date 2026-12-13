'use strict';
// Apply before the first paint. file:// and restricted browsers may deny storage.
try {
  if (localStorage.getItem('mirusync-theme') === 'light') {
    document.documentElement.dataset.theme = 'light';
  }
} catch { /* Theme changes still work in memory. */ }
