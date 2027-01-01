'use strict';
// What the app knows, and how it is loaded from the backend (desktop/CONTRACT.md).
/* ---------- state ---------- */
let T = null;                                    // the Tauri API, or the mock with the same shape
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const S = {
  screen: 'connect', busy: false, err: {},
  status: null,
  deck: null, deckDraft: null, deckSel: 0,
  plugins: null,
  keyNames: [], keyLookup: new Map()
};
async function load(key, cmd, apply) {
  try { apply(await invoke(cmd)); delete S.err[key]; }
  catch (e) { S.err[key] = typeof e === 'string' ? e : String(e?.message || e); }
}
const loadStatus = () => load('status', 'get_status', v => S.status = v);
const loadDeck = () => load('deck', 'get_deck', v => { S.deck = v; S.deckDraft = clone(v); S.deckSel = 0; });
const loadPlugins = () => load('plugins', 'list_plugins', v => S.plugins = v);
const loadKeys = () => load('keys', 'key_names', v => { S.keyNames = v; S.keyLookup = new Map(v.map(n => [n.toLowerCase(), n])); });
