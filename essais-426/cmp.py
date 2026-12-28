import json,sys,statistics as S
def L(n): return {(g['seed'],tuple(x.split('=')[0] for x in g['players']) if 0 else 0):g for g in map(json.loads,open(f'/tmp/j/res/{n}.jsonl'))}
b=L(sys.argv[1])
for n in sys.argv[2:]:
    t=L(n);K=[k for k in b if k in t];o=[]
    f=dict(score=lambda g:g['seats'][0]['score'],gloire=lambda g:S.mean(s['fame'] for s in g['seats']),rev=lambda g:g['cities_revealed'],unites=lambda g:S.mean(s['units_recruited'] for s in g['seats']),cites=lambda g:sum(s['cities_conquered'] for s in g['seats']),gagne=lambda g:float(bool(g['seats'][0]['won'])),temps=lambda g:sum(s['thinking_us'] for s in g['seats'])/1e6)
    for m,h in f.items():
        d=[h(t[k])-h(b[k]) for k in K];o.append(f"{m} {S.mean(h(b[k]) for k in K):.2f}->{S.mean(h(t[k]) for k in K):.2f} ({S.mean(d):+.2f}±{S.stdev(d)/len(d)**.5:.2f})")
    print(n,len(K),' | '.join(o))
