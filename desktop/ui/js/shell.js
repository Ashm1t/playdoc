'use strict';
// The frame around the screens: tabs, header, bridge status, and moving between screens.
/* ---------- shell ---------- */
const SCREENS = {
  connect: { title: 'Connect', draw: drawConnect },
  deck:    { title: 'Deck', draw: drawDeck, edit: { what: 'The deck', dirty: deckDirty, save: saveDeck, revert: revertDeck } },
  plugins: { title: 'Plugins', draw: drawPlugins }
};

function drawTabs() {
  put($('tabs'), ...Object.entries(SCREENS).map(([name, sc], i) =>
    h('button', { type: 'button', class: 'tab', 'aria-current': name === S.screen ? 'page' : null, 'data-f': 'tab-' + name,
      title: `Ctrl+${i + 1}`, onclick: () => go(name) },
      h('span', { class: 'tab-n', text: '0' + (i + 1), 'aria-hidden': 'true' }), sc.title)));
}
function drawBridge() {
  const st = S.status, n = st?.devices.length || 0;
  const state = !st ? 'off' : st.error ? 'bad' : st.running ? 'on' : 'off';
  $('bridge').className = state;
  put($('bridge'), 
    h('span', { class: 'b1', text: !st ? 'Bridge not reached' : st.error ? 'Bridge error' : st.running ? 'Bridge running' : 'Bridge stopped' }),
    h('span', { class: 'b2', text: !st || !st.running ? '' : n === 0 ? 'No phone connected' : n === 1 ? '1 phone connected' : `${n} phones connected` }));
}
function drawHead() {
  const sc = SCREENS[S.screen];
  $('title').textContent = sc.title;
  const box = $('actions');
  if (sc.edit) {
    const dirty = sc.edit.dirty();
    put(box, 
      dirty ? h('span', { class: 'unsaved', text: 'Unsaved changes' }) : '',
      btn('Revert', () => { sc.edit.revert(); say('Changes reverted.'); draw(); }, { disabled: !dirty || S.busy, f: 'revert' }),
      btn('Save', () => sc.edit.save(), { go: true, disabled: !dirty || S.busy, f: 'save', title: 'Ctrl+S' }));
  } else if (S.screen === 'plugins') {
    put(box, btn('Export my deck', exportPlugin, { f: 'export', disabled: !S.plugins }),
      btn('Install from file', installPlugin, { go: true, f: 'install', disabled: !S.plugins }));
  } else put(box, );
}
function draw(key) {
  keepFocus(() => { drawTabs(); drawHead(); SCREENS[S.screen].draw($('view')); }, key);
}
// Ask before leaving a changed draft. Resolves false when the user stays.
async function settle() {
  const ed = SCREENS[S.screen].edit;
  if (!ed || !ed.dirty()) return true;
  const r = await modal({ title: 'Unsaved changes', body: `${ed.what} has changes that are not saved.`, focus: 2,
    actions: [{ label: 'Keep editing', value: null }, { label: 'Discard', value: 'discard' }, { label: 'Save', value: 'save', primary: true }] });
  if (r === 'save') return ed.save();
  if (r === 'discard') { ed.revert(); return true; }
  return false;
}
async function go(name) {
  if (name === S.screen || document.querySelector('dialog[open]') || !(await settle())) return;
  S.screen = name; say(''); draw('tab-' + name);
  $('view').scrollTop = 0;
}
function problemState(what, msg, retry) {
  return h('div', { class: 'state' }, h('h2', { text: what }), h('p', { class: 'mono', text: msg }),
    btn('Try again', async () => { await retry(); if (S.err.keys) await loadKeys(); say(''); draw(); }, { f: 'retry' }));
}
const loadingState = () => h('div', { class: 'state' }, h('p', { text: 'Loading' }));
