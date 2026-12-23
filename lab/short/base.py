# What studio.rs and play.rs stand on, asked of a real Studio once: which number on the link is ours, what lives on between two trips, what a trip into the game may do.
# usage: base.py [question...]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
K = ctypes.WinDLL('kernel32'); K.CreateFileW.restype = ctypes.c_void_p; K.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, ctypes.c_void_p, w.DWORD, w.DWORD, w.HANDLE]
P = raw.HERE + 'saved.rbxl'; Q = {}
def q(f): Q[f.__name__] = f; return f
def said(S, a, secs=1): time.sleep(secs); return [f'{(t - S.t) * 1000:.0f} ms {k}: {x[:200]}' for t, k, x in S.log.lines[a:]]
def trip(S, code, world='Edit'): t = now(); r = S.L.lua(S.id, code, world).wait(); return f'{r[:240]!r} {(now() - t) * 1000:.0f} ms'
@q
def whose(S):
    "an empty Studio is asked to open a file that we hold shut: does it refuse, and does its own log name the file?"
    S.close(); f = os.path.abspath(SCRATCH + f'mine-{os.getpid()}.rbxl'); shutil.copyfile(P, f)
    h = K.CreateFileW(f, 0xC0000000, 0, None, 3, 0x80, None)
    for _ in range(3): a = len(S.log.lines); S.t = now(); r = S.L.fly('open_place', studio_id=S.host, file_path=f).wait(); print('  ', r[:300], f'{(now() - S.t) * 1000:.0f} ms', *said(S, a, .3), sep='\n      ')
    K.CloseHandle(ctypes.c_void_p(h)); os.remove(f)
    a = len(S.log.lines); S.t = now(); r = S.L.fly('open_place', studio_id=S.host, file_path='C:/no/such/folder/x.rbxl').wait(); print('   no such folder:', r[:300], *said(S, a, .3), sep='\n      ')
    t = now(); S.open(P); print(f'   afterwards a real place opens in {now() - t:.2f} s')
@q
def between(S):
    "does a value live on from one trip into Edit to the next?"
    print('  ', trip(S, '_G.a = 5 shared.b = {6} return _G.a')); print('  ', trip(S, 'return tostring(_G.a) .. " " .. tostring(shared.b and shared.b[1])'))
@q
def count(S):
    "how many things does the open place hold, against the number in the head of its file?"
    print('   file', int.from_bytes(open(P, 'rb').read()[20:24], 'little'), 'game', trip(S, 'return #game:GetDescendants()'), 'without CoreGui', trip(S, 'local n = 0 for _, s in game:GetChildren() do local ok, d = pcall(function() return s.Archivable and #s:GetDescendants() or 0 end) n += ok and d or 0 end return n'))
@q
def ingame(S):
    "a trip into the running game: loadstring, a real script made there, and a second one: both worlds"
    S.L.fly('start_stop_play', studio_id=S.id, is_start=True).wait(); S.linked('return 42', 'Client')
    for side in ('Server', 'Client'):
        print('  ', side, 'loadstring', trip(S, 'return tostring(pcall(function() return loadstring("return 7")() end))', side)); a = len(S.log.lines); S.t = now()
        print('  ', side, 'script', trip(S, f'local s = Instance.new("Script") s.Name = "KITtest" s.RunContext = Enum.RunContext.{side} s.Source = "print(\'KITx|' + side + '|made\', workspace.Name)" s.Parent = game:GetService("TestService") return 42', side)); print('     ', *said(S, a, .3), sep='\n      ')
@q
def keys(S):
    "do keys and clicks reach a game without a window?"
    S.linked('return 42', 'Client')
    print('  ', trip(S, 'local u = game:GetService("UserInputService") u.InputBegan:Connect(function(i, g) print("KITkey", i.UserInputType, i.KeyCode, i.Position, g) end) u.InputEnded:Connect(function(i) print("KITend", i.UserInputType, i.KeyCode) end) return tostring(workspace.CurrentCamera.ViewportSize) .. tostring(u:GetMouseLocation())', 'Client'))
    for tool, acts in (('user_keyboard_input', [{'action': 'keyDown', 'key_code': 'W'}, {'action': 'wait', 'wait_time_ms': 500}, {'action': 'keyUp', 'key_code': 'W'}]), ('user_mouse_input', [{'action': 'mouseButtonClick', 'mouse_button': 'left', 'x': 200, 'y': 150}])):
        a = len(S.log.lines); S.t = now(); r = S.L.fly(tool, studio_id=S.id, datamodel_type='Client', actions=acts).wait(); print('  ', tool, r[:200], f'{(now() - S.t) * 1000:.0f} ms', *said(S, a, .3), sep='\n      ')
with turn(gb=1.8, minutes=3, who='short'), Studio('base', minutes=4) as S:
    for l in open(S.log.f.name, encoding='utf8', errors='replace'):
        if 'setAssetFolder' in l or 'Login ready' in l: print('  ', l[:12], l[24:220].strip())
    S.open(P)
    for n in sys.argv[1:] or Q:
        print(n, '-', Q[n].__doc__, flush=True)
        try: Q[n](S)
        except Exception as e: print('   !!', type(e).__name__, str(e)[:300], flush=True)
