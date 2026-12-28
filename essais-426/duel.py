import json,statistics as S
w=[];m=[];sc=[[],[]];c=[0,0]
for f,k in(('Da',0),('Db',1)):
    for l in open(f'/tmp/j/res/{f}.jsonl'):
        g=json.loads(l)['seats'];a,b=g[k],g[1-k]
        w.append(.5 if a['won']==b['won'] else float(a['won']));m.append(a['score']-b['score']);sc[0].append(a['score']);sc[1].append(b['score']);c[0]+=a['cities_conquered'];c[1]+=b['cities_conquered']
n=len(w);p=S.mean(w);print('duels',n,'juge gagne %.0f %% ± %.0f'%(100*p,100*(p*(1-p)/n)**.5),'score %.1f contre %.1f (%+.1f ± %.1f)'%(S.mean(sc[0]),S.mean(sc[1]),S.mean(m),S.stdev(m)/n**.5),'cités',c)
