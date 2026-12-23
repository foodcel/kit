# Runs kit's own tests against a real Studio, with a booking at the desk.
# usage: real.py studio::real|play::real [small|big|file] [alone] [core] [job.luau...]      core: goes first at the desk
import json, os, shutil, subprocess, sys; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(HERE)); ROOT = HERE + '/../..'
from turn import turn
import link
name, *rest = [a for a in sys.argv[1:] if a not in ('alone', 'core')]; jobs = [os.path.abspath(a) for a in rest if a.endswith('.luau')]; place = [a for a in rest if not a.endswith('.luau')]
PLACES = {'small': os.path.dirname(HERE) + '/saved.rbxl', 'big': 'C:/tmp/kit-new/short/real-harmless.rbxl'}
env = {**os.environ, 'KIT_HOME': os.environ.get('KIT_HOME') or 'C:\\tmp\\kit-new\\short\\home', 'KIT_PLACE': PLACES.get(place[0], place[0]) if place else PLACES['small'], 'KIT_JOBS': ';'.join(jobs)}
# Built first, at low priority, and run as a copy: so nobody holds the desk while cargo builds, and the sources may go on changing
out = subprocess.run(['cargo', 'test', '--no-run', '--message-format=json'], cwd=ROOT, check=True, creationflags=0x4000, stdout=subprocess.PIPE, text=True).stdout
exe = next(d['executable'] for d in map(json.loads, out.splitlines()) if d.get('executable') and d['profile']['test'] and 'bin' in d['target']['kind']); mine = f'C:/tmp/kit-new/short/run/{os.getpid()}.exe'
os.makedirs(os.path.dirname(mine), exist_ok=True); shutil.copy(exe, mine)
try:
    with turn(gb=2.4 if 'big' in place else 1.8, minutes=4, who='hub' if 'core' in sys.argv else 'short', core='core' in sys.argv, alone='alone' in sys.argv): sys.exit(subprocess.run([mine, name, '--ignored', '--nocapture', '--test-threads=1'], cwd=ROOT, env=env).returncode)
finally:
    os.remove(mine)
    # Our link helper outlives us, so that nobody loses his link. Here we can look: it goes unless it owns the port of the PC (F254)
    home = os.path.normcase(os.path.abspath(env['KIT_HOME'])); rows = subprocess.run(['powershell', '-NoProfile', '-Command', "Get-CimInstance Win32_Process -Filter \"Name='StudioMCP.exe'\" | % { \"$($_.ProcessId)|$($_.ExecutablePath)\" }"], capture_output=True, text=True).stdout
    for pid, path in (l.split('|') for l in rows.split('\n') if '|' in l):
        if os.path.normcase(path.strip()).startswith(home) and link.owner() != int(pid): os.kill(int(pid), 9)
