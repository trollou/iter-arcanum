#!/usr/bin/env python3
"""Relevé des combats de cité dans des traces de l'arène (essai, branche jamais fusionnée).

Usage : arena --scenario blitz-cooperation --seats hard,hard --seed 20000 --games 24 --traces t
        scripts/assauts.py t/*.jsonl
"""
import json,glob,sys,collections
def cities(v): return {(c[0]['q'],c[0]['r']):c[1] for c in v['cities']}
def wounds(v):
    return sum('Wound' in json.dumps(c['card']) for z in('hand','discard','deck_cards','play_area') for c in v[z])+sum(u['wounds'] for u in v['units'])
rows=[];props=collections.Counter()
games=set()
for f in sys.argv[1:]:
    A={}
    try: L=[json.loads(l) for l in open(f)]
    except Exception: continue
    if L[-1]['type']!='result': continue
    games.add(f)
    turn={}
    for l in L:
        if l['type']!='decision':continue
        v=l['view'];k=(v['round'],v['turn'],l['player'])
        a=l['legal_actions'][l['chosen']]; a=a if isinstance(a,str) else next(iter(a))
        if 'ooperativeAssault' in a: props[a+(str(l['legal_actions'][l['chosen']].get(a)) if a.startswith('Answer') else '')]+=1
        turn.setdefault(k,len(v['hand']))
        s=v['assault']
        if not s: continue
        h=(s['site']['q'],s['site']['r'])
        if h not in cities(v): continue
        r=A.setdefault(k,dict(f=f[-10:-6],k=k,niv=v['level'],cite=cities(v)[h]['level'],debut=turn[k],main=len(v['hand']),w0=wounds(v),wmain=sum('Wound' in json.dumps(c['card']) for c in v['hand']),unites=sum(u['ready'] and not u['wounds'] for u in v['units']),deja=len(cities(v)[h]['shields']),coop=bool(v['cooperative_assault']),vaincus=0,face=0))
        r['w1']=wounds(v)
        c=v['combat']
        if c:
            e=[e for e in c['enemies'] if e['city']]
            r['face']=max(r['face'],len(e)); r['autres']=len(c['enemies'])-len(e)
            r['vaincus']=max(r['vaincus'],sum(e_['defeated'] for e_ in e))
    rows+=A.values()
for r in rows[:14]: print(r)
n=len(rows); m=lambda g:sum(g)/max(1,n)
print('parties',len(games),'combats',n,props)
for lab,R in [('tous',rows)]+[(f'niveau {x}',[r for r in rows if r['niv']==x]) for x in range(1,9)]+[('coop',[r for r in rows if r['coop']]),('seul',[r for r in rows if not r['coop']])]:
    if R:
        n=len(R); M=lambda g:round(sum(g)/n,2)
        print(lab,n,'zéro vaincu',sum(r['vaincus']==0 for r in R),'vaincus',M(r['vaincus'] for r in R),'face',M(r['face'] for r in R),'bless',M(r['w1']-r['w0'] for r in R),'main',M(r['main'] for r in R),'dont bless',M(r['wmain'] for r in R),'main début',M(r['debut'] for r in R),'unités',M(r['unites'] for r in R))
