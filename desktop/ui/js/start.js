'use strict';
/* ---------- start ---------- */
document.addEventListener('keydown', e => {
  if (!e.ctrlKey || e.altKey || e.shiftKey || document.querySelector('dialog[open]')) return;
  const i = '123'.indexOf(e.key);
  if (i >= 0 && e.key) { e.preventDefault(); go(Object.keys(SCREENS)[i]); }
  if (e.key.toLowerCase() === 's') {
    e.preventDefault();
    const ed = SCREENS[S.screen].edit;
    if (ed && ed.dirty() && !S.busy) ed.save();
  }
});

async function start() {
  T = window.__TAURI__ || window.PlaydocMock;
  const wanted = new URLSearchParams(location.search).get('screen');
  if (SCREENS[wanted]) S.screen = wanted;
  drawBridge(); draw();
  T.event.listen('playdoc://status', e => {
    S.status = e.payload; delete S.err.status;
    drawBridge();
    if (S.screen === 'connect' && !document.querySelector('dialog[open]')) draw();
  });
  await Promise.all([loadStatus(), loadDeck(), loadKeys(), loadPlugins()]);
  if (S.err.keys) say('The list of key names could not be loaded, so key names are not checked here. ' + S.err.keys, true);
  drawBridge(); draw();
  if (!S.err.keys) say('');
}
if (window.__TAURI__) start();
else {                                           // a plain browser: preview against the mock
  const mock = document.createElement('script');
  mock.src = 'mock.js';
  mock.onload = start;
  document.head.append(mock);
}
