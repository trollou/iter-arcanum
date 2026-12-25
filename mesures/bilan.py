import collections,math
d=collections.OrderedDict()
for l in open('/home/user/mesures/brut.txt'):
    n,seed,pl,f,rf,sc,rs,w,c,t,tu=l.split(); d.setdefault(n,[]).append((float(f),float(rf),float(sc),float(rs),int(w),int(c)>0,float(t),int(tu)))
for n,v in d.items():
    k=len(v); m=lambda i:sum(x[i] for x in v)/k; w=m(4); se=lambda i:(sum((x[i]-m(i))**2 for x in v)/max(k-1,1)/k)**.5
    print(f"{n:14} n={k:3} Gloire {m(0):.1f}±{se(0):.1f} / {m(1):.1f} score {m(2):.1f}±{se(2):.1f} / {m(3):.1f} gagné {100*w:.0f}%±{100*math.sqrt(w*(1-w)/k):.0f} cité {100*m(5):.0f}% {m(6)/m(7):.2f}s/tour")
