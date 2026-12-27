"""A PC so full that Studio gets no turn for many seconds (F346): does each job still get its one right answer?
python -I -X utf8 freeze.py <exe> <empty folder> [twice]      about 60 s, 3 GB. Stops only the Studios of its own home, and wakes them again.
Red when a wait in the game goes by the clock on the wall: the gate, the player's side and the walk then come back as FAIL. Red when a FAIL from a
Studio that had no turn is believed the first time: Roblox ends `counts` after 10 s on the wall, though it computes for 3. Red when `web`, which may
not run twice, loses its own error. Red when `never`, frozen in both Studios, still blames the PC (F395).
`twice`, 3 min: the gate, frozen in two Studios one after the other for longer than kit waits: red when it calls that a loop. And code that takes
3 s in each frame, for ever: red when that has no end. And a loop that starts after a pause: on a PC that is not full it has to take one try, not two.
And the gate with 5 minutes of patience in a Studio that stands still for 100 s: red when kit waits for it, and not only for the minute (F388)."""
import ctypes, json, os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here, twice = sys.argv[1], os.path.abspath(sys.argv[2]), 'twice' in sys.argv[3:]
# its text, the part in which Studio stands still, for how many seconds, how often, and what the answer must hold
GATE = '--@ job gate\n--@ server\ntask.delay(3, function() workspace:SetAttribute("Gate", true) end) return "armed"\n--@ server until workspace:GetAttribute("Gate") max=15s\nreturn "open"\n'
JOBS = [(GATE, 2, 70, 2, ['OK', 'open']),
    ('--@ job slow\n--@ server max=3s\nwhile true do local t = os.clock() repeat until os.clock() - t > 3 task.wait() end\n', 1, 0, 0,
     ['FAIL', 'not over after 3 s, and Studio stood still for']),
    (GATE.replace('gate', 'patient', 1).replace('max=15s', 'max=300s'), 2, 100, 1, ['OK', 'open']),
    ('--@ job loop\n--@ server\ntask.wait(4) while true do end\n', 1, 0, 0, ['FAIL', 'Roblox ended this code after 10 s'])] if twice else [
    (GATE, 2, 16, 1, ['OK', 'open']),
    ('--@ job side\n--@ client max=4s\ntask.wait(3) return "back"\n', 1, 16, 1, ['OK', 'back']),
    ('--@ job walk\n--@ server\nlocal n = 0 task.spawn(function() while task.wait(0.1) do n += 1 workspace:SetAttribute("n", n) end end)\n--@ wait 5s\n'
     '--@ server\nlocal n = workspace:GetAttribute("n") assert(n > 30, n) return "walked"\n', 2, 16, 1, ['OK', 'walked']),
    ('--@ job counts\n--@ server\nlocal n = 0 for i = 1, 1e9 do n += i % 7 end return "counted"\n', 1, 14, 1, ['OK', 'counted']),
    ('--@ job web\n--@ game web\n--@ server\ntask.wait(1) error("my own")\n', 2, 9, 1, ['FAIL', 'my own (the PC was so full']),
    ('--@ job never\n--@ server until false max=3s\n', 1, 9, 2, ['FAIL', 'it failed the same way twice', 2])]
nt = ctypes.WinDLL('ntdll'); K = ctypes.WinDLL('kernel32'); K.OpenProcess.restype = ctypes.c_void_p
def stands(pid, still):
    h = ctypes.c_void_p(K.OpenProcess(0x0800, False, pid))
    if h: (nt.NtSuspendProcess if still else nt.NtResumeProcess)(h); K.CloseHandle(h)
def read(path):
    try: return json.load(open(path, encoding='utf-8'))
    except (OSError, ValueError): return {}

assert not os.path.exists(here + '/home'), 'an empty folder, please'
os.makedirs(here + '/home'); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': here + '/home', 'ROOM_THREAD_ID': 'freeze'}; still = {}; frozen = {}
def kit(*a, **k): return subprocess.Popen([here + '/kit.exe', *a], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8', **k)
with turn(gb=2.6, minutes=5, who='freeze', core=True):
    t0 = time.time()
    try:
        ask = kit('do', 'P.rbxl', stdin=subprocess.PIPE); ask.stdin.write(''.join(j[0] for j in JOBS)); ask.stdin.close()
        while not all(os.path.exists(f'{here}/home/jobs/{n + 1}/answer.json') for n in range(len(JOBS))) and time.time() - t0 < 280:
            for s in read(here + '/home/now.json').get('studios', []):
                n = s.get('job')
                if n and str(s.get('part')).startswith(f'{JOBS[n - 1][1]} of ') and s['pid'] not in still and (n, s['pid']) not in frozen and sum(j == n for j, _ in frozen) < JOBS[n - 1][3]:
                    stands(s['pid'], True); still[s['pid']] = time.time() + JOBS[n - 1][2]; frozen[n, s['pid']] = 1; print(f'{time.time() - t0:5.1f} s: the Studio of job {n} stands still for {JOBS[n - 1][2]} s', flush=True)
            for pid in [p for p, end in still.items() if time.time() > end]: stands(pid, False); del still[pid]
            time.sleep(0.05)
    finally:
        for pid in still: stands(pid, False)
        kit('stop', *[f'j{n + 1}' for n in range(len(JOBS))]).wait(60)
        open(here + '/home/pause', 'w').close()
wrong = 0
for n, (_, _, _, times, right) in enumerate(JOBS, 1):
    a = read(f'{here}/home/jobs/{n}/answer.json'); said = json.dumps(a); tries = open(f'{here}/home/jobs/{n}/tries').read().strip()
    froze = sum(j == n for j, _ in frozen); good = a.get('verdict') == right[0] and right[1] in said and froze == times and (not twice or len(tries) == froze + 1) and len(tries) == (right[2:] or [len(tries)])[0]; wrong += not good
    print(f"{'right' if good else 'WRONG'}  job {n}: {a.get('verdict')}, frozen {froze} times, try {tries} | {a.get('why') or [p['value'] for p in a.get('parts', [])]}")
print(f'{time.time() - t0:.0f} s, {"ALL RIGHT" if not wrong else str(wrong) + " WRONG"}'); sys.exit(bool(wrong))
