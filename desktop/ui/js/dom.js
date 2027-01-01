'use strict';
// Helpers every screen uses to build the page. Every string that comes from a plugin, a phone or
// the backend is placed with textContent or as a text node. Nothing in these scripts parses markup.
const NS = 'http://www.w3.org/2000/svg';
const $ = id => document.getElementById(id);
const clone = v => JSON.parse(JSON.stringify(v));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const ID = /^[a-z0-9-]{1,64}$/;

// Icons only the desktop uses; the rest are the phone's, in shared/deck-shape.js.
const UI_ICONS = {
  x:      ['M6 6l12 12M18 6 6 18'],
  plus:   ['M12 5v14M5 12h14'],
  rec:    ['M12 4.5a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15z', 'M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z']
};

/* ---------- building the page ---------- */
const put = (el, ...kids) => { el.replaceChildren(); append(el, kids); };
function append(el, kids) { for (const kid of kids.flat(Infinity)) if (kid != null && kid !== false) el.append(kid); }
function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  let value;
  for (const k in props || {}) {
    const v = props[k];
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k === 'text') el.textContent = v;
    else if (k === 'value') value = v;
    else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'checked' || k === 'disabled') el[k] = true;
    else el.setAttribute(k, v === true ? '' : v);
  }
  append(el, kids);
  if (value !== undefined) el.value = value;     // after the options of a select exist
  return el;
}
function s(tag, attrs, ...kids) {
  const el = document.createElementNS(NS, tag);
  for (const k in attrs || {}) if (attrs[k] != null) el.setAttribute(k, attrs[k]);
  append(el, kids);
  return el;
}
function icon(name, size = 18) {
  const [line, fill] = ICONS[name] || UI_ICONS[name] || ICONS.stop;
  return s('svg', { class: 'ic', viewBox: '0 0 24 24', width: size, height: size, 'aria-hidden': 'true' },
    s('path', { d: line }), fill && s('path', { class: 'fl', d: fill }));
}
const btn = (label, onclick, o = {}) => h('button', { type: 'button', class: 'btn' + (o.go ? ' go' : ''), onclick, disabled: o.disabled, 'data-f': o.f, title: o.title }, label);
const tool = (name, label, onclick, o = {}) => h('button', { type: 'button', class: 'tool', 'aria-label': label, title: label, onclick, disabled: o.disabled, 'data-f': o.f }, icon(name, 16));
const field = (label, control, hint) => h('label', { class: 'field' }, h('span', { class: 'lab', text: label }), control, hint && h('span', { class: 'hint', text: hint }));
const check = (label, checked, onchange, f) => h('label', { class: 'check' },
  h('input', { type: 'checkbox', checked, 'data-f': f, onchange: e => onchange(e.target.checked) }), h('span', { text: label }));

function focusKey(key) {
  const el = key && document.querySelector(`[data-f="${CSS.escape(key)}"]`);
  if (el) el.focus();
}
// Redraw part of the page without dropping the keyboard focus.
function keepFocus(fn, key) {
  const was = document.activeElement?.dataset?.f;
  fn();
  if (key) focusKey(key);
  else if (was && !document.activeElement?.dataset?.f) focusKey(was);
}

function say(text, bad) {
  const r = $('readout');
  const st = S.status;
  r.textContent = text || (st && st.running && !st.error ? [st.computer, st.address].filter(Boolean).join(' · ') : '');
  r.classList.toggle('bad', !!bad);
}
const fail = e => say(typeof e === 'string' ? e : String(e?.message || e), true);

function modal({ title, body, actions, wide, focus = 0 }) {
  return new Promise(resolve => {
    let result = null;
    const dlg = h('dialog', { class: wide ? 'wide' : null, 'aria-labelledby': 'dlg-title' },
      h('h2', { id: 'dlg-title', text: title }),
      h('div', { class: 'dlg-body' }, typeof body === 'string' ? h('p', { text: body }) : body),
      h('p', { class: 'dlg-err', role: 'alert' }),
      h('div', { class: 'dlg-actions' }, actions.map(a => btn(a.label, async () => {
        if (a.check) {
          const problem = await a.check();
          if (problem) { dlg.querySelector('.dlg-err').textContent = problem; return; }
        }
        result = a.value; dlg.close();
      }, { go: a.primary }))));
    dlg.addEventListener('close', () => { dlg.remove(); resolve(result); });
    document.body.append(dlg);
    dlg.showModal();
    (dlg.querySelector('[data-first]') || dlg.querySelectorAll('.dlg-actions button')[focus]).focus();
  });
}
const confirmBox = (title, body, yes) =>
  modal({ title, body, actions: [{ label: 'Cancel', value: null }, { label: yes, value: true, primary: true }] });
