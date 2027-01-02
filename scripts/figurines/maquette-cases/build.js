// Aperçu animé des cases : node scripts/figurines/maquette-cases/build.js <sortie.html>, à ouvrir dans un navigateur.
// page.html : gestes et rythmes, fonctions pures du temps ; art.js et sites2.js : dessins refaits, au cadre des SVG du jeu.
const fs=require('fs'),path=require('path');const I=path.join(__dirname,'../../../assets/images/');const sortie=process.argv[2];
if(!sortie){console.error('Usage : node build.js <sortie.html>');process.exit(1)}
const S={},D=[];
function load(rel,reps=[]){const k=rel.replace(/\W/g,'_');let s=fs.readFileSync(I+rel+'.svg','utf8');
 for(const[a,b]of reps){if(!s.includes(a))throw Error(rel+' : '+a);s=s.replace(a,b)}
 s=s.replace(/id="(\w+)"/g,`id="${k}_$1"`).replace(/url\(#(\w+)\)/g,`url(#${k}_$1)`);
 D.push(s.match(/<defs>([\s\S]*?)<\/defs>/)[1]);
 S[rel]=s.replace(/<defs>[\s\S]*?<\/defs>/,'').replace(/<\/?svg[^>]*>/g,'').replace(/\n\s*/g,'').trim()}
const src=(rel,start)=>{const s=fs.readFileSync(I+rel+'.svg','utf8');const i=s.indexOf(start);if(i<0)throw Error(rel+start);return s.slice(i,s.indexOf('\n',i))};
const d=n=>`<g data-d="${n}"></g>`;
for(const t of['plains','hills','forest','mountain','swamp','desert','lake','wasteland','sea'])load('terrain/'+t);
for(const r of['forest','hills','mountain']){load('relief/'+r);load('relief/'+r+'_clear')}
load('site/portal',[[src('site/portal','<path d="M100,112'),d('a')]]);
load('site/village',[[src('site/village','<path d="M56,114'),d('a')]]);
load('site/keep',[[src('site/keep','<path d="M110,33'),d('a')]]);
load('site/monster_den',[[src('site/monster_den','<path d="M82,158'),d('a')]]);
load('site/spawning_grounds',[[src('site/spawning_grounds','<circle cx="127.3"'),d('a')]]);
load('site/mage_tower',[[src('site/mage_tower','<circle cx="100" cy="6"'),d('a')],[src('site/mage_tower','<path d="M70,40'),'']]);
const t1=src('site/dungeon','<path d="M44,146'),t2=src('site/dungeon','<path d="M48,144'),t3=src('site/dungeon','<path d="M144,146'),t4=src('site/dungeon','<path d="M148,144');
load('site/dungeon',[[src('site/dungeon','<circle cx="92"'),d('a')],[t1,''],[t2,''],[t3,''],[t4,d('b')]]);
load('site/tomb',[[src('site/tomb','<circle cx="100" cy="106"'),d('a')],[src('site/tomb','<path d="M36,146'),d('b')]]);
load('site/monastery',[[src('site/monastery','<path d="M35,118'),d('a')]]);
let g=fs.readFileSync(I+'site/magical_glade.svg','utf8');const gl=g.indexOf('<g id="lucioles"');
load('site/magical_glade',[[g.slice(gl,g.indexOf('</g>',gl)+4),d('b')],[src('site/magical_glade','<path d="M76,172'),d('a')]]);
load('site/mine_blue',[['<g id="wagonnet"',d('a')+'<g id="wagonnet"']]);
load('site/city_red',[[src('site/city_red','<path d="M58,12 L78'),d('a')],[src('site/city_red','<path d="M146,18 L166'),d('b')]]);
load('site/ruins',[['<g id="debris"',d('a')+'<g id="debris"']]);
load('figure/arythea');load('figure/tovak');
D.push('<linearGradient id="neuf_terre" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e6c284"/><stop offset=".55" stop-color="#bd8f4c"/><stop offset="1" stop-color="#7d5a2c"/></linearGradient><linearGradient id="neuf_herbe" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b9c265"/><stop offset="1" stop-color="#6b7a33"/></linearGradient><linearGradient id="neuf_pierre" x1="0" x2="1"><stop offset="0" stop-color="#d8d2c6"/><stop offset=".5" stop-color="#a39a8c"/><stop offset="1" stop-color="#6a6156"/></linearGradient>');
const rd=r=>fs.readFileSync(I+r+'.svg','utf8');const B=require('./art.js')(S,rd('relief/hills'),rd('relief/hills_clear'));
const N=require('./sites2.js');D.push(N.defs);B['site/monastery']=N.monastere;B['site/ruins@temple']=N.temple;B['site/ruins@colosse']=N.colosse;B['site/village']=N.village;B['site/monastery_burned']=N.incendie;S['site/monastery_burned']=S['site/monastery'];for(const k of['racines','gouffre','ruche'])B['site/spawning_grounds@'+k]=N[k];
const out=fs.readFileSync(path.join(__dirname,'page.html'),'utf8').replace('/*DATA*/',()=>'const A='+JSON.stringify(S).replace(/</g,'\\u003c')+';const B='+JSON.stringify(B).replace(/</g,'\\u003c')+';').replace('/*JONCTIONS*/',()=>fs.readFileSync(path.join(__dirname,'jonctions.js'),'utf8')).replace('<!--DEFS-->',()=>D.join('').replace(/\n\s*/g,''));
fs.writeFileSync(sortie,out);console.log(out.length)
