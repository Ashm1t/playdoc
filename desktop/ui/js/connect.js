'use strict';
/* ================= Connect ================= */
let sinceCells = [];
function ago(ms) {
  const min = Math.floor((Date.now() - ms) / 60000);
  return min < 1 ? 'under a minute' : min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${min % 60} min`;
}
async function copyText(text, what) {
  try { await navigator.clipboard.writeText(text); say(`${what} copied.`); }
  catch { say(`Could not copy. Select the ${what.toLowerCase()} and press Ctrl+C.`, true); }
}
async function bridgeCall(cmd, done) {
  S.busy = true;
  try { S.status = await invoke(cmd); say(S.status.error ? S.status.error : done, !!S.status.error); }
  catch (e) { fail(e); }
  S.busy = false; drawBridge();
  if (S.screen === 'connect') draw();
}
async function resetPairing() {
  const ok = await confirmBox('Reset pairing?',
    'This makes a new code. Every phone paired with this computer stops working until it scans the new code.', 'Reset pairing');
  if (ok) bridgeCall('reset_pairing', 'Pairing reset. Scan the new code with each phone.');
}
function drawConnect(view) {
  sinceCells = [];
  if (!S.status) return put(view, S.err.status ? problemState('The bridge could not be reached', S.err.status, loadStatus) : loadingState());
  const st = S.status;
  const row = (name, value, copyLabel) => h('div', { class: 'kv' }, h('span', { class: 'lab', text: name }),
    h('span', { class: 'mono val', text: value }), copyLabel && tool('copy', `Copy the ${copyLabel}`, () => copyText(value, name)));
  const alert = st.error
    ? h('div', { class: 'alert', role: 'alert' }, h('div', {}, h('strong', { text: 'The bridge is not running.' }), h('p', { class: 'mono', text: st.error })),
        btn('Restart bridge', () => bridgeCall('restart_bridge', 'Bridge restarted.'), { f: 'restart' }))
    : !st.running
      ? h('div', { class: 'alert' }, h('div', {}, h('strong', { text: 'The bridge is stopped.' }), h('p', { text: 'Phones cannot connect until it runs.' })),
          btn('Start bridge', () => bridgeCall('restart_bridge', 'Bridge started.'), { f: 'restart' }))
      : null;
  const usable = st.running && !st.error;
  const pair = h('section', { class: 'panel pair' },
    h('h2', { text: 'Pair a phone' }),
    h('div', { class: 'pair-body' },
      h('div', { class: 'qr' + (usable ? '' : ' off') },
        // an image, so nothing inside the SVG can run
        st.qrSvg ? h('img', { alt: 'Pairing code to scan with the phone', src: 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(st.qrSvg) }) : h('span', { text: 'No code' })),
      h('div', { class: 'pair-info' },
        h('p', { text: usable ? 'Open Playdoc on the phone and scan this code. If the camera is not an option, type the address and the code.'
                              : 'The code works once the bridge is running.' }),
        row('Computer', st.computer || 'Unknown'),
        st.address ? row('Address', st.address, 'address')
                   : h('div', { class: 'kv' }, h('span', { class: 'lab', text: 'Address' }), h('span', { class: 'val warn', text: st.running ? 'No network address. Connect this computer to Wi-Fi or a cable.' : 'Shown once the bridge is running.' })),
        row('Code', st.code, 'code'))));
  const phones = h('section', { class: 'panel' },
    h('h2', { text: st.devices.length ? `Connected phones (${st.devices.length})` : 'Connected phones' }),
    st.devices.length
      ? h('ul', { class: 'phones' }, st.devices.map(d => {
          const cell = h('span', { class: 'since', text: ago(d.since) });
          sinceCells.push([cell, d.since]);
          return h('li', {}, h('span', { class: 'mono', text: d.address }), cell);
        }))
      : h('p', { class: 'empty', text: usable ? 'No phone is connected. A phone that was paired before reconnects by itself when it is on the same network.'
                                                : 'No phone can connect while the bridge is down.' }));
  const keyBox = h('section', { class: 'panel' },
    h('h2', { text: 'Pairing code' }),
    h('p', { text: 'Anyone with the code can control this computer from the same network. If a phone is lost or the code was shared, reset it. Every phone must then scan again.' }),
    h('div', { class: 'line' }, btn('Reset pairing', resetPairing, { f: 'reset' }),
      usable && btn('Restart bridge', () => bridgeCall('restart_bridge', 'Bridge restarted.'), { f: 'restart' })));
  put(view, h('div', { class: 'connect' }, alert, pair, h('div', { class: 'two' }, phones, keyBox)));
}
setInterval(() => { for (const [cell, since] of sinceCells) cell.textContent = ago(since); }, 20000);
