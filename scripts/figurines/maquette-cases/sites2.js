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
 fen(135,153,8,19)+fen(155,146.5,8,19)+
 `<path d="M123,169 L127,168 L127,136 L123,134Z M143,163 L147,161.700 L147,129.500 L143,127.500Z M163,156.800 L167,155.500 L167,123 L163,121Z" fill="url(#n_mur)" stroke-width="1.5"/>`+
 // façade
 `<path d="M60,174 L118,174 L118,124 L89,88 L60,124Z" fill="url(#n_mur)"/><path d="M54,126 L89,80 L124,126 L118,130 L89,92 L60,130Z" fill="url(#n_toit)"/>`+
 `<circle cx="89" cy="119" r="10.500" fill="url(#n_pierre)"/><circle cx="89" cy="119" r="7.800" fill="url(#n_rose)" stroke-width="1.5"/><path d="M89,111.200 V126.800 M81.200,119 H96.800 M83.500,113.500 L94.500,124.500 M94.500,113.500 L83.500,124.500" stroke-width="1"/>`+
 `<path d="M75,174 V154 C75,140 103,140 103,154 V174Z" fill="url(#n_pierre)"/><path d="M79,174 V155 C79,144 99,144 99,155 V174Z" fill="#6a3f20"/><path d="M89,174 V147 M79,160 H99" stroke-width="1.3"/><path d="M71,178 L75,174 H103 L107,178Z" fill="#e6e0d4" stroke-width="1.6"/><path d="M62,140 h6 M110,136 h6 M64,158 h7 M108,162 h7" stroke-width="1.3" stroke-opacity=".4"/>`+
 // clocher
 `<path d="M56,178 L66,172 L66,70 L56,76Z" fill="url(#n_ombre)"/><rect x="26" y="76" width="30" height="102" fill="url(#n_mur)"/><path d="M22,178 L26,170 H56 L60,178Z" fill="url(#n_pierre)"/><path d="M23,78 H57 L68,71 L68,65 L57,71 H23Z" fill="url(#n_pierre)"/><path d="M23,110 H56 L66,104" stroke-width="3.6" fill="none"/>`+
 `<path d="M18,72 L41,22 L62,72Z" fill="url(#n_toit)"/><path d="M41,22 L62,72 L72,65Z" fill="url(#n_toits)"/><path d="M29,60 h23 M34,48 h14" stroke-width="1.1" stroke-opacity=".5"/><path d="M41,23 V14" stroke-width="2.6"/><circle cx="41" cy="12" r="4.200" fill="#f0cf6a" stroke-width="1.8"/>`+
 `<path d="M31,106 V90 C31,79 51,79 51,90 V106Z" fill="#2b1a0c"/>`)+d('a')+g(`<path d="M30,106 H52" stroke="#d6cbb0" stroke-width="3"/>`+fen(41,138,7,17)+`<path d="M29,122 h6 M46,152 h7 M29,160 h6" stroke-width="1.3" stroke-opacity=".4"/>`+
 // jardin et muret
 cypres(16,182,40)+`<path d="M128,186 V174 H184 V182 L180,188 H128Z" fill="url(#n_pierre)"/><path d="M125,174 H187 V170 H125Z" fill="#e6e0d4"/><path d="M142,174 v13 M156,174 v6 M170,174 v13" stroke-width="1.2" stroke-opacity=".5"/><circle cx="137" cy="166" r="6" fill="#5f9a44"/><circle cx="151" cy="166" r="6" fill="#74b050"/>`)+`<circle cx="135" cy="164" r="1.700" fill="#ff9ab8"/><circle cx="139" cy="167" r="1.700" fill="#fff"/><circle cx="149" cy="167" r="1.700" fill="#ff9ab8"/><circle cx="153" cy="164" r="1.700" fill="#fff"/>`;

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

// Village autour de sa place ; maison : façade à pignon en (x, y), côté fuyant vers la droite (s = -1 : vers la gauche)
const maison=(x,y,w,h,rh,dx,dy,toit,s=1,extra='')=>{const X=v=>s>0?x+v:x-v,P=(a,b)=>`${+X(a).toFixed(1)},${+b.toFixed(1)}`,px=w/2,py=y-h-rh,[t,tc,mur]=toit;
 return `<path d="M${P(w,y)} L${P(w+dx,y-dy)} L${P(w+dx,y-dy-h)} L${P(w,y-h)}Z" fill="${s>0?'url(#n_ombre)':'#e9dcbb'}"/><path d="M${P(0,y)} L${P(w,y)} L${P(w,y-h)} L${P(px,py)} L${P(0,y-h)}Z" fill="${mur||'url(#n_mur)'}"/>`+
 `<path d="M${P(px,py-4)} L${P(w+4,y-h+3)} L${P(w+dx+4,y-dy-h+3)} L${P(px+dx,py-dy-4)}Z" fill="url(#n_${s>0?tc:t})"/><path d="M${P(-4,y-h+3)} L${P(px,py-4)} L${P(w+4,y-h+3)} L${P(w,y-h+5)} L${P(px,py+2)} L${P(0,y-h+5)}Z" fill="url(#n_${s>0?t:tc})"/>`+
 `<path d="M${P(1,y-h+1)} L${P(w-1,y-h+1)} M${P(w*.22,y-h)} V${y} M${P(w*.78,y-h)} V${y}" stroke="#6a4426" stroke-width="1.8" fill="none"/>`+
 `<path d="M${P(w*.36,y)} V${y-h*.62} Q${P(px,y-h*.85)} ${P(w*.64,y-h*.62)} V${y}Z" fill="#553419" stroke-width="1.6"/><rect x="${(X(px)-2.8).toFixed(1)}" y="${(y-h-rh*.5).toFixed(1)}" width="5.600" height="5.600" fill="#ffd94a" stroke-width="1.4"/><path d="M${P(w+dx*.32,y-dy*.32-h*.3)} L${P(w+dx*.72,y-dy*.72-h*.3)} L${P(w+dx*.72,y-dy*.72-h*.75)} L${P(w+dx*.32,y-dy*.32-h*.75)}Z" fill="#ffd94a" stroke-width="1.4"/>`+extra};
const TUILE=['toit','toits'],CHAUME=['chaume','chaumes'],ARD=['ardoise','ardoises'];
exports.defs+=lg('chaume','#ecca74','#b88c3c')+lg('chaumes','#ab7f34','#6c4e1e')+lg('ardoise','#8fa3b8','#566a80')+lg('ardoises','#5c7086','#34434f')+lg('suie','#8f877a','#5c544a','#3a332c')+lg('suies','#5a5147','#2a241e');
const chem=(x,y,h)=>`<path d="M${x},${y} V${y-h} H${x+9} V${y+3}Z" fill="url(#n_pierre)" stroke-width="1.8"/><path d="M${x-2},${y-h} h13" stroke-width="3.400"/>`;
const pave=(x,y)=>`<ellipse cx="${x}" cy="${y}" rx="5" ry="1.800" fill="#d9ccab" stroke="#9c8a62" stroke-width="1"/>`;
exports.village=ombre(94)+g(
 `<path d="M6,176 C6,148 50,136 100,136 C150,136 194,148 194,176 C194,194 150,197 100,197 C50,197 6,194 6,176Z" fill="#b59a62"/>`+
 maison(40,150,28,20,18,16,9,CHAUME)+chem(74,122,15)+maison(132,150,28,20,18,16,9,TUILE)+chem(150,122,15)+
 maison(82,146,32,25,22,17,9,ARD))+d('a')+g(
 `<path d="M44,176 C44,160 70,152 100,152 C130,152 156,160 156,176 C156,190 130,194 100,194 C70,194 44,190 44,176Z" fill="#c9b88e" stroke-width="1.6"/>`)+
 [[62,168],[78,160],[100,157],[122,160],[138,168],[70,180],[56,176],[130,180],[144,176],[84,188],[100,191],[116,188]].map(p=>pave(...p)).join('')+g(
 maison(8,182,28,22,19,15,8,TUILE)+maison(192,182,28,22,19,15,8,CHAUME,-1)+
 // le puits, au milieu de la place
 `<ellipse cx="100" cy="184" rx="19" ry="5" fill="#000" opacity=".25" stroke="none"/><path d="M84,170 V182 C84,189 116,189 116,182 V170Z" fill="url(#n_pierre)"/><path d="M84,177 C90,181 110,181 116,177 M92,174 v6 M108,174 v6 M100,181 v5 M88,180 v5 M112,180 v5" stroke-width="1.2" stroke-opacity=".55" fill="none"/><ellipse cx="100" cy="170" rx="16" ry="5" fill="#dcd5c6"/><ellipse cx="100" cy="170.500" rx="11.500" ry="3.200" fill="#24506a"/>`+
 `<path d="M87,169 V146 M113,169 V146" stroke="#17120c" stroke-width="5.400"/><path d="M87,169 V146 M113,169 V146" stroke="#8a5a34" stroke-width="2.600"/><path d="M87,154 H113" stroke-width="3.400"/><path d="M100,154 V161" stroke-width="1.400"/><path d="M96,161 h8 l-1.200,7 h-5.600Z" fill="#8a5a34" stroke-width="1.600"/><path d="M80,149 L100,134 L120,149Z" fill="url(#n_toit)"/><path d="M87,144.500 h26 M93,139.500 h14" stroke-width="1" stroke-opacity=".5"/>`+
 // tonneau, caisse et buissons
 `<path d="M54,190 v-9 q5,-3 10,0 v9 q-5,3 -10,0Z" fill="#8a5a34" stroke-width="1.800"/><path d="M54,184 q5,2.500 10,0" stroke-width="1.300" fill="none"/><path d="M137,191 v-8 h11 v8Z M137,183 l3,-3 h11 l-3,3Z M148,191 l3,-3 v-8" fill="#a8794a" stroke-width="1.600"/><circle cx="140.500" cy="181" r="2.200" fill="#d8452e" stroke-width="1"/><circle cx="145" cy="180.500" r="2.200" fill="#e8b03a" stroke-width="1"/>`);

// Monastère incendié : toit effondré, clocher sans flèche, cloche tombée dans la cour
const trou2=(x,y,w=8,h=19)=>`<path d="M${x-w/2},${y} v${-(h-w*.8)} q0,${-w*.5} ${w/2},${-w} q${w/2},${w*.5} ${w/2},${w} v${h-w*.8}Z" fill="#17120c" stroke-width="1.6"/><path d="M${x-w/2-1},${y-h} q${w/2+1},-15 ${w*.7},-20 q${w*.5},10 ${w*.5},20Z" fill="#17120c" stroke="none" opacity=".4"/>`;
const mort=(x,y,h)=>`<path d="M${x},${y} V${y-h} M${x},${y-h*.35} l-6,-9 M${x},${y-h*.55} l6,-9 M${x},${y-h*.75} l-4,-7" stroke="#2a211a" stroke-width="3" stroke-linecap="round" fill="none"/>`;
exports.incendie=ombre(92)+g(
 `<path d="M12,182 C14,162 44,154 100,154 C158,154 186,162 188,182 C186,193 14,193 12,182Z" fill="#8f836a"/><path d="M30,184 C50,176 70,184 92,186 C120,182 150,188 172,180 C160,192 40,193 30,184Z" fill="#3f382f" stroke="none" opacity=".55"/>`+mort(178,166,44)+
 // intérieur, puis murs éventrés
 `<path d="M90,122 L146,104 L170,112 L170,140 L118,160 L90,150Z" fill="#241c16"/>`)+d('b')+g(
 `<path d="M100,126 L146,92 M112,130 L160,98 M126,126 L112,92 M146,119 L134,84" stroke="#17120c" stroke-width="6" stroke-linecap="round"/><path d="M100,126 L146,92 M112,130 L160,98 M126,126 L112,92 M146,119 L134,84" stroke="#4a382a" stroke-width="2.800" stroke-linecap="round"/>`+
 `<path d="M118,170 L170,154 L170,124 L164,119 L158,128 L150,121 L144,131 L136,126 L130,137 L118,130Z" fill="url(#n_suies)"/>`+trou2(135,153)+trou2(155,146.5)+
 `<path d="M143,163 L147,161.700 L147,134 L143,136Z M163,156.800 L167,155.500 L167,128 L163,130Z" fill="url(#n_suie)" stroke-width="1.500"/>`+
 `<path d="M60,174 L118,174 L118,130 L112,122 L107,126 L100,106 L94,110 L89,98 L82,104 L78,118 L70,114 L60,128Z" fill="url(#n_suie)"/><path d="M79,119 a10.500,10.500 0 1 0 20,0 l-5,3 l-4,-5 l-5,4Z" fill="#17120c"/>`+
 `<path d="M75,174 V154 C75,140 103,140 103,154 V174Z" fill="#6f6656"/><path d="M79,174 V155 C79,144 99,144 99,155 V174Z" fill="#17120c"/><path d="M79,160 L92,174 M80,151 L99,168" stroke="#4a382a" stroke-width="3"/><path d="M68,140 q3,-14 8,-18 M104,138 q4,-10 2,-18 M64,160 h6 M108,162 h6" stroke="#17120c" stroke-width="3" stroke-opacity=".35" fill="none" stroke-linecap="round"/>`+
 // clocher décapité
 `<path d="M56,178 L66,172 L66,84 L61,78 L56,86Z" fill="url(#n_suies)"/><path d="M26,178 V80 L31,68 L37,76 L43,62 L49,74 L56,70 V178Z" fill="url(#n_suie)"/><path d="M31,106 V90 C31,79 51,79 51,90 V106Z" fill="#17120c"/><path d="M22,178 L26,170 H56 L60,178Z" fill="#6f6656"/><path d="M23,110 H56 L66,104" stroke-width="3.400" fill="none"/>`+trou2(41,138,7,17)+`<path d="M32,80 q4,-10 3,-16 M48,122 h7 M29,154 h6" stroke-width="1.500" stroke-opacity=".5" fill="none"/>`+mort(16,182,34)+
 // gravats, poutre et cloche
 `<path d="M116,188 L122,177 L131,181 L138,174 L148,180 L158,176 L168,183 L176,181 L182,188Z" fill="url(#n_suie)"/><path d="M128,186 L170,172" stroke="#17120c" stroke-width="6.400" stroke-linecap="round"/><path d="M128,186 L170,172" stroke="#4a382a" stroke-width="3" stroke-linecap="round"/>`+
 `<g transform="rotate(64 66 184)"><path d="M56,191 C60,186 59,174 66,174 C73,174 72,186 76,191Z" fill="#a8853c"/><path d="M58,188 h16" stroke-width="1.200" fill="none"/></g>`)+d('a');

// Ruines : A, temple effondré ; B, tête de colosse à demi enterrée
exports.defs+=lg('marbre','#f6efdc','#cfc3a6','#8f8468')+lg('marbres','#9c9076','#5f563f')+lg('mousse','#a3c667','#4c7a30')+'<linearGradient id="n_fut" x1="0" x2="1"><stop offset="0" stop-color="#f6efdc"/><stop offset=".45" stop-color="#d6cbb0"/><stop offset="1" stop-color="#857a5e"/></linearGradient>';
// colonne : pied en (x, y), hauteur, entière (chapiteau) ou cassée
const col=(x,y,h,ent,w=7)=>`<path d="M${x-w},${y} V${ent?y-h:y-h+5} ${ent?'':`L${x-w*.4},${y-h-3} L${x+w*.1},${y-h+4} L${x+w*.55},${y-h-1}`} L${x+w},${ent?y-h:y-h+7} V${y}Z" fill="url(#n_fut)"/><path d="M${x-w*.4},${y-3} V${y-h+8} M${x+w*.3},${y-3} V${y-h+8}" stroke-width="1.200" stroke-opacity=".45"/><path d="M${x-w-3},${y+1} v-5 h${2*w+6} v5Z" fill="url(#n_marbre)" stroke-width="1.800"/>`+(ent?`<path d="M${x-w-4},${y-h-6} h${2*w+8} l-3.500,7 h${-(2*w+1)}Z" fill="url(#n_marbre)" stroke-width="1.800"/>`:'');
const lierre=(pts,r=4)=>pts.map(([x,y],i)=>`<path d="M${x},${y-r} q${r*1.3},0 ${r},${r} q-${r*.3},${r} -${r},${r*1.1} q-${r*1.2},-${r*.2} -${r},-${r} q0,-${r} ${r},-${r*1.1}Z" fill="${i%2?'#6f9c45':'#4f7d34'}" stroke-width="1.100"/>`).join('');
const herbes=(x,y)=>`<path d="M${x-5},${y} q-1,-6 -4,-9 q5,2 6,7 q0,-7 2,-11 q2,5 1,11 q2,-5 6,-7 q-3,4 -4,9Z" fill="#7fa04a" stroke-width="1.100"/>`;
exports.temple=ombre(94)+g(
 // degrés
 `<path d="M8,188 L18,178 H172 L192,188Z" fill="url(#n_marbres)"/><path d="M8,188 V194 H192 V188Z" fill="url(#n_marbre)"/><path d="M20,178 V184 H178 V178Z" fill="url(#n_marbre)"/><path d="M20,178 L34,164 H166 L178,178Z" fill="#ddd2b6"/><path d="M44,178 L54,164 M76,178 L82,164 M108,178 V164 M140,178 L134,164 M50,188 v6 M96,188 v6 M140,188 v6" stroke-width="1.200" stroke-opacity=".45"/>`+
 // rang du fond et mur de la cella
 `<path d="M66,166 V112 L74,104 L82,110 L92,98 L100,108 L110,104 L116,118 L124,122 V166Z" fill="url(#n_marbres)"/><path d="M68,124 h24 M100,120 h18 M70,138 h20 M98,136 h24 M72,152 h16 M102,152 h20 M82,112 v12 M108,120 v16 M78,138 v14" stroke-width="1.200" stroke-opacity=".5"/><path d="M84,166 V142 C84,128 106,128 106,142 V166Z" fill="#241f18"/>`+
 col(150,168,38,false,6)+col(128,168,60,false,6)+
 // rang de devant : deux colonnes portent encore un morceau de fronton
 col(36,178,82,true)+col(70,178,82,true)+col(104,178,46,false)+col(162,178,26,false)+
 `<path d="M22,91 V80 H84 L90,86 L84,91Z" fill="url(#n_marbre)"/><path d="M84,80 L98,71 L102,78 L90,86Z" fill="url(#n_marbres)"/><path d="M18,80 L56,52 L64,58 L68,55 L78,66 L74,72 L84,80Z" fill="url(#n_marbre)"/><path d="M30,77 L55,59 L62,65 L66,77Z" fill="url(#n_marbres)" stroke-width="1.600"/><circle cx="52" cy="70" r="4.500" fill="#e9dfc6" stroke-width="1.400"/><path d="M34,85.500 h42" stroke-width="1.200" stroke-opacity=".5"/>`+
 // tambours tombés
 `<path d="M118,190 C113,186 114,174 120,172 L146,176 C152,179 151,190 145,194Z" fill="url(#n_fut)"/><ellipse cx="120" cy="181" rx="6" ry="9.500" fill="#e9dfc6" transform="rotate(-8 120 181)"/><path d="M128,175 l-1,16 M138,176 l-1,16" stroke-width="1.200" stroke-opacity=".45"/><path d="M168,194 l4,-11 l11,-2 l7,8 l-3,6Z" fill="url(#n_marbre)"/><path d="M12,194 l3,-8 l9,1 l3,8Z" fill="url(#n_marbre)"/>`+
 lierre([[76,100],[72,108],[77,116],[71,124],[75,133],[80,92],[88,90],[156,156],[164,160],[158,167],[114,138],[109,146],[24,84],[28,92]])+herbes(96,192)+herbes(56,193)+herbes(160,193))+d('a');
exports.colosse=ombre(94)+g(
 `<path d="M8,186 C14,172 50,164 100,164 C150,164 186,172 192,186 C186,195 14,195 8,186Z" fill="#8f8a62"/>`+
 col(24,180,64,false,7)+col(46,172,92,true,6.500)+`<path d="M36,73 L40,62 L62,60 L68,68 L60,74Z" fill="url(#n_marbre)"/>`+
 // tête penchée
 `<g transform="rotate(9 110 130)"><path d="M70,188 C62,160 62,110 76,86 C88,64 132,60 148,84 C160,104 160,160 154,188Z" fill="url(#n_marbre)"/><path d="M128,70 C150,76 158,104 157,140 L154,188 L134,188 C142,150 142,100 128,70Z" fill="url(#n_marbres)" stroke="none"/><path d="M70,104 C72,70 96,56 116,58 C142,60 156,80 157,106 L150,98 L144,106 L136,95 L126,103 L116,93 L106,102 L96,94 L88,104 L80,97Z" fill="#b5a987"/><path d="M78,92 C86,76 100,70 112,70 M96,86 C104,76 120,74 130,80 M134,88 C140,86 146,90 150,96" stroke-width="1.400" stroke-opacity=".55" fill="none"/>`+
 `<path d="M80,118 Q90,110 101,117 M115,117 Q126,110 137,118" stroke-width="3.400" fill="none"/><path d="M82,126 Q91,118 100,126 Q91,132 82,126Z M116,126 Q126,118 135,126 Q126,132 116,126Z" fill="#5f563f" stroke-width="1.600"/><path d="M104,118 L100,146 Q108,152 117,146 L112,118" fill="#e9dfc6" stroke-width="1.700"/><path d="M90,162 Q100,156 108,160 Q116,156 127,162 Q108,171 90,162Z" fill="#a89b78" stroke-width="1.700"/><path d="M92,162.500 Q108,165 125,162.500" stroke-width="1.200" fill="none"/><path d="M132,104 L124,124 L131,140 L123,158 M76,140 l8,7 l-3,9" stroke-width="1.700" fill="none"/></g>`+
 // terre qui recouvre le menton, main de pierre
 `<path d="M44,190 C56,176 74,180 88,183 C104,177 130,180 146,182 C158,178 168,184 176,191 C140,197 76,197 44,190Z" fill="#7d8450"/><path d="M158,190 C154,178 156,166 160,160 C162,156 166,158 166,163 L167,150 C168,145 173,146 173,151 L174,147 C175,142 180,143 180,149 L181,153 C183,149 187,151 187,156 L187,176 C187,184 186,188 184,191Z" fill="url(#n_marbre)"/><path d="M167,162 v9 M174,160 v10 M181,161 v9 M161,178 q12,4 25,0" stroke-width="1.300" stroke-opacity=".6" fill="none"/>`+
 lierre([[78,94],[71,101],[76,110],[69,118],[74,128],[86,84],[68,137],[28,128],[22,136],[27,146],[184,172],[178,180],[52,104],[47,112]])+herbes(60,190)+herbes(112,189)+herbes(148,191)+`<path d="M16,192 l3,-9 l10,1 l4,9Z M118,194 l3,-7 l9,1 l3,7Z" fill="url(#n_marbre)" stroke-width="1.800"/>`)+d('a');
