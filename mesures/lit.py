import sys,glob,re
from collections import defaultdict
for n in sys.argv[1:]:
    v=[];sr=0;games=0
    for f in glob.glob(f'/home/user/mesures/det/{n}-*.txt'):
        games+=1; seen={}
        for l in open(f):
            if not l.startswith('DET'): continue
            _,r,t,s,k,m=l.split()
            if (r,t) not in seen: seen[r,t]=len(v); v.append(0)
            v[seen[r,t]]+=float(s)
    v=sorted(v); c=len(v)
    if c: print(n,games,'parties',c,'tours : moyenne %.2f p90 %.2f p95 %.2f p99 %.2f max %.2f ; >5 s : %d, >15 s : %d'%(sum(v)/c,v[int(c*.9)],v[int(c*.95)],v[int(c*.99)],v[-1],sum(x>5 for x in v),sum(x>15 for x in v)))
