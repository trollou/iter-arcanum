#!/usr/bin/env python3
"""Relevé des assauts de cité (essai #402) : chaque part estimée à la proposition, à la réponse, après le tirage et à
l'entrée, puis les défenseurs vaincus et les Blessures prises.

Usage : arena --scenario blitz-cooperation --seats hard,hard --seed 20000 --games 24 --traces t
        scripts/assauts2.py t
"""
import json,glob,sys,collections
def key(h): return (h['q'],h['r'])
def cities(v): return {key(c[0]):c[1] for c in v['cities']}
def wounds(v):
    return sum('Wound' in json.dumps(c['card']) for z in('hand','discard','deck_cards','play_area') for c in v[z])+sum(u['wounds'] for u in v['units'])
def load(f):
    L=[json.loads(l) for l in open(f)]
    return L if L and L[-1]['type']=='result' else None
def name(a): return a if isinstance(a,str) else next(iter(a))
def study(L):
    """Les combats de la partie, un par héros entré dans une cité ou qui y a renoncé."""
    F=[];est={};cur={}
    ds=[l for l in L if l['type']=='decision']
    for l in ds:
        v=l['view'];p=l['player'];a=l['legal_actions'][l['chosen']];n=name(a);e=l.get('assault')
        ca=v['cooperative_assault']
        if n=='ProposeCooperativeAssault': est={('propose',p):e[1]};est['p']=p
        elif n=='AnswerCooperativeAssault': est[('answer',p)]=e[1];est['yes']=a[n]['accept'];F.append(dict(kind='reponse',oui=a[n]['accept'],val=e[1],main=len(v['hand'])))
        elif e and e[0]=='drawn' and ('drawn',p) not in est: est[('drawn',p)]=e[1]
        if n=='GiveUpCooperativeAssault':
            F.append(dict(kind='renonce',role='initiateur' if ca['initiator']==p else 'invité',tire=est.get(('drawn',p))))
        c=v['combat'];s=v['assault']
        inside=s and key(s['site']) in cities(v)
        k=(v['round'],v['turn'],p)
        if inside:
            r=cur.get(k)
            if r is None:
                hx=key(s['site']);ct=cities(v)[hx]
                r=cur[k]=dict(kind='combat',seed=l['seed'],k=k,coop=bool(ca),role=('initiateur' if ca['initiator']==p else 'invité') if ca else 'seul',niv=v['level'],cite=ct['level'],main=len(v['hand']),utiles=sum('Wound' not in json.dumps(x['card']) for x in v['hand']),w0=wounds(v),vaincus=0,face=0,entree=None,propose=est.get(('propose',p)),reponse=est.get(('answer',p)),tire=est.get(('drawn',p)) if ca else None,assomme=False)
                F.append(r)
            if e and e[0]=='entry' and r['entree'] is None: r['entree']=e[1]
            r['w1']=wounds(v)
            if c:
                E=[x for x in c['enemies'] if x['city']]
                r['face']=max(r['face'],len(E));r['vaincus']=max(r['vaincus'],sum(x['defeated'] for x in E))
    return F
if __name__=='__main__':
    files=sorted(glob.glob(sys.argv[1]+'/*.jsonl'));A=[];G=[];n=0
    for f in files:
        L=load(f)
        if not L: continue
        n+=1;A+=study(L);G.append(L[-1])
    C=[r for r in A if r['kind']=='combat']
    if '-v' in sys.argv:
        for r in A: print(r)
    print('parties',n,'réponses',collections.Counter((r['oui'],None if r['val'] is None else r['val']>0) for r in A if r['kind']=='reponse'),'renoncements',sum(r['kind']=='renonce' for r in A))
    for lab,R in [('tous',C)]+[(x,[r for r in C if r['role']==x]) for x in('initiateur','invité','seul')]:
        m=len(R)
        if not m: continue
        M=lambda k:round(sum((r[k] or 0) for r in R)/m,2)
        print(f"{lab:11} combats {m} sans vaincu {sum(r['vaincus']==0 for r in R)} vaincus/combat {M('vaincus')} face {M('face')} Blessures {round(sum(r['w1']-r['w0'] for r in R)/m,2)} main {M('main')} utiles {M('utiles')}")
        for k in('reponse','tire','entree'):
            for t in('perdu','gagnable'):
                S=[r for r in R if (r[k] is None or r[k]<=0)==(t=='perdu')]
                if k=='reponse' and lab!='invité' or k=='tire' and lab=='seul': continue
                if S: print(f"      {k} {t}: {len(S)}, sans vaincu {sum(r['vaincus']==0 for r in S)}, vaincus {sum(r['vaincus'] for r in S)}")
