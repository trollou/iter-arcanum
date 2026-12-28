"""Expert avec et sans le juge : Coopération éclair (EC0/EC2) et duel (EDa/EDb), graines 99000."""
import json,os,statistics as S,sys
# Un dossier (un fichier par série) ou un seul fichier (champ `series`) ; plusieurs se cumulent.
R=sys.argv[1:] or ['/tmp/j/res']
def L(n):
    o={}
    for r in R:
        p=f'{r}/{n}.jsonl' if os.path.isdir(r) else r
        if os.path.exists(p): o.update({g['seed']:g for g in map(json.loads,open(p)) if g['series'] in(None,n)})
    return o
def e(d): return f'{S.mean(d):+.2f} ± {S.stdev(d)/len(d)**.5:.2f}' if len(d)>1 else '?'
b,t=L('EC0'),L('EC3') or L('EC2');K=sorted(b.keys()&t.keys())
F=dict(score=lambda g:S.mean(s['score'] for s in g['seats']),gloire=lambda g:S.mean(s['fame'] for s in g['seats']),cites=lambda g:sum(s['cities_conquered'] for s in g['seats']),gagnees=lambda g:float(all(s['won'] for s in g['seats'])),decouvertes=lambda g:g['cities_revealed'],combats=lambda g:S.mean(s['fights_won'] for s in g['seats']),unites=lambda g:S.mean(s['units_recruited'] for s in g['seats']),calcul=lambda g:sum(s['thinking_us'] for s in g['seats'])/1e6)
print('coop, paires',len(K))
for m,h in F.items():
    if len(K)>1: print(f"  {m:12}{S.mean(h(b[k]) for k in K):8.2f} -> {S.mean(h(t[k]) for k in K):8.2f}  {e([h(t[k])-h(b[k]) for k in K])}")
P=[(g['seats'][i],g['seats'][1-i],g) for n,i in(('EDa',0),('EDb',1)) for g in L(n).values()]
w=[.5 if a['won']==c['won'] else float(a['won']) for a,c,_ in P]
print('duel, parties',len(w))
if len(w)>1:
    print(f"  victoires du juge {100*S.mean(w):.0f} % ± {100*S.stdev(w)/len(w)**.5:.0f}")
    for m in('score','fame','cities_conquered','fights_won','units_recruited'): print(f"  {m:18}{S.mean(a[m] for a,_,_ in P):7.2f} contre {S.mean(c[m] for _,c,_ in P):7.2f}  {e([a[m]-c[m] for a,c,_ in P])}")
print('anomalies',[ (g['seed'],g['outcome']) for n in('EC0','EC2','EC3','EDa','EDb') for g in L(n).values() if g['outcome']!='Finished'])
