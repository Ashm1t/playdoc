'use strict';
// Key combos: checking them against key_names, recording a real press, and marking fields that need fixing.
/* ---------- key combos ---------- */
// Returns the combo spelled the way the backend spells it, or null when a part is unknown.
function canon(combo) {
  const parts = combo.split('+').map(p => p.trim());
  if (!S.keyNames.length) return parts.join('+');
  const out = [];
  for (const p of parts) {
    const hit = S.keyLookup.get(p.toLowerCase());
    if (!hit) return null;
    out.push(hit);
  }
  return out.join('+');
}
function comboProblem(combo) {
  if (!combo || !combo.trim()) return 'is not set';
  if (canon(combo) != null) return '';
  const bad = combo.split('+').map(p => p.trim()).find(p => !S.keyLookup.has(p.toLowerCase()));
  return bad ? `has an unknown key: ${bad}` : 'is not complete';
}
const MODS = { Control: ['Ctrl', 'Control'], Alt: ['Alt'], Shift: ['Shift'], Meta: ['Win', 'Meta', 'Super', 'Cmd', 'Command'] };
function known(candidates) {
  for (const c of candidates) { const hit = S.keyLookup.get(String(c).toLowerCase()); if (hit) return hit; }
  return S.keyNames.length ? null : candidates[0];
}
function pressedName(e) {
  if (MODS[e.key]) return known(MODS[e.key]);
  const code = e.code || '', c = [];
  if (/^Key[A-Z]$/.test(code)) c.push(code.slice(3));
  if (/^Digit\d$/.test(code)) c.push(code.slice(5));
  if (e.key === ' ') c.push('Space');
  if (e.key.length === 1) c.push(e.key.toUpperCase());
  c.push(e.key, code);
  if (e.key === 'Escape') c.push('Esc');
  return known(c);
}
function heldMods(e, except) {
  const out = [];
  for (const [flag, key] of [['ctrlKey', 'Control'], ['altKey', 'Alt'], ['shiftKey', 'Shift'], ['metaKey', 'Meta']])
    if (e[flag] && key !== except) { const n = known(MODS[key]); if (n) out.push(n); }
  return out;
}

// A combo box: type a combo (with suggestions from key_names) or record a real press.
function keyField({ value, onchange, f, label }) {
  const input = h('input', { type: 'text', class: 'combo', value: value || '', spellcheck: 'false', autocomplete: 'off',
    list: 'keylist', 'aria-label': label, 'data-f': f, placeholder: 'None' });
  const suggest = () => {
    const lead = input.value.slice(0, input.value.lastIndexOf('+') + 1);
    put($('keylist'), ...S.keyNames.map(n => h('option', { value: lead + n })));
  };
  input.addEventListener('focus', suggest);
  input.addEventListener('input', () => { suggest(); onchange(input.value.trim()); });
  input.addEventListener('change', () => {
    const fixed = canon(input.value);
    if (fixed != null && fixed !== input.value) { input.value = fixed; onchange(fixed); }
  });

  let on = false, lone = null, quiet = 0;
  const rec = h('button', { type: 'button', class: 'rec', 'aria-label': `Record a press for ${label}`, 'aria-pressed': 'false', title: 'Record a press' }, icon('rec', 16));
  const start = () => {
    on = true; lone = null;
    rec.classList.add('on'); rec.setAttribute('aria-pressed', 'true');
    say('Press the keys to use. Click elsewhere to cancel.');
  };
  const stop = combo => {
    if (!on) return;
    on = false; quiet = performance.now() + 400;
    rec.classList.remove('on'); rec.setAttribute('aria-pressed', 'false');
    if (combo === null) return say('That key cannot be sent by Playdoc.', true);
    if (!combo) return say('');
    input.value = combo; onchange(combo); say(`${label}: ${combo}`);
  };
  rec.addEventListener('click', () => { if (performance.now() < quiet) return; if (on) stop(''); else start(); });
  rec.addEventListener('blur', () => stop(''));
  rec.addEventListener('keydown', e => {
    if (!on) return;
    e.preventDefault(); e.stopPropagation();
    if (e.repeat) return;
    const name = pressedName(e);
    if (MODS[e.key]) { lone = name; return; }     // wait: it may be the start of a combo, or the whole bind
    stop(name ? [...heldMods(e), name].join('+') : null);
  });
  rec.addEventListener('keyup', e => {
    if (!on || !MODS[e.key]) return;
    e.preventDefault(); e.stopPropagation();
    stop(lone ? [...heldMods(e, e.key), lone].join('+') : null);
  });
  return h('span', { class: 'keyfield' }, input, rec);
}

// Mark the fields that need fixing and list the problems. problems: [{f, msg}]
function showProblems(box, problems) {
  for (const el of $('view').querySelectorAll('[aria-invalid]')) { el.removeAttribute('aria-invalid'); el.removeAttribute('title'); }
  for (const p of problems) {
    const el = $('view').querySelector(`[data-f="${CSS.escape(p.f)}"]`);
    if (el) { el.setAttribute('aria-invalid', 'true'); el.title = p.msg; }
  }
  put(box, ...problems.slice(0, 4).map(p => h('li', { text: p.msg })),
    problems.length > 4 ? h('li', { text: `and ${problems.length - 4} more` }) : '');
  box.hidden = !problems.length;
}
