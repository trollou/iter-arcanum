// Essai de jonctions entre terrains, sur trois cases : prairie, désert, lac. Repère du sol (173,2 x 200), écrasé à l'affichage.
module.exports=B=>{
let sd=11;const rnd=()=>{sd=(sd*16807)%2147483647;return sd/2147483647},R=(a,b)=>a+(b-a)*rnd(),f=n=>+n.toFixed(1),pick=a=>a[Math.floor(rnd()*a.length)];
const H=[[86.603,0],[173.205,50],[173.205,150],[86.603,200],[0,150],[0,50]];
const C={plains:[0,0],desert:[173.205,0],lake:[86.603,150]};
const sol=(k,t='')=>`<g transform="${t}translate(${C[k]})">${B['terrain/'+k]}</g>`;
const hexa=k=>H.map(p=>`${f(p[0]+C[k][0])},${f(p[1]+C[k][1])}`).join(' ');
// bords partagés, du sommet commun vers l'extérieur ; la normale va du premier terrain vers le second
const P=[173.205,150],BORDS=[['plains','desert',[173.205,50]],['plains','lake',[86.603,200]],['desert','lake',[259.808,200]]];
const geo=([a,b,Q],i)=>{const L=Math.hypot(Q[0]-P[0],Q[1]-P[1]),u=[(Q[0]-P[0])/L,(Q[1]-P[1])/L];let n=[-u[1],u[0]];
 const c=k=>[C[k][0]+86.6,C[k][1]+100],[ca,cb]=[c(a),c(b)];if(n[0]*(cb[0]-ca[0])+n[1]*(cb[1]-ca[1])<0)n=n.map(v=>-v);
 const pt=(t,w)=>[P[0]+u[0]*L*t+n[0]*w,P[1]+u[1]*L*t+n[1]*w];
 // miroir par rapport au bord : le terrain se prolonge chez le voisin sans couture
 const [x,y]=u,m=[x*x-y*y,2*x*y,2*x*y,y*y-x*x],e=[P[0]-m[0]*P[0]-m[2]*P[1],P[1]-m[1]*P[0]-m[3]*P[1]];
 return{a,b,Q,u,n,pt,i,L,mir:`matrix(${[...m,...e].map(v=>+v.toFixed(4))}) `}};
const lisse=p=>{let d='';for(let i=1;i<p.length-1;i++){const q=i<p.length-2?[(p[i][0]+p[i+1][0])/2,(p[i][1]+p[i+1][1])/2]:p[i+1];d+=` Q${f(p[i][0])},${f(p[i][1])} ${f(q[0])},${f(q[1])}`}return d};
const E=BORDS.map(geo);
const sous=E.map(g=>`<path d="M${P.map(f)} L${g.Q.map(f)}" stroke="${{desert:'#c8d47a',lake:g.a==='plains'?'#80baa5':'#a2bbb5'}[g.b]}" stroke-width="4"/>`).join('');
const net=sous+sol('plains')+sol('desert')+sol('lake');
// fondu : chaque terrain déborde de 22 unités chez l'autre en s'effaçant
const fondu=net+E.map(g=>[[g.a,1,g.b],[g.b,-1,g.a]].map(([k,s,chez])=>{const id=`jf${g.i}${k}`,q=g.pt(0,22*s);
 return `<linearGradient id="${id}g" gradientUnits="userSpaceOnUse" x1="${f(P[0])}" y1="${f(P[1])}" x2="${f(q[0])}" y2="${f(q[1])}"><stop offset="0" stop-color="#fff" stop-opacity=".5"/><stop offset=".5" stop-color="#fff" stop-opacity=".16"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient><mask id="${id}m" maskUnits="userSpaceOnUse" x="0" y="0" width="360" height="360"><polygon points="${hexa(chez)}" fill="url(#${id}g)"/></mask><g mask="url(#${id}m)">${sol(k,g.mir)}</g>`}).join('')).join('');
// lisière : une limite sinueuse, puis ce qu'on trouve entre ces deux terrains
const brin=(x,y,s,c)=>{let b='';for(let i=0;i<5;i++){const u=i/4-.5,h=(12-10*Math.abs(u)+R(-2,2))*s,t=u*15*s;b+=`<path d="M${f(x+u*7*s-1.3*s)},${f(y)} Q${f(x+u*7*s-s)},${f(y-h*.6)} ${f(x+u*7*s+t)},${f(y-h)} Q${f(x+u*7*s+s+t*.3)},${f(y-h*.45)} ${f(x+u*7*s+1.3*s)},${f(y)}Z" fill="${c[i%c.length]}"/>`}return b};
const galet=(x,y,s,c)=>`<ellipse cx="${f(x+s*.5)}" cy="${f(y+s*.6)}" rx="${f(4*s)}" ry="${f(1.9*s)}" fill="#17120c" opacity=".2"/><ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(3.6*s)}" ry="${f(2.5*s)}" fill="${c[0]}"/><ellipse cx="${f(x-.8*s)}" cy="${f(y-.8*s)}" rx="${f(2*s)}" ry="${f(1.1*s)}" fill="${c[1]}"/>`;
const tache=(x,y,r,c)=>{const p=[];for(let i=0;i<9;i++){const a=i/9*6.283,q=r*R(.7,1.2);p.push([x+Math.cos(a)*q*1.3,y+Math.sin(a)*q*.8])}const m=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2];let d=`M${m(p[8],p[0]).map(f)}`;for(let i=0;i<9;i++)d+=` Q${p[i].map(f)} ${m(p[i],p[(i+1)%9]).map(f)}`;return `<path d="${d}Z" fill="${c}"/>`};
const VERT=['#6fa53c','#8cc152','#5c9136'];
let dessus=[];
const lis=E.map(g=>{const ph=g.b==='desert'?1.2:R(0,6),k=g.b==='desert'?1.7:1,w=t=>Math.pow(Math.sin(Math.PI*t),.45)*k*(6.5*Math.sin(t*7.5+ph)+4*Math.sin(t*17+ph*2.3)+2*Math.sin(t*31+ph));
 const N=22,pts=[...Array(N+1)].map((_,i)=>g.pt(i/N,w(i/N))),c=`M${f(P[0])},${f(P[1])}`+lisse(pts),dec=v=>`M${g.pt(0,v*.3).map(f)}`+lisse([...Array(N+1)].map((_,i)=>g.pt(i/N,w(i/N)+v*Math.min(1,.3+Math.sin(Math.PI*i/N)*1.6))));
 const id=`jl${g.i}`,zone=(s,h)=>{const q=g.pt(1,-s*.7),p=g.pt(0,-s*.7);return `<clipPath id="${id}${h}c"><polygon points="${hexa(h)}"/></clipPath><clipPath id="${id}${h}"><path d="${c} L${q.map(f)} L${p.map(f)}Z"/></clipPath>`};
 const trait=(d,col,l,o=1)=>`<path d="${d}" fill="none" stroke="${col}" stroke-width="${l}" stroke-linecap="round" stroke-linejoin="round" opacity="${o}"/>`;
 let b=zone(1,g.b)+zone(-1,g.a)+`<g clip-path="url(#${id}${g.b}c)"><g clip-path="url(#${id}${g.b})">${sol(g.a,g.mir)}</g></g><g clip-path="url(#${id}${g.a}c)"><g clip-path="url(#${id}${g.a})">${sol(g.b,g.mir)}</g></g>`;
 const le=(t,v)=>g.pt(t,w(t)+v);
 if(g.b==='desert'){ // l'herbe se raréfie dans le sable
  b+=trait(dec(5),'#cfcb7c',13,.5)+trait(dec(2),'#b9c868',6,.6)+trait(dec(-3),'#97c05c',7,.55);
  for(let i=0;i<9;i++){const t=R(.1,.95),[x,y]=le(t,R(9,19));b+=tache(x,y,R(1.6,4),pick(['#b9c968','#c6cb72','#a9c45f']))}
  for(let i=0;i<7;i++){const t=R(.1,.95),[x,y]=le(t,-R(8,16));b+=tache(x,y,R(1.4,3.2),pick(['#d8d184','#cfcf7c']))}
  for(let i=0;i<13;i++){const t=(i+R(.1,.9))/13,[x,y]=le(t,R(-13,5));dessus.push([y,brin(x,y,R(.55,.95),i%3==2?['#a8a04a','#8a8238','#97b04e']:VERT)])}
  for(let i=0;i<5;i++){const[x,y]=le(R(.15,.9),R(12,28));dessus.push([y,brin(x,y,R(.4,.6),['#a8a04a','#8a8238'])])}
 }else{const sable=g.a==='desert';
  // rive, eau peu profonde, écume
  b+=trait(dec(12),'#7dbbe9',11,.6)+trait(dec(5),'#a9d8f0',8,.75)+(sable?trait(dec(-3),'#d3b56c',11)+trait(dec(-1),'#bd9a52',5,.8):trait(dec(-4),'#86b04c',9,.8)+trait(dec(-.5),'#8a7444',7)+trait(dec(-1.8),'#c0a566',4));
  b+=`<path d="${dec(7.500)}" fill="none" stroke="#f2fbff" stroke-width="1.800" stroke-linecap="round" stroke-dasharray="17 7 9 11 24 8" opacity=".95"/><path d="${dec(14)}" fill="none" stroke="#d8eeff" stroke-width="1.300" stroke-linecap="round" stroke-dasharray="10 19 14 23" opacity=".7"/>`;
  for(let i=0;i<(sable?6:5);i++){const[x,y]=le(R(.1,.95),R(-2,5));dessus.push([y,galet(x,y,R(.6,1.1),sable?['#a98548','#dcc28a']:['#8c8672','#c9c4b2'])])}
  if(!sable){for(let i=0;i<8;i++){const[x,y]=le((i+R(.2,.8))/8,-R(4,9));dessus.push([y,brin(x,y,R(.6,1),VERT)])}
   for(const t of[.22,.3,.68,.75,.82]){const[x,y]=le(t,R(2,6)),s=R(.8,1);dessus.push([y,brin(x,y,s,['#4a6b40','#5c7d48'])+[-2,2.4].map((d,i)=>`<path d="M${f(x+d)},${f(y)} L${f(x+d*1.9)},${f(y-(20-5*i)*s)}" stroke="#4a6b40" stroke-width="1.3"/><path d="M${f(x+d*1.6)},${f(y-(14-5*i)*s)} L${f(x+d*1.9)},${f(y-(20-5*i)*s)}" stroke="#6a4226" stroke-width="3.1" stroke-linecap="round"/>`).join('')])}}
  else for(const t of[.35,.8]){const[x,y]=le(t,-12);dessus.push([y,brin(x,y,.6,['#a8a04a','#8a8238'])])}
 }return b}).join('');
const lisiere=net+lis+dessus.sort((a,b)=>a[0]-b[0]).map(d=>d[1]).join('');
// tout reste dans les trois cases : le bord extérieur ne change pas
const vue=(b,nom,id)=>`<figure><svg viewBox="-6 -24 358.400 310" role="img" aria-label="${nom}"><clipPath id="jj${id}">${Object.keys(C).map(k=>`<polygon points="${hexa(k)}"/>`).join('')}</clipPath><g transform="scale(1 .8)"><g clip-path="url(#jj${id})">${b}</g></g></svg><figcaption>${nom}</figcaption></figure>`;
return vue(net,'Aujourd\'hui : rupture nette','n')+vue(lisiere,'A · Lisière : limite sinueuse, herbes, rive','a')+vue(fondu,'B · Fondu : les couleurs se mélangent','b')};
