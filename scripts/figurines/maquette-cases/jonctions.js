// Jonctions entre terrains (#531). Entre deux sols : un fondu calculé. Vers l'eau (lac ou mer) : une rive par sol et par côté, et l'eau peu profonde.
// Repère du sol : 173,2 x 200. Côtés : 0 nord-est, 1 est, 2 sud-est, 3 sud-ouest, 4 ouest, 5 nord-ouest.
const jonctions=(()=>{
let sd=1;const rnd=()=>{sd=(sd*16807)%2147483647;return sd/2147483647},R=(a,b)=>a+(b-a)*rnd(),f=n=>+n.toFixed(1),pick=a=>a[Math.floor(rnd()*a.length)];
const V=[[86.603,0],[173.205,50],[173.205,150],[86.603,200],[0,150],[0,50]],PTS=V.map(p=>p.join(',')).join(' ');
const PAS=[[86.603,-150],[173.205,0],[86.603,150],[-86.603,150],[-173.205,0],[-86.603,-150]];
const RI=[.4,2.1,3.3,5.2,1.3,4.4];
// la rive reste dans le lac et recule de 8 à chaque coin : la pointe s'arrondit, et deux lacs voisins se raccordent
const rive=k=>t=>{const u=Math.max(0,Math.min(1,t));return 8*(Math.exp(-u*u*40)+Math.exp(-(1-u)*(1-u)*40))+Math.sin(Math.PI*u)*(4+2.6*Math.sin(u*6.5+RI[k])+1.1*Math.sin(u*13+RI[k]*2))};
const bord=k=>{const A=V[k],Z=V[(k+1)%6],u=[(Z[0]-A[0])/100,(Z[1]-A[1])/100],n=[u[1],-u[0]],pt=(t,w)=>[A[0]+u[0]*100*t+n[0]*w,A[1]+u[1]*100*t+n[1]*w];
 const[x,y]=u,m=[x*x-y*y,2*x*y,2*x*y,y*y-x*x],e=[A[0]-m[0]*A[0]-m[2]*A[1],A[1]-m[1]*A[0]-m[3]*A[1]];return{pt,mir:`matrix(${[...m,...e].map(v=>+v.toFixed(4))})`}};
const lisse=p=>{let d=`M${p[0].map(f)}`;for(let i=1;i<p.length-1;i++){const q=i<p.length-2?[(p[i][0]+p[i+1][0])/2,(p[i][1]+p[i+1][1])/2]:p[i+1];d+=` Q${p[i].map(f)} ${q.map(f)}`}return d};
const ligne=(pt,w,v,a,z,s=1)=>lisse([...Array(23)].map((_,i)=>{const t=a+(z-a)*i/22;return pt(t,s*(w(t)+v(t)))}));
const trait=(d,c,l,o)=>`<path d="${d}" fill="none" stroke="${c}" stroke-width="${l}" stroke-linejoin="round" opacity="${o}"/>`;
const brin=(x,y,s,c)=>{let b='';for(let i=0;i<5;i++){const u=i/4-.5,h=(12-10*Math.abs(u)+R(-2,2))*s,t=u*15*s;b+=`<path d="M${f(x+u*7*s-1.3*s)},${f(y)} Q${f(x+u*7*s-s)},${f(y-h*.6)} ${f(x+u*7*s+t)},${f(y-h)} Q${f(x+u*7*s+s+t*.3)},${f(y-h*.45)} ${f(x+u*7*s+1.3*s)},${f(y)}Z" fill="${c[i%c.length]}"/>`}return b};
const jonc=(x,y,s)=>brin(x,y,s,['#4a6b40','#5c7d48'])+[-2,2.4].map((d,i)=>`<path d="M${f(x+d)},${f(y)} L${f(x+d*1.9)},${f(y-(20-5*i)*s)}" stroke="#4a6b40" stroke-width="1.3"/><path d="M${f(x+d*1.6)},${f(y-(14-5*i)*s)} L${f(x+d*1.9)},${f(y-(20-5*i)*s)}" stroke="#6a4226" stroke-width="3.1" stroke-linecap="round"/>`).join('');
const galet=(x,y,s,c)=>`<ellipse cx="${f(x+s*.5)}" cy="${f(y+s*.6)}" rx="${f(4*s)}" ry="${f(1.9*s)}" fill="#17120c" opacity=".2"/><ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(3.6*s)}" ry="${f(2.5*s)}" fill="${c[0]}"/><ellipse cx="${f(x-.8*s)}" cy="${f(y-.8*s)}" rx="${f(2*s)}" ry="${f(1.1*s)}" fill="${c[1]}"/>`;
const roc=(x,y,s,c)=>`<ellipse cx="${f(x+s)}" cy="${f(y+s*.5)}" rx="${f(6*s)}" ry="${f(2.3*s)}" fill="#17120c" opacity=".2"/><path d="M${f(x-5*s)},${f(y)} L${f(x-3*s)},${f(y-5*s)} L${f(x+s)},${f(y-6.5*s)} L${f(x+5*s)},${f(y)} L${f(x)},${f(y+1.8*s)}Z" fill="${c[0]}"/><path d="M${f(x-5*s)},${f(y)} L${f(x-3*s)},${f(y-5*s)} L${f(x+s)},${f(y-6.5*s)} L${f(x-.5*s)},${f(y-2*s)}Z" fill="${c[1]}"/>`;
// recettes : c = couleur du sol, r = rive, puis ce qui pousse ou traîne au bord [dessin, nombre, tailles]
const VERT=['#6fa53c','#8cc152','#5c9136'],SEC=['#a8a04a','#8a8238'];
const br=c=>(x,y,s)=>brin(x,y,s,c),ga=c=>(x,y,s)=>galet(x,y,s,c),ro=c=>(x,y,s)=>roc(x,y,s,c);
const T={
 plains:{c:'#a5d36a',r:'#d2c58a',eau:[[br(VERT),5,.6,1],[jonc,2,.8,1],[ga(['#8c8672','#c9c4b2']),2,.7,1]]},
 forest:{c:'#2f6a30',r:'#a9a46c',eau:[[br(['#3e8040','#57a257','#2f6a38']),5,.7,1.05],[jonc,2,.8,1],[ga(['#8c8672','#c9c4b2']),2,.7,1]]},
 hills:{c:'#c9a15e',r:'#d8bd86',eau:[[br(['#7e8f3e','#98a54c','#68782f']),3,.5,.8],[ga(['#a07c4c','#dcc59a']),4,.7,1.1]]},
 desert:{c:'#ead58a',r:'#cdb47a',eau:[[br(SEC),2,.5,.65],[ga(['#a98548','#dcc28a']),4,.6,1.1]]},
 wasteland:{c:'#9a9580',r:'#bdb69c',eau:[[ro(['#6a6452','#c4bfab']),5,.4,.9]]},
 swamp:{c:'#5e7d6b',r:'#86936a',eau:[[br(['#3c5a3c','#5c7d48','#4a6b40']),4,.7,1]]},
 mountain:{c:'#6e5e58',r:'#a3948a',eau:[[ro(['#62534d','#a8968f']),6,.5,1.1]]}};
const NOMS=Object.keys(T);
const defs=()=>V.map((_,k)=>{const{pt}=bord(k),z=(w,a,b)=>`${ligne(pt,w,()=>0,a,b)} L${pt(b,-1.6).map(f)} L${pt(a,-1.6).map(f)}Z`;
 return `<clipPath id="jv${k}"><polygon points="${PTS}" transform="translate(${PAS[k].map((v,i)=>f(v-[1.73,2][i]))}) scale(1.02)"/></clipPath><clipPath id="jr${k}"><path d="${z(rive(k),-.12,1.12)}"/></clipPath>`}).join('')+`<clipPath id="jg"><polygon points="${PTS}" transform="translate(-.5 -.6) scale(1.006)"/></clipPath><clipPath id="jh"><polygon points="${PTS}"/></clipPath>`;
// rive d'un sol sur l'eau voisine, côté k ; pas de roseaux au bord de la mer
const berge=(nom,k,mer)=>{const t=T[nom],{pt,mir}=bord(k),w=rive(k);sd=103+NOMS.indexOf(nom)*17+k*5;for(let i=0;i<5;i++)rnd();
 let b=`<g clip-path="url(#jv${k})"><g clip-path="url(#jr${k})"><polygon points="${PTS}" transform="${mir}" fill="none" stroke="${t.c}" stroke-width="4"/><use href="#sol-${nom}" transform="${mir}"/></g></g><g clip-path="url(#jv${k})">`+[[-5,11,.35],[-3,7,.5],[-.8,4,.85]].map(([v,l,o])=>trait(ligne(pt,w,()=>v,-.12,1.12),t.r,l,o)).join('')+'</g>',d=[];
 for(const[q,n,a,z]of t.eau)if(!mer||q!==jonc)for(let i=0;i<n;i++){const u=.06+.88*(i+R(.1,.9))/n,[x,y]=pt(u,w(u)+(q===jonc?R(0,3):R(-7,-1)));d.push([y,q(x,y,R(a,z))])}
 return b+d.sort((a,b)=>a[0]-b[0]).map(x=>x[1]).join('')};
// deux eaux, le lac et la mer : la mer est plus sombre, même rive
const EAU={lake:{c:'#5aa0e0',f:['#74b4e6','#86c2ec','#9ed0ee','#b9dfee']},sea:{c:'#1e4a86',f:['#2c62a3','#3d7abb','#5c9bd2','#93c6e8']}};
// eau peu profonde et écume, côté k, le long de la rive du voisin
const eau=(nom,k)=>{const F=EAU[nom].f;const{pt}=bord(k),r=rive((k+3)%6),w=t=>r(1-t),l=v=>ligne(pt,w,()=>v,-.12,1.12,-1);
 return `<g clip-path="url(#jh)">`+[[17,16,F[0],.22],[12,14,F[1],.3],[8,11,F[2],.4],[4,8,F[3],.5]].map(([v,e,c,o])=>trait(l(v),c,e,o)).join('')+`<path d="${l(4.500)}" fill="none" stroke="#f2fbff" stroke-width="1.400" stroke-linecap="round" stroke-dasharray="15 11 8 17 20 13" opacity=".75"/><path d="${l(12)}" fill="none" stroke="#d8eeff" stroke-width="1.200" stroke-linecap="round" stroke-dasharray="9 26 13 31" opacity=".5"/></g>`};
const symboles=()=>defs()+NOMS.flatMap(n=>V.map((_,k)=>`<g id="j-${n}-${k}">${berge(n,k)}</g><g id="j-${n}-${k}-mer">${berge(n,k,1)}</g>`)).join('')+Object.keys(EAU).flatMap(n=>V.map((_,k)=>`<g id="j-${n}-${k}">${eau(n,k)}</g>`)).join('');
// cases : [{t: terrain, x, y}] ; les sols et leur fondu, puis l'eau peu profonde, puis les rives
// Mélange des sols : à chaque point, la part de chaque sol ne dépend que de la distance aux cases voisines. Au bord, moitié-moitié ;
// à LARG de part et d'autre, un seul sol. Le point est d'abord déplacé par une ondulation douce : la limite serpente autour du bord.
// Chaque case reçoit par-dessus son dessin la couleur de ses voisins, plus ou moins opaque : une seule couche, quels que soient les terrains.
const LARG=26,OND=8,N6=[[.5,-.866],[1,0],[.5,.866],[-.5,.866],[-1,0],[-.5,-.866]],lis=x=>{x=Math.max(0,Math.min(1,x));return x*x*(3-2*x)};
const onde=(x,y)=>[OND*(.65*Math.sin(x*.071+y*.043+1.3)+.35*Math.sin(x*-.06+y*.148+.4)),OND*(.65*Math.sin(x*.052-y*.083+4.1)+.35*Math.sin(x*.151+y*.049+2.2))];
const part=(c,x,y)=>{const u=x-c.x-86.603,v=y-c.y-100;let d=-99;for(const n of N6)d=Math.max(d,u*n[0]+v*n[1]-86.603);return lis(.5-d/(2*LARG))};
const rgb=t=>[1,3,5].map(i=>parseInt((T[t]||EAU[t]).c.slice(i,i+2),16)),PX=3,NX=60,NY=68;
const fondu=(c,vs)=>{const l=[c,...vs.filter(v=>v&&!EAU[v.t]===!EAU[c.t])];if(l.every(v=>v.t===c.t))return'';
 const cv=document.createElement('canvas');cv.width=NX;cv.height=NY;const g=cv.getContext('2d'),im=g.createImageData(NX,NY);
 for(let j=0;j<NY;j++)for(let i=0;i<NX;i++){const X=c.x-3.4+(i+.5)*PX,Y=c.y-2+(j+.5)*PX,[a,b]=onde(X,Y);let som=0,moi=0,q=[0,0,0];
  for(const v of l){const p=part(v,X+a,Y+b);som+=p;if(v.t===c.t)moi+=p;else rgb(v.t).forEach((k,n)=>q[n]+=k*p)}
  const o=4*(j*NX+i),e=som-moi;if(e>0){for(let n=0;n<3;n++)im.data[o+n]=q[n]/e;im.data[o+3]=255*e/som}}
 g.putImageData(im,0,0);return `<image href="${cv.toDataURL()}" x="-3.4" y="-2" width="${NX*PX}" height="${NY*PX}" preserveAspectRatio="none"/>`};
// chaque case, sol et fondu ensemble, recouvre d'un cheveu la précédente : pas de filet entre deux cases
const poser=(cases,avec)=>{const cle=(x,y)=>Math.round(x)+','+Math.round(y),par={};cases.forEach(c=>par[cle(c.x,c.y)]=c);const vois=c=>PAS.map(p=>par[cle(c.x+p[0],c.y+p[1])]);
 const a=[],g=(c,k,v)=>a.push([EAU[c.t]?0:1,`<use href="#j-${c.t}-${k}${v.t==='sea'?'-mer':''}" transform="translate(${f(c.x)} ${f(c.y)})"/>`]);
 for(const c of cases)vois(c).forEach((v,k)=>{if(v&&!EAU[v.t]!==!EAU[c.t])g(c,k,v)});
 return cases.map(c=>`<g transform="translate(${f(c.x)} ${f(c.y)})"><g clip-path="url(#jg)"><polygon points="${PTS}" fill="none" stroke="${(T[c.t]||EAU[c.t]).c}" stroke-width="2"/><use href="#sol-${c.t}"/>${avec?fondu(c,vois(c)):''}</g></g>`).join('')+(!avec?[]:a).sort((a,b)=>a[0]-b[0]).map(x=>x[1]).join('')};
return{symboles,poser,NOMS:[...NOMS,...Object.keys(EAU)],PTS}})();
