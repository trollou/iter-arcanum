import subprocess,random,os,sys
random.seed(int(sys.argv[1])); K=int(sys.argv[2]); S=int(sys.argv[3])
# clé: (base, facteur min, max)
P=dict(level_progress=(3,.7,4),wound_in_hand=(-1,.4,1.6),expected_wound=(-1.5,.4,1.3),units=(3,.6,1.5),round_reserve=(.1,.3,4),reputation=(.5,.5,2),crystals=(.5,.4,2),cards=(1,.7,1.8),skill_value=(3,.6,2),exploration=(2.5,.4,1.6),combat=(1,.7,1.6),recruitment=(1,.6,2),runner_up=(.25,.2,2.5),reach=(20,.5,1.5),deck_share=(.5,.6,1.8),urgency=(1,.3,1.7),city_reward=(10,.6,2),ready_units=(.2,.5,3))
import math
def make(name,d):
    subprocess.run(['python3','/tmp/mk.py',f'/tmp/v/{name}.ron']+[f'{k}={v:.3f}' for k,v in d.items()],check=True)
def run(name,seed,n):
    o=subprocess.run(['/home/user/maq/target/release/examples/essai_cites','solo',f'/tmp/v/{name}.ron',str(seed),str(n)],env={**os.environ,'STOP':'4'},capture_output=True,text=True).stdout
    c=[float(x) for x in next(l for l in o.split('\n') if l.startswith('3 (')).split(')')[1].split('|')]
    return c[0]+c[3]+c[4], c[0],c[1],c[3],c[4],c[5]
def show(t,n,r,d={}): print(t,n,[round(x,1) for x in r],{k:round(v,2) for k,v in d.items()},flush=True)
C={'cem0':{}}
for i in range(1,K):
    d={}
    for k,(b,lo,hi) in P.items():
        if random.random()<.5: d[k]=min(1.0,b*math.exp(random.uniform(math.log(lo),math.log(hi)))) if k in('runner_up','deck_share') else b*math.exp(random.uniform(math.log(lo),math.log(hi)))
    C[f'cem{i}']=d
R={}
for n,d in C.items():
    make(n,d); R[n]=run(n,S,24); show('A',n,R[n],d)
top=sorted((n for n in C if n!='cem0'),key=lambda n:-R[n][0])[:5]
R2={n:run(n,S+1000,64) for n in ['cem0']+top}
for n,r in R2.items(): show('B',n,r)
top=sorted(top,key=lambda n:-R2[n][0])[:2]
for n in ['cem0']+top: show('C',n,run(n,S+2000,100),C[n])
