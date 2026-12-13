// Run from the repository root: node --test site/qa/coverage.test.cjs
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const {join} = require('node:path');
const coverage = require('../coverage.js');

const fixtures = process.env.MIRU_COVERAGE_VECTORS || join(
  __dirname, '..', '..', 'crates', 'miru-core', 'tests', 'coverage.json'
);
const vectors = JSON.parse(readFileSync(fixtures, 'utf8'));
assert.ok(vectors.length, 'Expected nonempty MiruCore fixtures.');
for (const [index, item] of vectors.entries()) {
  test('MiruCore vector ' + (index + 1) + ', threshold ' + item.threshold + '%', () => {
    const outcome = coverage(item.duration_ms, item.intervals, item.threshold);
    assert.equal(outcome.milliseconds, item.viewed_ms);
    assert.equal(outcome.watched, item.watched);
  });
}

test('reordered, overlapping, out-of-range and repeated intervals', () => {
  const spans = [[40, 52], [0, 3], [3, 5], [-2, 1], [40, 52], [22, 20]];
  const input = structuredClone(spans);
  assert.deepEqual(coverage(50, spans, 31), {
    spans: [[0, 5], [40, 50]], milliseconds: 15, goal: 16, remaining: 1, watched: false
  });
  assert.deepEqual(spans, input, 'Do not reorder input: last position is independent of coverage.');
});

test('invalid rules and durations are rejected', () => {
  for (const n of [0, -10, NaN, 1.1, Infinity, Number.MAX_SAFE_INTEGER + 1]) {
    assert.throws(() => coverage(n, [], 50), RangeError);
    assert.throws(() => coverage(1000, [], n), RangeError);
  }
  assert.throws(() => coverage(1000, [], 101), RangeError);
  assert.throws(() => coverage(1000, [[null, 23]], 1), RangeError);
  assert.equal(coverage(1000, [], 1).watched, false);
  const max = Number.MAX_SAFE_INTEGER;
  assert.equal(coverage(max, [[0, max - 1]], 100).remaining, 1);
});

test('all percent settings agree with direct sample counting', () => {
  const examples = [[23, 27], [23, 27], [3, 7], [12, 16], [9, 15], [15, 22], [1, 2]];
  for (let d = 1; d < 32; ++d) {
    const count = Array.from({length: d}, (_, i) => i)
      .filter(i => examples.some(([a, b]) => a <= i && i < b)).length;
    for (let t = 1; t <= 100; ++t) {
      const outcome = coverage(d, examples, t);
      assert.equal(outcome.milliseconds, count);
      assert.equal(outcome.watched, 100 * count >= t * d);
    }
  }
});
