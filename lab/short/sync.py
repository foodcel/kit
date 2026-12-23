# Since 23 Dec 10:29 Roblox refuses a web call of Studio's assistant (429, studio-assistant/v1/skills/assets) for nearly every place that is
# opened on this PC, and the place answers only after the 5 s that Studio's web client rests before it asks once more. Which switch of Roblox ends that?
# Opens a small place again and again, in two Studios in turns: with and without the switch. usage: sync.py nosync|norest [places each]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
JOIN = '503:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6|429:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6'      # Roblox's own value on 23 Dec
REST = JOIN + '|429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::'
flags.SETS |= {'nosync': {'FFlagAssistantSkillsCloudSync': 'False'}, 'norest': {'DFStringHttpRetryOverridesDsv2': REST, 'FStringHttpRetryOverridesDsv2Static': REST}}
P = raw.HERE + 'saved.rbxl'; new = sys.argv[1]; n = int((sys.argv[2:] + ['12'])[0])
with turn(gb=2.2, minutes=4, who='short'), Studio('sync', minutes=5) as A, Studio(new, minutes=5, switches='fps60+' + new) as B:
    r = {A: [], B: []}
    for k in range(n):
        for S in (A, B): t = now(); S.open(P); r[S].append(now() - t); S.close()
    for S in (A, B):
        s = [l for l in open(S.log.f.name, encoding='utf8', errors='replace') if 'skills/assets' in l]; v = sorted(r[S])
        rest = [float(m[1]) for l in s if (m := re.search(r'timeInRetryQueue:([\d.]+)ms', l))]
        print(f"{S.switches}: open {v[len(v) // 2]:.2f} middle {v[-1]:.2f} slowest {v[0]:.2f} fastest, {sum(x > 3 for x in v)} of {len(v)} over 3 s; skills calls refused {len(s)}, of them rested before asking again {sum(x > 100 for x in rest)}", flush=True)
