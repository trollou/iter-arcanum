import re,sys
# mk.py out key=value ...  ; note.tiles / note.defenders ajoutés
out=sys.argv[1]; s=open('/home/user/maq/crates/arcanum-players/content/ai/normal.ron').read()
s=re.sub(r'//.*','',s)
s=s.replace("duel_reference_hand: 5.0,","duel_reference_hand: 5.0,\n tiles: 0.0,\n defenders: 0.0,\n %EXTRA%")
s=s.replace("%EXTRA%","").replace("deck_share: 0.5,","deck_share: 0.5,\n siege: 0.0,\n besieging: 1.0,\n night_assaults: true,")
for kv in sys.argv[2:]:
    k,v=kv.split('='); s,n=re.subn(r'(\b%s: )[-\w.]+'%k,r'\g<1>'+v,s,count=1); assert n,k
open(out,'w').write(s)
