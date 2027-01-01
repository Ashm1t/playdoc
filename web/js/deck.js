// The landscape deck: the fan of keys, its menus, and the layout drawn around them.
const glyph = n => { const [line, fill] = ICONS[Object.hasOwn(ICONS, n) ? n : 'keys']; return `<path d="${line}"/>` + (fill ? `<path class="fl" d="${fill}"/>` : ''); };
const place = (x, y, s) => `translate(${f1(x - 12 * s)} ${f1(y - 12 * s)}) scale(${s})`;
for (const b of document.querySelectorAll('[data-i]'))
  b.insertAdjacentHTML('afterbegin', `<svg class="ic" viewBox="0 0 24 24" aria-hidden="true">${glyph(b.dataset.i)}</svg>`);

/* ---------- arc keys ---------- */
const discord = action => () => send('discord', {action});
const MENUS = {
  home: [['copy','Copy',()=>send('clipboard.pull')], ['paste','Paste',()=>pushClipboard()],
         ['file','Send file',()=>$('file').click()], ['claude','Claude',()=>show('claude')], ['discord','Discord',()=>show('discord')]],
  discord: [['back','Back',()=>show('home')], ['mute','Mute',discord('mute')], ['deafen','Deafen',discord('deafen')],
            ['open','Open',discord('open')], ['file','Send file',()=>$('file').click()]],
  claude: [['back','Back',()=>show('home')], ['prompt','Prompt',()=>openKeys()], ['context','Context',()=>pushClipboard()],
           ['remote','Remote',()=>{ send('claude.remote'); native?.openClaude(); }], ['enter','Enter',()=>send('key',{key:'Enter'})], ['stop','Stop',()=>send('key',{key:'Escape'})]]
};
const NS = 'http://www.w3.org/2000/svg';

// The home keys and pointer feel come from the computer. Anything in them may come from a
// downloaded plugin, so it is only ever treated as text.
const pointer = {speed:1, scrollSpeed:1, naturalScroll:false};
const BUILTIN = {copy:() => send('clipboard.pull'), paste:() => pushClipboard(), file:() => $('file').click(),
  claude:() => show('claude'), discord:() => show('discord'), keyboard:() => openKeys()};
function applyDeck(deck) {
  Object.assign(pointer, deck.pointer);
  const keys = (deck.keys || []).slice(0, 6).map(({label, icon, action}) => [icon, String(label).slice(0, 12), () => {
    if (action.type === 'builtin') BUILTIN[action.name]?.();
    else if (action.type === 'hotkey') send('key', {key:action.combo});
    else if (action.type === 'text') send('text', {text:action.text});
  }]);
  if (keys.length) MENUS.home = keys;
  if (menu === 'home') show('home');
}
const plain = t => String(t).replace(/[&<>]/g, ch => ({'&':'&amp;', '<':'&lt;', '>':'&gt;'}[ch]));
let G = null, menu = 'home';

// Draws everything around the keys. The geometry itself is in shared/deck-shape.js.
function layout() {
  const W = $('deck').clientWidth, H = $('deck').clientHeight;
  const shape = screenShape();
  document.documentElement.style.setProperty('--corner', Math.max(14, shape.radius - 4) + 'px');
  if (!W || !H) return;                              // hidden while typing
  const sizes = deckSizes(W, H, shape.radius), fr = sizes.fr;
  G = deckShape(sizes);                              // shared/deck-shape.js
  const {x0, x1, y1, R, Rr, A, B, Q, P, arc, padD} = G;
  $('pad').style.clipPath = `path('${padD}')`;

  let rings = '';
  const far = Math.hypot(W, H);
  for (let r = A + 46; r < far; r += 46) rings += `<circle class="ring" cx="${x0}" cy="${y1}" r="${r}"/>`;
  for (let r = B + 46; r < B + 150; r += 46) rings += `<circle class="ring b" cx="${x1}" cy="${y1}" r="${r}"/>`;

  // machined lip between the fans carries the readout
  const lx = x0 + A + 8, lw = x1 - B - 8 - lx, lh = 24, ly = y1 - lh - 6, etch = lw > 300 ? 86 : 0;
  const lip = lw < 70 ? '' : `
    <rect x="${lx}" y="${ly}" width="${lw}" height="${lh}" rx="3" fill="url(#metal)" stroke="#000"/>
    <path d="M${lx+3} ${ly+.8}h${lw-6}" stroke="#fff" opacity=".3"/>
    <rect x="${lx+7}" y="${ly+4}" width="${lw-14-etch}" height="${lh-8}" rx="2" fill="#050101" stroke="#000"/>
    <path d="M${lx+8} ${ly+lh-4.2}h${lw-16-etch}" stroke="#fff" opacity=".12"/>
    ${etch ? `<text class="etch" x="${lx+lw-9}" y="${ly+15.6}" fill="#fff" opacity=".3">PLAYDOC</text><text class="etch" x="${lx+lw-9}" y="${ly+15}" fill="#050404">PLAYDOC</text>` : ''}`;
  const log = $('log').style;
  if (lip) { log.left = lx + 13 + 'px'; log.top = ly + 4 + 'px'; log.width = lw - 26 - etch + 'px'; }
  else { log.left = '22px'; log.top = '58px'; log.width = W - 60 + 'px'; }   // no room for the lip: readout sits under the status
  log.height = lh - 8 + 'px';

  const tr = .6 * R, tw = .034 * R;
  $('fx').innerHTML = `
    <defs>
      <radialGradient id="gk" gradientUnits="userSpaceOnUse" cx="${x0}" cy="${y1}" r="${R}">
        <stop offset="0" stop-color="#ff3b30" stop-opacity=".30"/><stop offset=".5" stop-color="#ff3b30" stop-opacity=".07"/><stop offset=".64" stop-color="#ff3b30" stop-opacity=".20"/><stop offset="1" stop-color="#ff3b30" stop-opacity=".05"/>
      </radialGradient>
      <radialGradient id="gc" gradientUnits="userSpaceOnUse" cx="${x1}" cy="${y1}" r="${Rr}">
        <stop offset="0" stop-color="#ff3b30" stop-opacity=".34"/><stop offset=".6" stop-color="#ff3b30" stop-opacity=".08"/><stop offset=".64" stop-color="#ff3b30" stop-opacity=".20"/><stop offset="1" stop-color="#ff3b30" stop-opacity=".05"/>
      </radialGradient>
      <linearGradient id="metal" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#8a7e81"/><stop offset=".12" stop-color="#4a4245"/><stop offset=".6" stop-color="#2a2426"/><stop offset="1" stop-color="#4d4447"/>
      </linearGradient>
      <clipPath id="pc"><path d="${padD}"/></clipPath>
      <path id="tl" d="${arc(x0, 1, A + 12, .04, Q)}"/>
      <path id="tr" d="M${P(x1,-1,B+12,Q-.04)}A${B+12} ${B+12} 0 0 1 ${P(x1,-1,B+12,0)}"/>
    </defs>
    <g clip-path="url(#pc)">
      ${rings}
      <path class="frame-i" d="${padD}"/>
      <path class="tick" d="${arc(x0, 1, A + 25)}" stroke-width="6" stroke-dasharray="1 5"/>
      <path class="tick maj" d="${arc(x0, 1, A + 27)}" stroke-width="10" stroke-dasharray="1.4 28.6"/>
      <path class="fine" d="${arc(x0, 1, A + 33)}"/>
      <path class="tick" d="${arc(x1, -1, B + 25)}" stroke-width="6" stroke-dasharray="1 5"/>
      <path class="fine" d="${arc(x1, -1, B + 31)}"/>
      <text class="micro"><textPath href="#tl" startOffset="3%">COMMAND RING · PLAYDOC LINK · 06 CH</textPath></text>
      <text class="micro"><textPath href="#tr" startOffset="4%">POINTER · L / R</textPath></text>
    </g>
    <path class="frame-g" d="${padD}"/><path class="frame" d="${padD}"/>
    ${lip}
    <path class="tick" d="${arc(x0, 1, tr)}" stroke-width="${f1(tw)}" stroke-dasharray="1 4.5"/>
    <path class="tick maj" d="${arc(x0, 1, tr)}" stroke-width="${f1(tw * 1.7)}" stroke-dasharray="1.4 26.1"/>
    <path class="hub" d="M${x0} ${y1}L${P(x0,1,.225*R,0)}A${.225*R} ${.225*R} 0 0 1 ${P(x0,1,.225*R,Q)}Z"/>
    <path class="fine" d="${arc(x0, 1, .19 * R)}" stroke-dasharray="2 3"/>
    <text id="hubt" x="${x0 + .075 * R}" y="${y1 - .09 * R}"></text>
    <path class="fine" d="${arc(x1, -1, .615 * Rr)}" stroke-dasharray="1 4"/>`;

  const hud = $('hud').style;
  hud.setProperty('--cx', x0 + 'px'); hud.setProperty('--cy', y1 + 'px');
  hud.setProperty('--fs', Math.max(8.5, Math.min(10.5, R / 28)).toFixed(1) + 'px');

  for (const [id, icon] of [['lc', 'mouseL'], ['rc', 'mouseR']]) {
    const el = $(id), {x, y, d} = G.clicks[id], small = Rr < 150;
    for (const p of el.querySelectorAll(':scope > path')) p.setAttribute('d', d);
    const ic = el.querySelector('.ic'), tx = el.querySelector('text');
    ic.innerHTML = glyph(icon);
    ic.setAttribute('transform', place(x, y - (small ? 0 : 8), id === 'lc' && !small ? 1.25 : 1));
    tx.setAttribute('x', f1(x)); tx.setAttribute('y', f1(y + 19));
    tx.style.display = small ? 'none' : '';
  }
  clearHoles($('status'), shape, fr, 'left', W);
  clearHoles($('legend'), shape, fr, 'right', W);
  show(menu);
}

// The shape of this particular screen, as reported by the app. A plain browser reports a rectangle.
function screenShape() {
  let s = {};
  try { s = JSON.parse(window.Android.getScreen()); } catch {}
  return {radius: s.radius || 0, holes: s.holes || []};
}
// Keep a corner label clear of the rounded corner and of any camera hole under it.
function clearHoles(el, shape, fr, side, W) {
  const top = Math.max(20, fr * .45);
  let edge = Math.max(22, fr * .55);
  el.style.top = top + 'px';
  el.style[side] = edge + 'px';
  const height = el.offsetHeight || 70, width = el.offsetWidth || 160;
  for (const [l, t, r, b] of shape.holes) {
    const from = side === 'left' ? l : W - r, to = side === 'left' ? r : W - l;
    if (t < top + height && b > top && from < edge + width && to > edge) edge = to + 10;
  }
  el.style[side] = edge + 'px';
}

function show(name) {
  menu = name;
  if (!G) return;
  const {x0, y1} = G, grp = $('arcs');
  grp.textContent = '';
  $('hubt').textContent = name;
  MENUS[name].forEach(([icon, label, run], i) => {
    const {inner, r1, a0, x, y, d} = G.key(MENUS[name].length, i);
    const ix = x0 + (r1 - 9) * Math.sin(a0 + 16 / r1), iy = y1 - (r1 - 9) * Math.cos(a0 + 16 / r1) + 2;
    const g = document.createElementNS(NS, 'g');
    g.setAttribute('class', 'key' + (icon === 'back' ? ' back' : ''));
    g.setAttribute('role', 'button');
    g.setAttribute('aria-label', label);
    g.style.setProperty('--d', i * 26 + 'ms');
    g.innerHTML = `<path class="glow" d="${d}"/><path class="face" d="${d}"/><path class="lit" d="${d}"/>` +
      `<g class="ic" transform="${place(x, y - 8, i < 3 ? 1 : 1.2)}">${glyph(icon)}</g>` +
      `<text x="${f1(x)}" y="${f1(y + (inner ? 17 : 20))}">${plain(label)}</text><text class="ix" x="${f1(ix)}" y="${f1(iy)}">0${i + 1}</text>`;
    g.addEventListener('click', () => {
      buzz(12);
      g.classList.add('hit'); setTimeout(() => g.classList.remove('hit'), 90);
      run();
    });
    grp.appendChild(g);
    dodgeHoles(g, x, y);
  });
}
// A camera can sit over a key on the edge of the screen: move its icon and label the shortest way out.
function dodgeHoles(g, x, y) {
  const ic = g.querySelector('.ic'), label = g.querySelector('text');
  const half = Math.max(16, label.getComputedTextLength() / 2), top = y - 20, bottom = y + 22;
  for (const [l, t, r, b] of screenShape().holes) {
    if (l >= x + half || r <= x - half || t >= bottom || b <= top) continue;
    const across = (l + r) / 2 < innerWidth / 2 ? r + 6 + half - x : l - 6 - half - x;
    const along = (t + b) / 2 < y ? b + 3 - top : t - 3 - bottom;
    const [dx, dy] = Math.abs(across) < Math.abs(along) ? [across, 0] : [0, along];
    ic.setAttribute('transform', `translate(${f1(dx)} ${f1(dy)}) ${ic.getAttribute('transform')}`);
    label.setAttribute('x', f1(x + dx)); label.setAttribute('y', f1(+label.getAttribute('y') + dy));
  }
}
