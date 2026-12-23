# One small and one big place, step by step, with Studio's own log beside our clock. usage: look.py [small|big] [play]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from probe import *
kind = sys.argv[1] if len(sys.argv) > 1 else 'small'; play = 'play' in sys.argv
with turn(gb=2.1, minutes=3, who='short'), Warm('look', minutes=3) as S:
    L = S.L; ev = []; print('log found:', bool(S.log), 'pid', S.pid); time.sleep(2)
    print('tools round trip:', [round((lambda c: (c.wait(), c.t1 - c.t0)[1])(L.fly('list_roblox_studios')) * 1000, 1) for _ in range(5)], 'ms')
    for k in range(3):
        p = S.copy(kind); _, a = S.lines(); w0 = time.time(); th0 = threads(S.pid); c0 = S.cpu(); t = now(); ev = []
        def at(x, tt=None): ev.append((round(((tt or now()) - t) * 1000), x))
        o = L.fly('open_place', studio_id=S.host, file_path=p); seen = None; first = None; tries = []
        while not first:
            if not seen:
                c = L.fly('list_roblox_studios'); c.wait(); j = json.loads(c.text); x = [s for s in j['studios'] if os.path.basename(p) in json.dumps(s)]
                if x: seen = x[0]['id']; at('in the list: ' + json.dumps({k: v for k, v in x[0].items() if k != 'file'})[:300], c.t1)
            if seen:
                c = L.lua(seen, 'return #game:GetDescendants()'); c.wait(); tries.append((round((c.t0 - t) * 1000), round((c.t1 - t) * 1000), c.text[-90:]))
                if not c.text.startswith('ERR') and c.text.strip().isdigit(): first = c
            if o.t1 and not seen: seen = json.loads(o.text)['studio_id']
            time.sleep(.005)
        at('first right call ' + first.text, first.t1); o.wait(); at('open_place: ' + re.sub(r'"file[^,]*,', '', o.text)[:300], o.t1)
        ev.append((0, f'tries {tries[:3]} .. {tries[-3:]} ({len(tries)})')); at('cpu %.2f core-s; %s' % (S.cpu() - c0, busiest(th0, threads(S.pid))))
        i = json.loads(o.text)['studio_id']; th0 = threads(S.pid); c0 = S.cpu()
        rt = []
        for _ in range(5): c = L.lua(i, 'return 1'); c.wait(); rt.append(round((c.t1 - c.t0) * 1000, 1))
        at(f'5 calls: {rt} ms')
        c = L.lua(i, 'Instance.new("Part",workspace).Name="Mine" return #workspace:GetChildren()'); c.wait(); at('edit ' + c.text, c.t1)
        if play:
            tp = now(); g = L.fly('start_stop_play', studio_id=i, is_start=True); at('play asked'); done = {}
            while len(done) < 2:
                for wd in ('Server', 'Client'):
                    if wd not in done:
                        c = L.lua(i, 'local R=game:GetService("RunService") return tostring(R:IsServer())..tostring(R:IsClient())..tostring(R:IsRunning()).." loaded "..tostring(game:IsLoaded()).." players "..#game.Players:GetPlayers()', wd); c.wait()
                        if 'loaded' in c.text and not c.text.startswith('ERR') and 'rror' not in c.text: done[wd] = 1; at(wd + ' ' + c.text[:100], c.t1)
                        elif f'E{wd}' not in done and c.text[-60:] != getattr(S, 'last' + wd, ''): setattr(S, 'last' + wd, c.text[-60:]); at(wd + ' says ' + c.text[:160], c.t1)
                time.sleep(.005)
            g.wait(); at('start_stop_play: ' + g.text[:200], g.t1); at('cpu %.2f core-s; %s' % (S.cpu() - c0, busiest(th0, threads(S.pid)))); time.sleep(.5)
        th0 = threads(S.pid); c0 = S.cpu(); at('close asked'); c = L.fly('close_place', studio_id=i); back = None
        while not back:
            q = L.fly('list_roblox_studios'); q.wait()
            if any(s['id'] == S.host and 'not open' in json.dumps(s).lower() for s in json.loads(q.text)['studios']): back = 1; at('empty again in the list', q.t1)
            time.sleep(.005)
        c.wait(); at('close_place: ' + c.text[:200], c.t1); at('cpu %.2f core-s; %s' % (S.cpu() - c0, busiest(th0, threads(S.pid))))
        rows, _ = S.lines(a)
        import datetime
        for ck, sec, tid, cat, txt in rows:
            try: q = datetime.datetime.fromisoformat(ck.replace('Z', '+00:00')).timestamp() - w0
            except ValueError: continue
            ev.append((round(q * 1000), f'      LOG {tid} [{cat}] {txt[:150]}'))
        with open(f'{SCRATCH}look-{kind}-{"play" if play else "edit"}-{k}.txt', 'w', encoding='utf8') as f:
            for x in sorted(ev, key=lambda x: x[0]): f.write(f'{x[0]:6} {x[1]}\n')
        print(f'--- run {k}'); [print(f'{x[0]:6} {x[1]}') for x in sorted(ev, key=lambda x: x[0]) if 'LOG' not in x[1]]
clean()
