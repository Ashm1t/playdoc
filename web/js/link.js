// The link to the computer: pairing, the encrypted channel, and every message in or out.
const $ = id => document.getElementById(id);
const native = window.Android;                 // present only inside the APK
const link = {host:'', token:'', socket:null, ready:false, retry:0, wait:250, trying:'', heard:0, wrong:new Set()};
let stale = true;                              // true once the laptop's cursor may have moved elsewhere

function status(text) { document.querySelector('#status .st').textContent = text; }
const note = text => $('log').textContent = text;

function showSetup(why) {
  if (why) $('why').textContent = why;
  $('host').value = link.host; $('code').value = link.token;
  $('setup').classList.add('open');
  if (document.body.classList.contains('typing')) closeKeys();
}
const hideSetup = () => $('setup').classList.remove('open');

// The encrypted link. Both ends hold the key from the QR code; each connection derives new keys from it.
const utf8 = new TextEncoder(), text = new TextDecoder();
function openChannel(host, token, onMessage, onClose) {
  const ws = new WebSocket(`ws://${host}/ws`);
  ws.binaryType = 'arraybuffer';
  const mine = [...crypto.getRandomValues(new Uint8Array(16))].map(b => b.toString(16).padStart(2, '0')).join('');
  let seal, open, sent = 0, received = 0, ready, done = false;
  let out = new Promise(resolve => ready = resolve), inbox = Promise.resolve();
  const iv = n => { const bytes = new Uint8Array(12); new DataView(bytes.buffer).setUint32(8, n); return bytes; };
  const end = () => { if (done) return; done = true; clearTimeout(timer); ws.onclose = ws.onmessage = null; ws.close(); onClose(); };
  const timer = setTimeout(end, 4000);            // an unreachable address would otherwise hang for a long time
  const channel = {
    send(data) {
      const bytes = typeof data === 'string' ? utf8.encode(data) : data;
      return out = out.then(async () => ws.send(await crypto.subtle.encrypt({name:'AES-GCM', iv:iv(sent++)}, seal, bytes))).catch(end);
    },
    waiting: () => ws.bufferedAmount,
    close() { done = true; clearTimeout(timer); ws.onclose = ws.onmessage = null; ws.close(); }
  };
  ws.onopen = () => ws.send(JSON.stringify({n:mine}));
  ws.onclose = end;
  ws.onmessage = e => {
    if (typeof e.data === 'string') {
      const m = JSON.parse(e.data);
      if (m.type === 'denied') { channel.close(); return onMessage(m); }
      inbox = inbox.then(async () => {
        const raw = await crypto.subtle.importKey('raw', utf8.encode(token), {name:'HMAC', hash:'SHA-256'}, false, ['sign']);
        const derive = async (label, use) => crypto.subtle.importKey('raw',
          await crypto.subtle.sign('HMAC', raw, utf8.encode(`${label}|${mine}|${m.n}`)), 'AES-GCM', false, [use]);
        seal = await derive('phone', 'encrypt'); open = await derive('computer', 'decrypt');
        ready(); channel.send('{"type":"hello"}');
      }).catch(end);
    } else {
      inbox = inbox.then(async () => {            // only the real computer can produce these
        const plain = await crypto.subtle.decrypt({name:'AES-GCM', iv:iv(received++)}, open, e.data);
        clearTimeout(timer);
        onMessage(JSON.parse(text.decode(plain)));
      }).catch(end);
    }
  };
  return channel;
}

const saveLink = () => native ? native.saveConfig(link.host, link.token) : localStorage.setItem('playdoc', JSON.stringify([link.host, link.token]));

function lost() {
  link.ready = false; link.trying = ''; link.socket = null;
  status('SEARCHING · TAP TO PAIR');
  $('kbd').hidden = true;
  clearTimeout(link.retry);
  link.retry = setTimeout(connect, link.wait);
  link.wait = Math.min(1000, link.wait * 2);
}

function connect(host = link.host) {
  clearTimeout(link.retry);
  if (link.socket) { link.socket.close(); link.socket = null; }
  link.ready = false;
  if (!link.host || !link.token) return showSetup();
  if (link.token.length !== 26) return showSetup('Playdoc now connects directly. Scan the new code from the bridge window.');
  status('CONNECTING…');
  link.trying = host;
  native?.discover?.();                          // search at the same time, in case the address has changed
  try {
    link.socket = openChannel(host, link.token, m => {
      if (m.type === 'denied') {
        if (host !== link.host) { link.wrong.add(host); return lost(); }   // some other computer answered the search
        link.socket = null; link.trying = ''; status('NOT PAIRED');
        return showSetup('Your computer refused that code. Scan the code it shows now.');
      }
      if (m.type === 'welcome') { link.heard = performance.now(); link.wait = 250; if (host !== link.host) { link.host = host; saveLink(); } }
      receive(m);
    }, lost);
  }
  catch { showSetup('That address is not valid.'); }
}
// The app calls this when a computer answers its search.
window.found = ip => setTimeout(() => {           // the saved address gets a short head start
  const host = ip + ':8787';
  if (!link.ready && link.token.length === 26 && host !== link.trying && !link.wrong.has(host)) connect(host);
}, 300);
// The app calls this when the phone rejoins a network.
window.wake = () => { link.wait = 250; if (!link.ready && link.token) connect(); };

function receive(m) {
  if (m.type === 'pong') { link.heard = performance.now(); status(`CONNECTED · ${Math.max(1, Math.round(link.heard - m.t))} MS`); }
  else if (m.type === 'welcome') { if (m.deck) applyDeck(m.deck); link.ready = true; ping(); if (m.name) for (const el of document.querySelectorAll('.nm')) el.textContent = m.name; status('CONNECTED'); hideSetup(); note('ready · drag anywhere on the glass'); }
  else if (m.type === 'config') { if (m.deck) applyDeck(m.deck); }
  else if (m.type === 'focus') $('kbd').hidden = !m.text;   // offer the keyboard; never jump to it
  else if (m.type === 'clipboard') {
    if (native) native.setClipboard(m.text); else navigator.clipboard?.writeText(m.text).catch(() => {});
    note('copied from the computer to this phone');
  }
  else if (m.type === 'toast') { note(m.message); native?.toast(m.message); }
}

// The only exit point to the computer.
function send(type, data = {}) {
  if (/^(click|button|clipboard\.push|discord|key|hotkey)$/.test(type)) stale = true;
  if (!link.ready) { if (type !== 'move' && type !== 'scroll') note('not connected'); return; }
  link.socket.send(JSON.stringify({type, ...data}));
  if (!['move','scroll','text','backspace','caret'].includes(type)) note('sent · ' + type);
}
const ping = () => link.socket.send(JSON.stringify({type:'ping', t:performance.now()}));
setInterval(() => {                              // measures the delay, and notices a dead link quickly
  if (!link.ready) return;
  if (performance.now() - link.heard > 3000) { link.socket.close(); return lost(); }
  ping();
}, 1000);
document.addEventListener('visibilitychange', () => { if (!document.hidden) { link.heard = performance.now(); wake(); } });

function pair(host, token) {
  link.host = host.trim().replace(/^\w+:\/\//, '').replace(/\/.*$/, '');
  if (link.host && !/:\d+$/.test(link.host)) link.host += ':8787';
  link.token = token.trim().toUpperCase();
  saveLink(); link.wait = 250; link.wrong.clear();
  hideSetup();
  connect();
}

async function pushClipboard() {
  let text = '';
  try { text = native ? native.getClipboard() : await navigator.clipboard.readText(); } catch {}
  if (!text) return note('this phone has nothing to paste');
  send('clipboard.push', {text: text.slice(0, 50000)});
}

const buzz = ms => navigator.vibrate && navigator.vibrate(ms);
