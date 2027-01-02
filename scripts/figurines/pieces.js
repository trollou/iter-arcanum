// Pièces des cases animées (spec #531) : fonds des sites sans leurs parties mobiles, pièces des sites, des
// créatures et du brouillard. Le viewBox d'une pièce est sa place dans le repère de sa scène : il doit rester
// celui du `Sprite` de même nom (crates/arcanum-ui/src/board/), ce qu'un test vérifie.
// Usage : node scripts/figurines/pieces.js, après batiments.js et sites.py dont il reprend les dessins.
const fs = require('fs');
const path = require('path');
const { dessins, svg } = require('./batiments.js');
const images = path.join(__dirname, '..', '..', 'assets', 'images');
const lire = (rel) => fs.readFileSync(path.join(images, `${rel}.svg`), 'utf8');
let compte = 0;
const ecrire = (rel, texte) => {
  const fichier = path.join(images, `${rel}.svg`);
  fs.mkdirSync(path.dirname(fichier), { recursive: true });
  fs.writeFileSync(fichier, texte);
  compte += 1;
};
const INK = '#17120c';
const trait = (w, corps) =>
  `<g stroke="${INK}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round">${corps}</g>`;
const piece = (rel, [x, y, w, h], corps, defs = '') =>
  ecrire(
    rel,
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x} ${y} ${w} ${h}" width="${w}" height="${h}">\n${defs ? `<defs>${defs}</defs>\n` : ''}${corps}\n</svg>\n`,
  );

// ---- fonds : l'image du site, moins ce qui bouge ----
const sans = (texte, morceaux) =>
  morceaux.reduce((reste, morceau) => {
    const suite = reste.replace(morceau, '');
    if (suite === reste) throw Error(`introuvable : ${morceau}`);
    return suite;
  }, texte);
const ligne = (debut) => new RegExp(`\\n *${debut.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}[^\\n]*`);
const fond = (site, ...morceaux) => ecrire(`site-anime/${site}/fond`, sans(lire(`site/${site}`), morceaux));
const SPIRALE = '<path d="M100,112 C112,112';
fond('portal', ligne(SPIRALE));
fond('keep', ligne('<path d="M110,33 L130'));
fond('monster_den', ligne('<path d="M82,158'));
fond('mage_tower', /\n *<g id="eclat"[\s\S]*?<\/g>/);
fond('dungeon', ligne('<circle cx="92" cy="152"'), ...[50, 150].flatMap((x) => [ligne(`<path d="M${x - 6},146`), ligne(`<path d="M${x - 2},144`)]));
fond('tomb', ligne('<circle cx="100" cy="106"'), ligne('<path d="M36,146'));
// La clairière se coupe en deux : l'onde de la source passe sous les plantes.
const PLANTES = /\n *<g id="plantes"[\s\S]*?<\/g>/;
fond('magical_glade', PLANTES, /\n *<g id="lucioles"[\s\S]*?<\/g>/);
const clairiere = lire('site/magical_glade');
ecrire('site-anime/magical_glade/devant', sans(clairiere, [/\n *<ellipse id="ombre"[^\n]*/, ...['lueur', 'pierre', 'source', 'lucioles'].map((id) => new RegExp(`\\n *<g id="${id}"[\\s\\S]*?</g>`))]));
const FANION = / *<path d="M[\d.]+,[\d.]+ L[\d.]+,[\d.]+ L[\d.]+,[\d.]+ L[\d.]+,[\d.]+ L[\d.]+,[\d.]+ Z" fill="#[0-9a-f]{6}"\/>\n/;
for (const couleur of ['blue', 'green', 'red', 'white'])
  for (const site of [`city_${couleur}`, `megapolis_left_${couleur}`, `megapolis_right_${couleur}`]) fond(site, FANION, FANION);
const vide = { a: '', b: '' };
for (const site of ['village', 'spawning_grounds', 'monastery', 'ruins']) ecrire(`site-anime/${site}/fond`, svg(dessins[site](vide)));
// Les braises du monastère incendié luisent derrière ses murs : un fond, puis un devant.
const [derriere, devant] = dessins.monastery_burned({ a: '', b: '|' }).split('|');
ecrire('site-anime/monastery_burned/fond', svg(derriere));
ecrire('site-anime/monastery_burned/devant', svg(devant));

// ---- pièces communes, blanches : le code les teinte ----
piece('site-anime/common/disc', [-11, -11, 22, 22], '<circle r="10" fill="#fff"/>');
piece('site-anime/common/halo', [-21, -21, 42, 42], '<circle r="10" fill="#fff" opacity=".5"/><circle r="20" fill="#fff" opacity=".28"/>');
piece('site-anime/common/ring', [-26, -9, 52, 18], '<ellipse rx="24" ry="7" fill="none" stroke="#fff" stroke-width="1.8"/>');
piece('site-anime/common/lip', [-28, -4, 56, 14], '<path d="M-24,0 q12,8 24,6 t24,-6" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round"/>');

// ---- pièces des sites ----
const trace = (rel, debut) => lire(rel).split('\n').find((l) => l.includes(debut)).trim();
piece('site-anime/portal/spiral', [59, 79, 80, 80], trace('site/portal', SPIRALE));
piece('site-anime/monster_den/eyes', [80, 156, 40, 10], '<path d="M82,158 L90,160 L82,164 Z M118,158 L110,160 L118,164 Z" fill="#ffd94a"/>');
const ETOFFE = (c) => trait(2.2, `<path d="M0,0 L24,0 L16.3,7 L24,14 L0,14Z" fill="${c}"/>`);
for (const [nom, c] of Object.entries({ grey: '#5f6b78', blue: '#2f5fae', green: '#2f8a44', red: '#b8322e', white: '#c9d2db' }))
  piece(`site-anime/flag/${nom}`, [-2, -2, 28, 18], ETOFFE(c));
piece(
  'site-anime/mage_tower/orb',
  [84, -10, 32, 32],
  '<circle cx="100" cy="6" r="16" fill="url(#orb)"/>',
  '<radialGradient id="orb"><stop offset="0" stop-color="#fff"/><stop offset=".35" stop-color="#ffe37a"/><stop offset="1" stop-color="#ffe37a" stop-opacity="0"/></radialGradient>',
);
piece('site-anime/mage_tower/spark', [-5, -8, 10, 16], trait(1.2, '<path d="M-3,0 l3,-6 l3,6 l-3,6Z" fill="#ffe37a"/>'));
piece(
  'site-anime/dungeon/flame',
  [-10, -29, 20, 31],
  trait(2.2, '<path d="M-6,0 C-8,-12 -2,-18 0,-26 C4,-16 8,-12 6,0Z" fill="#ff9a2a"/>') + '<path d="M-2,-2 C-3,-8 0,-12 0,-16 C2,-10 3,-6 2,-2Z" fill="#ffe37a"/>',
);
const gemme = (c) => trait(1.6, `<circle cx="100" cy="106" r="6" fill="${c}"/>`);
piece('site-anime/tomb/gem', [92, 98, 16, 16], gemme('#8be8a0'));
piece('site-anime/tomb/gem-lit', [92, 98, 16, 16], gemme('#b6ffc6'));
piece('site-anime/tomb/wisp', [-4, -8, 8, 14], '<path d="M-3,2 Q0,-13 3,2 Q0,5 -3,2Z" fill="#c9ffd6"/>');
piece(
  'site-anime/monastery/bell',
  [31, 82, 20, 26],
  trait(1.6, '<path d="M41,84 V90"/><path d="M33,103 C36,99 35,89 41,89 C47,89 46,99 49,103Z" fill="url(#bell)"/><circle cx="41" cy="104.5" r="2" fill="#8a6524"/>'),
  '<linearGradient id="bell" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6dc8c"/><stop offset="1" stop-color="#8a6524"/></linearGradient>',
);
piece('site-anime/monastery/sill', [28, 103, 26, 6], '<path d="M30,106 H52" stroke="#d6cbb0" stroke-width="3"/>');
piece('site-anime/mine/glint', [-12, -12, 24, 24], '<path d="M0,-11 L1.6,-1.6 L11,0 L1.6,1.6 L0,11 L-1.6,1.6 L-11,0 L-1.6,-1.6Z" fill="#fff"/>');
piece(
  'site-anime/ruins/crow',
  [-15, -17, 34, 23],
  trait(
    1.6,
    '<path d="M-13,-3 L-5,-8 L-4,-3Z" fill="#2c2f3c"/><path d="M-7,-3 C-7,-12 6,-14 7,-6 C7,0 -4,2 -7,-3Z" fill="#3c4052"/><path d="M-3,1 V4 M2,1 V4" fill="none"/><circle cx="7" cy="-11" r="4.4" fill="#3c4052"/><path d="M11,-12 L17,-10 L11,-9Z" fill="#e0b040"/>',
  ) + '<circle cx="8.3" cy="-12" r="1.1" fill="#fff"/>',
);
const aile = (w) => trait(1.6, `<path d="M-5,-6 C0,${-9 - 15 * w} 3,${-7 - 13 * w} 4,-5 C1,-2 -3,-2 -5,-6Z" fill="#50556c"/>`);
piece('site-anime/ruins/wing-folded', [-7, -10, 13, 9], aile(0));
piece('site-anime/ruins/wing', [-7, -21, 13, 20], aile(1));

// ---- drapeau d'un héros : la hampe, la même pour tous, et l'étoffe ----
const drapeau = lire('flag/arythea');
piece('site-anime/hero-flag/pole', [0, 0, 100, 100], drapeau.split('\n').slice(1, 5).join('\n'));
for (const heros of ['arythea', 'goldyx', 'norowas', 'tovak'])
  piece(`site-anime/hero-flag/${heros}`, [24, 6, 70, 54], lire(`flag/${heros}`).split('\n').slice(5, -2).join('\n'));

// ---- créatures, autour de leur point de pose ----
const C = (rel, cadre, corps) => piece(`critter/${rel}`, cadre, corps);
const K = (corps) => trait(2.2, corps);
C('bird/body', [-27, -17, 58, 28], K('<path d="M-24,-5 L-9,-4 L-10,3 L-22,4Z" fill="#7a3a24"/><path d="M-12,0 C-10,-11 8,-12 13,-4 C14,7 -6,10 -12,0Z" fill="#e2572f"/><circle cx="13" cy="-7" r="7" fill="#e2572f"/><path d="M19,-9 L28,-6 L19,-4Z" fill="#ffd94a"/>') + `<circle cx="15" cy="-8.5" r="1.8" fill="${INK}"/>`);
C('bird/wing', [-10, -25, 20, 28], K('<path d="M-7,-3 C-8,-27 2,-29 7,-3 C3,2 -4,2 -7,-3Z" fill="#ffb07a"/>'));
const queue = 'M4,-8 C26,-10 34,-34 16,-46';
C('scorpion/tail', [-4, -55, 42, 54], K(`<path d="${queue}" fill="none" stroke-width="11"/><path d="${queue}" fill="none" stroke="#a8482a" stroke-width="7"/><path d="M16,-51 l-15,3 l13,8Z" fill="#ffd94a"/>`));
C('scorpion/body', [-30, -21, 60, 40], K('<path d="M-20,16 C-22,-24 18,-26 20,16Z" fill="#c8603a"/><path d="M-10,-8 L-26,-16 M8,-8 L26,-16" stroke-width="6"/>') + '<circle cx="-6" cy="-10" r="3" fill="#fff"/><circle cx="3" cy="-10" r="3" fill="#fff"/>');
C('scorpion/claw-upper', [-6, -14, 22, 18], K('<path d="M-4,2 C-4,-10 8,-14 14,-8 L4,-2Z" fill="#c8603a"/>'));
C('scorpion/claw-lower', [-6, -4, 22, 13], K('<path d="M-4,0 C0,8 10,8 14,2 L4,-2Z" fill="#a8482a"/>'));
C('scorpion/pupils', [-9, -13, 15, 6], `<circle cx="-6" cy="-10" r="1.5" fill="${INK}"/><circle cx="3" cy="-10" r="1.5" fill="${INK}"/>`);
const tige = 'M-5,6 C-10,-10 8,-16 0,-30';
C('swamp-eye/stalk', [-15, -38, 30, 52], K(`<path d="${tige}" fill="none" stroke-width="13"/><path d="${tige}" fill="none" stroke="#7a4f9a" stroke-width="8.6"/>`));
C('swamp-eye/ball', [-18, -57, 36, 38], K('<circle cy="-38" r="15" fill="#f2f5d0"/><path d="M-14,-42 C-10,-58 10,-58 14,-42 Q0,-50 -14,-42Z" fill="#7a4f9a"/>'));
C('swamp-eye/ball-closed', [-18, -57, 36, 38], K('<circle cy="-38" r="15" fill="#7a4f9a"/><path d="M-13,-38 q13,7 26,0" fill="none"/>'));
C('swamp-eye/iris', [-8, -47, 16, 20], trait(1.4, '<ellipse cy="-37" rx="6" ry="8" fill="#b8e04a"/>') + `<ellipse cy="-37" rx="1.8" ry="6.5" fill="${INK}"/>`);
C('swamp-eye/bubble', [-6, -6, 12, 12], '<circle r="5" fill="#b6d4c8" fill-opacity=".5" stroke="#d8ece2" stroke-width="1.2"/>');
C('butterfly/wing', [-1, -17, 26, 30], trait(1.8, '<path d="M1,-1 C6,-18 24,-17 19,-3 C22,10 8,13 1,2Z" fill="#fff"/>'));
C('butterfly/body', [-3, -11, 6, 22], trait(4, '<path d="M0,-8 V8"/>'));
C('rabbit/body', [-25, -38, 50, 46], K('<path d="M8,-19 C4,-38 12,-40 14,-20Z M13,-19 C14,-38 22,-36 18,-18Z" fill="#c9b49a"/><path d="M-18,4 C-20,-16 2,-18 10,-8 L10,6 L-16,6Z" fill="#b89e80"/><circle cx="12" cy="-12" r="8.5" fill="#c9b49a"/><circle cx="-18" cy="-2" r="5" fill="#fff"/>') + `<circle cx="15" cy="-14" r="1.9" fill="${INK}"/>`);
C('eagle/wing-far', [-32, -34, 30, 38], K('<path d="M-4,-1 C-8,-30.3 -20,-34.1 -30,-30.3 C-16,-10 -12,-4 -8,2Z" fill="#6a4626"/>'));
C('eagle/body', [-26, -9, 45, 21], K('<path d="M-24,2 L-8,-3 L-8,4 L-22,10Z" fill="#f2efe6"/><path d="M-12,0 C-6,-8 10,-8 16,-2 C10,7 -6,8 -12,0Z" fill="#8a5a34"/>'));
C('eagle/wing-near', [0, -35, 36, 41], K('<path d="M6,0 C4,-24.1 18,-34.6 34,-32.8 C24,-12 16,-2 2,4Z" fill="#8a5a34"/>'));
C('eagle/head', [10, -11, 24, 16], K('<circle cx="18" cy="-3" r="6.5" fill="#f2efe6"/><path d="M24,-5 L32,-1 L23,0Z" fill="#ffc53a"/>') + `<circle cx="20" cy="-4" r="1.5" fill="${INK}"/>`);
C('fish/body', [-29, -17, 50, 30], K('<path d="M-14,0 L-27,-9 L-23,0 L-27,9Z" fill="#d86a3a"/><path d="M-16,0 C-8,-13 12,-11 18,0 C12,10 -8,11 -16,0Z" fill="#ff9a5a"/><path d="M-4,-9 L3,-15 L7,-8Z" fill="#d86a3a"/>') + `<circle cx="11" cy="-2" r="2" fill="${INK}"/>`);
C('tumbleweed/ball', [-20, -20, 40, 40], '<circle r="17" fill="#8a6a3a" opacity=".45"/>' + [0, 1, 2, 3, 4].map((i) => `<ellipse rx="17" ry="${+(5 + i * 2.6).toFixed(1)}" transform="rotate(${i * 36})" fill="none" stroke="${i % 2 ? '#6a4c26' : '#a88248'}" stroke-width="2.6"/>`).join(''));
C('tumbleweed/trail', [-63, -3, 36, 20], '<path d="M-30,14 q-9,-7 -18,0 M-36,4 q-12,-6 -24,0" stroke="#d8d2bc" stroke-width="3" fill="none" stroke-linecap="round"/>');

// ---- brouillard : les morceaux de figure/fog.svg, gris, teintés par le code ----
const fog = lire('figure/fog');
const degrade = (id) => fog.match(new RegExp(`<(linear|radial)Gradient id="${id}"[\\s\\S]*?</\\1Gradient>`))[0];
piece('figure-fog/shadow', [12, 140, 96, 20], fog.match(/<ellipse id="ombre"[^>]*>/)[0], degrade('shadow'));
piece('figure-fog/puff', [-20, -20, 40, 40], '<circle r="20" fill="url(#puff)"/>', degrade('puff'));
piece('figure-fog/shape', [20, 14, 80, 134], [...fog.matchAll(/<path [^>]*url\(#shape\)[^>]*>/g)].map((m) => m[0]).join('\n'), degrade('shape'));
console.log('ok', compte);
