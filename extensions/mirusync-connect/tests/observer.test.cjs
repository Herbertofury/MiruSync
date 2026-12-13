'use strict';
const assert = require('node:assert/strict');
const {test} = require('node:test');
const {readFileSync} = require('node:fs');
const {join} = require('node:path');
const {capture, available} = require('../extension/observer.js');

global.location = {href: 'https://example.invalid/page?private=never-record'};

function player(overrides = {}) {
  const callbacks = new Map();
  return {
    isConnected: true, currentSrc: 'blob:https://example.invalid/never-export',
    duration: 100, readyState: 4, paused: true, ended: false, seeking: false,
    currentTime: 0, playbackRate: 1, mediaKeys: null, error: null,
    addEventListener: (type, fn) => callbacks.set(type, fn),
    removeEventListener: type => callbacks.delete(type),
    trigger: (type, isTrusted = true) => callbacks.get(type)?.({type, isTrusted}),
    attached: () => callbacks.size,
    ...overrides
  };
}

function lines(record) {
  const parts = [];
  record.exportTo(chunk => parts.push(chunk));
  return parts.join('').trimEnd().split('\n').map(JSON.parse);
}

test('MV3 requires an explicit action, not ongoing access to sites or accounts', () => {
  const manifest = JSON.parse(readFileSync(join(__dirname, '../extension/manifest.json')));
  assert.equal(manifest.manifest_version, 3);
  assert.deepEqual(manifest.permissions, ['activeTab', 'scripting']);
  for (const field of ['host_permissions', 'optional_host_permissions', 'content_scripts',
    'background', 'web_accessible_resources', 'externally_connectable']) {
    assert.equal(manifest[field], undefined, field);
  }
  assert.ok(manifest.action.default_popup);
  assert.match(manifest.content_security_policy.extension_pages, /default-src 'none'/);
});

test('no records until playback; starting a paused item, user seeking or forged events do not qualify', () => {
  const video = player();
  const recording = capture(video, 'Mock S01E02', () => {});
  video.currentTime = 97;
  video.trigger('seeking');
  video.trigger('seeked');
  video.paused = false;
  video.trigger('playing', false);
  assert.equal(recording.status().count, 0);
  recording.stop();
  assert.equal(video.attached(), 0);
  assert.throws(() => lines(recording), /before export/);
});

test('trusted events produce increasing times, state boundaries and no site URL in export', () => {
  const video = player({paused: false});
  const recording = capture(video, 'Mock S01E02', () => {});
  assert.throws(() => lines(recording), /Stop/);
  video.currentTime = 2;
  video.trigger('waiting');
  video.trigger('timeupdate');
  video.trigger('playing');
  video.playbackRate = 1.5;
  video.trigger('ratechange');
  video.currentTime = 87;
  video.trigger('seeking');
  video.trigger('seeked');
  video.currentTime = 88;
  video.paused = true;
  video.trigger('pause');
  recording.stop();
  const events = lines(recording);
  assert.deepEqual(events.map(event => event.state), [
    'playing', 'buffering', 'playing', 'playing', 'seeking', 'playing', 'paused', 'stopped'
  ]);
  assert.ok(events.every((e, i) => !i || e.at_ms > events[i - 1].at_ms));
  assert.equal(events[3].rate, 1.5);
  assert.ok(events.every(e => e.title === 'Mock S01E02' && e.source === 'mirusync-connect'));
  assert.doesNotMatch(JSON.stringify(events), /never-record|never-export|https:|blob:/);
  recording.clear();
  assert.throws(() => lines(recording), /before export/);
});

test('unknown, encrypted, live and detached videos require another source', () => {
  for (const overrides of [
    {duration: Infinity}, {duration: NaN}, {duration: 0}, {isConnected: false},
    {currentSrc: ''}, {mediaKeys: {}}, {srcObject: {}}, {error: {}}, {readyState: 0}
  ]) assert.equal(available(player(overrides)), false);
  for (const forbidden of ['', '  ', null, 'https://example.invalid/watch', '/private/movie',
    'file:secret', 'C:\\private\\movie', 'data:xyz', 'my\ntitle']) {
    assert.throws(() => capture(player(), forbidden, () => {}), /title/);
  }
});

test('stop on SPA transition, source swap or key acquisition; never carry over a title', () => {
  for (const replacement of [{currentSrc: 'new'}, {mediaKeys: {}}, {duration: 50},
    {isConnected: false}, {error: {}}, {srcObject: {}}]) {
    const video = player({paused: false, currentTime: 3});
    const recording = capture(video, 'Old', () => {});
    Object.assign(video, replacement, {currentTime: 22});
    video.trigger('timeupdate');
    assert.equal(recording.active, false);
    assert.equal(video.attached(), 0);
    assert.equal(lines(recording).at(-1).position_ms, 3000);
  }
  const recording = capture(player({paused: false}), 'Old', () => {});
  location.href += '#next';
  assert.equal(recording.status().active, false);
});

test('stop safely on unsupported rates without fabricated completion', () => {
  const video = player({paused: false});
  const recording = capture(video, 'Test', () => {});
  video.playbackRate = -1;
  video.trigger('ratechange');
  assert.deepEqual(lines(recording).map(e => e.state), ['playing', 'stopped']);
});

test('a new session is isolated; large exports span messages without loss', () => {
  const video = player({paused: false, duration: 1000});
  const first = capture(video, 'Test', () => {});
  const other = capture(player({paused: false}), 'Test', () => {});
  assert.notEqual(other.session, first.session);
  for (let i = 1; i <= 512; ++i) {
    video.currentTime = i;
    video.trigger('seeking');
    video.trigger('seeked');
  }
  first.stop();
  const events = lines(first);
  assert.equal(events.length, 1026);
  assert.equal(events.at(-1).position_ms, 512000);
  assert.equal(other.status().count, 1);
  assert.equal(other.active, true);
  other.stop();
});
