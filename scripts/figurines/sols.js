// Sols de la plaine, du désert, du marais, des terres désolées, du lac, de la mer et des collines, et buttes des
// collines (spec #531). Forêt et montagne : relief.py. Cadres : sol 173,2 x 200, décor 360 x 480.
// Usage : node scripts/figurines/sols.js
const fs = require('fs');
const path = require('path');
const images = path.join(__dirname, '..', '..', 'assets', 'images');
// Chaque dessin repart de sa graine : il ne dépend pas des autres.
let sd = 1;
const rnd = () => {
    sd = (sd * 16807) % 2147483647;
    return sd / 2147483647;
  },
  R = (a, b) => a + (b - a) * rnd(),
  f = (n) => +n.toFixed(1),
  pick = (a) => a[Math.floor(rnd() * a.length)];
const inside = (x, y, m = 0) =>
  Math.abs(x - 86.6) < 86.6 - m && Math.abs(y - 100) < 100 - m - Math.abs(x - 86.6) * 0.577;
// points espacés, triés de l'arrière vers l'avant
const scatter = (n, d, m = 4) => {
  const p = [];
  for (let i = 0; i < n * 60 && p.length < n; i++) {
    const x = R(0, 173),
      y = R(0, 200);
    if (inside(x, y, m) && p.every((q) => Math.hypot(q[0] - x, q[1] - y) > d)) p.push([x, y]);
  }
  return p.sort((a, b) => a[1] - b[1]);
};
const hex = (c) => `<polygon points="86.603,0 173.205,50 173.205,150 86.603,200 0,150 0,50" fill="${c}"/>`;
const wrap = (c, b) => hex(c) + `<g clip-path="url(#c)">${b}</g>`;
const spotE = (x, y, rx, ry, c, o) =>
  `<ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(rx)}" ry="${f(ry)}" fill="${c}" opacity="${o}"/>`;
const tuft = (x, y, s, cols, n = 6) => {
  let b = spotE(x, y, 7 * s, 2.2 * s, '#17120c', 0.16);
  for (let i = 0; i < n; i++) {
    const u = i / (n - 1) - 0.5,
      h = (13 - 12 * Math.abs(u) + R(-2, 2)) * s,
      t = u * 17 * s + R(-1, 1),
      w = 1.5 * s,
      x0 = x + u * 8 * s;
    b += `<path d="M${f(x0 - w)},${f(y)} Q${f(x0 - w + t * 0.1)},${f(y - h * 0.6)} ${f(x0 + t)},${f(y - h)} Q${f(x0 + w + t * 0.35)},${f(y - h * 0.45)} ${f(x0 + w)},${f(y)}Z" fill="${cols[i % cols.length]}"/>`;
  }
  return b;
};
const fleur = (x, y, c) =>
  `<path d="M${f(x)},${f(y)} v-6" stroke="#5c9136" stroke-width="1.1"/>` +
  [0, 1, 2, 3, 4]
    .map(
      (i) =>
        `<circle cx="${f(x + 2 * Math.cos(i * 1.257))}" cy="${f(y - 7 + 2 * Math.sin(i * 1.257))}" r="1.5" fill="${c}"/>`,
    )
    .join('') +
  `<circle cx="${f(x)}" cy="${f(y - 7)}" r="1.2" fill="#f0b52e"/>`;
const caillou = (x, y, s, a, b, c) =>
  spotE(x + s, y + s * 0.5, s * 6, s * 2.4, '#17120c', 0.2) +
  `<path d="M${f(x - 5 * s)},${f(y)} L${f(x - 3.6 * s)},${f(y - 4.6 * s)} L${f(x + 0.6 * s)},${f(y - 6.4 * s)} L${f(x + 4.6 * s)},${f(y - 3 * s)} L${f(x + 5.4 * s)},${f(y + 0.6 * s)} L${f(x)},${f(y + 2 * s)}Z" fill="${b}"/><path d="M${f(x - 5 * s)},${f(y)} L${f(x - 3.6 * s)},${f(y - 4.6 * s)} L${f(x + 0.6 * s)},${f(y - 6.4 * s)} L${f(x - 0.4 * s)},${f(y - 2 * s)}Z" fill="${a}"/><path d="M${f(x + 0.6 * s)},${f(y - 6.4 * s)} L${f(x + 4.6 * s)},${f(y - 3 * s)} L${f(x + 5.4 * s)},${f(y + 0.6 * s)} L${f(x - 0.4 * s)},${f(y - 2 * s)}Z" fill="${c}"/>`;
const B = {};
{
  sd = 77;
  let b = '';
  for (const [x, y] of scatter(9, 38, -6))
    b += spotE(x, y, R(22, 38), R(11, 18), pick(['#b9e082', '#97c75c', '#b2dc78']), 0.55);
  for (const [x, y] of scatter(70, 9, 3))
    b += `<path d="M${f(x)},${f(y)} q${f(R(-1, 1))},-3 ${f(R(-2.5, 2.5))},-${f(R(4, 6))}" stroke="${pick(['#86b94e', '#c3e890', '#7aad45'])}" stroke-width="1.3" stroke-linecap="round" fill="none"/>`;
  const P = scatter(25, 21, 9);
  P.forEach(([x, y], i) => {
    b +=
      i % 4 == 3
        ? [0, 1, 2]
            .map(() => fleur(x + R(-7, 7), y + R(-4, 4), i % 8 == 3 ? '#fff' : pick(['#f6e36b', '#ff8f6a', '#d9b3f0'])))
            .join('')
        : tuft(x, y, R(0.7, 1.15), ['#6fa53c', '#8cc152', '#5c9136'], 5 + (i % 3));
  });
  B['terrain/plains'] = wrap('#A5D36A', b);
}
{
  sd = 21;
  let b = '';
  for (const [x, y] of scatter(8, 36, -6)) b += spotE(x, y, R(24, 40), R(8, 14), pick(['#f2e2a4', '#e0c878']), 0.6);
  const dune = (x, y, w, h) => {
    const p = 0.56;
    let r = '';
    for (let i = 1; i < 4; i++)
      r += `<path d="M${f(x + w * (0.1 + 0.07 * i))},${f(y - h * (0.1 + 0.14 * i))} q${f(w * 0.12)},${f(h * 0.03)} ${f(w * 0.25 - i * 2)},${f(-h * 0.1)}" stroke="#dcc27a" stroke-width="1.3" fill="none" stroke-linecap="round"/>`;
    return (
      spotE(x + w * 0.62, y + 1, w * 0.5, h * 0.22, '#a8843c', 0.35) +
      `<path d="M${f(x)},${f(y)} C${f(x + w * 0.25)},${f(y - h * 0.25)} ${f(x + w * 0.38)},${f(y - h)} ${f(x + w * p)},${f(y - h)} C${f(x + w * 0.72)},${f(y - h * 0.85)} ${f(x + w * 0.8)},${f(y - h * 0.2)} ${f(x + w)},${f(y)} C${f(x + w * 0.7)},${f(y + h * 0.2)} ${f(x + w * 0.3)},${f(y + h * 0.2)} ${f(x)},${f(y)}Z" fill="#f6e7ae"/>${r}<path d="M${f(x + w * p)},${f(y - h)} C${f(x + w * 0.72)},${f(y - h * 0.85)} ${f(x + w * 0.8)},${f(y - h * 0.2)} ${f(x + w)},${f(y)} C${f(x + w * 0.85)},${f(y + h * 0.13)} ${f(x + w * 0.7)},${f(y + h * 0.16)} ${f(x + w * 0.55)},${f(y + h * 0.15)} C${f(x + w * 0.72)},${f(y - h * 0.25)} ${f(x + w * 0.45)},${f(y - h * 0.5)} ${f(x + w * p)},${f(y - h)}Z" fill="#cfab5c"/><path d="M${f(x + w * 0.36)},${f(y - h * 0.74)} Q${f(x + w * 0.46)},${f(y - h * 1.02)} ${f(x + w * p)},${f(y - h)}" stroke="#fff7d6" stroke-width="1.8" fill="none" stroke-linecap="round"/>`
    );
  };
  for (const [x, y] of scatter(16, 24, 4))
    b += `<path d="M${f(x - 11)},${f(y)} q5.5,-3.4 11,0 t11,0" stroke="#d3b668" stroke-width="1.5" fill="none" stroke-linecap="round"/>`;
  for (const a of [
    [54, 36, 62, 20],
    [2, 68, 62, 20],
    [98, 76, 72, 23],
    [30, 114, 76, 25],
    [112, 128, 58, 18],
    [6, 150, 50, 15],
    [62, 172, 64, 19],
  ])
    b += dune(...a);
  b +=
    caillou(80, 90, 0.8, '#d8bd80', '#a98548', '#8c6c38') +
    caillou(140, 146, 1, '#d8bd80', '#a98548', '#8c6c38') +
    caillou(147, 148, 0.6, '#d8bd80', '#a98548', '#8c6c38') +
    tuft(22, 92, 0.7, ['#a8a04a', '#8a8238'], 5) +
    tuft(108, 146, 0.75, ['#a8a04a', '#8a8238'], 5);
  B['terrain/desert'] = wrap('#EAD58A', b);
}
{
  sd = 5;
  let b = '';
  for (const [x, y] of scatter(9, 36, -6))
    b += spotE(x, y, R(20, 34), R(10, 16), pick(['#6c8f74', '#4f6f5c', '#73946a']), 0.5);
  const M = [
    [124.5, 143.8, 21, 9],
    [84.7, 67.6, 22, 10],
    [22.1, 122.1, 20, 9],
    [82.8, 135.3, 18, 10],
    [57.2, 141.1, 20, 9],
    [116.3, 88.3, 17, 9],
    [46.9, 107.3, 20, 9],
  ];
  const m = (k, c, dy = 0) =>
    M.map(
      ([x, y, a, q]) =>
        `<path d="M${f(x - a - k)},${f(y + dy)} C${f(x - a - k)},${f(y - q * 1.2 - k + dy)} ${f(x - a * 0.2)},${f(y - q * 0.9 - k + dy)} ${f(x + a * 0.3)},${f(y - q - k + dy)} C${f(x + a + k * 1.3)},${f(y - q * 0.9 - k + dy)} ${f(x + a + k * 1.3)},${f(y + q * 0.7 + k + dy)} ${f(x + a * 0.4)},${f(y + q + k + dy)} C${f(x - a * 0.3)},${f(y + q * 0.8 + k + dy)} ${f(x - a - k)},${f(y + q * 1.1 + k + dy)} ${f(x - a - k)},${f(y + dy)}Z" fill="${c}"/>`,
    ).join('');
  b += m(3.5, '#3f5848') + m(0, '#35525f') + m(-2.5, '#45707f', 1.6);
  for (const [x, y, a] of M)
    b += `<path d="M${f(x - a * 0.5)},${f(y - 2)} h${f(a * 0.5)} M${f(x - a * 0.1)},${f(y + 2.5)} h${f(a * 0.4)}" stroke="#a9cdd4" stroke-width="1.3" stroke-linecap="round" opacity=".75"/>`;
  const nen = (x, y, s, fl) =>
    `<path d="M${f(x)},${f(y)} L${f(x + 5 * s)},${f(y - 1.8 * s)} A${f(5.4 * s)},${f(3.6 * s)} 0 1 1 ${f(x + 4.4 * s)},${f(y + 2 * s)}Z" fill="#7fb05a" stroke="#3e6a3a" stroke-width=".9"/>` +
    (fl
      ? `<path d="M${f(x - 4)},${f(y - 1)} q-1,-5 2,-5 q2,-4 4,0 q3,0 2,5 q-4,2 -8,0Z" fill="#f4bcd4" stroke="#b8608c" stroke-width=".8"/>`
      : '');
  b +=
    nen(76, 69, 1, 1) +
    nen(95, 65, 0.8) +
    nen(130, 145, 1) +
    nen(118, 147, 0.8, 1) +
    nen(41, 106, 0.9) +
    nen(52, 143, 0.9) +
    nen(18, 123, 0.9, 1);
  const jonc = (x, y, s) =>
    tuft(x, y, s * 1.1, ['#3c5a3c', '#5c7d48', '#4a6b40'], 6) +
    [-3, 2.5]
      .map(
        (d, i) =>
          `<path d="M${f(x + d)},${f(y)} Q${f(x + d * 1.2)},${f(y - 12 * s)} ${f(x + d * 1.9)},${f(y - (21 - 5 * i) * s)}" stroke="#4a6b40" stroke-width="1.3" fill="none"/><path d="M${f(x + d * 1.6)},${f(y - (15 - 5 * i) * s)} L${f(x + d * 1.9)},${f(y - (21 - 5 * i) * s)}" stroke="#6a4226" stroke-width="3.2" stroke-linecap="round"/>`,
      )
      .join('');
  for (const [x, y, s] of [
    [62, 54, 0.9],
    [104, 58, 0.8],
    [150, 80, 1],
    [22, 80, 1],
    [134, 100, 0.9],
    [70, 100, 0.8],
    [155, 122, 1],
    [100, 122, 0.9],
    [36, 137, 1],
    [104, 160, 1],
    [68, 165, 0.9],
  ])
    b += jonc(x, y, s);
  B['terrain/swamp'] = wrap('#5E7D6B', b);
}
{
  sd = 9;
  let b = '';
  for (const [x, y] of scatter(9, 36, -6))
    b += spotE(x, y, R(22, 38), R(10, 17), pick(['#a8a38e', '#8b8671', '#a39a80']), 0.55);
  const W = 30,
    H = 26,
    V = {};
  const v = (i, j, k) =>
    (V[[i, j, k]] ??= [(i + (j & 1) / 2) * W + (k ? 0 : 0) + R(-5, 5), j * H + (k ? H * 0.32 : -H * 0.05) + R(-4, 4)]);
  let d = '',
    g = '';
  for (let j = -1; j < 9; j++)
    for (let i = -1; i < 7; i++) {
      const a = v(i, j, 0),
        c = v(i, j, 1),
        o = j & 1;
      const E = [
        [a, c],
        [c, v(i + o, j + 1, 0)],
        [c, v(i + o - 1, j + 1, 0)],
      ];
      for (const [p, q] of E) {
        if (rnd() < 0.2) continue;
        const mx = (p[0] + q[0]) / 2 + R(-2.5, 2.5),
          my = (p[1] + q[1]) / 2 + R(-2.5, 2.5);
        const s = `M${p.map(f)}L${f(mx)},${f(my)}L${q.map(f)}`;
        rnd() < 0.5 ? (d += s) : (g += s);
      }
    }
  b += `<g transform="translate(0 1.6)" opacity=".6"><path d="${d + g}" stroke="#bdb8a4" stroke-width="1.6" fill="none"/></g><path d="${g}" stroke="#716b58" stroke-width="1.3" fill="none" stroke-linejoin="round" stroke-linecap="round"/><path d="${d}" stroke="#5f5a49" stroke-width="2.3" fill="none" stroke-linejoin="round" stroke-linecap="round"/>`;
  for (const [x, y, s] of [
    [40, 46, 1.1],
    [49, 49, 0.6],
    [128, 62, 1.3],
    [28, 104, 0.8],
    [150, 112, 1],
    [142, 115, 0.6],
    [62, 150, 1.3],
    [73, 153, 0.7],
    [112, 166, 0.9],
  ])
    b += caillou(x, y, s, '#c4bfab', '#8c8672', '#6a6452');
  b +=
    tuft(98, 44, 0.7, ['#8f8550', '#736a3c'], 5) +
    tuft(24, 76, 0.7, ['#8f8550', '#736a3c'], 5) +
    tuft(122, 140, 0.75, ['#8f8550', '#736a3c'], 5);
  b += `<g transform="translate(-62 -6)" fill="none" stroke="#4d4234" stroke-linecap="round"><path d="M98,132 Q96,122 99,112" stroke-width="3.4"/><path d="M98,122 Q90,116 88,108 M99,116 Q106,110 107,101 M99,112 Q96,105 97,98 M90,113 l-5,-2 M105,107 l5,-2" stroke-width="1.7"/></g>`;
  B['terrain/wasteland'] = wrap('#9A9580', b);
}
{
  sd = 33;
  let b = '';
  for (const [x, y] of scatter(7, 42, -10))
    b += spotE(x, y, R(30, 46), R(16, 24), pick(['#4a8dd0', '#4488cc', '#66abe8']), 0.5);
  for (const [x, y] of scatter(30, 19, 5)) {
    const w = R(8, 15),
      h = w * 0.3,
      c = rnd() < 0.35;
    b += `<path d="M${f(x - w)},${f(y)} Q${f(x - w * 0.1)},${f(y - h * 2)} ${f(x + w)},${f(y - h * 0.1)} Q${f(x)},${f(y - h * 0.7)} ${f(x - w)},${f(y)}Z" fill="${c ? '#d8eeff' : '#8cc2f0'}" opacity="${c ? 0.9 : 0.75}"/><path d="M${f(x - w * 0.7)},${f(y + h * 1.1)} q${f(w * 0.7)},${f(h * 0.7)} ${f(w * 1.3)},0" stroke="#3f80c0" stroke-width="1.5" stroke-linecap="round" fill="none" opacity=".6"/>`;
  }
  B['terrain/lake'] = wrap('#5AA0E0', b);
}
{
  sd = 14;
  let b = '';
  for (const [x, y] of scatter(9, 36, -6))
    b += spotE(x, y, R(18, 32), R(8, 14), pick(['#be9454', '#d4b070', '#b5a056']), 0.6);
  for (const [x, y] of scatter(18, 26, 6)) b += tuft(x, y, R(0.55, 0.85), ['#7e8f3e', '#98a54c', '#68782f'], 5);
  b += caillou(70, 148, 0.8, '#dcc59a', '#a07c4c', '#80603a') + caillou(122, 172, 0.9, '#dcc59a', '#a07c4c', '#80603a');
  B['terrain/hills'] = wrap('#C9A15E', b);
}
// Buttes, les mêmes dans les deux variantes : (u, v) en rayons de case, demi-largeur ; `clear` : reste dans la variante
// dégagée (loin du centre, où se tiennent le site et les figurines : relief/README.md).
const BUTTES = [
  [-0.4, -0.5, 66],
  [0.4, -0.52, 60],
  [0, -0.05, 78],
  [-0.64, -0.02, 42],
  [0.64, 0.02, 44],
  [-0.38, 0.45, 56],
  [0.4, 0.46, 58],
];
sd = 3;
const buttes = BUTTES.map(([u, v, w0]) => ({
  x: f(180 + u * 200 + w0 * 0.12),
  y: f(300 + v * 160 + 2),
  r: f(w0 * 1.1),
  clear: v < -0.18 || (Math.abs(u) > 0.6 && v < 0.12),
}))
  .sort((a, b) => a.y - b.y || a.x - b.x)
  .map(({ x, y, r, clear }, i) => {
    const w = r * 0.96,
      h = w * R(0.72, 0.86),
      k = i % 2 ? 1 : -1,
      X = (v) => f(x + k * v * w);
    let t = '';
    const d = `M${X(-1)},${f(y)} C${X(-0.82)},${f(y - h * 0.55)} ${X(-0.5)},${f(y - h * 1.02)} ${X(-0.12)},${f(y - h)} C${X(0.25)},${f(y - h * 0.98)} ${X(0.42)},${f(y - h * 0.62)} ${X(0.62)},${f(y - h * 0.5)} C${X(0.82)},${f(y - h * 0.4)} ${X(0.93)},${f(y - h * 0.2)} ${X(1)},${f(y)} C${X(0.5)},${f(y + h * 0.13)} ${X(-0.5)},${f(y + h * 0.13)} ${X(-1)},${f(y)}Z`;
    const herbe = `M${X(-0.8)},${f(y - h * 0.45)} C${X(-0.62)},${f(y - h * 0.85)} ${X(-0.4)},${f(y - h * 1.01)} ${X(-0.12)},${f(y - h)} C${X(0.25)},${f(y - h * 0.98)} ${X(0.42)},${f(y - h * 0.62)} ${X(0.62)},${f(y - h * 0.5)} C${X(0.5)},${f(y - h * 0.34)} ${X(0.4)},${f(y - h * 0.52)} ${X(0.28)},${f(y - h * 0.5)} C${X(0.16)},${f(y - h * 0.36)} ${X(0.04)},${f(y - h * 0.62)} ${X(-0.1)},${f(y - h * 0.58)} C${X(-0.26)},${f(y - h * 0.38)} ${X(-0.4)},${f(y - h * 0.66)} ${X(-0.52)},${f(y - h * 0.55)} C${X(-0.64)},${f(y - h * 0.36)} ${X(-0.72)},${f(y - h * 0.5)} ${X(-0.8)},${f(y - h * 0.45)}Z`;
    t += `<path d="M${X(-0.6)},${f(y - h * 0.14)} q${f(k * w * 0.14)},-5 ${f(k * w * 0.3)},-3 M${X(0.2)},${f(y - h * 0.18)} q${f(k * w * 0.12)},-4 ${f(k * w * 0.28)},0 M${X(-0.1)},${f(y - h * 0.06)} q${f(k * w * 0.1)},-3 ${f(k * w * 0.2)},-1" stroke-width="1.5" stroke-opacity=".4" fill="none" stroke-linecap="round"/>`;
    const dessin = `<ellipse cx="${x}" cy="${y}" rx="${r}" ry="${f(r * 0.2)}" fill="#000" opacity=".22" stroke="none"/><path d="${d}" fill="url(#terre)"/><path d="${herbe}" fill="url(#herbe)" stroke-width="1.5"/>${t}<g stroke="none">${tuft(f(x - k * w * 0.55), y + 3, 1.15, ['#7e8f3e', '#98a54c', '#5f6e2b'], 5)}${w > 34 ? tuft(f(x + k * w * 0.1), f(y - h * 0.94), 1, ['#7e8f3e', '#a8b55a', '#5f6e2b'], 5) : ''}</g>`;
    return { clear, dessin };
  });
const colline = (l) =>
  `<g id="buttes" stroke="#17120c" stroke-width="2.2" stroke-linejoin="round">${l.map((b) => b.dessin).join('')}</g>`;
B['relief/hills'] = colline(buttes);
B['relief/hills_clear'] = colline(buttes.filter((b) => b.clear));
// la mer : le dessin du lac, en eaux profondes
B['terrain/sea'] = Object.entries({
  '#5AA0E0': '#1E4A86',
  '#4a8dd0': '#1a4179',
  '#4488cc': '#1b437c',
  '#66abe8': '#27589a',
  '#d8eeff': '#86b0dc',
  '#8cc2f0': '#4a7dbd',
  '#3f80c0': '#163a6c',
}).reduce((s, [a, b]) => s.replaceAll(a, b), B['terrain/lake']);

const DEFS = {
  terrain: '<clipPath id="c"><polygon points="86.603,0 173.205,50 173.205,150 86.603,200 0,150 0,50"/></clipPath>',
  relief:
    '<linearGradient id="terre" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e6c284"/><stop offset=".55" stop-color="#bd8f4c"/><stop offset="1" stop-color="#7d5a2c"/></linearGradient><linearGradient id="herbe" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b9c265"/><stop offset="1" stop-color="#6b7a33"/></linearGradient>',
};
const CADRE = { terrain: [173.205, '200.0'], relief: [360, 480] };
for (const [nom, corps] of Object.entries(B)) {
  const dossier = nom.split('/')[0],
    [w, h] = CADRE[dossier];
  fs.writeFileSync(
    path.join(images, `${nom}.svg`),
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">\n<defs>${DEFS[dossier]}</defs>\n${corps.replace(/></g, '>\n<')}\n</svg>\n`,
  );
}
console.log('ok', Object.keys(B).length);
