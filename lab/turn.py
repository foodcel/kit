# The booking desk: every program of this build that starts a Studio asks here first, so that all of them together leave 6 GB free.
#   from turn import turn
#   with turn(gb=3, minutes=5, who='short'): ...        waits for its place, then holds the booking until the block or the process ends
#   with turn(gb=2, minutes=5, who='hub', core=True): ...             the tool itself (src/) in a real Studio: ahead of everybody who measures
#   with turn(gb=3, minutes=2, who='short', alone=True): ...        for a run that measures time: nobody else of this build has a Studio meanwhile
#   with turn(gb=5.7, minutes=5, who='fit', one=True): ...          one single job and nothing else of ours meanwhile: 3 GB stay free, not 6 (the owner, 23 Dec 12:50)
# One without a window: 1 GB idle, 1.6 in a game, 2.1 with a picture. With a window 4. Two players 6.
# `python -I turn.py` shows who holds what.
import contextlib, ctypes, json, os, shutil, sys, time
from ctypes import wintypes as w
K = ctypes.WinDLL('kernel32', use_last_error=True); PS = ctypes.WinDLL('psapi')
FILE = 'C:/tmp/kit-new/turns.json'; FLOOR = 6.0          # GB that stay free for everybody else by day: the owner's rule
K.CreateMutexW.restype = K.OpenProcess.restype = K.CreateToolhelp32Snapshot.restype = w.HANDLE
class PE(ctypes.Structure): _fields_ = [('n', w.DWORD), ('u', w.DWORD), ('pid', w.DWORD), ('heap', ctypes.c_size_t), ('m', w.DWORD), ('t', w.DWORD), ('ppid', w.DWORD), ('pri', ctypes.c_long), ('f', w.DWORD), ('exe', w.WCHAR * 260)]
class PMC(ctypes.Structure): _fields_ = [('cb', w.DWORD), ('pf', w.DWORD)] + [(n, ctypes.c_size_t) for n in ('pws', 'ws', 'qpp', 'qp', 'qnp', 'qn', 'pfu', 'ppfu', 'priv')]
class MS(ctypes.Structure): _fields_ = [('l', w.DWORD), ('load', w.DWORD)] + [(n, ctypes.c_ulonglong) for n in ('tp', 'ap', 'tpf', 'apf', 'tv', 'av', 'x')]
MUTEX = K.CreateMutexW(None, False, 'Local\\kit-new-turn')

def night():
    "the owner's words of 23 Dec: the PC is ours from 00:00 to 08:00, each night until the 30,000 jobs are done"
    return time.strftime('%Y-%m-%d') >= '2026-12-24' and time.strftime('%H') < '08'
def floor_now():
    "GB that stay free; at night as many as the lead has written down after the climb"
    if not night(): return FLOOR
    try: return float(open('C:/tmp/kit-new/exe/floor.txt').read())
    except (OSError, ValueError): return 3.5
def page_file_max():
    "GB the page files may still grow to: Windows makes them bigger by itself when promised memory runs short (seen on 22 Dec: 95 GB promised in all)"
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r'SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management') as k: rows = winreg.QueryValueEx(k, 'PagingFiles')[0]
    return sum(int(r.split()[-1]) for r in rows if len(r.split()) == 3) / 1024
def free():
    "GB of memory free, and GB that Windows can still promise once its page file has grown (20 GB of the disk stay free)"
    m = MS(); m.l = ctypes.sizeof(m); K.GlobalMemoryStatusEx(ctypes.byref(m)); left = m.apf / 2**30
    grow = max(0, page_file_max() - (m.tpf - m.tp) / 2**30); return m.ap / 2**30, left + min(grow, max(0, shutil.disk_usage('C:/').free / 2**30 - 20))
def born(pid):
    "the moment a program started, 0 if it has ended: a number alone is no identity, Windows gives it away again"
    h = K.OpenProcess(0x101000, False, pid)
    if not h: return 0
    t = [w.FILETIME() for _ in range(4)]; ok = K.GetProcessTimes(w.HANDLE(h), *[ctypes.byref(x) for x in t]); lives = K.WaitForSingleObject(w.HANDLE(h), 0) == 0x102
    K.CloseHandle(w.HANDLE(h)); return (t[0].dwHighDateTime << 32 | t[0].dwLowDateTime) if ok and lives else 0
def tree():
    s = w.HANDLE(K.CreateToolhelp32Snapshot(2, 0)); e = PE(); e.n = ctypes.sizeof(e); kids = {}; ok = K.Process32FirstW(s, ctypes.byref(e))
    while ok: kids.setdefault(e.ppid, []).append((e.pid, e.exe)); ok = K.Process32NextW(s, ctypes.byref(e))
    K.CloseHandle(s); return kids
def used(pid, kids):
    "GB the program and all it started hold now"
    todo, gb = [pid], 0.0
    while todo:
        p = todo.pop(); todo += [c for c, _ in kids.get(p, [])]
        h = K.OpenProcess(0x1000, False, p)
        if h:
            m = PMC(); m.cb = ctypes.sizeof(m)
            if PS.GetProcessMemoryInfo(w.HANDLE(h), ctypes.byref(m), m.cb): gb += m.priv / 2**30
            K.CloseHandle(w.HANDLE(h))
    return gb
def his():
    "a job of the owner's chats waits for memory: whatever else we want has time (seen 25 Dec: a test run of ours got its 3 GB while two of his waited)"
    try: n = json.load(open(os.environ['LOCALAPPDATA'] + '/kit-jobs/now.json', encoding='utf8')); return time.time() * 1000 - n['at'] < 5000 and any('of memory' in w['why'] for w in n['waiting'])
    except (OSError, ValueError, KeyError): return False
def desk(change):
    "change(rows) under the lock; rows of dead programs are gone first"
    if K.WaitForSingleObject(w.HANDLE(MUTEX), 30000) not in (0, 0x80): raise TimeoutError('the booking desk is held for 30 s')
    try:
        os.makedirs(os.path.dirname(FILE), exist_ok=True)
        try: rows = json.load(open(FILE, encoding='utf8'))
        except (OSError, ValueError): rows = []
        rows = [r for r in rows if born(r['pid']) == r['born']]
        out = change(rows); json.dump(rows, open(FILE, 'w', encoding='utf8'), indent=1); return out
    finally: K.ReleaseMutex(w.HANDLE(MUTEX))

@contextlib.contextmanager
def turn(gb, minutes, who, alone=False, wait_minutes=60, quiet=False, core=False, one=False):
    "alone: no other program of this build has a Studio meanwhile, for a run that measures time; 5 minutes at most. core: the tool's own runs go ahead of all measuring"
    one = one or bool(os.environ.get('ONE')); alone = alone or one   # ONE=1 python check.py: a whole check as one job at a time
    assert not alone or minutes <= 5, 'alone for 5 minutes at most'
    assert gb <= 2.6 or minutes <= 15 or night(), 'several Studios open for more than 15 minutes need the owner\'s word'
    me = os.getpid(); row = {'pid': me, 'born': born(me), 'who': who, 'gb': gb, 'since': time.time() - 7200 * core, 'until': 0, 'in': False, 'alone': alone, 'floor': min(3.0, floor_now()) if one else floor_now()}; t0 = said = time.time()
    def ask(rows):
        mine = next((r for r in rows if r['pid'] == me and r['since'] == row['since']), None)
        if not mine: rows.append(row); mine = row
        ahead = [r for r in rows if not r['in'] and r['since'] < mine['since']]
        kids = tree(); held = {r['pid']: used(r['pid'], kids) for r in rows if r['in']}; promised = sum(max(0, r['gb'] - held[r['pid']]) for r in rows if r['in'])
        ram, commit = free(); room = min(ram, commit - 4) - (min(3.0, floor_now()) if one else floor_now()) - promised
        # one who would not fit even if nothing of ours ran (others hold the memory) keeps nobody waiting
        ahead = [r for r in ahead if r['gb'] <= min(ram, commit - 4) - r.get('floor', floor_now()) + sum(held.values())]      # with the floor that HE must leave
        # first come, first served; a small one may pass as long as the first has waited under 3 minutes (a core run stands in the line as if it had come 2 hours before)
        inside = [r for r in rows if r['in']]; clash = alone and inside or any(r['alone'] for r in inside)
        clash = clash or not core and time.time() - t0 < 600 and his()     # 10 minutes at most: beside a line that is never empty nothing would ever be built
        if not clash and gb <= room and (not ahead or gb <= 2.6 and not alone and time.time() - min(r['since'] + 7200 * (time.time() - r['since'] > 7000) for r in ahead) < 180):
            mine.update(**{'in': True, 'until': time.time() + minutes * 60}); return True, room, ahead
        return False, room, ahead
    while True:
        ok, room, ahead = desk(ask)
        if ok: break
        if time.time() - t0 > wait_minutes * 60: desk(lambda rows: rows.__setitem__(slice(None), [r for r in rows if r['since'] != row['since']])); raise TimeoutError(f'no room for {gb} GB in {wait_minutes} minutes')
        if not quiet and time.time() - said > 30: said = time.time(); print(f'   waits for {gb} GB: {room:.1f} GB to give, {len(ahead)} ahead', flush=True)
        time.sleep(1)
    try: yield
    finally: desk(lambda rows: rows.__setitem__(slice(None), [r for r in rows if not (r['pid'] == me and r['since'] == row['since'])]))

if __name__ == '__main__':
    kids = tree(); ram, commit = free(); print(f'free {ram:.1f} GB, commit left {commit:.1f} GB, floor {floor_now()} GB')
    for r in desk(lambda rows: list(rows)): print(f"{r['who']}: pid {r['pid']}, {r['gb']} GB booked, {used(r['pid'], kids):.1f} used, " + (f"{(r['until'] - time.time()) / 60:.1f} min left{', alone' if r['alone'] else ''}" if r['in'] else f"waits {time.time() - r['since']:.0f} s"))
