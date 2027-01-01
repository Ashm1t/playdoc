'use strict';
/* ================= Deck ================= */
const DECK_ICONS = { copy:'Copy', paste:'Paste', file:'File', claude:'Claude', discord:'Discord', keys:'Keyboard',
                     enter:'Enter', stop:'Stop', mute:'Mute', open:'Open', prompt:'Prompt', remote:'Remote' };
const BUILTINS = { copy:'Copy from the computer to the phone', paste:'Paste from the phone on the computer', file:'Send a file from the phone',
                   claude:'Open the Claude keys', discord:'Open the Discord keys', keyboard:'Open the phone keyboard' };
function deckDirty() { return !!S.deck && !same(S.deck, S.deckDraft); }
function revertDeck() { S.deckDraft = clone(S.deck); S.deckSel = 0; }
function deckProblems(d = S.deckDraft) {
  const out = [];
  d.keys.forEach((k, i) => {
    const sel = i === S.deckSel, name = `Key ${i + 1}`, add = (f, msg) => out.push({ i, f: sel ? f : 'k' + i, msg: `${name} ${msg}` });
    const len = k.label.trim().length;
    if (len < 1) add('label', 'needs a label');
    else if (k.label.length > 12) add('label', 'has a label longer than 12 characters');
    if (k.action.type === 'hotkey') { const p = comboProblem(k.action.combo); if (p) add('combo', 'hotkey ' + p); }
    if (k.action.type === 'text') {
      if (!k.action.text) add('text', 'has no text to type');
      else if (k.action.text.length > 2000) add('text', 'has more than 2000 characters of text');
    }
  });
  return out;
}
async function saveDeck() {
  const problems = deckProblems();
  if (problems.length) { S.deckSel = problems[0].i; draw(); say(deckProblems()[0].msg + '.', true); return false; }
  S.busy = true; drawHead();
  try {
    const d = clone(S.deckDraft);
    for (const k of d.keys) { k.label = k.label.trim(); if (k.action.type === 'hotkey') k.action.combo = canon(k.action.combo); }
    S.deck = await invoke('save_deck', { deck: d });
    S.deckDraft = clone(S.deck);
    say('Deck saved. Connected phones have the new layout.');
    return true;
  } catch (e) { fail(e); return false; }
  finally { S.busy = false; draw(); }
}
async function resetDeck() {
  if (!(await confirmBox('Restore the default deck?', 'Your keys and pointer settings are replaced by the ones Playdoc ships with: Copy, Paste, Send file, Claude and Discord.', 'Restore default'))) return;
  try { S.deck = await invoke('reset_deck'); S.deckDraft = clone(S.deck); S.deckSel = 0; say('Default deck restored.'); }
  catch (e) { fail(e); }
  draw();
}
const actionText = a => a.type === 'builtin' ? (BUILTINS[a.name] || a.name)
  : a.type === 'hotkey' ? (a.combo ? `Presses ${a.combo}` : 'No hotkey yet')
  : a.text ? `Types "${a.text.length > 28 ? a.text.slice(0, 28) + '…' : a.text}"` : 'No text yet';

// The phone's deck, drawn with the phone's own icons and geometry (shared/deck-shape.js), at a size that suits the preview.
function deckPreview(d, sel, pick) {
  const shape = deckShape({ W: 560, H: 260, R: 200, Rr: 150, fr: 16, ch: 22 });
  const { W, H, x0, x1, y1, R, Rr, A, B, Q, P, arc, padD } = shape;
  const stop = (offset, opacity, color = '#ff3b30') => s('stop', { offset, 'stop-color': color, 'stop-opacity': opacity });
  const place = (x, y, k) => `translate(${f1(x - 12 * k)} ${f1(y - 12 * k)}) scale(${k})`;
  const glyph = (name, x, y, k) => { const [line, fill] = ICONS[name] || ICONS.stop; return s('g', { class: 'ic', transform: place(x, y, k) }, s('path', { d: line }), fill && s('path', { class: 'fl', d: fill })); };

  const rings = [];
  for (let r = A + 46; r < Math.hypot(W, H); r += 46) rings.push(s('circle', { class: 'ring', cx: x0, cy: y1, r }));
  const lx = x0 + A + 8, lw = x1 - B - 8 - lx, lh = 20, ly = y1 - lh - 5;
  const svg = s('svg', { class: 'pv', viewBox: `0 0 ${W} ${H}`, role: 'img', 'aria-label': 'Preview of the deck on the phone' },
    s('defs', {},
      s('radialGradient', { id: 'gk', gradientUnits: 'userSpaceOnUse', cx: x0, cy: y1, r: R }, stop(0, .30), stop(.5, .07), stop(.64, .20), stop(1, .05)),
      s('radialGradient', { id: 'gc', gradientUnits: 'userSpaceOnUse', cx: x1, cy: y1, r: Rr }, stop(0, .34), stop(.6, .08), stop(.64, .20), stop(1, .05)),
      s('linearGradient', { id: 'metal', x1: 0, y1: 0, x2: 0, y2: 1 }, stop(0, 1, '#8a7e81'), stop(.12, 1, '#4a4245'), stop(.6, 1, '#2a2426'), stop(1, 1, '#4d4447')),
      s('clipPath', { id: 'pc' }, s('path', { d: padD }))),
    s('path', { class: 'glass', d: padD }),
    s('g', { 'clip-path': 'url(#pc)' }, rings,
      s('path', { class: 'tick', d: arc(x0, 1, A + 18), 'stroke-width': 5, 'stroke-dasharray': '1 5' }),
      s('path', { class: 'tick maj', d: arc(x0, 1, A + 20), 'stroke-width': 8, 'stroke-dasharray': '1.4 28.6' }),
      s('path', { class: 'fine', d: arc(x0, 1, A + 25) }),
      s('path', { class: 'tick', d: arc(x1, -1, B + 18), 'stroke-width': 5, 'stroke-dasharray': '1 5' }),
      s('path', { class: 'fine', d: arc(x1, -1, B + 23) })),
    s('path', { class: 'frame-g', d: padD }), s('path', { class: 'frame', d: padD }),
    s('rect', { x: lx, y: ly, width: lw, height: lh, rx: 3, fill: 'url(#metal)', stroke: '#000' }),
    s('rect', { x: lx + 6, y: ly + 4, width: lw - 12, height: lh - 8, rx: 2, fill: '#050101' }),
    s('text', { class: 'log', x: lx + 11, y: ly + 13.5 }, 'ready'),
    s('circle', { class: 'pip', cx: 24, cy: 24, r: 3 }),
    s('text', { class: 'nm', x: 34, y: 28 }, 'PLAYDOC'), s('text', { class: 'st', x: 34, y: 40 }, 'CONNECTED'),
    s('path', { class: 'tick', d: arc(x0, 1, .6 * R), 'stroke-width': 6.8, 'stroke-dasharray': '1 4.5' }),
    s('path', { class: 'hub', d: `M${x0} ${y1}L${P(x0,1,.225*R,0)}A${.225*R} ${.225*R} 0 0 1 ${P(x0,1,.225*R,Q)}Z` }),
    s('text', { class: 'hubt', x: x0 + .06 * R, y: y1 - .08 * R }, 'HOME'));

  d.keys.forEach((k, i) => {
    const { inner, r1, a0, x, y, d: path } = shape.key(d.keys.length, i);
    const g = s('g', { class: 'pkey' + (i === sel ? ' sel' : '') },
      s('path', { class: 'glow', d: path }), s('path', { class: 'face', d: path }),
      glyph(k.icon, x, y - 7, inner ? .8 : 1.05),
      s('text', { x: f1(x), y: f1(y + (inner ? 13 : 17)) }, k.label),
      s('text', { class: 'ix', x: f1(x0 + (r1 - 8) * Math.sin(a0 + 14 / r1)), y: f1(y1 - (r1 - 8) * Math.cos(a0 + 14 / r1) + 2) }, '0' + (i + 1)));
    g.addEventListener('click', () => pick(i));
    svg.append(g);
  });
  for (const [cls, ic, label] of [['lc', 'mouseL', 'LEFT'], ['rc', 'mouseR', 'RIGHT']]) {
    const { x, y, d: path } = shape.clicks[cls];
    svg.append(s('g', { class: 'pclick ' + cls }, s('path', { class: 'glow', d: path }), s('path', { class: 'face', d: path }),
      glyph(ic, x, y - 6, .9), s('text', { x: f1(x), y: f1(y + 15) }, label)));
  }
  return svg;
}

function drawDeck(view) {
  if (!S.deckDraft) return put(view, S.err.deck ? problemState('The deck could not be loaded', S.err.deck, loadDeck) : loadingState());
  const d = S.deckDraft;
  S.deckSel = Math.max(0, Math.min(S.deckSel, d.keys.length - 1));
  const list = h('ol', { class: 'keys' }), editor = h('section', { class: 'panel editor' }), preview = h('div', { class: 'preview' });
  const problems = h('ul', { class: 'problems', hidden: true }), count = h('span', { class: 'count' });
  const memo = new WeakMap();                    // what a key held under each action type, so switching back loses nothing

  const touch = () => {                          // the draft changed: bring everything but the editor up to date
    keepFocus(drawList);
    put(preview, deckPreview(d, S.deckSel, pick));
    showProblems(problems, deckProblems());
    drawHead();
  };
  const pick = (i, key) => { S.deckSel = i; keepFocus(() => { drawEditor(); touch(); }, key); };
  const move = (i, by) => {
    const j = i + by;
    if (j < 0 || j >= d.keys.length) return;
    [d.keys[i], d.keys[j]] = [d.keys[j], d.keys[i]];
    const stay = by < 0 ? (j > 0 ? `up${j}` : `down${j}`) : (j < d.keys.length - 1 ? `down${j}` : `up${j}`);
    pick(j, stay);
    say(`${d.keys[j].label || 'Key'} is now key ${j + 1}.`);
  };
  const add = () => {
    if (d.keys.length >= 6) return;
    d.keys.push({ label: 'New key', icon: 'enter', action: { type: 'hotkey', combo: '' } });
    pick(d.keys.length - 1, 'label');
    document.querySelector('[data-f="label"]')?.select();
  };
  const remove = i => {
    if (d.keys.length <= 1) return;
    const [gone] = d.keys.splice(i, 1);
    say(`${gone.label || 'Key'} removed. Revert brings it back.`);
    pick(Math.min(i, d.keys.length - 1), 'k' + Math.min(i, d.keys.length - 1));
  };

  function drawList() {
    count.textContent = `${d.keys.length} of 6`;
    put(list, ...d.keys.map((k, i) => h('li', { class: i === S.deckSel ? 'sel' : null },
      h('button', { type: 'button', class: 'rowmain', 'data-f': 'k' + i, 'aria-current': i === S.deckSel ? 'true' : null,
        onclick: () => pick(i, 'k' + i),
        onkeydown: e => { if (e.altKey && e.key === 'ArrowUp') { e.preventDefault(); move(i, -1); focusKey('k' + (i - 1)); }
                          if (e.altKey && e.key === 'ArrowDown') { e.preventDefault(); move(i, 1); focusKey('k' + (i + 1)); } } },
        h('span', { class: 'ix', text: '0' + (i + 1) }), icon(k.icon, 20),
        h('span', { class: 'rowtext' }, h('span', { class: 'name', text: k.label || 'No label' }), h('span', { class: 'sub', text: actionText(k.action) }))),
      tool('up', `Move ${k.label} up`, () => move(i, -1), { disabled: i === 0, f: 'up' + i }),
      tool('down', `Move ${k.label} down`, () => move(i, 1), { disabled: i === d.keys.length - 1, f: 'down' + i }),
      tool('x', `Remove ${k.label}`, () => remove(i), { disabled: d.keys.length <= 1, f: 'rm' + i }))));
    addBtn.disabled = d.keys.length >= 6;
  }
  function drawEditor() {
    const k = d.keys[S.deckSel], a = k.action;
    const counter = h('span', { class: 'hint', text: `${(a.text || '').length} of 2000` });
    const setType = type => {
      const kept = memo.get(k) || {};
      kept[k.action.type] = k.action; memo.set(k, kept);
      k.action = kept[type] || (type === 'builtin' ? { type, name: 'copy' } : type === 'hotkey' ? { type, combo: '' } : { type, text: '' });
      keepFocus(() => { drawEditor(); touch(); }, 'type-' + type);
    };
    put(editor, 
      h('h2', { text: `Key ${S.deckSel + 1}` }),
      h('div', { class: 'keytop' },
        field('Label', h('input', { type: 'text', maxlength: 12, value: k.label, 'data-f': 'label', oninput: e => { k.label = e.target.value; touch(); } }), 'Up to 12 characters'),
        h('fieldset', { class: 'seg' }, h('legend', { class: 'lab', text: 'When pressed' }),
          [['builtin', 'Built in'], ['hotkey', 'Hotkey'], ['text', 'Text']].map(([type, label]) => h('label', {},
            h('input', { type: 'radio', name: 'atype', checked: a.type === type, 'data-f': 'type-' + type, onchange: () => setType(type) }), h('span', { text: label }))))),
      a.type === 'builtin' && field('Action', h('select', { value: a.name, 'data-f': 'builtin', onchange: e => { a.name = e.target.value; touch(); } },
        Object.entries(BUILTINS).map(([name, text]) => h('option', { value: name, text })))),
      a.type === 'hotkey' && h('div', { class: 'field' }, h('span', { class: 'lab', text: 'Hotkey' }),
        keyField({ value: a.combo, f: 'combo', label: 'Hotkey', onchange: v => { a.combo = v; touch(); } }),
        h('span', { class: 'hint', text: 'Type it, for example Ctrl+Shift+M, or press the round button and then the keys.' })),
      a.type === 'text' && field('Text to type', h('textarea', { rows: 3, maxlength: 2000, value: a.text, 'data-f': 'text', spellcheck: 'false',
        oninput: e => { a.text = e.target.value; counter.textContent = `${a.text.length} of 2000`; touch(); } }), null),
      a.type === 'text' && counter,
      h('fieldset', { class: 'icons' }, h('legend', { class: 'lab', text: 'Icon' }),
        Object.entries(DECK_ICONS).map(([name, label]) => h('label', { title: label },
          h('input', { type: 'radio', name: 'icon', checked: k.icon === name, 'aria-label': label, 'data-f': 'icon-' + name, onchange: () => { k.icon = name; touch(); } }),
          icon(name, 20)))));
  }

  const addBtn = btn('Add key', add, { f: 'add' });
  const p = d.pointer;
  const slider = (label, prop, f) => {
    const out = h('output', { text: p[prop].toFixed(2) + '×' });
    return h('label', { class: 'slider' }, h('span', { class: 'lab', text: label }),
      h('input', { type: 'range', min: .25, max: 3, step: .05, value: p[prop], 'data-f': f,
        oninput: e => { p[prop] = +e.target.value; out.textContent = p[prop].toFixed(2) + '×'; drawHead(); } }), out);
  };
  put(view, h('div', { class: 'deck' },
    h('div', { class: 'deck-left' },
      h('div', { class: 'sechead' }, h('h2', { text: 'Home keys' }), count, addBtn),
      list, problems, editor),
    h('div', { class: 'deck-right' },
      preview,
      h('p', { class: 'hint', text: 'The deck as the phone draws it. Click a key to edit it.' }),
      h('section', { class: 'panel' }, h('h2', { text: 'Pointer' }),
        slider('Pointer speed', 'speed', 'speed'), slider('Scroll speed', 'scrollSpeed', 'scroll'),
        check('Natural scrolling: content follows the fingers', p.naturalScroll, v => { p.naturalScroll = v; drawHead(); }, 'natural')),
      h('div', { class: 'line' }, btn('Restore default deck', resetDeck, { f: 'resetdeck' })))));
  drawEditor(); touch();
}
