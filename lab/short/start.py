# What does the start of a game cost, and which part of it can go away? One small game job (jobs/c.luau), the sides in turn, one job at a time.
#   start.py [rounds] [side ...]      sides: now, bald (the same Studio, a player without the account's looks), or a set of lab/fit/flags.py on top of ours
#   start.py pic|bigpic [rounds] [side ...]      what the first and the second picture cost, and the memory they leave; bigpic: the 9 MB map
# The side named first starts first: swap them once before you believe a difference in memory.
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collections
from job import *
from fit import PMC2, K, PS, PMC
from probe import threads, FREQ, PLACES
args = sys.argv[1:]; pic = args[0] if args and args[0].endswith('pic') else ''; args = args[bool(pic):]; ROUNDS = int(args.pop(0)) if args and args[0].isdigit() else 8
sides = args or ['now', 'bald', 'nohelp', 'plugcache', 'nopre']; OURS = 'fps60+norest'
TEXT = open(os.path.dirname(os.path.abspath(__file__)) + '/jobs/c.luau', encoding='utf8').read(); PLACE = PLACES['big' if pic == 'bigpic' else 'small']
def gb(S):
    "GB of memory that is only this Studio's: in use now, and promised"
    a = b = 0
    for pid in S.J.pids():
        h = K.OpenProcess(0x1000, False, pid); m = PMC2(); m.cb = ctypes.sizeof(m)
        if h: PS.GetProcessMemoryInfo(w.HANDLE(h), ctypes.cast(ctypes.byref(m), ctypes.POINTER(PMC)), m.cb); a += m.pws2; b += m.priv; K.CloseHandle(w.HANDLE(h))
    return a / 2**30, b / 2**30
def mid(v): v = sorted(v); return v[len(v) // 2]
class Watch(threading.Thread):
    "the processor time of each kind of thread while the block runs; threads that end meanwhile count too"
    def __init__(s, pid): super().__init__(daemon=True); s.pid = pid; s.on = True; s.a = threads(pid); s.b = dict(s.a); s.start()
    def run(s):
        while s.on: s.b |= threads(s.pid); time.sleep(.05)
    def end(s):
        s.on = False; s.join(); d = collections.Counter(); n = collections.Counter()
        for k, v in s.b.items():
            if v > s.a.get(k, 0): name = re.sub(r'[\d]+', '#', k[1]); d[name] += v - s.a.get(k, 0); n[name] += 1
        return d, n
def game(S, side, watch=False):
    "one job: open, run, answer, close; the numbers of it"
    text = TEXT.replace('--@ edit\n', '--@ edit\ngame.StarterPlayer.LoadCharacterAppearance = false\n', 1) if side == 'bald' else TEXT
    f = open(S.log.f.name, 'rb'); f.seek(0, 2); c0 = S.J.cpu(); t = now(); S.open(PLACE); c1 = S.J.cpu(); T = watch and Watch(S.J.pids()[0])
    a = S.run(PLACE, text, again=False); t1 = now(); c2 = S.J.cpu(); m = gb(S); S.behind.join(); S.behind = None; t2 = now()
    if T: d, n = T.end(); print(f'   threads of {side}, core-s from the open place to the closed one:', ', '.join(f'{k} x{n[k]} {v / FREQ:.2f}' for k, v in d.most_common(14)), flush=True)
    when = {x: ms / 1000 for ms, x in a['line']}; first = next((s for x, s in when.items() if x.startswith('first part of the game')), 0) - when.get('game asked', 0)
    plug = [int(x) for x in re.findall(rb"Plugin file read '[^']*' took (\d+)", f.read())]
    return {'ok': a['word'] == 'OK', 'open cpu': c1 - c0, 'game cpu': S.J.cpu() - c1, 'cpu': S.J.cpu() - c0, 'to the code': first, 'to the answer': when['ANSWER'], 'then free': t2 - t1, 'GB': m[0], 'GB promised': m[1], 'plugin reads': len(plug), 'ms': sum(plug)}, a
def picture(S, side):
    m = [gb(S)[0]]; S.open(PLACE); m.append(gb(S)[0]); r = {}
    for k in ('first', 'second'):
        t = now(); c0 = S.J.cpu(); c = S.L.fly('screen_capture', studio_id=S.id, datamodel_type='Edit', capture_id=k); c.wait(); r[k] = c.t1 - t; r['ok'] = r.get('ok', True) and any(x.get('type') == 'image' for x in c.content)
        m.append(gb(S)[0]); time.sleep(2); m.append(gb(S)[0]); r[k + ' cpu'] = S.J.cpu() - c0
    S.close(); time.sleep(1); m.append(gb(S)[0])
    return r | dict(zip(('GB empty', 'GB open', 'GB 1st', 'GB 1st + 2 s', 'GB 2nd', 'GB 2nd + 2 s', 'GB closed'), m)), None
if __name__ == '__main__':
    kinds = [x for x in sides if x != 'bald']; got = {x: [] for x in sides}
    with turn(gb=(2.2 if pic == 'bigpic' else 1.1) * len(kinds) + .8, minutes=10, who='short'):
        S = {}
        try:
            for x in kinds: s = Studio('start-' + x, minutes=12, switches=OURS + ('' if x == 'now' else '+' + x)); s.__enter__(); S[x] = s; print('ready', x, flush=True)
            if 'bald' in sides: S['bald'] = S['now']
            for r in range(-1, ROUNDS):          # round -1 warms each Studio up and does not count
                for x in sides[r % len(sides):] + sides[:r % len(sides)]:
                    one, a = picture(S[x], x) if pic else game(S[x], x, r in (0, ROUNDS - 1) and x in ('now', 'nohelp', 'bald', 'nocore'))
                    if r >= 0: got[x].append(one)
                    print(r, x, ' '.join(f'{k} {v:.2f}' if isinstance(v, float) else f'{k} {v}' for k, v in one.items()), flush=True)
                    if not one['ok'] and a: tell(a)
        finally:
            for s in {id(s): s for s in S.values()}.values(): s.__exit__()
    print()
    for x in sides: print(f'{x:10}', ' · '.join(f'{k} {mid([o[k] for o in got[x]]):.2f} ({max(o[k] for o in got[x]):.2f})' for k in got[x][0] if k != 'ok'), f"· {sum(o['ok'] for o in got[x])} of {len(got[x])} right")
    print('middle (highest)')
