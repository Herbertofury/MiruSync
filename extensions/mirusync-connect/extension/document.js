// Executed in Chromium's isolated world in the top frame, only after action
// invocation. The popup cannot reuse a grant for a different document.
(() => {
  'use strict';
  if (window !== window.top || !/^https?:$/.test(location.protocol)) return null;
  if (globalThis.miruConnectInstalled) return location.origin;
  globalThis.miruConnectInstalled = true;
  const media = globalThis.miruMedia;
  const ports = new Set();
  let recording = null;

  function status() {
    return {type: 'status', recording: recording?.status() ?? null};
  }

  function notify() {
    for (const port of ports) {
      try { port.postMessage(status()); }
      catch { ports.delete(port); } // The popup closed during this event.
    }
  }

  chrome.runtime.onConnect.addListener(port => {
    if (port.name !== 'miru-observations-v1' || port.sender?.id !== chrome.runtime.id ||
        port.sender?.url !== chrome.runtime.getURL('popup.html')) {
      port.disconnect();
      return;
    }
    const choices = new Map();
    ports.add(port);
    port.onDisconnect.addListener(() => ports.delete(port));
    port.onMessage.addListener(message => {
      try {
        if (!message || message.origin !== location.origin) {
          throw new Error('Page changed. Close and reopen MiruSync Connect.');
        }
        if (message.type === 'status') {
          port.postMessage(status());
          return;
        }
        if (message.type === 'find') {
          if (recording) throw new Error('Discard the previous recording before starting another.');
          choices.clear();
          const options = [];
          [...document.querySelectorAll('video')].forEach((video, i) => {
            if (!media.available(video)) return;
            const key = media.token();
            choices.set(key, {video, matches: media.identify(video)});
            options.push({
              key, ordinal: i + 1, duration: media.milliseconds(video.duration),
              width: video.videoWidth, height: video.videoHeight, paused: video.paused
            });
          });
          port.postMessage({type: 'choices', options});
          return;
        }
        if (message.type === 'start') {
          if (recording) throw new Error('There is already a recording in this tab.');
          const choice = choices.get(message.key);
          if (!choice?.matches()) throw new Error('The video changed. Refresh the choices.');
          recording = media.capture(choice.video, message.title, notify);
          choices.clear();
          notify();
          return;
        }
        if (!recording || message.session !== recording.session) {
          throw new Error('No matching recording in this document. Reopen Connect.');
        }
        if (message.type === 'stop') recording.stop();
        if (message.type === 'export') {
          recording.exportTo(chunk => port.postMessage({type: 'chunk', chunk}));
          port.postMessage({type: 'complete'});
        }
        if (message.type === 'discard') {
          const old = recording;
          recording = null;
          old.clear();
          notify();
        }
      } catch (error) {
        port.postMessage({type: 'error', text: error.message});
      }
    });
  });

  window.addEventListener('pagehide', () => {
    for (const port of ports) port.disconnect();
    ports.clear();
    const old = recording;
    recording = null;
    old?.clear();
  });
  return location.origin;
})();
