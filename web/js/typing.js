/* ---------- typing: portrait while typing, landscape otherwise ---------- */
let remote = [], cursor = 0, keyboardSeen = false;   // what the computer holds, and where its text cursor is
const tall = {};
const turn = o => screen.orientation?.lock?.(o).catch(() => {});
const clearCanvas = () => { ta.value = ''; remote = []; cursor = 0; };

function openKeys(fresh) {
  if (document.body.classList.contains('typing') || $('setup').classList.contains('open')) return;
  if (fresh === true || stale) clearCanvas();
  stale = false;
  document.body.classList.add('typing');
  keyboardSeen = false;
  ta.focus();
  if (native) native.setTyping(true); else turn('portrait');
}
function closeKeys() {
  if (!document.body.classList.contains('typing')) return;
  ta.blur();
  document.body.classList.remove('typing');
  if (native) native.setTyping(false); else turn('landscape');
  layout();
}

ta.addEventListener('input', () => {                // diff, so autocorrect, swipe typing and mid-text edits arrive
  const now = [...ta.value];
  let p = 0, q = 0;
  while (p < now.length && p < remote.length && now[p] === remote[p]) p++;
  while (q < now.length - p && q < remote.length - p && now[now.length-1-q] === remote[remote.length-1-q]) q++;
  const removed = remote.length - p - q, added = now.slice(p, now.length - q).join('');
  if (!removed && !added) return;
  const target = remote.length - q;
  if (target !== cursor) send('caret', {n: target - cursor});
  if (removed) send('backspace', {n: removed});
  if (added) send('text', {text: added});
  cursor = now.length - q; remote = now;
  if (added.endsWith('\n') && !q) clearCanvas();    // Enter at the end sends the line, so start a new one
});
ta.addEventListener('beforeinput', e => {           // backspace on an empty canvas still reaches the computer
  if (!ta.value && e.inputType === 'deleteContentBackward') send('backspace', {n:1});
});
$('kbd').addEventListener('click', () => openKeys());
$('swap').addEventListener('pointerdown', e => e.preventDefault());
$('swap').addEventListener('click', closeKeys);

visualViewport.addEventListener('resize', () => {   // browser only; the APK reports this itself
  if (native) return;
  const w = Math.round(visualViewport.width), h = visualViewport.height;
  tall[w] = Math.max(tall[w] || 0, h);
  if (!document.body.classList.contains('typing')) return;
  if (h < tall[w] * .75) keyboardSeen = true;
  else if (keyboardSeen) closeKeys();
});
