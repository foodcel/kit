# What lies between the first word of a game and the next ready place? Stops or closes as soon as the game has spoken, and says what Studio answers meanwhile;
# then: which services of the Edit world hold another number of things than before the game?
# usage: after.py [small|big] [rounds]
import sys, os, json, time; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
big = 'big' in sys.argv; rounds = int(([a for a in sys.argv[1:] if a.isdigit()] + ['3'])[0]); PLACE = SCRATCH + 'real-harmless.rbxl' if big else raw.HERE + 'saved.rbxl'
COUNT = 'local o = {} for _, s in game:GetChildren() do o[s.ClassName .. "." .. s.Name] = #s:GetDescendants() end return game:GetService("HttpService"):JSONEncode(o)'
PLANT = 'local s = Instance.new("Script") s.Name = "Hello" s.RunContext = Enum.RunContext.Server s.Source = \'print("HELLO")\' s.Parent = game:GetService("TestService") return 42'
def until(ask, good, t, limit=30):
    "asks again every 10 ms; [(ms since t, how often, what Studio said)]"
    said = []
    while True:
        x = ask(); ms = round((now() - t) * 1000)
        if said and said[-1][2] == x: said[-1][1:2] = [said[-1][1] + 1]; said[-1].append(ms) if len(said[-1]) == 3 else said[-1].__setitem__(3, ms)
        else: said.append([ms, 1, x])
        if good(x) or ms > limit * 1000: return said
        time.sleep(.01)
def show(said): return ' -> '.join(f"{s[0]}{'..' + str(s[3]) if len(s) > 3 else ''} ms x{s[1]} {s[2][:90]!r}" for s in said)
with turn(gb=2.1 if big else 1.8, minutes=4, who='hub', core=True), Studio('after', minutes=4, switches='fps60+norest') as S:
    for n in range(rounds):
        for how in ('stop', 'close'):
            S.behind and S.behind.join(); S.ready or S.open(PLACE); S.ready = None; i = S.id; at = len(S.log.lines)
            before = json.loads(S.L.lua(i, COUNT).wait()); S.L.lua(i, PLANT).wait(); t0 = now()
            go = S.L.fly('start_stop_play', studio_id=i, is_start=True); hello = S.log.find(at, lambda k, x: 'HELLO' in x, 40)
            if not hello: print(n, how, 'the game never spoke', go.t1 and go.text); break
            t = hello[0]; print(f'{n} {how}: the game speaks after {(t - t0) * 1000:.0f} ms', end='; ')
            if how == 'stop':
                said = until(lambda: S.L.fly('start_stop_play', studio_id=i, is_start=False).wait(), lambda x: 'finished yet' not in x, t)
                print('stop:', show(said)); print('   start was answered', go.t1 and round((go.t1 - t) * 1000), 'ms')
                print('   Edit:', show([[*s[:2], s[2][:20], *s[3:]] for s in (until(lambda: S.L.lua(i, 'return 42').wait(), lambda x: x.strip() == '42', t))]))
                after = json.loads(S.L.lua(i, COUNT).wait()); print('   other numbers:', {k: (before.get(k), after.get(k)) for k in {**before, **after} if before.get(k) != after.get(k)})
                t = now()
            print('   close:', show(until(lambda: S.L.fly('close_place', studio_id=i).wait(), lambda x: 'rror' not in x and 'yet' not in x and 'fail' not in x.lower(), t)))
            for a, k, x in S.log.lines[at:]:
                if k == 'HeadlessMcp' and re.search('Started a playtest|Stopped the playtest|Closed |finished', x): print(f'   log {(a - t) * 1000:.0f} ms: {x[:60]}')
            S.id = None; sys.stdout.flush()
