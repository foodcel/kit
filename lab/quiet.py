"""An ordinary pause is no standstill: a game waits for some seconds, then a check fails. It must fail once, at once, and nobody may blame a full PC.
python -I -X utf8 lab/quiet.py <exe> <empty folder>"""
import json, os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here = sys.argv[1], os.path.abspath(sys.argv[2])
assert not os.path.exists(here), 'an empty folder, please'
os.makedirs(here + '/home'); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': here + '/home', 'ROOM_THREAD_ID': 'quiet'}
HELD = json.dumps({'datamodel_type': 'Client', 'actions': [{'action': 'keyDown', 'key_code': 'W'}, {'action': 'wait', 'wait_time_ms': 7000}, {'action': 'keyUp', 'key_code': 'W'}]})
JOBS = {'a wait between two parts of the player': '--@ client\nreturn 1\n--@ wait 7s\n--@ client\nerror("my own")\n',
        '7 s on the server between them': '--@ client\nreturn 1\n--@ server\ntask.wait(7)\n--@ client\nassert(false, "my own")\n',
        'a tool of Studio of 7 s, then the server': '--@ server\nreturn 1\n--@ studio user_keyboard_input ' + HELD + '\n--@ server\nerror("my own")\n',
        'the same, then a wait': '--@ server\nreturn 1\n--@ studio user_keyboard_input ' + HELD + '\n--@ wait 1s\n--@ server\nerror("my own")\n',
        'a game that was kept': '--@ server\nreturn 1\n--@ keep\n'}
def kit(what, text): return subprocess.Popen([here + '/kit.exe', 'do', what, text], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8')
bad = 0
with turn(gb=4.5, minutes=5, who='quiet', core=True):
    t = time.time()
    try:
        asks = {k: kit('P.rbxl', v) for k, v in JOBS.items()}; said = {k: p.communicate(timeout=200)[0].strip() for k, p in asks.items()}
        kept = next(l for l in said['a game that was kept'].split('\n') if l.startswith('j')).split()[0]
        time.sleep(8); said['a game that was kept'] = kit(kept, '--@ client\nerror("my own")\n').communicate(timeout=200)[0].strip()
    finally: open(here + '/home/pause', 'w').close()
for k, text in said.items():
    n = next((l for l in text.split('\n') if l.startswith('j')), 'j0').split()[0]
    tries = len(open(f'{here}/home/jobs/{n[1:]}/tries').read()) if n != 'j0' else 0; good = ' FAIL ' in text and 'my own' in text and 'so full' not in text and tries == 1; bad += not good
    print('right' if good else 'WRONG', f'| {k} | {n}, tries {tries} |', ' / '.join(text.split('\n'))[:260])
print(f'{time.time() - t:.0f} s,', f'{bad} WRONG' if bad else 'ALL RIGHT'); sys.exit(bad)
