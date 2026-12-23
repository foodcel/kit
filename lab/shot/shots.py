# src/shot.rs on a real Studio: this program holds the Studio, the Rust code (its test `lab`) says what it wants from it. Each wish gives a picture, its line and its time.
# usage: shots.py small|big wishes.txt [core] [until=00:25] (starts nothing it could not end by then)        a line of wishes: [game] name = path, path      (nothing behind = : no `of`)      `lua World code` runs code between them
import sys, os, json, time, subprocess, glob, socket
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE + '/..', HERE + '/../fit']
import raw, flags
from link import Job, Link, copy
from turn import turn
OUT = 'C:/tmp/kit-new/shot/'; KIND, WISHES = sys.argv[1], [l.strip() for l in open(sys.argv[2], encoding='utf8') if l.strip() and l[0] != '#']
PLACE = {'small': 'saved.rbxl', 'big': 'C:/tmp/kit-new/short/real-harmless.rbxl'}[KIND]      # big = only the harmless copy, made by fit/nopbr.py (F271)
def say(*a): print(f'{time.time() - T:6.2f}', *a, flush=True)
exe = max(glob.glob(HERE + '/../../target/debug/deps/kit-*.exe'), key=os.path.getmtime)
left = 60.0
for a in sys.argv[3:]:
    if a.startswith('until='):
        h, m = map(int, a[6:].split(':')); n = time.localtime(); left = (h * 60 + m - n.tm_hour * 60 - n.tm_min - n.tm_sec / 60) % 1440 - 3
        if not 0 < left < 180: sys.exit(f'nothing started: {left + 3:.0f} minutes to {a[6:]}, a run may take 3')
with turn(wait_minutes=left, gb=2.6, minutes=3, who='shot', core='core' in sys.argv):
    for door in ('www', 'auth', 'apis'): socket.create_connection((door + '.roblox.com', 443), 5).close()      # one of them silent = an error here, and no Studio is started
    T = time.time(); J = Job(4000, minutes=3); J.x = flags.exe('fps60+norest'); L = Link(J.x)
    R = subprocess.Popen([exe, 'shot::tests::lab', '--ignored', '--nocapture'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf8', creationflags=0x08000000)
    try:
        host = J.empty(L, 'shot'); i = json.loads(L.call('open_place', {'studio_id': host, 'file_path': copy(PLACE, f'shot{os.getpid()}')}))['studio_id']
        def tool(name, a): return L.rpc('tools/call', {'name': name, 'arguments': {**a, 'studio_id': i}}, 60)
        def lua(code, world='Edit'):
            r = tool('execute_luau', {'datamodel_type': world, 'code': code}); return (r.get('result', {}).get('content') or [{'text': str(r.get('error'))}])[0].get('text', '')
        while lua('return 1').strip() != '1': time.sleep(.03)
        if KIND == 'small': say('scene', lua(open(HERE + '/scene.luau', encoding='utf8').read()))
        say('open', f'{sum(m[1] for m in J.mem())} MB'); game = False
        for w in WISHES:
            if w.startswith('lua '): _, world, code = w.split(' ', 2); say(w[:90], '->', lua(code, world)[:3000]); continue
            if w.startswith('sleep '): time.sleep(float(w[6:])); continue
            left, of = w.split('=', 1); g = left.startswith('game '); name = left.split()[-1]
            if g and not game:
                game = True; L.call('start_stop_play', {'studio_id': i, 'is_start': True})
                while 'true' not in lua('return game.Players.LocalPlayer~=nil and game:IsLoaded()', 'Client'): time.sleep(.03)
                say('the game runs, the client answers')
            R.stdin.write(json.dumps({'game': g, 'of': [x.strip() for x in of.split(',') if x.strip()], 'to': f'{OUT}{KIND}-{name}.jpg'}) + '\n'); R.stdin.flush(); steps = []
            for line in R.stdout:
                if not line.startswith('@'): continue
                q = json.loads(line[1:])
                if 'said' in q: say(name, q['ms'], 'ms', steps, f'{sum(m[1] for m in J.mem())} MB', q['said'].replace(OUT, '')); break
                if not q['wait']: L.send({'jsonrpc': '2.0', 'id': 'back', 'method': 'tools/call', 'params': {'name': q['tool'], 'arguments': {**q['args'], 'studio_id': i}}}); continue
                t = time.time(); r = tool(q['tool'], q['args']); steps.append(f"{q['args']['datamodel_type'][:1]}{q['tool'][:4]} {(time.time() - t) * 1000:.0f}")
                R.stdin.write(json.dumps(r.get('result', {'isError': True, 'why': r.get('error')})) + '\n'); R.stdin.flush()
        J.say('at the end'); L.call('close_place', {'studio_id': i}); time.sleep(1); J.say('a second after the place was closed')
    finally: R.kill(); J.end(); L.end()
