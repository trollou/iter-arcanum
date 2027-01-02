// Village, monastère, monastère incendié, Sombre Terrier et ruines (spec #531), au cadre 200 x 200 des sites
// (assets/images/site/README.md). Les autres sites : sites.py.
// Usage : node scripts/figurines/batiments.js [nom…]
// Un dessin est une fonction de ses pièces, les morceaux qui bougeront (cloche, yeux, corbeau…), à part du reste.
const fs = require('fs');
const path = require('path');
const images = path.join(__dirname, '..', '..', 'assets', 'images');
const K = 'stroke="#17120c" stroke-width="2.2" stroke-linejoin="round"';
const g = (b) => `<g ${K}>${b}</g>`;
const lg = (id, ...c) =>
  `<linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1">${c.map((x, i) => `<stop offset="${i / (c.length - 1)}" stop-color="${x}"/>`).join('')}</linearGradient>`;
const dessins = {};
let defs =
  lg('mur', '#fdf8ea', '#e6dabd', '#c9ba97') +
  lg('flanc', '#b9ab88', '#857757') +
  lg('toit', '#e08a4c', '#b5552c') +
  lg('toits', '#9a4526', '#642614') +
  lg('pierre', '#dcd5c6', '#a59b89', '#6f6656') +
  lg('cypres', '#6fa556', '#2c5a2c') +
  lg('boue', '#8a683e', '#553719', '#2e1c0d') +
  lg('bois', '#9a8470', '#5e4a3c', '#32261f') +
  lg('os', '#fdf7e4', '#d6c9a6', '#9a8c68') +
  '<radialGradient id="sh"><stop offset="0" stop-color="#000" stop-opacity=".5"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient><radialGradient id="rose" cx=".5" cy=".5"><stop offset="0" stop-color="#ffe9a0"/><stop offset=".45" stop-color="#e08a4c"/><stop offset="1" stop-color="#3f7fb8"/></radialGradient>';
const ombre = (rx = 90) => `<ellipse id="ombre" cx="100" cy="185" rx="${rx}" ry="9" fill="url(#sh)"/>`;
const fen = (x, y, w = 7, h = 15) =>
  `<path d="M${x - w / 2},${y} v${-(h - w * 0.8)} q0,${-w * 0.5} ${w / 2},${-w} q${w / 2},${w * 0.5} ${w / 2},${w} v${h - w * 0.8}Z" fill="#7fc0e8" stroke-width="1.6"/><path d="M${x},${y} v${-h}" stroke-width=".9"/>`;
const cypres = (x, y, h) =>
  `<path d="M${x},${y} v-6" stroke="#553419" stroke-width="3.4"/><path d="M${x},${y - h} C${x + 9},${y - h * 0.55} ${x + 8},${y - 6} ${x},${y - 4} C${x - 8},${y - 6} ${x - 9},${y - h * 0.55} ${x},${y - h}Z" fill="url(#cypres)"/>`;
const tuiles = (x0, y0, x1, y1, dx, dy) =>
  [0.33, 0.66].map((u) => `M${x0 + dx * u},${y0 + dy * u} L${x1 + dx * u},${y1 + dy * u}`).join(' ');
dessins.monastery = (p) =>
  ombre(92) +
  g(
    // cour dallée
    `<path d="M12,182 C14,162 44,154 100,154 C158,154 186,162 188,182 C186,193 14,193 12,182Z" fill="#cdbf9c"/><path d="M84,192 C86,184 92,180 92,174 L112,174 C112,180 118,184 122,192Z" fill="#e6dcc4" stroke-width="1.4"/>` +
      cypres(178, 166, 50) +
      // abside et nef, vues de trois quarts
      `<path d="M118,170 L170,154 L170,112 L118,126Z" fill="url(#flanc)"/><path d="M90,84 L122,128 L176,110 L146,70Z" fill="url(#toits)"/><path d="${tuiles(90, 84, 146, 70, 32, 44)}" stroke-width="1.1" stroke-opacity=".5" fill="none"/>` +
      fen(135, 153, 8, 19) +
      fen(155, 146.5, 8, 19) +
      `<path d="M123,169 L127,168 L127,136 L123,134Z M143,163 L147,161.700 L147,129.500 L143,127.500Z M163,156.800 L167,155.500 L167,123 L163,121Z" fill="url(#mur)" stroke-width="1.5"/>` +
      // façade
      `<path d="M60,174 L118,174 L118,124 L89,88 L60,124Z" fill="url(#mur)"/><path d="M54,126 L89,80 L124,126 L118,130 L89,92 L60,130Z" fill="url(#toit)"/>` +
      `<circle cx="89" cy="119" r="10.500" fill="url(#pierre)"/><circle cx="89" cy="119" r="7.800" fill="url(#rose)" stroke-width="1.5"/><path d="M89,111.200 V126.800 M81.200,119 H96.800 M83.500,113.500 L94.500,124.500 M94.500,113.500 L83.500,124.500" stroke-width="1"/>` +
      `<path d="M75,174 V154 C75,140 103,140 103,154 V174Z" fill="url(#pierre)"/><path d="M79,174 V155 C79,144 99,144 99,155 V174Z" fill="#6a3f20"/><path d="M89,174 V147 M79,160 H99" stroke-width="1.3"/><path d="M71,178 L75,174 H103 L107,178Z" fill="#e6e0d4" stroke-width="1.6"/><path d="M62,140 h6 M110,136 h6 M64,158 h7 M108,162 h7" stroke-width="1.3" stroke-opacity=".4"/>` +
      // clocher
      `<path d="M56,178 L66,172 L66,70 L56,76Z" fill="url(#flanc)"/><rect x="26" y="76" width="30" height="102" fill="url(#mur)"/><path d="M22,178 L26,170 H56 L60,178Z" fill="url(#pierre)"/><path d="M23,78 H57 L68,71 L68,65 L57,71 H23Z" fill="url(#pierre)"/><path d="M23,110 H56 L66,104" stroke-width="3.6" fill="none"/>` +
      `<path d="M18,72 L41,22 L62,72Z" fill="url(#toit)"/><path d="M41,22 L62,72 L72,65Z" fill="url(#toits)"/><path d="M29,60 h23 M34,48 h14" stroke-width="1.1" stroke-opacity=".5"/><path d="M41,23 V14" stroke-width="2.6"/><circle cx="41" cy="12" r="4.200" fill="#f0cf6a" stroke-width="1.8"/>` +
      `<path d="M31,106 V90 C31,79 51,79 51,90 V106Z" fill="#2b1a0c"/>`,
  ) +
  p.a +
  g(
    `<path d="M30,106 H52" stroke="#d6cbb0" stroke-width="3"/>` +
      fen(41, 138, 7, 17) +
      `<path d="M29,122 h6 M46,152 h7 M29,160 h6" stroke-width="1.3" stroke-opacity=".4"/>` +
      // jardin et muret
      cypres(16, 182, 40) +
      `<path d="M128,186 V174 H184 V182 L180,188 H128Z" fill="url(#pierre)"/><path d="M125,174 H187 V170 H125Z" fill="#e6e0d4"/><path d="M142,174 v13 M156,174 v6 M170,174 v13" stroke-width="1.2" stroke-opacity=".5"/><circle cx="137" cy="166" r="6" fill="#5f9a44"/><circle cx="151" cy="166" r="6" fill="#74b050"/>`,
  ) +
  `<circle cx="135" cy="164" r="1.700" fill="#ff9ab8"/><circle cx="139" cy="167" r="1.700" fill="#fff"/><circle cx="149" cy="167" r="1.700" fill="#ff9ab8"/><circle cx="153" cy="164" r="1.700" fill="#fff"/>`;

// Sombre Terrier : galeries sous les racines d'un arbre mort
dessins.spawning_grounds = (p) =>
  ombre(94) +
  g(
    `<path d="M10,186 C14,164 40,148 100,144 C160,148 186,164 190,186Z" fill="url(#boue)"/>` +
      `<path d="M78,188 V172 C78,150 122,150 122,172 V188Z M28,187 V178 C28,163 60,163 60,178 V187Z M140,187 V178 C140,162 174,162 174,178 V187Z" fill="#120c08"/>`,
  ) +
  p.a +
  g(
    `<path d="M70,128 C62,146 64,166 50,188 L66,188 C76,172 78,158 86,150 C92,146 106,146 112,150 C120,158 124,172 132,188 L148,188 C136,166 138,146 128,128 C122,108 124,92 128,78 C134,66 148,60 158,42 C150,50 138,54 130,60 C130,48 138,38 136,20 C130,36 120,44 116,58 C110,44 112,30 100,12 C102,32 96,44 98,60 C88,54 80,44 64,40 C52,38 46,30 40,24 C42,38 52,46 62,50 C74,56 80,66 80,82 C80,100 76,116 70,128Z" fill="url(#bois)"/>` +
      `<path d="M72,134 C56,142 40,150 24,162 C14,168 10,176 6,188 L20,188 C26,176 40,166 54,160 C64,156 70,150 78,148Z M126,132 C144,140 160,148 174,160 C184,168 190,178 194,188 L180,188 C174,176 160,166 146,160 C136,156 130,152 122,148Z" fill="url(#bois)"/>` +
      `<path d="M90,142 C86,122 92,104 90,86 M104,140 C108,118 102,100 108,80 M116,128 C112,116 116,104 114,96 M44,156 C54,150 62,148 68,142 M156,156 C146,150 138,146 132,142" stroke-width="1.6" stroke-opacity=".55" fill="none" stroke-linecap="round"/>` +
      `<path d="M92,112 C92,98 110,98 110,112 C110,122 92,122 92,112Z" fill="#120c08"/>`,
  ) +
  p.b +
  g(
    `<path d="M60,50 C66,66 72,70 80,74 M64,50 C66,60 70,62 78,64" stroke="#e8e4dc" stroke-width="1" stroke-opacity=".7" fill="none"/><path d="M30,190 l6,-6 l4,6Z M160,191 l5,-7 l6,7Z" fill="url(#os)" stroke-width="1.5"/><path d="M84,191 C84,181 100,181 100,191Z" fill="url(#os)" stroke-width="1.6"/>`,
  ) +
  `<circle cx="89" cy="188" r="1.800" fill="#17120c"/><circle cx="95" cy="188" r="1.800" fill="#17120c"/>`;

// Village autour de sa place ; maison : façade à pignon en (x, y), côté fuyant vers la droite (s = -1 : vers la gauche)
const maison = (x, y, w, h, rh, dx, dy, toit, s = 1, extra = '') => {
  const X = (v) => (s > 0 ? x + v : x - v),
    P = (a, b) => `${+X(a).toFixed(1)},${+b.toFixed(1)}`,
    px = w / 2,
    py = y - h - rh,
    [t, tc, mur] = toit;
  return (
    `<path d="M${P(w, y)} L${P(w + dx, y - dy)} L${P(w + dx, y - dy - h)} L${P(w, y - h)}Z" fill="${s > 0 ? 'url(#flanc)' : '#e9dcbb'}"/><path d="M${P(0, y)} L${P(w, y)} L${P(w, y - h)} L${P(px, py)} L${P(0, y - h)}Z" fill="${mur || 'url(#mur)'}"/>` +
    `<path d="M${P(px, py - 4)} L${P(w + 4, y - h + 3)} L${P(w + dx + 4, y - dy - h + 3)} L${P(px + dx, py - dy - 4)}Z" fill="url(#${s > 0 ? tc : t})"/><path d="M${P(-4, y - h + 3)} L${P(px, py - 4)} L${P(w + 4, y - h + 3)} L${P(w, y - h + 5)} L${P(px, py + 2)} L${P(0, y - h + 5)}Z" fill="url(#${s > 0 ? t : tc})"/>` +
    `<path d="M${P(1, y - h + 1)} L${P(w - 1, y - h + 1)} M${P(w * 0.22, y - h)} V${y} M${P(w * 0.78, y - h)} V${y}" stroke="#6a4426" stroke-width="1.8" fill="none"/>` +
    `<path d="M${P(w * 0.36, y)} V${y - h * 0.62} Q${P(px, y - h * 0.85)} ${P(w * 0.64, y - h * 0.62)} V${y}Z" fill="#553419" stroke-width="1.6"/><rect x="${(X(px) - 2.8).toFixed(1)}" y="${(y - h - rh * 0.5).toFixed(1)}" width="5.600" height="5.600" fill="#ffd94a" stroke-width="1.4"/><path d="M${P(w + dx * 0.32, y - dy * 0.32 - h * 0.3)} L${P(w + dx * 0.72, y - dy * 0.72 - h * 0.3)} L${P(w + dx * 0.72, y - dy * 0.72 - h * 0.75)} L${P(w + dx * 0.32, y - dy * 0.32 - h * 0.75)}Z" fill="#ffd94a" stroke-width="1.4"/>` +
    extra
  );
};
const TUILE = ['toit', 'toits'],
  CHAUME = ['chaume', 'chaumes'],
  ARD = ['ardoise', 'ardoises'];
defs +=
  lg('chaume', '#ecca74', '#b88c3c') +
  lg('chaumes', '#ab7f34', '#6c4e1e') +
  lg('ardoise', '#8fa3b8', '#566a80') +
  lg('ardoises', '#5c7086', '#34434f') +
  lg('suie', '#8f877a', '#5c544a', '#3a332c') +
  lg('suies', '#5a5147', '#2a241e');
const chem = (x, y, h) =>
  `<path d="M${x},${y} V${y - h} H${x + 9} V${y + 3}Z" fill="url(#pierre)" stroke-width="1.8"/><path d="M${x - 2},${y - h} h13" stroke-width="3.400"/>`;
const pave = (x, y) =>
  `<ellipse cx="${x}" cy="${y}" rx="5" ry="1.800" fill="#d9ccab" stroke="#9c8a62" stroke-width="1"/>`;
dessins.village = (p) =>
  ombre(94) +
  g(
    `<path d="M6,176 C6,148 50,136 100,136 C150,136 194,148 194,176 C194,194 150,197 100,197 C50,197 6,194 6,176Z" fill="#b59a62"/>` +
      maison(40, 150, 28, 20, 18, 16, 9, CHAUME) +
      chem(74, 122, 15) +
      maison(132, 150, 28, 20, 18, 16, 9, TUILE) +
      chem(150, 122, 15) +
      maison(82, 146, 32, 25, 22, 17, 9, ARD),
  ) +
  p.a +
  g(
    `<path d="M44,176 C44,160 70,152 100,152 C130,152 156,160 156,176 C156,190 130,194 100,194 C70,194 44,190 44,176Z" fill="#c9b88e" stroke-width="1.6"/>`,
  ) +
  [
    [62, 168],
    [78, 160],
    [100, 157],
    [122, 160],
    [138, 168],
    [70, 180],
    [56, 176],
    [130, 180],
    [144, 176],
    [84, 188],
    [100, 191],
    [116, 188],
  ]
    .map((p) => pave(...p))
    .join('') +
  g(
    maison(8, 182, 28, 22, 19, 15, 8, TUILE) +
      maison(192, 182, 28, 22, 19, 15, 8, CHAUME, -1) +
      // le puits, au milieu de la place
      `<ellipse cx="100" cy="184" rx="19" ry="5" fill="#000" opacity=".25" stroke="none"/><path d="M84,170 V182 C84,189 116,189 116,182 V170Z" fill="url(#pierre)"/><path d="M84,177 C90,181 110,181 116,177 M92,174 v6 M108,174 v6 M100,181 v5 M88,180 v5 M112,180 v5" stroke-width="1.2" stroke-opacity=".55" fill="none"/><ellipse cx="100" cy="170" rx="16" ry="5" fill="#dcd5c6"/><ellipse cx="100" cy="170.500" rx="11.500" ry="3.200" fill="#24506a"/>` +
      `<path d="M87,169 V146 M113,169 V146" stroke="#17120c" stroke-width="5.400"/><path d="M87,169 V146 M113,169 V146" stroke="#8a5a34" stroke-width="2.600"/><path d="M87,154 H113" stroke-width="3.400"/><path d="M100,154 V161" stroke-width="1.400"/><path d="M96,161 h8 l-1.200,7 h-5.600Z" fill="#8a5a34" stroke-width="1.600"/><path d="M80,149 L100,134 L120,149Z" fill="url(#toit)"/><path d="M87,144.500 h26 M93,139.500 h14" stroke-width="1" stroke-opacity=".5"/>` +
      // tonneau, caisse et buissons
      `<path d="M54,190 v-9 q5,-3 10,0 v9 q-5,3 -10,0Z" fill="#8a5a34" stroke-width="1.800"/><path d="M54,184 q5,2.500 10,0" stroke-width="1.300" fill="none"/><path d="M137,191 v-8 h11 v8Z M137,183 l3,-3 h11 l-3,3Z M148,191 l3,-3 v-8" fill="#a8794a" stroke-width="1.600"/><circle cx="140.500" cy="181" r="2.200" fill="#d8452e" stroke-width="1"/><circle cx="145" cy="180.500" r="2.200" fill="#e8b03a" stroke-width="1"/>`,
  );

// Monastère incendié : toit effondré, clocher sans flèche, cloche tombée dans la cour
const trou2 = (x, y, w = 8, h = 19) =>
  `<path d="M${x - w / 2},${y} v${-(h - w * 0.8)} q0,${-w * 0.5} ${w / 2},${-w} q${w / 2},${w * 0.5} ${w / 2},${w} v${h - w * 0.8}Z" fill="#17120c" stroke-width="1.6"/><path d="M${x - w / 2 - 1},${y - h} q${w / 2 + 1},-15 ${w * 0.7},-20 q${w * 0.5},10 ${w * 0.5},20Z" fill="#17120c" stroke="none" opacity=".4"/>`;
const mort = (x, y, h) =>
  `<path d="M${x},${y} V${y - h} M${x},${y - h * 0.35} l-6,-9 M${x},${y - h * 0.55} l6,-9 M${x},${y - h * 0.75} l-4,-7" stroke="#2a211a" stroke-width="3" stroke-linecap="round" fill="none"/>`;
dessins.monastery_burned = (p) =>
  ombre(92) +
  g(
    `<path d="M12,182 C14,162 44,154 100,154 C158,154 186,162 188,182 C186,193 14,193 12,182Z" fill="#8f836a"/><path d="M30,184 C50,176 70,184 92,186 C120,182 150,188 172,180 C160,192 40,193 30,184Z" fill="#3f382f" stroke="none" opacity=".55"/>` +
      mort(178, 166, 44) +
      // intérieur, puis murs éventrés
      `<path d="M90,122 L146,104 L170,112 L170,140 L118,160 L90,150Z" fill="#241c16"/>`,
  ) +
  p.b +
  g(
    `<path d="M100,126 L146,92 M112,130 L160,98 M126,126 L112,92 M146,119 L134,84" stroke="#17120c" stroke-width="6" stroke-linecap="round"/><path d="M100,126 L146,92 M112,130 L160,98 M126,126 L112,92 M146,119 L134,84" stroke="#4a382a" stroke-width="2.800" stroke-linecap="round"/>` +
      `<path d="M118,170 L170,154 L170,124 L164,119 L158,128 L150,121 L144,131 L136,126 L130,137 L118,130Z" fill="url(#suies)"/>` +
      trou2(135, 153) +
      trou2(155, 146.5) +
      `<path d="M143,163 L147,161.700 L147,134 L143,136Z M163,156.800 L167,155.500 L167,128 L163,130Z" fill="url(#suie)" stroke-width="1.500"/>` +
      `<path d="M60,174 L118,174 L118,130 L112,122 L107,126 L100,106 L94,110 L89,98 L82,104 L78,118 L70,114 L60,128Z" fill="url(#suie)"/><path d="M79,119 a10.500,10.500 0 1 0 20,0 l-5,3 l-4,-5 l-5,4Z" fill="#17120c"/>` +
      `<path d="M75,174 V154 C75,140 103,140 103,154 V174Z" fill="#6f6656"/><path d="M79,174 V155 C79,144 99,144 99,155 V174Z" fill="#17120c"/><path d="M79,160 L92,174 M80,151 L99,168" stroke="#4a382a" stroke-width="3"/><path d="M68,140 q3,-14 8,-18 M104,138 q4,-10 2,-18 M64,160 h6 M108,162 h6" stroke="#17120c" stroke-width="3" stroke-opacity=".35" fill="none" stroke-linecap="round"/>` +
      // clocher décapité
      `<path d="M56,178 L66,172 L66,84 L61,78 L56,86Z" fill="url(#suies)"/><path d="M26,178 V80 L31,68 L37,76 L43,62 L49,74 L56,70 V178Z" fill="url(#suie)"/><path d="M31,106 V90 C31,79 51,79 51,90 V106Z" fill="#17120c"/><path d="M22,178 L26,170 H56 L60,178Z" fill="#6f6656"/><path d="M23,110 H56 L66,104" stroke-width="3.400" fill="none"/>` +
      trou2(41, 138, 7, 17) +
      `<path d="M32,80 q4,-10 3,-16 M48,122 h7 M29,154 h6" stroke-width="1.500" stroke-opacity=".5" fill="none"/>` +
      mort(16, 182, 34) +
      // gravats, poutre et cloche
      `<path d="M116,188 L122,177 L131,181 L138,174 L148,180 L158,176 L168,183 L176,181 L182,188Z" fill="url(#suie)"/><path d="M128,186 L170,172" stroke="#17120c" stroke-width="6.400" stroke-linecap="round"/><path d="M128,186 L170,172" stroke="#4a382a" stroke-width="3" stroke-linecap="round"/>` +
      `<g transform="rotate(64 66 184)"><path d="M56,191 C60,186 59,174 66,174 C73,174 72,186 76,191Z" fill="#a8853c"/><path d="M58,188 h16" stroke-width="1.200" fill="none"/></g>`,
  ) +
  p.a;

// Ruines : un temple effondré
defs +=
  lg('marbre', '#f6efdc', '#cfc3a6', '#8f8468') +
  lg('marbres', '#9c9076', '#5f563f') +
  lg('mousse', '#a3c667', '#4c7a30') +
  '<linearGradient id="fut" x1="0" x2="1"><stop offset="0" stop-color="#f6efdc"/><stop offset=".45" stop-color="#d6cbb0"/><stop offset="1" stop-color="#857a5e"/></linearGradient>';
// colonne : pied en (x, y), hauteur, entière (chapiteau) ou cassée
const col = (x, y, h, ent, w = 7) =>
  `<path d="M${x - w},${y} V${ent ? y - h : y - h + 5} ${ent ? '' : `L${x - w * 0.4},${y - h - 3} L${x + w * 0.1},${y - h + 4} L${x + w * 0.55},${y - h - 1}`} L${x + w},${ent ? y - h : y - h + 7} V${y}Z" fill="url(#fut)"/><path d="M${x - w * 0.4},${y - 3} V${y - h + 8} M${x + w * 0.3},${y - 3} V${y - h + 8}" stroke-width="1.200" stroke-opacity=".45"/><path d="M${x - w - 3},${y + 1} v-5 h${2 * w + 6} v5Z" fill="url(#marbre)" stroke-width="1.800"/>` +
  (ent
    ? `<path d="M${x - w - 4},${y - h - 6} h${2 * w + 8} l-3.500,7 h${-(2 * w + 1)}Z" fill="url(#marbre)" stroke-width="1.800"/>`
    : '');
const lierre = (pts, r = 4) =>
  pts
    .map(
      ([x, y], i) =>
        `<path d="M${x},${y - r} q${r * 1.3},0 ${r},${r} q-${r * 0.3},${r} -${r},${r * 1.1} q-${r * 1.2},-${r * 0.2} -${r},-${r} q0,-${r} ${r},-${r * 1.1}Z" fill="${i % 2 ? '#6f9c45' : '#4f7d34'}" stroke-width="1.100"/>`,
    )
    .join('');
const herbes = (x, y) =>
  `<path d="M${x - 5},${y} q-1,-6 -4,-9 q5,2 6,7 q0,-7 2,-11 q2,5 1,11 q2,-5 6,-7 q-3,4 -4,9Z" fill="#7fa04a" stroke-width="1.100"/>`;
dessins.ruins = (p) =>
  ombre(94) +
  g(
    // degrés
    `<path d="M8,188 L18,178 H172 L192,188Z" fill="url(#marbres)"/><path d="M8,188 V194 H192 V188Z" fill="url(#marbre)"/><path d="M20,178 V184 H178 V178Z" fill="url(#marbre)"/><path d="M20,178 L34,164 H166 L178,178Z" fill="#ddd2b6"/><path d="M44,178 L54,164 M76,178 L82,164 M108,178 V164 M140,178 L134,164 M50,188 v6 M96,188 v6 M140,188 v6" stroke-width="1.200" stroke-opacity=".45"/>` +
      // rang du fond et mur de la cella
      `<path d="M66,166 V112 L74,104 L82,110 L92,98 L100,108 L110,104 L116,118 L124,122 V166Z" fill="url(#marbres)"/><path d="M68,124 h24 M100,120 h18 M70,138 h20 M98,136 h24 M72,152 h16 M102,152 h20 M82,112 v12 M108,120 v16 M78,138 v14" stroke-width="1.200" stroke-opacity=".5"/><path d="M84,166 V142 C84,128 106,128 106,142 V166Z" fill="#241f18"/>` +
      col(150, 168, 38, false, 6) +
      col(128, 168, 60, false, 6) +
      // rang de devant : deux colonnes portent encore un morceau de fronton
      col(36, 178, 82, true) +
      col(70, 178, 82, true) +
      col(104, 178, 46, false) +
      col(162, 178, 26, false) +
      `<path d="M22,91 V80 H84 L90,86 L84,91Z" fill="url(#marbre)"/><path d="M84,80 L98,71 L102,78 L90,86Z" fill="url(#marbres)"/><path d="M18,80 L56,52 L64,58 L68,55 L78,66 L74,72 L84,80Z" fill="url(#marbre)"/><path d="M30,77 L55,59 L62,65 L66,77Z" fill="url(#marbres)" stroke-width="1.600"/><circle cx="52" cy="70" r="4.500" fill="#e9dfc6" stroke-width="1.400"/><path d="M34,85.500 h42" stroke-width="1.200" stroke-opacity=".5"/>` +
      // tambours tombés
      `<path d="M118,190 C113,186 114,174 120,172 L146,176 C152,179 151,190 145,194Z" fill="url(#fut)"/><ellipse cx="120" cy="181" rx="6" ry="9.500" fill="#e9dfc6" transform="rotate(-8 120 181)"/><path d="M128,175 l-1,16 M138,176 l-1,16" stroke-width="1.200" stroke-opacity=".45"/><path d="M168,194 l4,-11 l11,-2 l7,8 l-3,6Z" fill="url(#marbre)"/><path d="M12,194 l3,-8 l9,1 l3,8Z" fill="url(#marbre)"/>` +
      lierre([
        [76, 100],
        [72, 108],
        [77, 116],
        [71, 124],
        [75, 133],
        [80, 92],
        [88, 90],
        [156, 156],
        [164, 160],
        [158, 167],
        [114, 138],
        [109, 146],
        [24, 84],
        [28, 92],
      ]) +
      herbes(96, 192) +
      herbes(56, 193) +
      herbes(160, 193),
  ) +
  p.a;

// ---- pièces au repos, telles que l'image entière du site les montre ----
const oeil = (x, y, r, c) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/>`;
const yeux = (x, y, e, r, c = '#ffd94a') => oeil(x - e, y, r, c) + oeil(x + e, y, r, c);
const halo = (x, y, r, c, o) =>
  oeil(x, y, r / 2, c).replace('/>', ` opacity="${(o * 0.5).toFixed(2)}"/>`) +
  oeil(x, y, r, c).replace('/>', ` opacity="${(o * 0.28).toFixed(2)}"/>`);
const bouffees = (l, c) => l.map(([x, y, r, o]) => oeil(x, y, r, c).replace('/>', ` opacity="${o}"/>`)).join('');
defs += lg('bell', '#f6dc8c', '#8a6524');
const PIECES = {
  monastery: {
    a: `<g stroke="#17120c" stroke-width="1.6" stroke-linejoin="round"><path d="M41,84 V90"/><path d="M33,103 C36,99 35,89 41,89 C47,89 46,99 49,103Z" fill="url(#bell)"/><circle cx="41" cy="104.5" r="2" fill="#8a6524"/></g>`,
  },
  spawning_grounds: {
    a: yeux(100, 172, 7, 3.4) + yeux(44, 179, 4, 2.2, '#ff8a3a') + yeux(157, 178, 4.5, 2.3, '#ff8a3a'),
    b: yeux(101, 110, 3.6, 2, '#c8ff6a'),
  },
  village: {
    a: bouffees(
      [
        [79, 100, 3.4, 0.5],
        [83, 88, 5, 0.36],
        [86, 75, 6.6, 0.2],
        [155, 101, 3.2, 0.5],
        [158, 90, 4.8, 0.38],
        [163, 77, 6.4, 0.2],
      ],
      '#fff',
    ),
  },
  monastery_burned: {
    a:
      bouffees(
        [
          [139, 102, 5, 0.36],
          [146, 84, 8, 0.24],
          [152, 68, 11, 0.12],
          [47, 62, 5, 0.34],
          [54, 46, 8, 0.2],
          [96, 95, 5, 0.3],
          [101, 79, 8, 0.18],
        ],
        '#3a342e',
      ) +
      [
        [126, 183],
        [147, 184],
        [163, 181],
        [89, 172],
      ]
        .map(([x, y]) => halo(x, y, 5, '#ff7a2a', 0.8) + oeil(x, y, 1.6, '#ffb347'))
        .join(''),
    b: [
      [108, 138],
      [124, 128],
      [142, 122],
      [156, 128],
    ]
      .map(([x, y]) => halo(x, y, 12.5, '#ff6a1a', 0.75))
      .join(''),
  },
  ruins: {
    a: `<g transform="translate(57 47)"><g stroke="#17120c" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"><path d="M-13,-3 L-5,-8 L-4,-3Z" fill="#2c2f3c"/><path d="M-7,-3 C-7,-12 6,-14 7,-6 C7,0 -4,2 -7,-3Z" fill="#3c4052"/><path d="M-3,1 V4 M2,1 V4" fill="none"/><path d="M-5,-6 C0,-9 3,-7 4,-5 C1,-2 -3,-2 -5,-6Z" fill="#50556c"/><circle cx="7" cy="-11" r="4.4" fill="#3c4052"/><path d="M11,-12 L17,-10 L11,-9Z" fill="#e0b040"/></g><circle cx="8.3" cy="-12" r="1.1" fill="#fff"/></g>`,
  },
};
// Seuls les dégradés que le dessin emploie vont dans son fichier.
const svg = (corps) => {
  const utiles = defs
    .match(/<(linear|radial)Gradient[\s\S]*?<\/\1Gradient>/g)
    .filter((d) => corps.includes(`url(#${d.match(/id="(\w+)"/)[1]})`));
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">\n<defs>\n${utiles.join('\n')}\n</defs>\n${corps.replace(/></g, '>\n<')}\n</svg>\n`;
};
// pieces.js y reprend les mêmes dessins, sans leurs pièces.
module.exports = { dessins, PIECES, svg };
const seuls = process.argv.slice(2);
for (const [nom, dessin] of Object.entries(require.main === module ? dessins : {})) {
  if (seuls.length && !seuls.includes(nom)) continue;
  fs.writeFileSync(path.join(images, 'site', `${nom}.svg`), svg(dessin(PIECES[nom])));
}
if (require.main === module) console.log('ok', Object.keys(dessins).length);
