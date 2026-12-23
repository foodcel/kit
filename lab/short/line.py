# One clock for everything: our calls, Studio's log (its own stamps and the moment we could read them) and the processor in slices of 50 ms.
# usage: line.py open|play [small|big] [seconds between a close and the next open]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from probe import *
import datetime
K.QueryProcessCycleTime.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_ulonglong)]
class Clock:
    def __init__(s, S):
        s.S = S; s.zero = now(); s.off = time.time() - s.zero; s.ev = []; s.cy = []; s.on = True; s.shift = 9; s.pos = os.path.getsize(S.log); s.h = K.OpenProcess(0x1000, False, S.pid)
        threading.Thread(target=s.cycles, daemon=True).start(); threading.Thread(target=s.tail, daemon=True).start()
    def cycles(s):
        c = ctypes.c_ulonglong()
        while s.on: K.QueryProcessCycleTime(s.h, ctypes.byref(c)); s.cy.append((now(), c.value)); time.sleep(.01)
    def tail(s):
        while s.on:
            if os.path.getsize(s.S.log) > s.pos:
                t = now(); rows, s.pos = s.S.lines(s.pos)
                for ck, _, tid, cat, txt in rows:
                    try: q = datetime.datetime.fromisoformat(ck.replace('Z', '+00:00')).timestamp() - s.off
                    except ValueError: continue
                    s.shift = min(s.shift, t - q); s.ev.append((q, f'      LOG {tid} [{cat.split("::")[-1]}] {txt[:170]}'))
            time.sleep(.004)
    def at(s, x, t=None): s.ev.append((t or now(), x)); return t or now()
    def all(s): "Studio's log clock is shifted by up to a second, another shift in each process: true time = stamp + the smallest delay seen"; return [(t + s.shift * ('LOG' in x[:12]), x) for t, x in s.ev]
    def show(s, a, b, f, full=False):
        "writes what happened from a to b; load = cores in use"
        bins = collections.defaultdict(list)
        for t, c in s.cy:
            if a - .06 <= t <= b + .06: bins[int((t - a) / .05)].append((t, c))
        rows = [(a + k * .05, '~' * round(8 * x) + f' {x:.1f} cores') for k, v in bins.items() if len(v) > 1 for x in [(v[-1][1] - v[0][1]) / FREQ / (v[-1][0] - v[0][0])]] if full else []
        for t, x in sorted(rows + [e for e in s.all() if a - .1 <= e[0] <= b + .1 and (full or 'LOG' not in e[1])], key=lambda e: e[0]): f.write(f'{(t - a) * 1000:6.0f} {x}\n')
        f.flush()
NOISE = r'Hello|Clearing|InputDevice|Unable to find|Registered global|NamedMutex|TestServiceLog|SessionL2|KeyRing|NetworkEmulation|PatchConfigurer\] (getC|\[_)|StudioDataModelProxy|Unloading'
if __name__ == '__main__':
    what, kind = sys.argv[1], (sys.argv[2:] + ['small'])[0]; gaps = [float(x) for x in sys.argv[3:]] or [0, 0, 1, 3]
    with turn(gb=1.8, minutes=2, who="short"), Warm("line", minutes=3) as S:
        L = S.L; C = Clock(S); time.sleep(1); out = open(f'{SCRATCH}line-{what}-{kind}.txt', 'w', encoding='utf8')
        for g in gaps:
            time.sleep(g); p = S.copy(kind); a = C.at(f'ASK open, {g} s after the last close'); o = L.fly('open_place', studio_id=S.host, file_path=p); o.wait(); C.at('open_place SAID', o.t1); i = json.loads(o.text)['studio_id']
            while True:
                c = L.lua(i, 'return 41+1'); c.wait()
                if c.text.strip() == '42': break
            C.at('FIRST RIGHT CALL', c.t1)
            if what == 'play':
                C.at('ASK play'); y = L.fly('start_stop_play', studio_id=i, is_start=True); d = set()
                while len(d) < 2:
                    for wd in ('Server', 'Client'):
                        c = L.lua(i, 'return 41+1', wd); c.wait()
                        if wd not in d and c.text.strip() == '42': d.add(wd); C.at(f'{wd} ANSWERS', c.t1)
                y.wait(); C.at('start_stop_play SAID', y.t1); time.sleep(.3)
            else: L.lua(i, 'Instance.new("Part",workspace)').wait()
            C.at('ASK close'); c = L.fly('close_place', studio_id=i); c.wait(); C.at('close_place SAID', c.t1); b = now(); time.sleep(.05)
            C.show(a, b, sys.stdout); out.write(f'##### gap {g}\n'); C.show(a, b + .3, out, True)
        C.on = False; time.sleep(.05)
    clean()
