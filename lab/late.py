"""A game on a full PC falls behind the wall: a frame moves it by 1/15 s at most (F351). A check that fails for that reason must not be believed.
python -I -X utf8 lab/late.py <exe> <empty folder>       about 40 s, 2 GB, and the whole processor: only while the PC is ours.
64 programs that count take every processor, until the job begins for a second time; then they end, one after the other. Right: OK, two tries.
Red when a FAIL of a game that was late is believed the first time: then the job says how little its game has moved in 3 s."""
import json, os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here = sys.argv[1], os.path.abspath(sys.argv[2])
assert not os.path.exists(here), 'an empty folder, please'
os.makedirs(here + '/home'); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': here + '/home', 'ROOM_THREAD_ID': 'late'}
def kit(text): return subprocess.Popen([here + '/kit.exe', 'do', 'P.rbxl', text], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8')
def tries(n):
    try: return len(open(f'{here}/home/jobs/{n}/tries').read())
    except OSError: return 0
LATE = '--@ game players=0\n--@ server\nlocal t = time() task.wait(3) local moved = time() - t assert(moved > 2.5, "in 3 s the game has moved by " .. moved) return "moved"\n'
full = []
with turn(gb=2.6, minutes=4, who='late', core=True):
    try:
        print(kit('--@ server return "warm"').communicate(timeout=90)[0].split('\n')[1])
        for _ in range(64): full.append(subprocess.Popen([sys.executable, '-I', '-c', 'while True: pass'], creationflags=0x08000000)); time.sleep(0.05) # not at one blow: that is hard on a power supply
        t = time.time(); ask = kit(LATE)
        while tries(2) < 2 and ask.poll() is None and time.time() - t < 60: time.sleep(0.1)
        took = time.time() - t
        while full: full.pop().kill(); time.sleep(0.03)
        said = ask.communicate(timeout=120)[0]
    finally:
        for p in full: p.kill()
        open(here + '/home/pause', 'w').close()
try: died = open(f'{here}/home/jobs/2/died').read().strip()
except OSError: died = ''
good = ' OK' in said and 'moved' in said and tries(2) == 2 and 'the PC was full' in died
print('right' if good else 'WRONG', f'| tries {tries(2)}, the first took {took:.0f} s and was not believed: {died or "it was"} |', ' / '.join(said.split('\n'))[:260]); sys.exit(not good)
