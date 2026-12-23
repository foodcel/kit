# The web call of Studio's assistant (studio-assistant/v1/skills/assets) that makes 1 place in 5 wait: does Roblox's switch FFlagAssistantSkillsCloudSync end it?
# Opens a small place again and again, in two Studios in turns: with and without the switch. usage: sync.py [places each]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
flags.SETS['nosync'] = {'FFlagAssistantSkillsCloudSync': 'False'}
P = raw.HERE + 'saved.rbxl'; n = int((sys.argv[1:] + ['20'])[0])
with turn(gb=2.2, minutes=3, who='short'), Studio('sync', minutes=4) as A, Studio('nosync', minutes=4, switches='fps60+nosync') as B:
    r = {A: [], B: []}; web = {}
    for k in range(n):
        for S in (A, B):
            a = len(S.log.lines); t = now(); S.open(P); r[S].append(now() - t); S.close()
    for S in (A, B):
        s = open(S.log.f.name, encoding='utf8', errors='replace').read(); v = sorted(r[S])
        print(f"{S.switches}: open {v[len(v) // 2]:.2f} middle {v[-1]:.2f} slowest {v[0]:.2f} fastest, {sum(x > 1 for x in v)} of {len(v)} over 1 s; skills calls refused {len(re.findall('skills/assets', s))}; tools on the link {len(S.L.rpc('tools/list', {}).get('result', {}).get('tools', []))}; works: {S.host is not None}")
