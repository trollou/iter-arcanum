"""fit.py SORTIE|- marge|score dossier[:poids]... : modèle linéaire (48+13 grandeurs, et fois le temps restant), par partie."""
import os
os.environ["OPENBLAS_NUM_THREADS"]="1"
import sys,json,os,glob,collections,numpy as np
BONUS=float(os.environ.get('CITE',0))  # points ajoutés à chacun par cité prise par l'équipe
out,mode=sys.argv[1:3];X=[];Y=[];G=[];W=[]
for a in sys.argv[3:]:
    d,_,w=a.partition(':');w=float(w or 1)
    res={}
    for l in open(f'/tmp/j/res/{d}.jsonl'):
        g=json.loads(l)
        if g['outcome']=='Finished': res[g['seed']]=[s['score']+BONUS*sum(x['cities_conquered'] for x in g['seats']) for s in g['seats']]
    for f in glob.glob(f'/tmp/j/feat/{d}/*'):
        n=int(f.split('/')[-1]);seed,seat=n//10,n%10
        if seed not in res: continue
        s=res[seed];t=s[seat]-(max(s[:seat]+s[seat+1:]) if mode=='marge' else 0)
        for l in open(f):
            r=json.loads(l);X.append(r);Y.append(t-r[0]);G.append(seed);W.append(w)
X=np.array(X,float);Y=np.array(Y,float);G=np.array(G);W=np.array(W)
if mode=='score' and '48' in os.environ.get('N',''): X=X[:,:48]
D=os.environ.get('DROP');K=[i for i in range(X.shape[1]) if D is None or i not in map(int,D.split(','))]
if os.environ.get('KEEP'): K=list(map(int,os.environ['KEEP'].split(',')))
X0=X
u=np.unique(G)
def expand(X): return np.hstack([X[:,K],X[:,K]*X[:,1:2]])
def fit(A,y,w,a):
    m=np.average(A,0,w);s=np.sqrt(np.average((A-m)**2,0,w));ok=s>1e-9;s[~ok]=1;Z=(A-m)/s*ok;b=np.average(y,weights=w)
    H=(Z*w[:,None]).T@Z/w.sum()+a*np.eye(Z.shape[1]);c=np.linalg.solve(H,(Z*w[:,None]).T@(y-b)/w.sum())/s*ok
    return b-m@c,c
A=expand(X);fold={g:i%5 for i,g in enumerate(np.random.RandomState(0).permutation(u))};F=np.array([fold[g] for g in G]);tot=Y+X[:,0]
best=None
for a in ((.1,) if os.environ.get('ONE') else (1e-3,1e-2,3e-2,1e-1,.3)):
    P=np.zeros(len(Y))
    for k in range(5):
        tr=F!=k;b,c=fit(A[tr],Y[tr],W[tr],a);P[~tr]=b+A[~tr]@c
    R=[1-((Y-P)[X[:,2]==r]**2).mean()/tot[X[:,2]==r].var() for r in sorted(set(X[:,2]))]
    e=np.average((Y-P)**2,weights=W)
    print(a,'rmse %.2f'%e**.5,'R2 par manche',' '.join('%.2f'%r for r in R))
    if best is None or e<best[0]: best=(e,a)
b,c=fit(A,Y,W,best[1]);print(len(u),'parties',len(Y),'positions, a',best[1])
n=X.shape[1];ww=np.zeros(2*n);ww[K]=c[:len(K)];ww[[n+k for k in K]]=c[len(K):];c=ww
if out!='-': json.dump(dict(b=b,w=list(c),margin=mode=='marge'),open(out,'w'))
