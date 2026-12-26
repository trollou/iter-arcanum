"""python3 essais-304/ecrire.py poids.json : écrit difficile.ron, expert.ron et normal.ron avec ces poids."""
import json, re, sys
w = json.load(open(sys.argv[1]))
ai = "crates/arcanum-players/content/ai/"
block = "    weights: {\n" + "".join(f'        "{k}": {v:.4f},\n' for k, v in w.items()) + "    },\n"
for level in ("difficile", "expert"):
    s = open(ai + level + ".ron").read()
    open(f"essais-304/{level}.ron", "w").write(s.replace("    policy: (", block + "    policy: (", 1))
s = open(ai + "normal.ron").read()
for k, v in w.items():
    parts = k.split(".")
    at = 0
    for p in parts[:-1]:
        at = s.index(f"\n{'    ' * (parts.index(p) + 1)}{p}: (", at) + 1
    s = s[:at] + re.sub(rf"(\n\s+{parts[-1]}: )[-\d.]+", lambda m: m.group(1) + f"{v:.4f}", s[at:], count=1)
open("essais-304/normal.ron", "w").write(s)
