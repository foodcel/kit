# What the measuring programs of this folder share: a warm Studio, calls that do not wait for each other, its log and its threads.
import sys, os, time, json, threading, glob, re, ctypes, shutil, collections
LAB = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path[:0] = [LAB, LAB + '/fit']
import raw, flags
from link import Job, Link, K, free, w
from turn import turn
SCRATCH = 'C:/tmp/kit-new/short/'
PLACES = {'small': raw.HERE + 'saved.rbxl', 'big': SCRATCH + 'real-harmless.rbxl', 'plain': SCRATCH + 'plain.rbxl'}      # big = the owner's map after lab/fit/nopbr.py: Studio uploads texture packs of the original. Never in git
now = time.perf_counter

class Call:
    "one call on its way: .t0 sent, .t1 answered, .text"
    def __init__(s): s.t0 = now(); s.t1 = None; s.raw = None; s.ev = threading.Event()
    @property
    def text(s): return ' '.join(c.get('text', f"<{c.get('type')} {len(c.get('data', ''))}>") for c in s.raw.get('result', {}).get('content', [])) or 'ERR ' + json.dumps(s.raw.get('error'))[:300]
    def wait(s, t=60):
        if not s.ev.wait(t): raise TimeoutError(f'no answer in {t} s')
        return s.text
class Fly(Link):
    "Link whose calls may overlap"
    def __init__(s, x): s.lock = threading.Lock(); s.open = {}; super().__init__(x)
    def send(s, o):
        with s.lock: super().send(o)
    def read(s):
        for l in s.p.stdout:
            t = now()
            try: d = json.loads(l)
            except ValueError: continue
            c = s.open.pop(d.get('id'), None)
            if c: c.raw = d; c.t1 = t; c.ev.set()
            else:
                with s.ev: s.got[d.get('id')] = d; s.ev.notify_all()
    def fly(s, tool, **a):
        c = Call()
        with s.ev: s.n += 1; i = s.n
        s.open[i] = c; s.send({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": tool, "arguments": a}}); return c
    def lua(s, i, code, world='Edit'): return s.fly('execute_luau', studio_id=i, datamodel_type=world, code=code)

class TE(ctypes.Structure): _fields_ = [('n', w.DWORD), ('u', w.DWORD), ('tid', w.DWORD), ('pid', w.DWORD), ('b', ctypes.c_long), ('d', ctypes.c_long), ('f', w.DWORD)]
K.OpenThread.restype = w.HANDLE; K.CreateToolhelp32Snapshot.restype = w.HANDLE; K.GetThreadDescription.argtypes = [w.HANDLE, ctypes.POINTER(w.LPWSTR)]
FREQ = 4.2e9      # shortcut: cycles are turned into seconds with one fixed clock (7800X3D, about 4.2 to 5 GHz), good for shares only
def threads(pid):
    "{(number, name): cycles so far}"
    h = w.HANDLE(K.CreateToolhelp32Snapshot(4, 0)); e = TE(); e.n = ctypes.sizeof(e); r = {}; ok = K.Thread32First(h, ctypes.byref(e))
    while ok:
        if e.pid == pid:
            t = K.OpenThread(0x0800 | 0x0040, False, e.tid)
            if t:
                s = w.LPWSTR(); K.GetThreadDescription(t, ctypes.byref(s)); c = ctypes.c_ulonglong(); K.QueryThreadCycleTime(w.HANDLE(t), ctypes.byref(c)); r[e.tid, s.value or '?'] = c.value; K.CloseHandle(t)
        ok = K.Thread32Next(h, ctypes.byref(e))
    K.CloseHandle(h); return r
def busiest(a, b, n=8):
    d = collections.Counter()
    for k, v in b.items(): d[k[1]] += v - a.get(k, 0)
    return ', '.join(f'{k} {v / FREQ:.2f}' for k, v in d.most_common(n) if v / FREQ > .004)

class RMP(ctypes.Structure): _fields_ = [('pid', w.DWORD), ('t', w.FILETIME), ('app', w.WCHAR * 256), ('svc', w.WCHAR * 64), ('kind', ctypes.c_int), ('st', w.ULONG), ('ses', w.DWORD), ('re', w.BOOL)]
def holders(f):
    "the processes that have file f open, asked from Windows' Restart Manager (it only looks)"
    R = ctypes.WinDLL('rstrtmgr'); h = w.DWORD(); key = ctypes.create_unicode_buffer(33); R.RmStartSession(ctypes.byref(h), 0, key)
    try:
        R.RmRegisterResources(h, 1, (w.LPCWSTR * 1)(f), 0, None, 0, None); need = w.UINT(); n = w.UINT(8); a = (RMP * 8)(); why = w.DWORD()
        return {a[i].pid for i in range(n.value)} if not R.RmGetList(h, ctypes.byref(need), ctypes.byref(n), a, ctypes.byref(why)) else set()
    finally: R.RmEndSession(h)

def no_packs(log):
    "Studio must not have tried to upload texture packs: nothing goes out without the owner's yes"
    n = len(re.findall(rb'^(?!.*FFlag).*TexturePack', open(log, 'rb').read(), re.M))      # a switch of that name is only listed
    print(f"!!!!!! {n} LINES ABOUT TEXTURE PACKS in this Studio's log: it may have uploaded something. Tell the lead" if n else '   no texture packs in the log', flush=True)

class Warm:
    "with Warm('name') as S: S.L the link, S.host the empty Studio, S.pid its process"
    def __init__(s, name, cap=3500, minutes=6): s.name = name; s.cap = cap; s.minutes = minutes; s.n = 0
    def __enter__(s):
        s.J = Job(s.cap, minutes=s.minutes); s.J.x = flags.exe('fps60'); s.L = Fly(s.J.x)
        try: t = time.time(); s.host = s.J.empty(s.L, 'short-' + s.name); s.pid = s.J.pids()[0]; s.log = s.find_log(t)
        except BaseException: s.__exit__(); raise
        return s
    def __exit__(s, *a):
        if getattr(s, 'log', None): no_packs(s.log)
        s.J.end(); s.L.end()
    def find_log(s, t): return next(f for f in glob.glob(raw.LOGS + r'\*Studio*.log') if os.path.getctime(f) > t - 1 and s.pid in holders(f))
    def copy(s, kind):
        s.n += 1; p = f'{SCRATCH}{s.name}-{os.getpid()}-{s.n}.rbxl'; shutil.copyfile(PLACES[kind], p); return p.replace('/', '\\')
    def lines(s, start=0):
        "log lines from byte `start`: [(clock text, thread, category, text)], and the new end. Lines that may name the account are dropped"
        with open(s.log, 'rb') as f: f.seek(start); b = f.read()
        r = []
        for l in b.decode('utf8', 'replace').splitlines():
            m = re.match(r'(\S+?),([\d.]+),(\w+),(\w+)(?:,\w+)? ?(?:\[([^\]]*)\])? ?(.*)', l)
            if m and not re.search(r'(?i)Player \d|user|login|account|auth|token|cookie|displayname', l): r.append((m[1], float(m[2]), m[3], m[5] or '', m[6]))
        return r, start + len(b)
    def cpu(s): return s.J.cpu()
def clean():
    for f in glob.glob(SCRATCH + '*-*-*.rbxl*'):
        try: os.remove(f)
        except OSError: pass
def stats(v): v = sorted(v); return f'middle {v[len(v) // 2]:.2f} s, slowest {v[-1]:.2f} s, fastest {v[0]:.2f} s, {len(v)} runs'
