import re,statistics as S,sys
L=lambda n:{(m[1],m[2],m[3]):(int(m[4]),int(m[5])) for m in re.finditer(r'(\w+)-\S+ M(\d) chance (\d+) score (\d+) cités (\d)',open('/tmp/j/bench/'+n).read())}
a,b=L('h'),L('hs2f')
for M in('3','4','5',''):
    K=[k for k in a if k in b and (not M or k[1]==M)];g=[b[k][0]-a[k][0] for k in K]
    print('M'+M,len(K),'score %.1f -> %.1f (%+.1f ± %.1f)'%(S.mean(a[k][0] for k in K),S.mean(b[k][0] for k in K),S.mean(g),S.stdev(g)/len(g)**.5),'cités',sum(a[k][1] for k in K),sum(b[k][1] for k in K))
