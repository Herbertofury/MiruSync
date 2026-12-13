'use strict';

(() => {
  const id = name => document.getElementById(name);
  let port;
  let session;
  let origin;
  let chunks = null;

  function error(text, fatal = false) {
    id('error').textContent = text;
    id('error').hidden = false;
    if (fatal) {
      id('choose').hidden = true;
      id('current').hidden = true;
    }
    chunks = null;
    id('export').disabled = false;
  }

  function send(type, fields = {}) {
    id('error').hidden = true;
    try { port.postMessage({type, origin, session, ...fields}); }
    catch { error('Connection closed. Reopen Connect on this page.', true); }
  }

  function clock(ms) {
    const total = Math.floor(ms / 1000);
    const two = n => String(n).padStart(2, '0');
    const hours = total >= 3600 ? Math.floor(total / 3600) + ':' : '';
    return hours + two(Math.floor(total / 60) % 60) + ':' + two(total % 60);
  }

  function options(items) {
    const select = id('video');
    select.replaceChildren();
    for (const item of items) {
      const label = 'Video ' + item.ordinal + ' · ' + clock(item.duration) +
        ' · ' + item.width + '×' + item.height + (item.paused ? ' · paused' : ' · active');
      select.add(new Option(label, item.key));
    }
    id('find').textContent = 'Refresh videos';
    id('setup').hidden = !items.length;
    id('message').hidden = items.length > 0;
    id('message').textContent = 'No supported video found. Load a finite, unencrypted video in the main page, then refresh.';
    if (items.length) select.focus();
  }

  function status(record) {
    id('choose').hidden = !!record;
    id('current').hidden = !record;
    if (!record) {
      session = null;
      id('find').textContent = 'Find videos here';
      id('setup').hidden = true;
      id('title').value = '';
      id('video').replaceChildren();
      id('message').hidden = true;
      id('saved').hidden = true;
      id('confirm').hidden = true;
      id('discard').hidden = false;
      return;
    }
    session = record.session;
    id('name').textContent = record.title;
    id('state').textContent = {
      ready: 'Waiting for playback', playing: 'Recording playback',
      paused: 'Paused', buffering: 'Buffering', seeking: 'Seeking', finished: 'Recording stopped'
    }[record.state];
    id('time').textContent = clock(record.position) + ' / ' + clock(record.duration);
    id('count').textContent = record.count;
    id('stop').hidden = !record.active;
    id('review').hidden = record.active;
    id('export').hidden = !record.count;
    id('note').textContent = record.active
      ? 'You can close this panel. Reopen it here to stop and save before leaving the page.'
      : record.reason + (record.count ? ' Save the events for offline replay.' : ' No playback to export.');
  }

  function download() {
    if (!chunks || !chunks.length) return error('No observations were received.');
    const blob = new Blob(chunks, {type: 'application/x-ndjson'});
    chunks = null;
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = 'mirusync-playback.jsonl';
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    id('saved').hidden = false;
    id('export').disabled = false;
  }

  function receive(message) {
    switch (message.type) {
      case 'status': status(message.recording); break;
      case 'choices': options(message.options); break;
      case 'error': error(message.text); break;
      case 'chunk': chunks?.push(message.chunk); break;
      case 'complete': download(); break;
    }
  }

  async function connect() {
    try {
      const [tab] = await chrome.tabs.query({active: true, currentWindow: true});
      if (!tab?.url || tab.incognito || !/^https?:\/\//i.test(tab.url)) {
        id('origin').textContent = 'Unavailable on this tab';
        return error('Choose a regular HTTP or HTTPS video tab. Private and browser pages are excluded.', true);
      }
      origin = new URL(tab.url).origin;
      id('origin').textContent = origin;
      const [frame] = await chrome.scripting.executeScript({
        target: {tabId: tab.id}, world: 'ISOLATED', files: ['observer.js', 'document.js']
      });
      // Use the browser-supplied document ID, not the completion value of
      // an injected file. The isolated receiver verifies origin on every message.
      if (!frame?.documentId || frame.frameId !== 0) {
        return error('Page changed. Reopen Connect and confirm the site.', true);
      }
      port = chrome.tabs.connect(tab.id, {documentId: frame.documentId, name: 'miru-observations-v1'});
      port.onMessage.addListener(receive);
      port.onDisconnect.addListener(() => {
        void chrome.runtime.lastError;
        error('This page is no longer available. Reopen Connect on a video tab.', true);
      });
      send('status');
    } catch {
      error('Could not reach this page. Reopen Connect on a regular video tab.', true);
    }
  }

  id('find').addEventListener('click', () => send('find'));
  id('setup').addEventListener('submit', event => {
    event.preventDefault();
    send('start', {key: id('video').value, title: id('title').value});
  });
  id('stop').addEventListener('click', () => send('stop'));
  id('export').addEventListener('click', () => {
    chunks = [];
    id('export').disabled = true;
    send('export');
  });
  id('discard').addEventListener('click', () => {
    id('confirm').hidden = false;
    id('discard').hidden = true;
    id('cancel').focus();
  });
  id('cancel').addEventListener('click', () => {
    id('confirm').hidden = true;
    id('discard').hidden = false;
    id('discard').focus();
  });
  id('clear').addEventListener('click', () => send('discard'));
  connect();
})();
