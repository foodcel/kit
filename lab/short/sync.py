# Since 23 Dec 10:29 Roblox refuses a web call of Studio's assistant (429, studio-assistant/v1/skills/assets) for nearly every place that is
# opened on this PC, and the place answers only after the 5 s that Studio's web client rests before it asks once more. Which switch of Roblox ends that?
# Each set of switches gets a Studio of its own that opens a small place a few times. usage: sync.py [set...]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
JOIN = '503:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6|429:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6'      # Roblox's own value on 23 Dec
REST = JOIN + '|429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::'
SETS = {'as it is': {}, 'norest': {'DFStringHttpRetryOverridesDsv2': REST, 'FStringHttpRetryOverridesDsv2Static': REST}, 'noheader': {'DFFlagHttpRetryOnExplicitHeader': 'False'},
        'after1': {'DFIntHttpMaxRetryAfterSec': '1'}, 'noskills': {'FFlagAssistantUserSkills': 'False', 'FFlagAssistantSkillImport': 'False'}, 'nosync': {'FFlagAssistantSkillsCloudSync': 'False'}}
P = raw.HERE + 'saved.rbxl'
with turn(gb=1.2, minutes=4, who='short'):
    for name in sys.argv[1:] or [*SETS, 'as it is']:
        flags.SETS[name] = SETS[name]
        with Studio('sync', minutes=2, switches='fps60' + ('+' + name if SETS[name] else '')) as S:
            r = []
            for k in range(3): t = now(); S.open(P); r.append(now() - t); S.close()
            s = [l for l in open(S.log.f.name, encoding='utf8', errors='replace') if 'skills/assets' in l]; rest = [float(m[1]) for l in s if (m := re.search(r'timeInRetryQueue:([\d.]+)ms', l))]
            print(f"{name}: opens {' '.join(f'{x:.2f}' for x in r)} s; skills calls refused {len(s)}, rested {[round(x / 1000, 1) for x in rest]} s", flush=True)
