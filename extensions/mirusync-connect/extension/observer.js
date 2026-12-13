// All evidence stays in the selected document until an explicit local export.
// No page titles, URLs or media bytes are included in the observation schema.
(function (root) {
  'use strict';

  const mediaEvents = [
    'playing', 'timeupdate', 'pause', 'waiting', 'seeking', 'seeked', 'ended',
    'ratechange', 'durationchange', 'emptied', 'loadstart', 'encrypted', 'error', 'abort'
  ];

  function token() {
    return Array.from(crypto.getRandomValues(new Uint8Array(16)),
      x => x.toString(16).padStart(2, '0')).join('');
  }

  function milliseconds(value) {
    const ms = Math.round(value * 1000);
    return Number.isSafeInteger(ms) && ms >= 0 ? ms : null;
  }

  function available(video) {
    return video.isConnected && !!video.currentSrc && !video.srcObject && !video.mediaKeys &&
      !video.error && !!milliseconds(video.duration) && video.readyState >= 1;
  }

  function identify(video) {
    // Identity is compared only in the isolated world. A different video, page
    // or duration requires fresh confirmation, never silent carry-over.
    const source = video.currentSrc;
    const duration = milliseconds(video.duration);
    const page = location.href;
    return () => video.isConnected && video.currentSrc === source &&
      milliseconds(video.duration) === duration && location.href === page &&
      !video.srcObject && !video.mediaKeys && !video.error;
  }

  function capture(video, label, changed) {
    const title = typeof label === 'string' ? label.trim() : '';
    if (!title || /[\p{Cc}\\]|:\/\/|^\/|^(?:blob|file|data|javascript):/iu.test(title)) {
      throw new Error('Enter a media title, not a link or file path.');
    }
    if (!available(video)) throw new Error('Video changed. Choose a loaded video again.');
    const duration = milliseconds(video.duration);
    let sameVideo = identify(video);
    const session = token();
    const records = [];
    let active = true;
    let waiting = false;
    let reason = '';
    let previous;

    function mode() {
      if (video.seeking) return 'seeking';
      if (video.paused || video.ended || video.playbackRate === 0) return 'paused';
      if (waiting || video.readyState < 3) return 'buffering';
      return 'playing';
    }

    function save(state, frequent = false, lastPosition = false) {
      const time = Math.floor(performance.timeOrigin + performance.now());
      const position = lastPosition ? previous?.position_ms : milliseconds(video.currentTime);
      const rate = lastPosition ? previous?.rate : video.playbackRate;
      if (position == null || position > duration || !Number.isFinite(rate) ||
          (state === 'playing' && (rate < .05 || rate > 16))) return false;
      if (!previous && state !== 'playing') return true;
      if (previous && state === previous.state && rate === previous.rate &&
          (position === previous.position_ms ||
            (frequent && time - previous.at_ms < 900))) return true;
      const record = {
        source: 'mirusync-connect', session, title,
        series: null, season: null, episode: null,
        position_ms: position, duration_ms: duration,
        at_ms: Math.max(time, (previous?.at_ms ?? -1) + 1),
        state, rate
      };
      records.push(record);
      previous = record;
      return true;
    }

    function finish(message, finalState = 'stopped', usePrevious = true) {
      if (!active) return;
      active = false;
      for (const type of mediaEvents) video.removeEventListener(type, observe);
      if (previous && !save(finalState, false, usePrevious)) save('stopped', false, true);
      reason = message;
      // Do not retain the old DOM node or its URL while awaiting export.
      video = null;
      sameVideo = null;
      changed();
    }

    function observe(event) {
      if (!active || !event.isTrusted) return;
      if (!sameVideo() || ['emptied', 'loadstart', 'encrypted', 'error', 'abort'].includes(event.type)) {
        finish('Media changed or became unavailable. Review the previous recording.');
        return;
      }
      if (event.type === 'ended') {
        finish('Video ended.', 'ended', false);
        return;
      }
      if (event.type === 'waiting') waiting = true;
      if (event.type === 'playing' || event.type === 'seeked') waiting = false;
      // Never turn a seek into viewed time, even when completion of the seek
      // raced delivery of the seeking event.
      const state = event.type === 'seeking' ? 'seeking' : mode();
      const before = records.length;
      if (!save(state, event.type === 'timeupdate')) {
        finish('The player reported unsupported timing. Review the recording.');
      } else if (records.length !== before) changed();
    }

    if (!save(mode())) throw new Error('Unsupported video position or playback rate.');
    for (const type of mediaEvents) video.addEventListener(type, observe);
    return {
      get active() { return active; },
      get session() { return session; },
      status() {
        if (active && !sameVideo()) finish('The selected video changed.');
        return {
          session, title, active, reason, count: records.length, duration,
          state: active ? (previous?.state || 'ready') : 'finished',
          position: previous?.position_ms ?? 0
        };
      },
      stop() {
        if (active && sameVideo() && previous) save(mode());
        finish('Stopped by you.');
      },
      clear() {
        finish('Discarded.');
        records.length = 0;
        previous = undefined;
      },
      exportTo(send) {
        if (active || !records.length) throw new Error('Stop a recording with playback before export.');
        // Split messages, never the exported file or the user's history.
        for (let i = 0; i < records.length; i += 128) {
          send(records.slice(i, i + 128).map(item => JSON.stringify(item) + '\n').join(''));
        }
      }
    };
  }

  const api = {available, capture, identify, milliseconds, token};
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.miruMedia = api;
})(globalThis);
