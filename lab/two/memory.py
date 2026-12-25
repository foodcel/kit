"""What does each Studio of a test with two players hold?   python -I -X utf8 memory.py <kit.exe> <place> [seconds to play]     (F360)
Memory of every program below our hub, every few seconds: what nobody else can have, and what Windows has promised. The roles by their start line."""
import ctypes, ctypes.wintypes as w, json, os, re, subprocess, sys, threading, time
sys.path[:0] = [os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')]
from turn import turn
exe, place, play = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else '20'
HOME = os.environ.get('KIT_HOME') or 'C:/tmp/kit-new/look/night/home'; env = {**os.environ, 'KIT_HOME': HOME}
K = ctypes.WinDLL('kernel32'); P = ctypes.WinDLL('psapi'); K.OpenProcess.restype = K.CreateToolhelp32Snapshot.restype = w.HANDLE
class Mem(ctypes.Structure): _fields_ = [('cb', w.DWORD), ('faults', w.DWORD)] + [(n, ctypes.c_size_t) for n in 'pws ws qpp qp qnp qn page ppage private held shared'.split()]
class Entry(ctypes.Structure): _fields_ = [('size', w.DWORD), ('u', w.DWORD), ('pid', w.DWORD), ('heap', ctypes.c_size_t), ('mod', w.DWORD), ('threads', w.DWORD), ('parent', w.DWORD), ('pri', ctypes.c_long), ('flags', w.DWORD), ('exe', ctypes.c_char * 260)]
class All(ctypes.Structure): _fields_ = [('l', w.DWORD), ('load', w.DWORD)] + [(n, ctypes.c_ulonglong) for n in 'tp ap tpf apf tv av ae'.split()]
def mem(pid):
    h = w.HANDLE(K.OpenProcess(0x1010, False, pid)); m = Mem(); m.cb = ctypes.sizeof(m)
    good = P.GetProcessMemoryInfo(h, ctypes.byref(m), m.cb); K.CloseHandle(h)
    return (m.held / 2**30, m.private / 2**30) if good else (0, 0)
def studios(root):
    s = w.HANDLE(K.CreateToolhelp32Snapshot(2, 0)); e = Entry(); e.size = ctypes.sizeof(e); all_ = []
    more = K.Process32First(s, ctypes.byref(e))
    while more: all_.append((e.pid, e.parent, e.exe)); more = K.Process32Next(s, ctypes.byref(e))
    K.CloseHandle(s); got = {root}
    for _ in range(6): got |= {p for p, q, _ in all_ if q in got}
    return [p for p, _, n in all_ if p in got and n.lower().startswith(b'robloxstudio')]
def free(): m = All(); m.l = ctypes.sizeof(m); K.GlobalMemoryStatusEx(ctypes.byref(m)); return m.ap / 2**30
def roles():
    line = 'Get-CimInstance Win32_Process -Filter "name=\'RobloxStudioBeta.exe\'" | ForEach-Object { "$($_.ProcessId)|$($_.CommandLine)" }'
    out = subprocess.run(['powershell', '-NoProfile', '-Command', line], capture_output=True, text=True, creationflags=0x08000000).stdout
    said = dict(l.partition('|')[::2] for l in out.splitlines() if '|' in l)
    return {int(p): 'server' if 'StartServer' in c else 'player' if 'StartClient' in c else 'asks' for p, c in said.items()}
job = f'--@ job what two players hold\n--@ game players=2\n--@ server until #game.Players:GetPlayers() == 2 max=60s\n--@ wait {play}s max=5m\n--@ shot one\n-- {time.time()}\n'
if os.path.exists(HOME + '/pause'): os.remove(HOME + '/pause')
with turn(gb=8, minutes=4, who='lead, two players', one=True):
    t0, f0, out, who = time.time(), free(), [], {}
    def run(*a, text=None):
        p = subprocess.Popen([exe, *a], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf8')
        if text: p.stdin.write(text)
        p.stdin.close(); threading.Thread(target=lambda: out.append(p.stdout.read()), daemon=True).start(); return p
    p, most = run('do', place, text=job), 0
    while time.time() - t0 < 230:
        if p.poll() is not None:
            time.sleep(.3); more = re.search(r'(j\d+) WAIT', out[-1])
            if not more: break
            p = run('wait', more[1])
        try: hub = json.load(open(HOME + '/now.json', encoding='utf8'))['pid']
        except (OSError, ValueError): continue
        row = {q: mem(q) for q in studios(hub)}; most = max(most, sum(h for h, _ in row.values()))
        if len(row) > 1 and any(q not in who for q in row): who = roles()
        if row: print(f"{time.time() - t0:5.0f} s  all {sum(h for h, _ in row.values()):5.2f} GB, free {free():5.1f} |", ', '.join(f'{who.get(q, "asks")} {h:.2f} of {a:.2f}' for q, (h, a) in sorted(row.items(), key=lambda r: who.get(r[0], 'asks'))), flush=True)
        time.sleep(4)
    print(out[-1][:200]); print(f'free before {f0:.1f}; the most they held {most:.2f} GB')
    open(HOME + '/pause', 'w').close()
