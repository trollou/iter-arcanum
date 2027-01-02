// Rives (spec #531) : la rive d'un sol au bord de l'eau, par sol et par côté, et l'eau peu profonde du lac et de la mer.
// Le fondu entre deux sols n'a pas d'image : le jeu le calcule (crates/arcanum-ui/src/board/seams.rs).
// Repère du sol : 173,2 x 200. Une rive déborde de sa case vers l'eau : son cadre a MARGE de plus de chaque côté.
// Les rives reprennent le dessin de leur sol : relancer après sols.js et relief.py.
// Usage : node scripts/figurines/rives.js
const fs = require('fs');
const path = require('path');
const images = path.join(__dirname, '..', '..', 'assets', 'images');
const MARGE = 40;
const COTES = ['ne', 'e', 'se', 'sw', 'w', 'nw'];

// Chaque rive repart de sa graine : elle ne dépend pas des autres.
let sd = 1;
const rnd = () => {
    sd = (sd * 16807) % 2147483647;
    return sd / 2147483647;
  },
  R = (a, b) => a + (b - a) * rnd(),
  f = (n) => +n.toFixed(1);

const V = [
    [86.603, 0],
    [173.205, 50],
    [173.205, 150],
    [86.603, 200],
    [0, 150],
    [0, 50],
  ],
  PTS = V.map((p) => p.join(',')).join(' ');
// de la case à sa voisine, côté k
const PAS = [
  [86.603, -150],
  [173.205, 0],
  [86.603, 150],
  [-86.603, 150],
  [-173.205, 0],
  [-86.603, -150],
];
const PHASE = [0.4, 2.1, 3.3, 5.2, 1.3, 4.4];

// Largeur de la rive le long du bord (t de 0 à 1) : elle reste dans l'eau et recule de 8 à chaque sommet, où elle se
// raccorde à la suivante.
const rive = (k) => (t) => {
  const u = Math.max(0, Math.min(1, t));
  return (
    8 * (Math.exp(-u * u * 40) + Math.exp(-(1 - u) * (1 - u) * 40)) +
    Math.sin(Math.PI * u) * (4 + 2.6 * Math.sin(u * 6.5 + PHASE[k]) + 1.1 * Math.sin(u * 13 + PHASE[k] * 2))
  );
};
// Le côté k : pt(t, w) est à la fraction t du bord et à w unités dehors ; mir est la symétrie par rapport au bord.
const bord = (k) => {
  const A = V[k],
    Z = V[(k + 1) % 6],
    u = [(Z[0] - A[0]) / 100, (Z[1] - A[1]) / 100],
    n = [u[1], -u[0]],
    pt = (t, w) => [A[0] + u[0] * 100 * t + n[0] * w, A[1] + u[1] * 100 * t + n[1] * w];
  const [x, y] = u,
    m = [x * x - y * y, 2 * x * y, 2 * x * y, y * y - x * x],
    e = [A[0] - m[0] * A[0] - m[2] * A[1], A[1] - m[1] * A[0] - m[3] * A[1]];
  const dedans = ([px, py]) => -((px - A[0]) * n[0] + (py - A[1]) * n[1]);
  return { pt, mir: `matrix(${[...m, ...e].map((v) => +v.toFixed(4))})`, dedans };
};

const lisse = (p) => {
  let d = `M${p[0].map(f)}`;
  for (let i = 1; i < p.length - 1; i++) {
    const q = i < p.length - 2 ? [(p[i][0] + p[i + 1][0]) / 2, (p[i][1] + p[i + 1][1]) / 2] : p[i + 1];
    d += ` Q${p[i].map(f)} ${q.map(f)}`;
  }
  return d;
};
// la ligne parallèle à la rive, v unités plus loin
const ligne = (pt, w, v, s = 1) =>
  lisse(
    [...Array(23)].map((_, i) => {
      const t = -0.12 + (1.24 * i) / 22;
      return pt(t, s * (w(t) + v));
    }),
  );
const trait = (d, c, l, o) =>
  `<path d="${d}" fill="none" stroke="${c}" stroke-width="${l}" stroke-linejoin="round" opacity="${o}"/>`;

const brin = (x, y, s, c) => {
  let b = '';
  for (let i = 0; i < 5; i++) {
    const u = i / 4 - 0.5,
      h = (12 - 10 * Math.abs(u) + R(-2, 2)) * s,
      t = u * 15 * s,
      x0 = x + u * 7 * s;
    b += `<path d="M${f(x0 - 1.3 * s)},${f(y)} Q${f(x0 - s)},${f(y - h * 0.6)} ${f(x0 + t)},${f(y - h)} Q${f(x0 + s + t * 0.3)},${f(y - h * 0.45)} ${f(x0 + 1.3 * s)},${f(y)}Z" fill="${c[i % c.length]}"/>`;
  }
  return b;
};
const roseau = (x, y, s) =>
  brin(x, y, s, ['#4a6b40', '#5c7d48']) +
  [-2, 2.4]
    .map((d, i) => {
      const haut = `${f(x + d * 1.9)},${f(y - (20 - 5 * i) * s)}`;
      return `<path d="M${f(x + d)},${f(y)} L${haut}" stroke="#4a6b40" stroke-width="1.3"/><path d="M${f(x + d * 1.6)},${f(y - (14 - 5 * i) * s)} L${haut}" stroke="#6a4226" stroke-width="3.1" stroke-linecap="round"/>`;
    })
    .join('');
const galet = (x, y, s, c) =>
  `<ellipse cx="${f(x + s * 0.5)}" cy="${f(y + s * 0.6)}" rx="${f(4 * s)}" ry="${f(1.9 * s)}" fill="#17120c" opacity=".2"/><ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(3.6 * s)}" ry="${f(2.5 * s)}" fill="${c[0]}"/><ellipse cx="${f(x - 0.8 * s)}" cy="${f(y - 0.8 * s)}" rx="${f(2 * s)}" ry="${f(1.1 * s)}" fill="${c[1]}"/>`;
const roc = (x, y, s, c) => {
  const arete = `M${f(x - 5 * s)},${f(y)} L${f(x - 3 * s)},${f(y - 5 * s)} L${f(x + s)},${f(y - 6.5 * s)}`;
  return `<ellipse cx="${f(x + s)}" cy="${f(y + s * 0.5)}" rx="${f(6 * s)}" ry="${f(2.3 * s)}" fill="#17120c" opacity=".2"/><path d="${arete} L${f(x + 5 * s)},${f(y)} L${f(x)},${f(y + 1.8 * s)}Z" fill="${c[0]}"/><path d="${arete} L${f(x - 0.5 * s)},${f(y - 2 * s)}Z" fill="${c[1]}"/>`;
};

// Par sol : c, sa couleur ; r, celle de la pente ; bord, ce qui pousse ou traîne au bord [dessin, nombre, tailles].
const br = (c) => (x, y, s) => brin(x, y, s, c),
  ga = (c) => (x, y, s) => galet(x, y, s, c),
  ro = (c) => (x, y, s) => roc(x, y, s, c);
const GALETS = ga(['#8c8672', '#c9c4b2']);
const SOLS = {
  plains: {
    c: '#a5d36a',
    r: '#d2c58a',
    bord: [
      [br(['#6fa53c', '#8cc152', '#5c9136']), 5, 0.6, 1],
      [roseau, 2, 0.8, 1],
      [GALETS, 2, 0.7, 1],
    ],
  },
  forest: {
    c: '#2f6a30',
    r: '#a9a46c',
    bord: [
      [br(['#3e8040', '#57a257', '#2f6a38']), 5, 0.7, 1.05],
      [roseau, 2, 0.8, 1],
      [GALETS, 2, 0.7, 1],
    ],
  },
  hills: {
    c: '#c9a15e',
    r: '#d8bd86',
    bord: [
      [br(['#7e8f3e', '#98a54c', '#68782f']), 3, 0.5, 0.8],
      [ga(['#a07c4c', '#dcc59a']), 4, 0.7, 1.1],
    ],
  },
  desert: {
    c: '#ead58a',
    r: '#cdb47a',
    bord: [
      [br(['#a8a04a', '#8a8238']), 2, 0.5, 0.65],
      [ga(['#a98548', '#dcc28a']), 4, 0.6, 1.1],
    ],
  },
  wasteland: { c: '#9a9580', r: '#bdb69c', bord: [[ro(['#6a6452', '#c4bfab']), 5, 0.4, 0.9]] },
  swamp: { c: '#5e7d6b', r: '#86936a', bord: [[br(['#3c5a3c', '#5c7d48', '#4a6b40']), 4, 0.7, 1]] },
  mountain: { c: '#6e5e58', r: '#a3948a', bord: [[ro(['#62534d', '#a8968f']), 6, 0.5, 1.1]] },
};

// Les points d'un élément, courbes comprises par leurs points de contrôle : son étendue, à son trait près.
const points = (el) => {
  const nb = (nom) => +(el.match(new RegExp(`\\b${nom}="([^"]*)"`)) || [0, 0])[1];
  const d = el.match(/ d="([^"]*)"/);
  if (!d) {
    const [x, y, a, b] = [nb('cx'), nb('cy'), nb('rx') || nb('r'), nb('ry') || nb('r')];
    return [-1, 1].flatMap((i) => [-1, 1].map((j) => [x + i * a, y + j * b]));
  }
  const p = [];
  let x = 0,
    y = 0;
  for (const [, c, reste] of d[1].matchAll(/([a-zA-Z])([^a-zA-Z]*)/g)) {
    const n = (reste.match(/-?(?:\d+\.?\d*|\.\d+)/g) || []).map(Number),
      pas = { M: 2, L: 2, T: 2, Q: 4, C: 6, A: 7, H: 1, V: 1 }[c.toUpperCase()],
      rel = c !== c.toUpperCase();
    for (let i = 0; pas && i < n.length; i += pas) {
      const [x0, y0] = rel ? [x, y] : [0, 0];
      if (pas === 1) [x, y] = c.toUpperCase() === 'H' ? [x0 + n[i], y] : [x, y0 + n[i]];
      else {
        if (pas === 7) {
          const r = 2 * Math.max(n[i], n[i + 1]);
          p.push([x - r, y - r], [x + r, y - r], [x - r, y + r], [x + r, y + r]);
        } else for (let j = 0; j < pas; j += 2) p.push([x0 + n[i + j], y0 + n[i + j + 1]]);
        [x, y] = [x0 + n[i + pas - 2], y0 + n[i + pas - 1]];
      }
      p.push([x, y]);
    }
  }
  return p;
};
// Le sol, réduit à ce que sa symétrie montre dans la rive du côté k (large de moins de 20 unités) : les autres éléments
// seraient coupés au dessin.
const solPres = (nom, k) => {
  const { dedans } = bord(k);
  const svg = fs.readFileSync(path.join(images, 'terrain', `${nom}.svg`), 'utf8');
  const lignes = svg
    .slice(svg.indexOf('</defs>') + 7, svg.lastIndexOf('</svg>'))
    .trim()
    .split(/\n\s*/);
  let deplace = 0;
  return lignes
    .filter((l) => {
      if (l.startsWith('<g')) deplace += deplace || /transform=/.test(l) ? 1 : 0;
      else if (l.startsWith('</g')) deplace -= deplace ? 1 : 0;
      else if (!deplace && /^<(path|ellipse|circle)/.test(l)) return Math.min(...points(l).map(dedans)) < 24;
      return true;
    })
    .join('\n');
};

// Rive d'un sol sur l'eau voisine, côté k ; pas de roseaux au bord de la mer.
const berge = (nom, k, mer) => {
  const t = SOLS[nom],
    { pt, mir } = bord(k),
    w = rive(k);
  sd = 103 + Object.keys(SOLS).indexOf(nom) * 17 + k * 5;
  for (let i = 0; i < 5; i++) rnd();
  const voisine = `translate(${PAS[k].map((v, i) => f(v - [1.73, 2][i]))}) scale(1.02)`,
    zone = `${ligne(pt, w, 0)} L${pt(1.12, -1.6).map(f)} L${pt(-0.12, -1.6).map(f)}Z`;
  const defs = `<clipPath id="c"><polygon points="${PTS}"/></clipPath><clipPath id="v"><polygon points="${PTS}" transform="${voisine}"/></clipPath><clipPath id="r"><path d="${zone}"/></clipPath>`;
  const sol = `<g clip-path="url(#v)"><g clip-path="url(#r)"><polygon points="${PTS}" transform="${mir}" fill="none" stroke="${t.c}" stroke-width="4"/><g transform="${mir}">${solPres(nom, k)}</g></g></g>`;
  const pente = [
    [-5, 11, 0.35],
    [-3, 7, 0.5],
    [-0.8, 4, 0.85],
  ].map(([v, l, o]) => trait(ligne(pt, w, v), t.r, l, o));
  const d = [];
  for (const [q, n, a, z] of t.bord)
    if (!mer || q !== roseau)
      for (let i = 0; i < n; i++) {
        const u = 0.06 + (0.88 * (i + R(0.1, 0.9))) / n,
          [x, y] = pt(u, w(u) + (q === roseau ? R(0, 3) : R(-7, -1)));
        d.push([y, q(x, y, R(a, z))]);
      }
  const objets = d.sort((a, b) => a[0] - b[0]).map((o) => o[1]);
  return [defs, `${sol}<g clip-path="url(#v)">${pente.join('')}</g>${objets.join('')}`];
};

// Eau peu profonde et écume, côté k, le long de la rive de la voisine ; la mer est plus sombre, même rive.
const EAUX = {
  lake: ['#74b4e6', '#86c2ec', '#9ed0ee', '#b9dfee'],
  sea: ['#2c62a3', '#3d7abb', '#5c9bd2', '#93c6e8'],
};
const eau = (nom, k) => {
  const c = EAUX[nom],
    { pt } = bord(k),
    r = rive((k + 3) % 6),
    l = (v) => ligne(pt, (t) => r(1 - t), v, -1);
  const bandes = [
    [17, 16, c[0], 0.22],
    [12, 14, c[1], 0.3],
    [8, 11, c[2], 0.4],
    [4, 8, c[3], 0.5],
  ].map(([v, e, couleur, o]) => trait(l(v), couleur, e, o));
  const ecume = (v, couleur, e, tirets, o) =>
    `<path d="${l(v)}" fill="none" stroke="${couleur}" stroke-width="${e}" stroke-linecap="round" stroke-dasharray="${tirets}" opacity="${o}"/>`;
  return [
    `<clipPath id="c"><polygon points="${PTS}"/></clipPath>`,
    `<g clip-path="url(#c)">${bandes.join('')}${ecume(4.5, '#f2fbff', 1.4, '15 11 8 17 20 13', '.75')}${ecume(12, '#d8eeff', 1.2, '9 26 13 31', '.5')}</g>`,
  ];
};

const ecrire = (nom, [x, y, w, h], [defs, corps]) => {
  const fichier = path.join(images, 'shore', `${nom}.svg`);
  fs.mkdirSync(path.dirname(fichier), { recursive: true });
  fs.writeFileSync(
    fichier,
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x} ${y} ${w} ${h}" width="${w}" height="${h}">\n<defs>${defs}</defs>\n${corps.replace(/></g, '>\n<')}\n</svg>\n`,
  );
  return fichier;
};
const CASE = [0, 0, 173.205, 200],
  LARGE = [-MARGE, -MARGE, 173.205 + 2 * MARGE, 200 + 2 * MARGE];
let n = 0;
COTES.forEach((cote, k) => {
  for (const [nom, sol] of Object.entries(SOLS)) {
    ecrire(`${nom}/${cote}`, LARGE, berge(nom, k, false));
    n++;
    if (sol.bord.some(([q]) => q === roseau)) {
      ecrire(`${nom}/${cote}-sea`, LARGE, berge(nom, k, true));
      n++;
    }
  }
  for (const nom of Object.keys(EAUX)) {
    ecrire(`${nom}/${cote}`, CASE, eau(nom, k));
    n++;
  }
});
console.log('ok', n);
