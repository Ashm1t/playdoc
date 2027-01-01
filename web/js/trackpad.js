/* ---------- trackpad: the landscape glass, and the typing canvas ---------- */
const pad = $('pad'), ta = $('ta');
// Raw updates arrive as the finger moves instead of once per screen refresh.
const MOVE = 'onpointerrawupdate' in window ? 'pointerrawupdate' : 'pointermove';
function surface(el, taps) {                    // taps: false on the canvas, where a tap places the text cursor
  const fingers = new Map();
  let gesture = null, lastTap = 0, remX = 0, remY = 0, scrollRem = 0;
  el.addEventListener('pointerdown', e => {
    if (taps) el.setPointerCapture(e.pointerId);
    fingers.set(e.pointerId, {x:e.clientX, y:e.clientY, sx:e.clientX, sy:e.clientY, t:e.timeStamp});
    if (fingers.size === 1) gesture = {t:e.timeStamp, max:1, moved:false, dragging:false, selecting:false, armed:taps && e.timeStamp - lastTap < 250};
    else if (gesture) gesture.max = Math.max(gesture.max, fingers.size);
  });
  el.addEventListener(MOVE, e => {
    const f = fingers.get(e.pointerId);
    if (!f || !gesture) return;
    let outX = 0, outY = 0;                          // one message for everything in this update
    const events = e.getCoalescedEvents ? e.getCoalescedEvents() : [];
    for (const ev of events.length ? events : [e]) {
      const dx = ev.clientX - f.x, dy = ev.clientY - f.y, dt = Math.max(1, ev.timeStamp - f.t);
      f.x = ev.clientX; f.y = ev.clientY; f.t = ev.timeStamp;
      if (!gesture.moved && Math.hypot(f.x - f.sx, f.y - f.sy) > 8) {
        gesture.moved = true;
        gesture.selecting = !taps && ev.timeStamp - gesture.t > 450;   // long press first = selecting text
      }
      if (gesture.selecting) continue;
      if (!gesture.moved) { remX += dx; remY += dy; continue; }
      if (fingers.size >= 2) {                       // scroll
        scrollRem += dy / fingers.size * pointer.scrollSpeed * (pointer.naturalScroll ? -1 : 1);
        const n = Math.trunc(scrollRem); scrollRem -= n;
        if (n) send('scroll', {dy:n});
      } else if (gesture.max === 1) {                // move
        if (gesture.armed && !gesture.dragging) { gesture.dragging = true; send('button', {b:'left', down:true}); buzz(20); }
        const gain = 1.2 + Math.min(2, Math.hypot(dx, dy) / dt);   // faster swipe, further travel
        remX += dx * gain * pointer.speed; remY += dy * gain * pointer.speed;        // keep fractions so no motion is lost
        const mx = Math.trunc(remX), my = Math.trunc(remY); remX -= mx; remY -= my;
        outX += mx; outY += my;
      }
    }
    if (outX || outY) send('move', {dx:outX, dy:outY});
    if (el === pad) {                                // compositor-only: no layout during a drag
      const r = pad.getBoundingClientRect(), dot = $('dot').style;
      dot.transform = `translate3d(${e.clientX - r.left}px,${e.clientY - r.top}px,0)`; dot.opacity = 1;
    }
  });
  function lift(e) {
    if (!fingers.delete(e.pointerId) || fingers.size || !gesture) return;
    const g = gesture; gesture = null; remX = remY = scrollRem = 0; $('dot').style.opacity = 0;
    if (g.dragging) return send('button', {b:'left', down:false});
    if (!taps || e.type === 'pointercancel' || g.moved || e.timeStamp - g.t > 250) return;
    if (g.max === 1) { lastTap = e.timeStamp; send('click', {b:'left'}); buzz(8); }
    else if (g.max === 2) { send('click', {b:'right'}); buzz(30); }
  }
  el.addEventListener('pointerup', lift);
  el.addEventListener('pointercancel', lift);
  return () => fingers.size > 0;
}
const padHeld = surface(pad, true);
surface(ta, false);
const held = () => padHeld() || !!document.querySelector('.click.on');
document.addEventListener('contextmenu', e => { if (e.target !== ta) e.preventDefault(); });

for (const [id, b] of [['lc','left'], ['rc','right'], ['kl','left'], ['kr','right']]) {   // hold to drag with one thumb, move with the other
  const el = $(id); let down = false;
  // preventDefault keeps the phone's keyboard open while clicking
  el.addEventListener('pointerdown', e => { e.preventDefault(); el.setPointerCapture(e.pointerId); down = true; el.classList.add('on'); buzz(10); send('button', {b, down:true}); });
  const up = () => { if (!down) return; down = false; el.classList.remove('on'); send('button', {b, down:false});
    if (document.body.classList.contains('typing')) clearCanvas();   // the click may have moved the computer's cursor
  };
  el.addEventListener('pointerup', up); el.addEventListener('pointercancel', up);
}
