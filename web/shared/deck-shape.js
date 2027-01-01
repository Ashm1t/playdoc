// Shared by the phone deck (web/js/deck.js) and the desktop app's deck preview (desktop/ui/js/deck.js),
// so the two cannot drift apart. The desktop build copies this file into desktop/ui/shared/.

/* ---------- icons: original line glyphs on a 24 grid, [stroke, fill] ---------- */
const ICONS = {
  keys:   ['M4.5 6h15a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM6.5 10h.01M10.2 10h.01M13.8 10h.01M17.5 10h.01M8 14.2h8'],
  copy:   ['M9.5 9h9.5v11H9.5zM5 15V4.5h9.5M12 14.5h4.5M12 17h3'],
  paste:  ['M8.5 5H6v15.5h12V5h-2.5M9 3.5h6v3H9zM12 10v6M9.5 13.5 12 16l2.5-2.5'],
  file:   ['M7 3h7l4 4v14H7zM14 3v4h4M12 17.5v-6.5M9.5 13.5 12 11l2.5 2.5'],
  claude: ['M12 2.5v6.3M12 15.2v6.3M2.5 12h6.3M15.2 12h6.3M5.3 5.3l4.4 4.4M14.3 14.3l4.4 4.4M18.7 5.3l-4.4 4.4M9.7 14.3l-4.4 4.4', 'M12 10.6a1.4 1.4 0 1 0 0 2.8 1.4 1.4 0 0 0 0-2.8z'],
  discord:['M4 6.5A2.5 2.5 0 0 1 6.5 4h11A2.5 2.5 0 0 1 20 6.5v8a2.5 2.5 0 0 1-2.5 2.5H11l-4.5 3.5V17A2.5 2.5 0 0 1 4 14.5zM9 10.7h.01M15 10.7h.01'],
  back:   ['M11 5.5 4.5 12l6.5 6.5M5 12h14.5'],
  mute:   ['M12 3.5A2.5 2.5 0 0 1 14.5 6v5a2.5 2.5 0 0 1-5 0V6A2.5 2.5 0 0 1 12 3.5zM6.5 11a5.5 5.5 0 0 0 11 0M12 16.5v4M4 4l16 16'],
  deafen: ['M5 14.5V12a7 7 0 0 1 14 0v2.5M5 14h2.5v5.5H6.5A1.5 1.5 0 0 1 5 18zM19 14h-2.5v5.5h1A1.5 1.5 0 0 0 19 18zM4 4l16 16'],
  open:   ['M13.5 4.5h6v6M19.5 4.5l-8.5 8.5M10 6H4.5v13.5H18V14'],
  prompt: ['M5 6.5l5.5 5.5L5 17.5M13 17.5h6.5'],
  context:['M12 3.5l8.5 4.3L12 12 3.5 7.8zM3.5 12 12 16.2l8.5-4.2M3.5 16.2 12 20.5l8.5-4.3'],
  remote: ['M3.5 4.5h17v11.5h-17zM8.5 20h7M12 16v4M7.5 8.3l2.7 2-2.7 2M12.5 12.3h4'],
  enter:  ['M19 5v7.5a2 2 0 0 1-2 2H5.5M9.5 10.5l-4 4 4 4'],
  stop:   ['M8.5 3.5h7l5 5v7l-5 5h-7l-5-5v-7z', 'M9 9h6v6H9z'],
  esc:    ['M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM9.2 9.2l5.6 5.6M14.8 9.2l-5.6 5.6'],
  tab:    ['M3.5 12h12M11.5 7.5l4.5 4.5-4.5 4.5M20 6v12'],
  up:     ['M12 19.5V5M5.5 11.5 12 5l6.5 6.5'],
  down:   ['M12 4.5V19M5.5 12.5 12 19l6.5-6.5'],
  left:   ['M19.5 12H5M11.5 5.5 5 12l6.5 6.5'],
  right:  ['M4.5 12H19M12.5 5.5 19 12l-6.5 6.5'],
  swap:   ['M4 9a8 8 0 0 1 14-3.5L20 8M20 3.5V8h-4.5M20 15a8 8 0 0 1-14 3.5L4 16M4 20.5V16h4.5'],
  done:   ['M4.5 12.5l5 5L19.5 7'],
  all:    ['M4.5 8V4.5H8M16 4.5h3.5V8M19.5 16v3.5H16M8 19.5H4.5V16M8.5 10h7M8.5 14h7'],
  undo:   ['M8.5 14.5 4 10l4.5-4.5M4.5 10H14a5.5 5.5 0 0 1 0 11h-3.5'],
  mouseL: ['M12 3a5.5 5.5 0 0 1 5.5 5.5v7a5.5 5.5 0 0 1-11 0v-7A5.5 5.5 0 0 1 12 3zM12 3v7.5M6.5 10.5h11', 'M12 3a5.5 5.5 0 0 0-5.5 5.5v2H12z'],
  mouseR: ['M12 3a5.5 5.5 0 0 1 5.5 5.5v7a5.5 5.5 0 0 1-11 0v-7A5.5 5.5 0 0 1 12 3zM12 3v7.5M6.5 10.5h11', 'M12 3a5.5 5.5 0 0 1 5.5 5.5v2H12z']
};
const f1 = n => +n.toFixed(1);

// The sizes the phone picks for a screen of W by H whose glass has corners of the given radius.
function deckSizes(W, H, radius) {
  const m = 4, gap = 8;
  const fr = Math.max(7, radius - m);                // the frame follows the glass of the phone
  const R = Math.round(Math.max(200, Math.min(.75 * (H - 2 * m), Math.max(.34 * W, Math.min(.6 * W, 260)), Math.max(330, .62 * H))));
  const Rr = Math.round(Math.max(96, Math.min(.78 * R, W - 2 * m - R - 2 * gap - 10)));
  const ch = Math.max(fr, Math.min(24, (H - m - (Rr + gap) - m) / 2));
  return {W, H, R, Rr, fr, ch};
}

// Geometry: two fans share the bottom edge (keys left, clicks right); the trackpad is the glass between and above them.
// R and Rr are the radii of the two fans, fr the corner radius of the frame, ch its chamfer.
function deckShape({W, H, R, Rr, fr, ch}) {
  const m = 4, gap = 8, x0 = m, y0 = m, x1 = W - m, y1 = H - m, Q = Math.PI / 2;
  const A = R + gap, B = Rr + gap;
  const P = (c, s, r, a) => f1(c + s * r * Math.sin(a)) + ' ' + f1(y1 - r * Math.cos(a));
  const seg = (c, s, r0, r1, a0, a1, gp) => {       // ring segment with a constant-width gutter
    const cw = s > 0 ? 1 : 0;
    return `M${P(c,s,r0,a0+gp/r0)}L${P(c,s,r1,a0+gp/r1)}A${r1} ${r1} 0 0 ${cw} ${P(c,s,r1,a1-gp/r1)}L${P(c,s,r0,a1-gp/r0)}A${r0} ${r0} 0 0 ${1-cw} ${P(c,s,r0,a0+gp/r0)}Z`;
  };
  const arc = (c, s, r, a0 = 0, a1 = Q) => `M${P(c,s,r,a0)}A${r} ${r} 0 0 ${s > 0 ? 1 : 0} ${P(c,s,r,a1)}`;
  const padD = `M${x0+fr} ${y0}L${x1-ch} ${y0}L${x1} ${y0+ch}L${x1} ${y1-B}A${B} ${B} 0 0 0 ${x1-B} ${y1}L${x0+A} ${y1}A${A} ${A} 0 0 0 ${x0} ${y1-A}L${x0} ${y0+fr}Q${x0} ${y0} ${x0+fr} ${y0}Z`;
  // click fan: left click is the quarter disc under the thumb, right click the ring beyond it
  const rl = .59 * Rr, spot = r => ({x: x1 - r * Math.SQRT1_2, y: y1 - r * Math.SQRT1_2});
  const clicks = {
    lc: {d: `M${x1-3} ${y1-3}L${P(x1,-1,rl,3/rl)}A${rl} ${rl} 0 0 0 ${P(x1,-1,rl,Q-3/rl)}Z`, ...spot(.32 * Rr)},
    rc: {d: seg(x1, -1, .64 * Rr, Rr, 0, Q, 3), ...spot(.82 * Rr)}
  };
  // Key i of count: up to three keys fill the ring near the thumb, the rest the ring beyond it.
  const key = (count, i) => {
    const near = count <= 3 ? count : count <= 5 ? 2 : 3, inner = i < near;
    const [r0, r1] = inner ? [.26 * R, .56 * R] : [.64 * R, R], step = Math.PI / 2 / (inner ? near : count - near);
    const a0 = (inner ? i : i - near) * step, a1 = a0 + step, rm = (r0 + r1) / 2, am = (a0 + a1) / 2;
    return {inner, r0, r1, a0, a1, x: x0 + rm * Math.sin(am), y: y1 - rm * Math.cos(am), d: seg(x0, 1, r0, r1, a0, a1, 2.5)};
  };
  return {W, H, x0, y0, x1, y1, R, Rr, A, B, Q, P, seg, arc, padD, clicks, key};
}
