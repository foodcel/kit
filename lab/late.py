"""A game on a full PC falls behind the wall: a frame moves it by 1/15 s at most (F351). A check that fails for that reason must not be believed.
python -I -X utf8 lab/late.py <exe> <empty folder>       about 40 s, 2 GB, and the whole processor: only while the PC is ours.
24 programs that count fill the PC, and Studio is held for 0.45 s of each 0.5, until the job begins for a second time. Right: OK, two tries.
Red when a FAIL of a game that was late is believed the first time: then the job says how little its game has moved in 3 s."""
import ctypes, json, os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here = sys.argv[1], os.path.abspath(sys.argv[2])
assert not os.path.exists(here), 'an empty folder, please'
os.makedirs(here + '/home'); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': here + '/home', 'ROOM_THREAD_ID': 'late'}
nt = ctypes.WinDLL('ntdll'); K = ctypes.WinDLL('kernel32'); K.OpenProcess.restype = ctypes.c_void_p
def stands(pid, still):
    h = ctypes.c_void_p(K.OpenProcess(0x0800, False, pid))
    if h: (nt.NtSuspendProcess if still else nt.NtResumeProcess)(h); K.CloseHandle(h)
def kit(text): return subprocess.Popen([here + '/kit.exe', 'do', 'P.rbxl', text], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8')
def tries(n):
    try: return len(open(f'{here}/home/jobs/{n}/tries').read())
    except OSError: return 0
def plays(): # the Studio in which part 2 of job 2 runs
    try: return next((s['pid'] for s in json.load(open(here + '/home/now.json', encoding='utf-8'))['studios'] if s.get('job') == 2 and str(s.get('part')).startswith('2 of')), 0)
    except (OSError, ValueError): return 0
LATE = '--@ game players=0\n--@ server\nlocal t = time() task.wait(3) local moved = time() - t assert(moved > 2.5, "in 3 s the game has moved by " .. moved) return "moved"\n'
full = []; held = 0
with turn(gb=2.6, minutes=4, who='late', core=True):
    try:
        print(kit('--@ server return "warm"').communicate(timeout=90)[0].split('\n')[1])
        for _ in range(24): full.append(subprocess.Popen([sys.executable, '-I', '-c', 'while True: pass'], creationflags=0x08000000)); time.sleep(0.1) # not at one blow: that is hard on a power supply
        t = time.time(); ask = kit(LATE)
        while tries(2) < 2 and ask.poll() is None and time.time() - t < 90:
            pid = plays()
            if pid: stands(pid, True); time.sleep(0.45); stands(pid, False); held += 1
            time.sleep(0.05)
        took = time.time() - t
        while full: full.pop().kill(); time.sleep(0.05)
        said = ask.communicate(timeout=120)[0]
    finally:
        for p in full: p.kill()
        open(here + '/home/pause', 'w').close()
try: died = open(f'{here}/home/jobs/2/died').read().strip()
except OSError: died = ''
good = ' OK' in said and 'moved' in said and tries(2) == 2 and 'the PC was full' in died
print('right' if good else 'WRONG', f'| tries {tries(2)}, held {held} times in the first {took:.0f} s, not believed: {died or "nothing"} |', ' / '.join(said.split('\n'))[:260]); sys.exit(not good)
