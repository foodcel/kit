"""N15: may our Studios run at normal priority? When others fill the PC, how much does kit still get done? And how much does the owner feel it?
python -I -X utf8 priority.py <exe> <empty folder> [night]
By day all of it stays on 4 of the 16 threads (6 foreign programs, 2 Studios, 2.6 GB, 6 min), so nobody else notices. `night`: the whole PC, 24 and 12, 8 GB.
`hand`: a program at normal priority that wakes every 20 ms and does 2 ms of work: how late is it? `work`: one that computes all the time, as his own
Studio does: how much of a processor does it get, compared with nobody else there?"""
import ctypes, json, os, shutil, subprocess, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here, night = sys.argv[1], os.path.abspath(sys.argv[2]), 'night' in sys.argv[3:]
assert not night or time.localtime().tm_hour < 8, 'the whole PC only at night: the owner works by day'
assert not os.path.exists(here), 'an empty folder, please'
K = ctypes.WinDLL('kernel32'); K.OpenProcess.restype = ctypes.c_void_p; K.GetCurrentProcess.restype = ctypes.c_void_p
K.SetProcessAffinityMask.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
BELOW, NORMAL = 0x4000, 0x20
SPIN, CALLERS, SECONDS, GB = (24, 24, 120, 8) if night else (6, 4, 70, 2.6)
JOBS = [('--@ server\ntask.delay(0.15, function() workspace:SetAttribute("Gate", true) end) return "armed"\n--@ server until workspace:GetAttribute("Gate") max=15s\nreturn "open"\n', 'open'),
        ('--@ client max=4s\ntask.wait(0.5) return "back"\n', 'back'),
        ('--@ edit\nlocal g = Instance.new("ScreenGui") g.Name = "Shop" local b = Instance.new("TextButton") b.Size, b.Text = UDim2.fromOffset(200, 80), "Buy" b.Parent = g g.Parent = game.StarterGui\n'
         'local s = Instance.new("LocalScript") s.Source = "script.Parent.Activated:Connect(function() script.Parent.Text = \'Sold\' end)" s.Parent = b\n--@ click Buy\n--@ client until game.Players.LocalPlayer.PlayerGui.Shop.TextButton.Text == "Sold" max=3s\nreturn "sold"\n', 'sold'),
        ('--@ edit\nlocal n = 0 for i = 1, 3e7 do n += i % 7 end return "counted"\n', 'counted'),
        ('--@ server\nlocal t, n = os.clock(), 0 for i = 1, 1.5e8 do n += i % 7 end return `computed`\n', 'computed')]
HAND = '''import time
end=time.perf_counter()+%d; late=[]
while time.perf_counter()<end:
    t=time.perf_counter(); time.sleep(0.02); x=0
    for i in range(30000): x+=i
    late.append((time.perf_counter()-t)*1000)
late.sort(); n=len(late); print("half within %%.0f ms, 95 of 100 within %%.0f, worst %%.0f" %% (late[n//2], late[int(n*.95)], late[-1]))'''
WORK = '''import time
end=time.perf_counter()+%d; n=0; t=time.process_time()
while time.perf_counter()<end:
    for i in range(20000): n+=1
print(n, time.process_time()-t)'''
def read(path):
    try: return json.load(open(path, encoding='utf-8'))
    except (OSError, ValueError): return None
home = here + '/home'; os.makedirs(home); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': home, 'ROOM_THREAD_ID': 'priority'}; want = [BELOW]; over = threading.Event()
def quiet(args, **k): return subprocess.Popen(args, creationflags=0x08000000, text=True, encoding='utf-8', **k)

def sets():  # only the Studios of this home, by their number; what it is now is read each time, for a new Studio starts below normal
    while not over.is_set():
        for s in (read(home + '/now.json') or {}).get('studios', []):
            h = ctypes.c_void_p(K.OpenProcess(0x1200, False, s.get('pid') or 0))
            if h and K.GetPriorityClass(h) != want[0]: K.SetPriorityClass(h, want[0])
            if h: K.CloseHandle(h)
        over.wait(0.1)

def phase(name, spins, kit, seconds, base=[0]):
    rows, end = [], time.time() + seconds
    spin = [quiet([sys.executable, '-I', '-c', 'while True: pass']) for _ in range(spins)]
    felt = [quiet([sys.executable, '-I', '-c', t % seconds], stdout=subprocess.PIPE) for t in (HAND, WORK)]
    def caller(k):
        n = k
        while time.time() < end:
            text, right = JOBS[n % len(JOBS)]; text += f'-- {k} {n}\n'; n += 1; t = time.time()  # the same text twice is one job
            r = subprocess.run([here + '/kit.exe', 'do', 'P.rbxl'], input=text, capture_output=True, cwd=here, env=env, text=True, encoding='utf-8', creationflags=0x08000000)
            rows.append((time.time() - t, r.returncode == 0 and right in r.stdout, r.stdout[-400:]))
    if kit: want[0] = kit
    ts = [threading.Thread(target=caller, args=(k,)) for k in range(CALLERS)] if kit else []
    for t in ts: t.start()
    try:
        hand, work = [p.communicate()[0].strip() for p in felt]
        for t in ts: t.join(200)
    finally:
        for p in spin: p.kill()
    n = int(work.split()[0]) / seconds; base[0] = base[0] or n
    took = sorted(r[0] for r in rows); bad = [r for r in rows if not r[1]]
    print(f'{name:28} hand: {hand:52} work: {n / base[0] * 100:4.0f} %' + (f' | {len(rows):3} jobs, half within {took[len(took) // 2]:5.1f} s, slowest {took[-1]:5.1f} s, wrong {len(bad)}' if rows else ''), flush=True)
    for r in bad[:4]: print('      ', r[2].replace('\n', ' / ')[:300])

with turn(gb=GB, minutes=12, who='priority', alone=night, core=True):
    if not night: K.SetProcessAffinityMask(ctypes.c_void_p(K.GetCurrentProcess()), 0xF000)  # all we start inherits it
    threading.Thread(target=sets, daemon=True).start()
    try:
        phase('nobody else', 0, None, 10); phase(f'{SPIN} foreign programs', SPIN, None, 15)
        phase('kit to get warm', 0, BELOW, 20)
        for again in range(1 if night else 2):
            phase('kit below normal', 0, BELOW, SECONDS); phase('kit normal', 0, NORMAL, SECONDS)
            phase(f'kit below normal, {SPIN} foreign', SPIN, BELOW, SECONDS); phase(f'kit normal, {SPIN} foreign', SPIN, NORMAL, SECONDS)
    finally:
        over.set(); open(home + '/pause', 'w').close()
