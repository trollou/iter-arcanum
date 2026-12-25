import sys
def gen(name,h=2,r=24,t=72,n=40,m=1.0,beam=2,cb=8,dn=2,ds=1,strat="ceaR"):
    S={'c':"city_reward: 4.0, expected_wound: 0.5",'R':"recruitment: 3.0",'e':"exploration: 2.5",'a':"expected_wound: 0.4"}
    st="".join(f"(destinations: {ds}, {S[k]})," for k in strat)
    open(f"mesures/{name}.ron","w").write(f"(destinations: {dn}, strategies: [{st}], rollouts: {r}, rollouts_per_turn: {t}, horizon: {h}, margin: {m}, policy: (horizon: None, beam_width: {beam}, combat_beam_width: {cb}, max_nodes: {n}, noise: 0.0))")
gen("a_h2")                       # référence
gen("b_h3",h=3,r=24,t=72)
gen("c_h2n20",n=20,beam=1,cb=4)
gen("d_h3n20",h=3,n=20,beam=1,cb=4)
gen("e_h3r48",h=3,r=48,t=144)
gen("f_h2r48",h=2,r=48,t=144)
gen("x_h3r160",h=3,r=160,t=480,n=40,dn=3,ds=2)
gen("g_h3r48n20",h=3,r=48,t=144,n=20,beam=1,cb=4)
gen("m_h3r48n150",h=3,r=48,t=144,n=150,m=0.0)
gen("h5r48n20",h=5,r=48,t=144,n=20,beam=1,cb=4)
gen("d0",h=3,r=24,t=72,n=20,beam=1,cb=4,m=0.0)
gen("g0",h=3,r=48,t=144,n=20,beam=1,cb=4,m=0.0)
gen("m1",h=3,r=48,t=144,n=150,m=1.0)
gen("n400",h=3,r=48,t=144,n=400,beam=4,cb=16,m=1.0)
gen("m1r128",h=3,r=128,t=384,n=150,m=1.0)
gen("m1h5",h=5,r=48,t=144,n=150,m=1.0)
gen("m1wide",h=3,r=96,t=288,n=150,m=1.0,dn=4,ds=2)
