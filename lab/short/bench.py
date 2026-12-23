# The way before, measured: every call waits for the link's word, code goes through the link, Studio as it is installed (a copy of its
# folder without a switch). One warm Studio. The same jobs through kit itself: real.py. Both, at night: night.py
# usage: bench.py <kind: a c d e e2 f> [small|big] [runs] [alone]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
kind = sys.argv[1]; big = 'big' in sys.argv; runs = next((int(x) for x in sys.argv[2:] if x.isdigit()), 10); alone = 'alone' in sys.argv
PLACE = SCRATCH + 'real-harmless.rbxl' if big else raw.HERE + 'saved.rbxl'
TEXT = open(f'{LAB}/short/jobs/{kind}.luau', encoding='utf8').read(); PARTS = parse(TEXT)
def old(S):
    "(seconds to the answer, seconds until the Studio is free again)"
    t = now(); c = f'{SCRATCH}old-{os.getpid()}.rbxl'.replace('/', '\\'); shutil.copyfile(PLACE, c); i = json.loads(S.L.fly('open_place', studio_id=S.host, file_path=c).wait())['studio_id']; game = False; said = ''
    def lua(src, world='Edit'):
        while 'not connected' in (r := S.L.lua(i, src, world).wait()) or 'not available' in r: time.sleep(.02)
        return r
    lua('return 1')
    for p in PARTS:
        if (p['kind'] in GAME) and not game:
            S.L.fly('start_stop_play', studio_id=i, is_start=True).wait(); game = True
            if kind != 'd' or not big:
                while 'true' not in lua('local p=game.Players:GetPlayers()[1] return p~=nil and p.Character~=nil', 'Server'): time.sleep(.05)
        if p['kind'] == 'edit': said = lua(p['src'])
        elif p['kind'] in ('server', 'client'): said = lua(p['src'], p['kind'].title())
        elif p['kind'] == 'shot': S.L.fly('screen_capture', studio_id=i, datamodel_type='Client' if game else 'Edit', capture_id='old').wait()
        elif p['kind'] == 'save': S.L.fly('save_place', studio_id=i).wait(); shutil.copyfile(c, SCRATCH + 'old-kept.rbxl')
    a = now() - t; r = S.L.fly('close_place', studio_id=i).wait(); assert '"closed":true' in r, r
    return a, now() - t, said
def mid(v): v = sorted(v); return f'{v[len(v) // 2]:6.2f} middle {v[-1]:6.2f} slowest {v[0]:6.2f} fastest'
if __name__ == '__main__':
    with turn(gb=2.1 if big or 'e' in kind else 1.7, minutes=5, who='short', alone=alone), Studio('old', minutes=6, switches='') as S:
        answer, whole, cpu = [], [], []
        for k in range(runs):
            c = S.J.cpu(); a, b, said = old(S); answer.append(a); whole.append(b); cpu.append(S.J.cpu() - c)
    print('the last answer:', ' '.join(said.split())[:200])
    print(f"RESULT {kind} {'big' if big else 'small'} before | answer {mid(answer)} | free again {mid(whole)} | core-s {mid(cpu)} | {len(answer)} runs")
