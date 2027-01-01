// Jonctions entre terrains (#531). Par terrain et par côté : le débord (s), la lisière posée dessus (0) et la rive (1) ; pour le lac, l'eau peu profonde.
// Aucune ne dépend du voisin : les deux terrains d'un bord suivent la même courbe, propre au côté, et chacun la déborde à son tour.
// Repère du sol : 173,2 x 200. Côtés : 0 nord-est, 1 est, 2 sud-est, 3 sud-ouest, 4 ouest, 5 nord-ouest.
const jonctions=(()=>{
let sd=1;const rnd=()=>{sd=(sd*16807)%2147483647;return sd/2147483647},R=(a,b)=>a+(b-a)*rnd(),f=n=>+n.toFixed(1),pick=a=>a[Math.floor(rnd()*a.length)];
const V=[[86.603,0],[173.205,50],[173.205,150],[86.603,200],[0,150],[0,50]],PTS=V.map(p=>p.join(',')).join(' ');
const PAS=[[86.603,-150],[173.205,0],[86.603,150],[-86.603,150],[-173.205,0],[-86.603,-150]];
const PH=[[1.2,2.8],[1.2,2.8],[4.1,.6]],RI=[.4,2.1,3.3,5.2,1.3,4.4];
const sec=k=>t=>{const c=(k,t)=>t<=0||t>=1?0:Math.pow(Math.sin(Math.PI*t),.45)*(8*Math.sin(t*7.5+PH[k][0])+4*Math.sin(t*17+PH[k][1])+2*Math.sin(t*31+PH[k][0]));return k<3?c(k,t):-c(k-3,1-t)};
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
const tache=(x,y,r,c)=>{const p=[];for(let i=0;i<9;i++){const a=i/9*6.283,q=r*R(.7,1.2);p.push([x+Math.cos(a)*q*1.3,y+Math.sin(a)*q*.8])}const m=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2];let d=`M${m(p[8],p[0]).map(f)}`;for(let i=0;i<9;i++)d+=` Q${p[i].map(f)} ${m(p[i],p[(i+1)%9]).map(f)}`;return `<path d="${d}Z" fill="${c}" opacity=".85"/>`};
// recettes : c = couleur qui se fond chez le voisin, r = rive, t = îlots, puis ce qui pousse ou traîne au bord [dessin, nombre, tailles]
const VERT=['#6fa53c','#8cc152','#5c9136'],SEC=['#a8a04a','#8a8238'];
const br=c=>(x,y,s)=>brin(x,y,s,c),ga=c=>(x,y,s)=>galet(x,y,s,c),ro=c=>(x,y,s)=>roc(x,y,s,c);
const T={
 plains:{c:'#a5d36a',r:'#d2c58a',t:['#a9cf68','#b9c968'],d:[[br(VERT),7,.55,.95]],eau:[[br(VERT),5,.6,1],[jonc,2,.8,1],[ga(['#8c8672','#c9c4b2']),2,.7,1]]},
 forest:{c:'#2f6a30',r:'#a9a46c',t:['#3a7539','#2f6a30'],d:[[br(['#3e8040','#57a257','#2f6a38']),8,.6,1.05]],eau:[[br(['#3e8040','#57a257','#2f6a38']),5,.7,1.05],[jonc,2,.8,1],[ga(['#8c8672','#c9c4b2']),2,.7,1]]},
 hills:{c:'#c9a15e',r:'#d8bd86',t:['#c9a15e','#bfa35c'],d:[[br(['#7e8f3e','#98a54c','#68782f']),5,.5,.8],[ga(['#a07c4c','#dcc59a']),3,.6,1]],eau:[[br(['#7e8f3e','#98a54c','#68782f']),3,.5,.8],[ga(['#a07c4c','#dcc59a']),4,.7,1.1]]},
 desert:{c:'#ead58a',r:'#cdb47a',t:['#e6d28a','#dcc77e'],d:[[br(SEC),4,.45,.7]],eau:[[br(SEC),2,.5,.65],[ga(['#a98548','#dcc28a']),4,.6,1.1]]},
 wasteland:{c:'#9a9580',r:'#bdb69c',t:['#a19c86','#8f8a75'],d:[[ro(['#6a6452','#c4bfab']),4,.4,.8],[br(['#8f8550','#736a3c']),2,.45,.65]],eau:[[ro(['#6a6452','#c4bfab']),5,.4,.9]]},
 swamp:{c:'#5e7d6b',r:'#86936a',t:['#5e7d6b','#4f6f5c'],d:[[br(['#3c5a3c','#5c7d48','#4a6b40']),5,.6,1],[jonc,1,.7,.85]],eau:[[br(['#3c5a3c','#5c7d48','#4a6b40']),4,.7,1],[jonc,4,.8,1]]},
 mountain:{c:'#6e5e58',r:'#a3948a',t:['#6e5e58','#857470'],d:[[ro(['#62534d','#a8968f']),7,.4,1]],eau:[[ro(['#62534d','#a8968f']),6,.5,1.1]]}};
const NOMS=Object.keys(T);
const defs=()=>V.map((_,k)=>{const{pt}=bord(k),z=(w,a,b)=>`${ligne(pt,w,()=>0,a,b)} L${pt(b,-.7).map(f)} L${pt(a,-.7).map(f)}Z`;
 return `<clipPath id="jv${k}"><polygon points="${PTS}" transform="translate(${PAS[k].map((v,i)=>f(v-[1.04,1.2][i]))}) scale(1.012)"/></clipPath><clipPath id="js${k}"><path d="${z(sec(k),0,1)}"/></clipPath><clipPath id="jr${k}"><path d="${z(rive(k),-.12,1.12)}"/></clipPath>`}).join('')+`<clipPath id="jh"><polygon points="${PTS}"/></clipPath>`;
// bande d'un terrain sur son voisin de côté k ; eau : le voisin est un lac
const bande=(nom,k,eau,bas)=>{const t=T[nom],{pt,mir}=bord(k),w=eau?rive(k):sec(k);sd=100+NOMS.indexOf(nom)*17+k*5+(eau?3:0);for(let i=0;i<5;i++)rnd();
 const sous=`<g clip-path="url(#jv${k})"><g clip-path="url(#j${eau?'r':'s'}${k})"><use href="#sol-${nom}" transform="${mir}"/></g></g>`,env=v=>u=>v*Math.min(1,.3+1.6*Math.sin(Math.PI*Math.max(0,Math.min(1,u))));
 if(bas)return sous;
 let b=eau?sous:'',d=[];
 if(eau)b+=`<g clip-path="url(#jv${k})">`+[[-5,11,.35],[-3,7,.5],[-.8,4,.85]].map(([v,l,o])=>trait(ligne(pt,w,()=>v,-.12,1.12),t.r,l,o)).join('')+'</g>';
 else{b+=[[7,15],[5.5,12],[4,9],[2.5,6.500],[1.2,4]].map(([v,l])=>trait(ligne(pt,w,env(v),0,1),t.c,l,.16)).join('');
  for(let i=0;i<7;i++){const u=R(.1,.92),[x,y]=pt(u,w(u)+R(6,15));b+=tache(x,y,R(1.5,3.6),pick(t.t))}}
 for(const[q,n,a,z]of eau?t.eau:t.d)for(let i=0;i<n;i++){const u=.06+.88*(i+R(.1,.9))/n,[x,y]=pt(u,w(u)+(eau?(q===jonc?R(0,3):R(-7,-1)):R(-7,6)));d.push([y,q(x,y,R(a,z))])}
 return b+d.sort((a,b)=>a[0]-b[0]).map(x=>x[1]).join('')};
// eau peu profonde et écume du lac, côté k, le long de la rive du voisin
const eau=k=>{const{pt}=bord(k),r=rive((k+3)%6),w=t=>r(1-t),l=v=>ligne(pt,w,()=>v,-.12,1.12,-1);
 return `<g clip-path="url(#jh)">`+[[17,16,'#74b4e6',.22],[12,14,'#86c2ec',.3],[8,11,'#9ed0ee',.4],[4,8,'#b9dfee',.5]].map(([v,e,c,o])=>trait(l(v),c,e,o)).join('')+`<path d="${l(4.500)}" fill="none" stroke="#f2fbff" stroke-width="1.400" stroke-linecap="round" stroke-dasharray="15 11 8 17 20 13" opacity=".75"/><path d="${l(12)}" fill="none" stroke="#d8eeff" stroke-width="1.200" stroke-linecap="round" stroke-dasharray="9 26 13 31" opacity=".5"/></g>`};
const symboles=()=>defs()+NOMS.flatMap(n=>V.flatMap((_,k)=>[0,1].map(e=>`<g id="j-${n}-${k}-${e}">${bande(n,k,e)}</g>`).concat(`<g id="j-${n}-${k}-s">${bande(n,k,0,1)}</g>`))).join('')+V.map((_,k)=>`<g id="j-lake-${k}">${eau(k)}</g>`).join('');
// cases : [{t: terrain, x, y}] ; d'abord l'eau, puis les bandes
const poser=cases=>{const par={};cases.forEach(c=>par[Math.round(c.x)+','+Math.round(c.y)]=c);let a='',s='',b='';
 for(const c of cases)PAS.forEach((p,k)=>{const v=par[Math.round(c.x+p[0])+','+Math.round(c.y+p[1])];if(!v||v.t===c.t)return;const g=`<use href="#j-${c.t}-${k}${c.t==='lake'?'':v.t==='lake'?'-1':'-0'}" transform="translate(${f(c.x)} ${f(c.y)})"/>`;if(c.t==='lake')a+=g;else{b+=g;if(v.t!=='lake')s+=g.replace('-0"','-s"')}});return a+s+b};
return{symboles,poser,NOMS:[...NOMS,'lake'],PTS,teinte:n=>T[n]?T[n].c:'#5aa0e0'}})();
