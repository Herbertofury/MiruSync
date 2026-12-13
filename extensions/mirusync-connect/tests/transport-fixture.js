// Test-only extension API boundary for local HTML5 playback; never package.
// The popup and document scripts are unchanged. This does not grant activeTab
// or prove that a real browser installed or dispatched the extension.
(() => {
  'use strict';
  globalThis.chrome ??= {};
  if (window.top !== window) {
    chrome.runtime = {lastError: undefined};
    chrome.tabs = {
      async query(params) {
        if (!params.active || !params.currentWindow) throw new Error('Expected the selected tab only');
        return [{id: 1, url: parent.location.href, incognito: !!parent.testPrivate}];
      },
      connect(id, options) {
        if (id !== 1 || options.documentId !== 'synthetic-document') throw new Error('Document mismatch');
        return parent.attach(options.name);
      }
    };
    chrome.scripting = {
      async executeScript(details) {
        if (details.target.tabId !== 1 || details.target.allFrames || details.world !== 'ISOLATED') {
          throw new Error('Only a selected, top-level video is permitted');
        }
        for (const name of details.files) await parent.inject(name);
        return [{documentId: 'synthetic-document', frameId: 0, result: parent.location.origin}];
      }
    };
    return;
  }

  let onConnect;
  chrome.runtime = {
    id: 'synthetic-test',
    getURL: name => new URL(name, location.href).href,
    onConnect: {addListener: listener => { onConnect = listener; }}
  };
  window.inject = name => new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.onload = resolve;
    script.onerror = reject;
    script.src = name;
    document.head.appendChild(script);
  });

  function stub() {
    let listener;
    return {
      addListener: fn => { listener = fn; },
      dispatch: data => listener?.(data)
    };
  }
  window.attach = name => {
    const a = {name, onMessage: stub(), onDisconnect: stub()};
    const b = {
      name,
      sender: {id: chrome.runtime.id, url: chrome.runtime.getURL('popup.html')},
      onMessage: stub(), onDisconnect: stub()
    };
    a.postMessage = m => queueMicrotask(() => b.onMessage.dispatch(structuredClone(m)));
    b.postMessage = m => queueMicrotask(() => a.onMessage.dispatch(structuredClone(m)));
    window.detach = a.disconnect = b.disconnect = () => {
      b.onDisconnect.dispatch();
      a.onDisconnect.dispatch();
    };
    onConnect(b);
    return a;
  };
})();
