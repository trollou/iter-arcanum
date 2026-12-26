#!/usr/bin/env python3
"""Essai #402 : bilan des lignes ASSAUT et REPONSES de la sortie d'erreur de l'arène (ASSAUTS=1), lue sur stdin."""
import sys,json,collections
R=[];rep=collections.Counter()
for l in sys.stdin:
    i=l.find('ASSAUT {')
    if i>=0: R.append(json.loads(l[i+7:]))
    i=l.find('REPONSES ')
    if i>=0:
        w=l[i:].split();rep.update(oui=int(w[2]),non=int(w[4]),renonce=int(w[6]))
print('réponses',dict(rep))
for lab,S in [('tous',R)]+[(x,[r for r in R if r['role']==x]) for x in('initiateur','invité','seul')]+[('à deux',[r for r in R if r['role']!='seul'])]:
    n=len(S)
    if not n: continue
    z=[r for r in S if not r['vaincus']]
    win=[r for r in S if (r['estime'] or 0)>0]
    print(f"{lab}: {n} combats, {len(z)} sans vaincu ({100*len(z)/n:.0f} %), {sum(r['vaincus'] for r in S)/n:.2f} vaincus et {sum(r['apres']-r['blessures'] for r in S)/n:.1f} Blessures par combat ; estimés gagnables {len(win)}, dont sans vaincu {sum(not r['vaincus'] for r in win)}")
