'use strict';
/* ================= Plugins ================= */
const slug = text => text.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 64);
const pluginFilter = [{ name: 'Playdoc plugin', extensions: ['playdocplugin', 'json'] }];
async function afterPluginChange(list, msg) {
  S.plugins = list; say(msg);
  if (S.screen === 'plugins') draw();
}
function kvList(rows) { return h('dl', { class: 'facts' }, rows.filter(r => r[1]).map(([k, v]) => [h('dt', { text: k }), h('dd', { text: v })])); }
async function installPlugin() {
  let path;
  try { path = await T.dialog.open({ multiple: false, directory: false, filters: pluginFilter }); } catch (e) { return fail(e); }
  if (path && typeof path === 'object') path = path.path;
  if (!path) return;
  let r;
  try { r = await invoke('inspect_plugin', { path }); } catch (e) { return fail(e); }
  const body = [
    kvList([['Name', r.name], ['Version', r.version], ['Author', r.author], ['Id', r.id], ['File', path]]),
    r.description && h('p', { text: r.description }),
    r.installed && h('p', { class: 'note', text: 'A plugin with this id is installed. Installing replaces it.' }),
    r.warnings?.length ? h('div', { class: 'warnbox' }, h('h3', { text: r.warnings.length === 1 ? 'Warning' : `${r.warnings.length} warnings` }),
      h('ul', {}, r.warnings.map(w => h('li', { text: w })))) : null,
    h('h3', { text: r.keys?.length ? `Keys it can press on this computer (${r.keys.length})` : 'It presses no keys' }),
    r.keys?.length ? h('div', { class: 'caps' }, r.keys.map(k => h('kbd', { text: k }))) : null,
    h('h3', { text: r.texts?.length ? `Text it can type on this computer (${r.texts.length})` : 'It types no text' }),
    r.texts?.length ? h('ul', { class: 'texts' }, r.texts.map(t => h('li', {}, h('pre', { text: t })))) : null,
    h('h3', { text: 'Deck' }),
    h('p', { text: 'Installing does not change your deck. You can switch to the deck in this plugin afterwards, from the Plugins screen.' })
  ];
  const ok = await modal({ title: `Install ${r.name || 'this plugin'}?`, wide: true, body,
    actions: [{ label: 'Cancel', value: null }, { label: r.installed ? 'Replace' : 'Install', value: true, primary: true }] });
  if (!ok) return say('Nothing was installed.');
  try { await afterPluginChange(await invoke('install_plugin', { path }), `${r.name} installed.`); } catch (e) { fail(e); }
}
async function applyPluginDeck(p) {
  const ok = await confirmBox('Use the deck from this plugin?', [
    h('p', { text: `Your home keys and pointer settings are replaced by the ones in ${p.name}. Connected phones change at once.` }),
    h('p', { text: 'To get your present layout back later you would have to build it again, or export it as a plugin first.' })], 'Replace my deck');
  if (!ok) return;
  try {
    S.deck = await invoke('apply_plugin_deck', { id: p.id });
    S.deckDraft = clone(S.deck); S.deckSel = 0; delete S.err.deck;
    say(`Your deck is now the one from ${p.name}.`);
  } catch (e) { fail(e); }
  draw();
}
async function removePlugin(p) {
  if (!(await confirmBox('Remove this plugin?', `${p.name} is removed from this computer. Your deck stays as it is, also if it came from this plugin.`, 'Remove'))) return;
  try { await afterPluginChange(await invoke('remove_plugin', { id: p.id }), `${p.name} removed.`); } catch (e) { fail(e); }
}
async function exportPlugin() {
  let typedId = false;
  const inputs = {
    name: h('input', { type: 'text', maxlength: 60, 'data-first': true, oninput: () => { if (!typedId) inputs.id.value = slug(inputs.name.value); } }),
    id: h('input', { type: 'text', maxlength: 64, class: 'mono', spellcheck: 'false', oninput: () => typedId = true }),
    version: h('input', { type: 'text', maxlength: 20, value: '1.0.0', class: 'mono' }),
    author: h('input', { type: 'text', maxlength: 60 }),
    description: h('textarea', { rows: 2, maxlength: 300 })
  };
  let path = null;
  const meta = () => Object.fromEntries(Object.entries(inputs).map(([k, el]) => [k, el.value.trim()]));
  const ok = await modal({ title: 'Export my deck as a plugin', wide: true,
    body: [
      h('p', { text: 'The file holds your deck as it is saved now: the home keys and the pointer settings. Anyone can install it in Playdoc.' }),
      h('div', { class: 'cols' }, field('Name', inputs.name), field('Id', inputs.id, 'Lowercase letters, digits and dashes')),
      h('div', { class: 'cols' }, field('Version', inputs.version), field('Author', inputs.author)),
      field('Description', inputs.description)],
    actions: [{ label: 'Cancel', value: null }, { label: 'Choose where to save', value: true, primary: true, check: async () => {
      const m = meta();
      if (!m.name) return 'Give the plugin a name.';
      if (!ID.test(m.id)) return 'The id can hold only lowercase letters, digits and dashes.';
      if (!m.version) return 'Give it a version, for example 1.0.0.';
      try {
        path = await T.dialog.save({ defaultPath: m.id + '.playdocplugin', filters: pluginFilter });
        if (!path) return 'No file was chosen.';
        await invoke('export_plugin', { meta: m, path });
        return '';
      } catch (e) { return typeof e === 'string' ? e : String(e?.message || e); }
    } }] });
  if (ok) say(`Exported to ${path}`);
}
function drawPlugins(view) {
  if (!S.plugins) return put(view, S.err.plugins ? problemState('The plugins could not be loaded', S.err.plugins, loadPlugins) : loadingState());
  if (!S.plugins.length) return put(view, h('div', { class: 'state' }, h('h2', { text: 'No plugins installed' }),
    h('p', { text: 'A plugin is a single file that carries a deck layout made by someone else. It holds data only, never a program. Before anything is installed you see every key it can press and every text it can type.' }),
    btn('Install from file', installPlugin, { go: true, f: 'install2' })));
  const toggle = async (p, enabled) => {
    try { await afterPluginChange(await invoke('set_plugin_enabled', { id: p.id, enabled }), `${p.name} ${enabled ? 'enabled' : 'disabled'}.`); }
    catch (e) { fail(e); draw(); }
    focusKey('en-' + p.id);
  };
  put(view, h('ul', { class: 'plugins' }, S.plugins.map(p => {
    return h('li', { class: 'panel plugin' + (p.enabled ? '' : ' off') },
      h('div', { class: 'plugin-main' },
        h('h2', {}, h('span', { text: p.name || p.id }), h('span', { class: 'ver mono', text: p.version || '' })),
        h('p', { class: 'sub', text: [p.author && 'by ' + p.author, p.id].filter(Boolean).join(' · ') }),
        p.description && h('p', { text: p.description }),
        h('p', { class: 'sub', text: p.enabled ? 'Your deck changes only if you choose to use the one in this plugin.' : 'Disabled. Enable it to use its deck.' })),
      h('div', { class: 'plugin-side' },
        check('Enabled', p.enabled, v => toggle(p, v), 'en-' + p.id),
        btn('Use its deck', () => applyPluginDeck(p), { f: 'deck-' + p.id, disabled: !p.enabled, title: p.enabled ? 'Replace your deck with the one in this plugin' : 'Enable the plugin to use its deck' }),
        btn('Remove', () => removePlugin(p), { f: 'rm-' + p.id })));
  })));
}
