// The site explains MiruCore's coverage rule. This is not a player, a tracker,
// or a remote sync client. Compare to the Rust conformance cases in tests/.
(function (root) {
  'use strict';

  function coverage(duration, intervals, threshold) {
    if (!Number.isSafeInteger(duration) || duration <= 0 ||
        !Number.isSafeInteger(threshold) || threshold < 1 || threshold > 100) {
      throw new RangeError('A positive duration and a 1–100% completion rule are required.');
    }
    const sorted = intervals.map(([start, end]) => {
      if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end)) {
        throw new RangeError('Use whole milliseconds.');
      }
      return [Math.max(start, 0), Math.min(end, duration)];
    }).filter(([start, end]) => end > start).sort(([a], [b]) => a - b);

    const spans = [];
    for (const [start, end] of sorted) {
      const tail = spans[spans.length - 1];
      if (tail && start <= tail[1]) tail[1] = Math.max(tail[1], end);
      else spans.push([start, end]);
    }
    const milliseconds = spans.reduce((total, [a, b]) => total + (b - a), 0);
    const goal = Number((BigInt(duration) * BigInt(threshold) + 99n) / 100n);
    return {
      spans, milliseconds, goal,
      remaining: Math.max(0, goal - milliseconds),
      watched: milliseconds >= goal
    };
  }
  if (typeof module === 'object' && module.exports) module.exports = coverage;
  else root.miruCoverage = coverage;
})(globalThis);
