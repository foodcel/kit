# The first picture of a game: does a picture of the place, asked while the game still starts and thrown away, make it quicker? usage: shots.py [pairs]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
def mem(S): m = S.J.mem(); return m[0][1] if m else 0
with turn(gb=2.1, minutes=3, who='short'), Studio('shots', minutes=4) as S:
    for k in range(int((sys.argv[1:] + ['4'])[0])):
        for early in (False, True):
            S.open(raw.HERE + 'saved.rbxl'); m0 = mem(S); c0 = S.J.cpu(); t = now(); g = S.L.fly('start_stop_play', studio_id=S.id, is_start=True); e = None
            if early: e = S.L.fly('screen_capture', studio_id=S.id, datamodel_type='Edit', capture_id='early')
            S.linked('return 42', 'Client'); a = now() - t; c = S.L.fly('screen_capture', studio_id=S.id, datamodel_type='Client', capture_id='one'); c.wait(); b = c.t1 - t; ok = [x.get('mimeType') for x in c.content]
            c2 = S.L.fly('screen_capture', studio_id=S.id, datamodel_type='Client', capture_id='two'); c2.wait()
            print(f"{'early ' if early else 'normal'} link reaches the client {a:.2f} s, picture there {b:.2f} s (took {b - a:.2f}), second took {c2.t1 - t - b:.2f} s; {m0} -> {mem(S)} MB, {S.J.cpu() - c0:.1f} core-s {ok} {'early one: %.2f s %s' % (e.t1 - t if e and e.t1 else -1, e.text[:80] if e and e.t1 else '') if early else ''}", flush=True)
            d = next((x for x in c.content if x.get('type') == 'image'), None)
            if d: open(f"{SCRATCH}shot-{'early' if early else 'normal'}-{k}.jpg", 'wb').write(base64.b64decode(d['data']))
            S.close()
