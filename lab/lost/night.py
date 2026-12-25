"""Random kills against the real kit with real Studios. Counted from outside: in the place files (read by Lune), in Studio's own logs, at a small
web server, and in what the agents' calls printed. Never from what the hub says of itself.

    python -I -X utf8 lab/lost/night.py <kit.exe> <minutes> <agents> <seconds between two kills> [GB to book, less when less is free] [seed]

Killed at random: a Studio that has signed in, the hub, an agent's call, our link helper (only while no Studio of others can hang on it: all of
the PC hang on the one that listens, F254).
One line for each run goes to C:/tmp/kit-new/lost/ledger.txt; the last line of the output is the result. It ends by itself after <minutes> + 4;
is NIGHT_END set (seconds since 1970), a long wait at the desk makes the run shorter and never its slot longer,
and the tool leaves as many GB free as the desk does: 6 by day, at night what the lead has written down."""
import collections, glob, http.server, json, os, random, re, shutil, socket, subprocess, sys, threading, time
from pathlib import Path
HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE.parent)); sys.path.insert(0, str(HERE))
from link import *   # raw, K, w, owner
import turn as desk; from turn import turn, free
import psutil
EXE, MINUTES, AGENTS, GAP = Path(sys.argv[1]).resolve(), float(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
SEED = int(sys.argv[6]) if len(sys.argv) > 6 else int(time.time()); END = float(os.environ.get('NIGHT_END', 'inf'))
NIGHT, FLOOR = desk.night(), desk.floor_now()
BOOK = min(float(sys.argv[5]) if len(sys.argv) > 5 else 2.6, max(2.6, free()[0] - FLOOR - 1))
HOME = Path(f'C:/tmp/kit-new/lost/n{SEED}'); WORK = Path(f'{HOME}-work'); HOME.mkdir(); WORK.mkdir(); (HOME / 'floor').write_text(str(FLOOR if NIGHT else FLOOR + 1))      # by day a grown Studio still leaves the 6 GB free
LEAST, LONG = (1.5 if NIGHT else 6), 5; NICE = 0x08004000; lock = threading.Lock(); did, said, hits = collections.Counter(), collections.Counter(), collections.Counter()
jobs, theirs, kills, live, bad, times, stops = [], [], [], {}, [], [], set(); halt = ''; T0 = until = 0; low = 99.; go = threading.Event(); go.set()
def tick(what):
    with lock: did[what] += 1
def say(*a): print(f'{time.time() - T0:6.1f}s', *a, flush=True)

class Web(http.server.BaseHTTPRequestHandler):
    def do_POST(s): hits[s.path[1:]] += 1; s.rfile.read(int(s.headers.get('content-length', 0))); s.send_response(200); s.end_headers(); s.wfile.write(b'yes')
    def log_message(s, *a): pass
class Server6(http.server.ThreadingHTTPServer): address_family = socket.AF_INET6     # Studio's `localhost` tries ::1 first (F165)
web = Server6(('::1', 0), Web); threading.Thread(target=web.serve_forever, daemon=True).start()

def P(uid, n, code):
    "every part writes into Studio's log which job, which part, in which opened copy: so the log says from outside whether a part ran twice in one copy"
    return f'print("KITRUN {uid} {n} "..tostring(workspace:GetAttribute("tok"))) {code}\n'
def text(uid, kind):
    first = f'workspace:SetAttribute("tok",Random.new():NextInteger(1,2^31)) '; mark = f'Instance.new("Folder",workspace).Name="m_{uid}" '
    one = '--@ edit\n' + first + P(uid, 1, f'{mark}return "{uid}"'); server = lambda n, c, l='': f'--@ server {l}\n' + P(uid, n, c)
    return {
        'save': one + '--@ save\n',
        'attr': '--@ edit\n' + first + P(uid, 1, f'workspace:SetAttribute("a_{uid}",true) return "{uid}"') + '--@ save\n',
        'game': one + server(2, f'return workspace:FindFirstChild("m_{uid}")~=nil') + '--@ client\n' + P(uid, 3, 'return game.Players.LocalPlayer.Name~=""') + '--@ save\n',
        'long': one + server(2, 'task.wait(8) return "slept"') + '--@ save\n',
        'error': one + '--@ edit\n' + P(uid, 2, '\n\nerror("oh")') + '--@ save\n',
        'endless': one + '--@ edit max=4s\n' + P(uid, 2, 'while true do end') + '--@ save\n',
        'web': one + '--@ game web\n' + server(3, f'return game:GetService("HttpService"):RequestAsync({{Url="http://localhost:{web.server_port}/{uid}",Method="POST",Body="x"}}).Body') + '--@ save\n',
        'on': one + server(2, f'return workspace:FindFirstChild("m_{uid}")~=nil') + '--@ keep\n',
        'shot': one + server(2, f'return workspace:FindFirstChild("m_{uid}")~=nil') + '--@ shot\n--@ studio get_studio_state\n--@ save\n',      # the helper may end under a picture or a tool
    }[kind]
KINDS = {'save': 40, 'attr': 12, 'game': 16, 'long': 4, 'error': 8, 'endless': 2, 'web': 10, 'on': 8, 'shot': 16}

def call(agent, args):
    "one call of an agent; None: it was killed before it had printed"
    p = subprocess.Popen([str(EXE), *args], env={**os.environ, 'KIT_HOME': str(HOME), 'ROOM_THREAD_ID': f'agent{agent}'}, cwd=WORK, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=NICE)
    with lock: live[p.pid] = p
    out = p.communicate()[0].decode('utf8', 'replace')
    with lock: del live[p.pid]
    return out or None
def ask(me, args):
    "as an agent does it: a call that died is sent again, after WAIT the same call asks again"
    while time.time() < until + 200:
        out = call(me, args)
        if out and not re.search(r'^\d+ .*WAIT', out): return out
        tick('asked again after WAIT' if out else 'sent again, the call was dead')
    return ''
def lune(*a):
    r = subprocess.run(['lune', 'run', str(HERE / 'his.luau'), *map(str, a)], capture_output=True, text=True, creationflags=NICE); assert r.returncode == 0, r.stderr[:300]; return r.stdout
def somebody(place, name):
    "another program that saves into the same file, and is honest: it does not write over what came after it read"
    new = HOME / f'his-{name}.rbxl'
    while True:
        try: was = place.read_bytes()
        except OSError: time.sleep(.02); continue
        Path(f'{new}.in').write_bytes(was); lune('add', f'{new}.in', name, new)
        try:
            if place.read_bytes() == was: os.replace(new, place); break
        except OSError: tick('his save found our hand on the file')
        time.sleep(.02)
    theirs.append((place, name)); tick('somebody else saved')
def agent(me):
    dice, n, place = random.Random(SEED * 100 + me), 0, WORK / f'a{me}.rbxl'; shutil.copy(HERE.parent / 'saved.rbxl', place)
    while time.time() < until:
        if not go.wait(.5): continue
        n += 1; uid = f'{me}x{n}'; kind = dice.choices(list(KINDS), KINDS.values())[0]; J = {'uid': uid, 'kind': kind, 'place': place}; t = time.time()
        event = dice.choices(('', 'his', 'stop'), (82, 12, 6))[0]
        if event: threading.Timer(dice.uniform(0, 4), stop if event == 'stop' else somebody, [me, J] if event == 'stop' else [place, 'H_' + uid]).start(); J[event] = True
        out = ask(me, ['do', place.name, text(uid, kind)])
        if kind == 'on' and (job := re.search(r'^(j\d+) OK', out, re.M)):
            time.sleep(dice.choice([0, 1, 5])); J['first'] = out; out = ask(me, ['do', job[1], '--@ save'])
        J.update(out=out, verdict=next((v for v in ('OK', 'FAIL', 'BROKEN', 'BAD') if v in out.split('\n')[0].split()), 'NONE'), sec=time.time() - t)
        with lock: jobs.append(J)
        if event == 'his':
            while not any(name == 'H_' + uid for _, name in theirs): time.sleep(.05)
def stop(me, J):
    for j in (HOME / 'line').glob('*'):
        try:
            if json.loads((HOME / 'jobs' / j.name / 'call.json').read_bytes())['chat'] == f'agent{me}': stops.add('j' + j.name); call(me, ['stop', f'j{j.name}'])         # it may be the agent's next job already
        except (OSError, ValueError): pass

def ours(name): return [p for p in psutil.process_iter(['name', 'exe']) if p.info['name'] == name and p.info['exe'] and HOME in Path(p.info['exe']).parents]
def now():
    try: return json.loads((HOME / 'now.json').read_bytes())
    except (OSError, ValueError): return {}
def end(pid):
    h = K.OpenProcess(0x101001, False, pid)
    if h: K.TerminateProcess(w.HANDLE(h), 77); K.WaitForSingleObject(w.HANDLE(h), 20000); K.CloseHandle(w.HANDLE(h))
    return bool(h)
def strangers(): return [p for p in psutil.process_iter(['name', 'exe']) if p.info['name'] == 'RobloxStudioBeta.exe' and not (p.info['exe'] and HOME in Path(p.info['exe']).parents)]
def attacker():
    dice = random.Random(SEED); time.sleep(GAP * 1.5)
    while time.time() < until:
        time.sleep(dice.uniform(.4, 1.6) * GAP); what = dice.choices(('Studio', 'hub', 'call', 'helper'), (40, 25, 20, 15))[0]; pid = 0
        try:
            if what == 'Studio': pid = dice.choice([s['pid'] for s in now().get('studios', []) if s['pid']] or [0])       # it has a number there only after its sign-in
            if what == 'hub': pid = next((p.pid for p in psutil.process_iter(['name', 'exe']) if p.info['exe'] and Path(p.info['exe']).parent == HOME), 0)
            if what == 'call':
                with lock: pid = dice.choice(list(live) or [0])
            if what == 'helper':
                pid = next((p.pid for p in ours('StudioMCP.exe')), 0)
                if pid and strangers() and pid in {c.pid for c in psutil.net_connections('tcp') if c.status == 'LISTEN'}: tick('helper not killed, others may hang on it'); continue
            if what == 'Studio' and pid and pid not in [p.pid for p in ours('RobloxStudioBeta.exe')]: continue
        except psutil.Error: continue
        if pid and end(pid): tick('killed ' + what); kills.append((time.time(), what, pid))

def guard():
    "the PC is signed out, Roblox does not answer twice in a row, or too little memory is free for too long (at night under 1.5 GB for 5 s): nobody starts anything more. By day, under 6 GB for 5 s, the agents wait until 7.5 are free: others' programs take and give"
    global halt, until, low
    sys.path.insert(0, str(HERE.parent.parent / 'proof')); from adapter import detect_signout
    def away():
        try: [socket.create_connection((f'{name}.roblox.com', 443), 5).close() for name in ('apis', 'www', 'auth')]
        except OSError: return True
    k = short = 0
    while True:
        why = k % 15 == 0 and away() and (time.sleep(10) or away()) and 'Roblox does not answer' or k % 60 == 0 and (f := detect_signout(T0)) and f'the PC may be SIGNED OUT, see {f}'
        gb = free()[0]; low = min(low, gb); short = short + 1 if gb < LEAST else 0
        if short >= LONG and NIGHT: why = f'only {gb:.1f} GB of memory free'
        elif short >= LONG and go.is_set(): go.clear(); tick('paused for memory'); say(f'the agents wait, {gb:.1f} GB free')
        elif not go.is_set() and gb >= LEAST + 1.5: go.set(); say(f'they go on, {gb:.1f} GB free')
        if why: halt = why; until = time.time(); (HOME / 'pause').write_text(''); say('HALT:', why); return
        k += 1; time.sleep(1)

def judge():
    # for somebody else's count: every answer, every kill, who was stopped, who else saved, how often the web was asked
    (HOME / 'count.json').write_text(json.dumps({'began': T0, 'jobs': [{**J, 'place': str(J['place'])} for J in jobs], 'kills': kills, 'stops': sorted(stops), 'theirs': [(str(p), name) for p, name in theirs], 'web': hits, 'did': did}, indent=1), 'utf8')
    has = {f: list(marks) for f, marks in json.loads(lune('list', *sorted({J['place'] for J in jobs}))).items()} if jobs else {}; runs, packs = collections.Counter(), 0      # no mark at all comes as {}
    for f in glob.glob(raw.LOGS + r'\*Studio*.log'):
        if os.path.getctime(f) > T0 - 5:
            log = open(f, encoding='utf8', errors='replace').read()
            runs.update(m.groups() for m in re.finditer(r'\] KITRUN (\S+) (\d+) (\d+)', log)); packs += 'KITRUN' in log and any('TexturePack' in l and 'FFlag' not in l for l in log.splitlines())
    if packs: bad.append(f'TEXTUREPACK lines in {packs} of our logs: an upload may have gone out')
    for (uid, n, _), c in runs.items():
        if c > 1: bad.append(f'{uid} part {n} ran {c} times in one copy')
    for J in jobs:
        uid, kind, v, out = J['uid'], J['kind'], J['verdict'], J['out']; there = has[str(J['place'])].count(('a_' if kind == 'attr' else 'm_') + uid); times.append(J['sec'])
        why = ' stopped' if ' stopped' in out else ' changed' if 'since this job copied it' in out else ''; said[f'{kind} {v}{why}'] += 1
        if v == 'NONE' and halt: continue
        if v == 'NONE': bad.append(f'{uid} {kind}: LOST, no answer: {out[:200]!r}'); continue
        if there != (v == 'OK'): bad.append(f'{uid} {kind}: {v} but {there} times in the file: {out[:300]!r}')
        good = 'FAIL' if kind in ('error', 'endless') else 'OK'
        if v not in (good, 'BROKEN') and not why: bad.append(f'{uid} {kind}: says {v}: {out[:300]!r}')
        if why == ' stopped' and not stops & set(re.findall(r'\bj\d+\b', out)) or why == ' changed' and not J.get('his'): bad.append(f'{uid} {kind}:{why}, but nobody did: {out[:300]!r}')
        if kind == 'error' and v == 'FAIL' and not why and not re.search(r'line \d+: .*oh', out): bad.append(f'{uid}: wrong error: {out[:200]!r}')
        if v == 'OK':
            values = J.get('first', '') + out; right = {'game': values.count('true') == 2, 'long': 'slept' in values, 'web': 'yes' in values, 'on': 'true' in values, 'shot': 'true' in values}.get(kind, True)
            if not right or kind != 'attr' and uid not in values: bad.append(f'{uid} {kind}: wrong values {values[:200]!r}')
            if not any(u == uid for u, _, _ in runs): bad.append(f'{uid} {kind}: OK, but no log says that it ran')
        if v == 'FAIL' and 'link helper has ended' in out: bad.append(f'{uid} {kind}: FAIL for the end of the helper: {out[:300]!r}')
        if kind == 'web' and (hits[uid] > 1 or v == 'OK' and hits[uid] != 1): bad.append(f'{uid}: the web was asked {hits[uid]} times, answer {v}')
    # Three deaths for each BROKEN, and nobody dies but by our hand; a job that had reached the web needs only one
    if (c := sum(J['verdict'] == 'BROKEN' and J['kind'] != 'web' for J in jobs)) * 3 > did['killed Studio'] + did['killed hub'] + 21 * did['killed helper']:        # a dead helper takes up to 7 Studios with it, and may cost a job two tries
        bad.append(f'{c} BROKEN, but only {did["killed Studio"]} Studios and {did["killed hub"]} hubs were killed')
    for place, name in theirs:
        if (c := has[str(place)].count(name)) != 1: bad.append(f"somebody's save {name}: {c} times in the file")
    for place, marks in has.items():
        for x in marks:
            if x[:2] != 'H_' and not halt and not any(J['uid'] == x[2:] for J in jobs): bad.append(f'a mark of nobody: {x}')
    if (left := [j.name for j in (HOME / 'line').glob('*')]) and not halt: bad.append(f'still in the line: {left}')
    log = (HOME / 'hub.log').read_text('utf8') if (HOME / 'hub.log').exists() else ''        # each lost Studio has a line there, and a thread of the hub that fell
    if 'panicked at' in log: bad.append(f"kit's own fault: {log[log.index('panicked at'):][:400]}")
    for why, c in collections.Counter(re.findall(r'^.*?Studio \d+ is of no more use: (.{0,150})', log, re.M)).most_common(12): print(f'   {c} Studios lost: {why}')

with turn(gb=BOOK, minutes=5 if os.environ.get('ONE') else MINUTES + 5, who='hub', wait_minutes=min(60, (END - time.time()) / 60)):
    T0 = time.time(); until = min(T0 + MINUTES * 60, END); crew = [threading.Thread(target=agent, args=(k,), daemon=True) for k in range(AGENTS)]
    [t.start() for t in crew]; [threading.Thread(target=f, daemon=True).start() for f in (attacker, guard)]; most = 0
    while any(t.is_alive() for t in crew) and time.time() < until + (60 if halt else 240):
        time.sleep(1); most = max(most, len(now().get('studios', [])))
        if int(time.time() - T0) % 60 == 0: say(len(jobs), 'jobs', dict(did))
    if any(t.is_alive() for t in crew) and not halt: bad.append('an agent still waits for an answer')
    (HOME / 'pause').write_text(''); last = time.time() + 60
    while time.time() < last and now().get('studios') and ours('RobloxStudioBeta.exe'): time.sleep(.3)
    hub = now().get('pid', 0); hub in [p.pid for p in psutil.process_iter(['exe']) if p.info['exe'] and Path(p.info['exe']).parent == HOME] and end(hub)
    # Each hub ends the helpers of the dead ones before it. The one that listens may carry others' Studios.
    helpers = ours('StudioMCP.exe'); listens = {c.pid for c in psutil.net_connections('tcp') if c.status == 'LISTEN'}
    if len(helpers) > 1: bad.append(f'{len(helpers)} link helpers were left behind')
    [end(p.pid) for p in helpers if p.pid not in listens or not strangers() and not ours('RobloxStudioBeta.exe')]
    if ours('RobloxStudioBeta.exe'): bad.append('a Studio of ours was left behind')
judge(); times.sort()
again = sum(len((j / 'tries').read_bytes()) > 1 for j in (HOME / 'jobs').glob('*') if (j / 'tries').exists())
line = f'{time.strftime("%H:%M")} night.py seed {SEED}: {halt and "HALT, " + halt + ". "}{len(jobs)} jobs in {(until - T0) / 60:.1f} min, {AGENTS} agents, up to {most} Studios, {low:.1f} GB free at the least, {sum(v for k, v in did.items() if k[:6] == "killed")} kills, {again} jobs begun more than once, {sum(v for k, v in said.items() if "BROKEN" in k)} BROKEN, middle {times[len(times) // 2] if times else 0:.1f} s, slowest {times[-1] if times else 0:.1f} s. WRONG: {len(bad)}'
print('  ', dict(did)); print('  ', dict(sorted(said.items()))); [print('   WRONG', b) for b in bad[:30]]; print(line)
open('C:/tmp/kit-new/lost/ledger.txt', 'a').write(line + ' | ' + json.dumps(did) + ' | ' + json.dumps(said) + ''.join('\n      ' + b for b in bad[:30]) + '\n'); sys.exit(bool(bad))
