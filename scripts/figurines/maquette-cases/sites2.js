// Monastère amélioré et trois Sombres Terriers, cadre 200 x 200 des sites ; <g data-d> = morceaux animés par page.html
const K='stroke="#17120c" stroke-width="2.2" stroke-linejoin="round"';
const g=b=>`<g ${K}>${b}</g>`, d=n=>`<g data-d="${n}"></g>`;
const lg=(id,...c)=>`<linearGradient id="n_${id}" x1="0" y1="0" x2="1" y2="1">${c.map((x,i)=>`<stop offset="${i/(c.length-1)}" stop-color="${x}"/>`).join('')}</linearGradient>`;
exports.defs=lg('mur','#fdf8ea','#e6dabd','#c9ba97')+lg('ombre','#b9ab88','#857757')+lg('toit','#e08a4c','#b5552c')+lg('toits','#9a4526','#642614')+lg('pierre','#dcd5c6','#a59b89','#6f6656')+lg('cypres','#6fa556','#2c5a2c')+lg('boue','#8a683e','#553719','#2e1c0d')+lg('bois','#9a8470','#5e4a3c','#32261f')+lg('os','#fdf7e4','#d6c9a6','#9a8c68')+lg('roc','#9b9287','#625a52','#38322d')+lg('ruche','#b58aa0','#74475f','#3a2032')
+'<radialGradient id="n_sh"><stop offset="0" stop-color="#000" stop-opacity=".5"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient><radialGradient id="n_vert"><stop offset="0" stop-color="#d6ff7a"/><stop offset=".45" stop-color="#6f9a2c"/><stop offset="1" stop-color="#17120c"/></radialGradient><radialGradient id="n_rose" cx=".5" cy=".5"><stop offset="0" stop-color="#ffe9a0"/><stop offset=".45" stop-color="#e08a4c"/><stop offset="1" stop-color="#3f7fb8"/></radialGradient>';
const ombre=(rx=90)=>`<ellipse cx="100" cy="185" rx="${rx}" ry="9" fill="url(#n_sh)"/>`;
const fen=(x,y,w=7,h=15)=>`<path d="M${x-w/2},${y} v${-(h-w*.8)} q0,${-w*.5} ${w/2},${-w} q${w/2},${w*.5} ${w/2},${w} v${h-w*.8}Z" fill="#7fc0e8" stroke-width="1.6"/><path d="M${x},${y} v${-h}" stroke-width=".9"/>`;
const cypres=(x,y,h)=>`<path d="M${x},${y} v-6" stroke="#553419" stroke-width="3.4"/><path d="M${x},${y-h} C${x+9},${y-h*.55} ${x+8},${y-6} ${x},${y-4} C${x-8},${y-6} ${x-9},${y-h*.55} ${x},${y-h}Z" fill="url(#n_cypres)"/>`;
const tuiles=(x0,y0,x1,y1,dx,dy)=>[.33,.66].map(u=>`M${x0+dx*u},${y0+dy*u} L${x1+dx*u},${y1+dy*u}`).join(' ');
exports.monastere=ombre(92)+g(
 // cour dallée
 `<path d="M12,182 C14,162 44,154 100,154 C158,154 186,162 188,182 C186,193 14,193 12,182Z" fill="#cdbf9c"/><path d="M84,192 C86,184 92,180 92,174 L112,174 C112,180 118,184 122,192Z" fill="#e6dcc4" stroke-width="1.4"/>`+
 cypres(178,166,50)+
 // abside et nef, vues de trois quarts
 `<path d="M118,170 L170,154 L170,112 L118,126Z" fill="url(#n_ombre)"/><path d="M90,84 L122,128 L176,110 L146,70Z" fill="url(#n_toits)"/><path d="${tuiles(90,84,146,70,32,44)}" stroke-width="1.1" stroke-opacity=".5" fill="none"/>`+
 fen(132,154,7,18)+fen(147,149,7,18)+fen(162,144,7,18)+
 `<path d="M123,169 L127,168 L127,136 L123,134Z M138,164.500 L142,163 L142,131 L138,129Z M153,160 L157,158.500 L157,127 L153,125Z" fill="url(#n_mur)" stroke-width="1.5"/>`+
 // façade
 `<path d="M60,174 L118,174 L118,124 L89,88 L60,124Z" fill="url(#n_mur)"/><path d="M54,126 L89,80 L124,126 L118,130 L89,92 L60,130Z" fill="url(#n_toit)"/><path d="M89,80 V66 M83.500,71 H94.500" stroke="#17120c" stroke-width="5"/><path d="M89,80 V66 M83.500,71 H94.500" stroke="#f0cf6a" stroke-width="2.2"/>`+
 `<circle cx="89" cy="119" r="10.500" fill="url(#n_pierre)"/><circle cx="89" cy="119" r="7.800" fill="url(#n_rose)" stroke-width="1.5"/><path d="M89,111.200 V126.800 M81.200,119 H96.800 M83.500,113.500 L94.500,124.500 M94.500,113.500 L83.500,124.500" stroke-width="1"/>`+
 `<path d="M75,174 V154 C75,140 103,140 103,154 V174Z" fill="url(#n_pierre)"/><path d="M79,174 V155 C79,144 99,144 99,155 V174Z" fill="#6a3f20"/><path d="M89,174 V147 M79,160 H99" stroke-width="1.3"/><path d="M71,178 L75,174 H103 L107,178Z" fill="#e6e0d4" stroke-width="1.6"/><path d="M62,140 h6 M110,136 h6 M64,158 h7 M108,162 h7" stroke-width="1.3" stroke-opacity=".4"/>`+
 // clocher
 `<path d="M56,178 L66,172 L66,70 L56,76Z" fill="url(#n_ombre)"/><rect x="26" y="76" width="30" height="102" fill="url(#n_mur)"/><path d="M22,178 L26,170 H56 L60,178Z" fill="url(#n_pierre)"/><path d="M23,78 H57 L68,71 L68,65 L57,71 H23Z" fill="url(#n_pierre)"/><path d="M23,110 H56 L66,104" stroke-width="3.6" fill="none"/>`+
 `<path d="M18,72 L41,22 L62,72Z" fill="url(#n_toit)"/><path d="M41,22 L62,72 L72,65Z" fill="url(#n_toits)"/><path d="M29,60 h23 M34,48 h14" stroke-width="1.1" stroke-opacity=".5"/><path d="M41,24 V8 M35.500,13.500 H46.500" stroke="#17120c" stroke-width="5"/><path d="M41,24 V8 M35.500,13.500 H46.500" stroke="#f0cf6a" stroke-width="2.2"/>`+
 `<path d="M31,106 V90 C31,79 51,79 51,90 V106Z" fill="#2b1a0c"/>`)+d('a')+g(`<path d="M30,106 H52" stroke="#d6cbb0" stroke-width="3"/>`+fen(41,138,7,17)+`<path d="M29,122 h6 M46,152 h7 M29,160 h6" stroke-width="1.3" stroke-opacity=".4"/>`+
 // jardin et muret
 cypres(16,182,40)+`<path d="M128,186 V174 H184 V182 L180,188 H128Z" fill="url(#n_pierre)"/><path d="M125,174 H187 V170 H125Z" fill="#e6e0d4"/><path d="M142,174 v13 M156,174 v6 M170,174 v13" stroke-width="1.2" stroke-opacity=".5"/><circle cx="134" cy="167" r="5" fill="#5f9a44"/><circle cx="143" cy="166" r="6" fill="#74b050"/><circle cx="152" cy="167" r="5" fill="#5f9a44"/>`)+`<circle cx="141" cy="164" r="1.600" fill="#ff9ab8"/><circle cx="133" cy="166" r="1.600" fill="#fff"/><circle cx="151" cy="165" r="1.600" fill="#ff9ab8"/><circle cx="146" cy="168" r="1.400" fill="#fff"/>`;

// A : galeries sous les racines d'un arbre mort
exports.racines=ombre(94)+g(
 `<path d="M10,186 C14,164 40,148 100,144 C160,148 186,164 190,186Z" fill="url(#n_boue)"/>`+
 `<path d="M78,188 V172 C78,150 122,150 122,172 V188Z M28,187 V178 C28,163 60,163 60,178 V187Z M140,187 V178 C140,162 174,162 174,178 V187Z" fill="#120c08"/>`)+d('a')+g(
 `<path d="M70,128 C62,146 64,166 50,188 L66,188 C76,172 78,158 86,150 C92,146 106,146 112,150 C120,158 124,172 132,188 L148,188 C136,166 138,146 128,128 C122,108 124,92 128,78 C134,66 148,60 158,42 C150,50 138,54 130,60 C130,48 138,38 136,20 C130,36 120,44 116,58 C110,44 112,30 100,12 C102,32 96,44 98,60 C88,54 80,44 64,40 C52,38 46,30 40,24 C42,38 52,46 62,50 C74,56 80,66 80,82 C80,100 76,116 70,128Z" fill="url(#n_bois)"/>`+
 `<path d="M72,134 C56,142 40,150 24,162 C14,168 10,176 6,188 L20,188 C26,176 40,166 54,160 C64,156 70,150 78,148Z M126,132 C144,140 160,148 174,160 C184,168 190,178 194,188 L180,188 C174,176 160,166 146,160 C136,156 130,152 122,148Z" fill="url(#n_bois)"/>`+
 `<path d="M90,142 C86,122 92,104 90,86 M104,140 C108,118 102,100 108,80 M116,128 C112,116 116,104 114,96 M44,156 C54,150 62,148 68,142 M156,156 C146,150 138,146 132,142" stroke-width="1.6" stroke-opacity=".55" fill="none" stroke-linecap="round"/>`+
 `<path d="M92,112 C92,98 110,98 110,112 C110,122 92,122 92,112Z" fill="#120c08"/>`)+d('b')+g(
 `<path d="M60,50 C66,66 72,70 80,74 M64,50 C66,60 70,62 78,64" stroke="#e8e4dc" stroke-width="1" stroke-opacity=".7" fill="none"/><path d="M30,190 l6,-6 l4,6Z M160,191 l5,-7 l6,7Z" fill="url(#n_os)" stroke-width="1.5"/><path d="M84,191 C84,181 100,181 100,191Z" fill="url(#n_os)" stroke-width="1.6"/>`)+`<circle cx="89" cy="188" r="1.800" fill="#17120c"/><circle cx="95" cy="188" r="1.800" fill="#17120c"/>`;

// B : gouffre bordé de côtes géantes
const cote=(x,y,m,h,w)=>`<path d="M${x-m*6},${y} C${x-m*(w+12)},${y-h*.55} ${x-m*(w-6)},${y-h} ${x+m*(w*.55)},${y-h-6} C${x-m*(w-14)},${y-h*.8} ${x-m*(w-6)},${y-h*.45} ${x+m*6},${y}Z" fill="url(#n_os)"/>`;
exports.gouffre=ombre(96)+g(
 `<path d="M4,168 C6,142 50,128 100,128 C150,128 194,142 196,168 C196,188 150,196 100,196 C50,196 4,188 4,168Z" fill="url(#n_roc)"/>`+
 cote(62,142,1,70,22)+cote(138,142,-1,70,22)+
 `<ellipse cx="100" cy="161" rx="70" ry="22" fill="#120c08"/><ellipse cx="100" cy="168" rx="50" ry="13" fill="url(#n_vert)" stroke="none"/>`+
 `<path d="M30,161 C36,142 66,139 100,139 C134,139 164,142 170,161 C160,149 136,146 100,146 C64,146 40,149 30,161Z" fill="#4a423a" stroke-width="1.5"/>`)+d('a')+g(
 cote(30,168,1,86,30)+cote(170,168,-1,86,30)+
 `<path d="M30,161 C40,178 66,183 100,183 C134,183 160,178 170,161 L176,170 C164,190 132,194 100,194 C68,194 36,190 24,170Z" fill="url(#n_roc)"/><path d="M50,178 l5,10 M78,183 l-2,9 M126,183 l4,9 M150,178 l-5,9" stroke-width="1.5" stroke-opacity=".6"/>`+
 `<path d="M16,186 l8,-13 l9,4 l4,12Z M166,190 l6,-14 l10,3 l6,10Z" fill="url(#n_roc)"/>`)+d('b');

// C : ruche de cire sombre
const trou=(x,y,r)=>`<ellipse cx="${x}" cy="${y}" rx="${r}" ry="${r*1.1}" fill="#c59ab0"/><ellipse cx="${x+.8}" cy="${y+1}" rx="${r*.74}" ry="${r*.84}" fill="#140a10" stroke-width="1.4"/>`;
exports.ruche=ombre(88)+g(
 `<path d="M18,187 C14,164 24,150 30,132 C32,116 42,112 46,126 C52,146 62,160 62,187Z" fill="url(#n_ruche)"/><path d="M140,187 C138,160 146,142 152,118 C154,100 166,98 168,116 C170,142 186,160 184,187Z" fill="url(#n_ruche)"/>`+
 `<path d="M44,188 C40,164 54,150 56,128 C58,110 70,104 72,84 C74,62 84,52 88,36 C92,16 108,14 112,34 C116,54 130,62 130,86 C130,106 144,112 146,132 C148,152 160,166 156,188 C130,194 68,194 44,188Z" fill="url(#n_ruche)"/>`+
 `<path d="M58,128 C76,138 124,138 144,126 M73,86 C88,94 116,94 129,84 M87,42 C94,47 106,47 113,40 M48,160 C76,172 126,172 152,158" stroke-width="1.8" stroke-opacity=".5" fill="none"/>`+
 trou(100,160,17)+trou(78,112,10)+trou(119,108,11)+trou(100,68,9)+trou(38,160,8)+trou(162,152,9)+
 `<path d="M92,126 C92,134 90,140 93,142 C97,140 95,134 96,126Z M132,126 C132,136 130,144 134,147 C138,144 136,134 137,125Z M66,128 C66,133 65,137 67,139 C70,137 69,132 70,128Z" fill="#f0a83a" stroke-width="1.5"/>`)+d('a')+g(
 `<path d="M26,190 C26,178 42,176 46,190Z M150,191 C150,176 172,176 174,191Z" fill="#e8d6c8" stroke-width="1.8"/><path d="M31,184 q3,-3 6,-3 M157,184 q4,-4 8,-3" stroke="#fff" stroke-width="1.6" fill="none"/>`);
