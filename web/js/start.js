/* ---------- files, pairing, start ---------- */
// Files travel on their own connection, so a large one never delays the pointer.
const sendFile = f => new Promise(resolve => {
  const channel = openChannel(link.host, link.token, async m => {
    if (m.type === 'saved') { channel.close(); resolve(true); }
    if (m.type !== 'welcome') return;
    channel.send(JSON.stringify({type:'file', name:f.name, size:f.size}));
    for (let at = 0; at < f.size; at += 65536) {
      await channel.send(new Uint8Array(await f.slice(at, at + 65536).arrayBuffer()));
      while (channel.waiting() > 1 << 20) await new Promise(r => setTimeout(r, 10));
    }
  }, () => resolve(false));
});
$('file').addEventListener('change', async e => {
  for (const f of [...e.target.files]) {
    note('sending ' + f.name + '…');
    const ok = await sendFile(f).catch(() => false);
    note(ok ? f.name + ' is in Downloads\\Playdoc' : 'send failed: ' + f.name);
    native?.toast(ok ? 'Sent ' + f.name : 'Could not send ' + f.name);
  }
  e.target.value = '';
});

$('status').addEventListener('pointerdown', e => e.stopPropagation());
$('status').addEventListener('pointerup', e => e.stopPropagation());
$('status').addEventListener('click', () => showSetup());
$('pair').addEventListener('submit', e => { e.preventDefault(); pair($('host').value, $('code').value); });
$('cancel').addEventListener('click', hideSetup);
$('scan').addEventListener('click', () => native ? native.scan() : $('why').textContent = 'Scanning works in the phone app. Type the address and code here.');

if (!native) document.addEventListener('pointerup', () => {   // browser: fullscreen so rotation can be locked
  if (document.fullscreenElement || !matchMedia('(pointer:coarse)').matches) return;
  document.documentElement.requestFullscreen?.().then(() => turn(document.body.classList.contains('typing') ? 'portrait' : 'landscape')).catch(() => {});
}, {once:true});
addEventListener('resize', layout);
layout();
try {
  [link.host, link.token] = native ? JSON.parse(native.getConfig())
    : JSON.parse(localStorage.getItem('playdoc')) || [location.host, ''];
} catch {}
connect();
