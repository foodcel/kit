# When does a windowless Studio save its throw-away copy as it closes, and can that be avoided?   python -I -X utf8 dirty.py small|big [way ...]
# One Studio. For each way: open a copy, do something, close; from Studio's own log: `save: ... action=N`, how long the save took, how long the close.
import sys, os, re, time, json, stat, msvcrt
LAB = 'C:/tmp/kit-new/next/lab'; sys.path[:0] = [LAB + '/short', LAB + '/fit', LAB]
import job, probe
from turn import turn
now = time.perf_counter
which, only = sys.argv[1], sys.argv[2:]
FOLDER = 'Instance.new("Folder", workspace):Destroy() '
CHS = 'game:GetService("ChangeHistoryService")'
EMPTY = CHS + ':SetEnabled(false) workspace.Terrain:Clear() for _, s in { "Workspace", "ServerStorage", "ReplicatedStorage", "ServerScriptService", "StarterGui", "Lighting" } do game:GetService(s):ClearAllChildren() end return 1'
SERVICES = '{ "Workspace", "ServerStorage", "ReplicatedStorage", "ServerScriptService", "StarterGui", "Lighting" }'
GONE = CHS + ':SetEnabled(false) workspace.Terrain:Clear() for _, s in ' + SERVICES + ' do for _, c in game:GetService(s):GetChildren() do pcall(c.Destroy, c) end end return 1'
MARKED = CHS + ':SetEnabled(false) local n = 0 for _, s in ' + SERVICES + ' do for _, c in game:GetService(s):GetChildren() do if pcall(function() c.Archivable = false end) then n += 1 end end end return n'
ONLY = 'local n = 0 for _, s in ' + SERVICES + ' do for _, c in game:GetService(s):GetChildren() do if pcall(function() c.Archivable = false end) then n += 1 end end end return n'
FILL = 'local r = Random.new(1) for i = 1, 400 do workspace.Terrain:FillBall(Vector3.new(r:NextNumber(-900, 900), r:NextNumber(-90, 90), r:NextNumber(-900, 900)), r:NextNumber(20, 90), Enum.Material:GetEnumItems()[r:NextInteger(20, 35)]) end return 1'
TOWN = 'C:/tmp/kit-new/fast/town-quiet.rbxl'
if os.path.exists(TOWN): probe.PLACES['town'] = TOWN
WAYS = {
 'open only':            dict(code=None),
 'a look':               dict(code='local n = 0 for _, d in game:GetDescendants() do n += 1 end return n'),
 'a folder':             dict(code=FOLDER + 'return 1'),
 'folder, reset':        dict(code=FOLDER + CHS + ':ResetWaypoints() return 1'),
 'off, folder':          dict(code=CHS + ':SetEnabled(false) ' + FOLDER + 'return 1'),
 'off, folder, on':      dict(code=CHS + ':SetEnabled(false) ' + FOLDER + CHS + ':SetEnabled(true) return 1'),
 'folder, read-only':    dict(code=FOLDER + 'return 1', before=lambda f: os.chmod(f, stat.S_IREAD)),
 'folder, file gone':    dict(code=FOLDER + 'return 1', before=os.remove),
 'lock file of others':  dict(code=FOLDER + 'return 1', lock=True),
 'a game':               dict(code=None, game=True),
 'folder, emptied':      dict(code=FOLDER + 'return 1', last=EMPTY),
 'terrain':              dict(code=FILL),
 'terrain, only marks':  dict(code=FILL, last=ONLY),
 'terrain, marked':      dict(code=FILL, last=MARKED),
 'folder, only marks':   dict(code=FOLDER + 'return 1', last=ONLY),
 'game+folder, only marks': dict(code=FOLDER + 'return 1', game=True, last=ONLY),
 'folder, gone':         dict(code=FOLDER + 'return 1', last=GONE),
 'folder, marked':       dict(code=FOLDER + 'return 1', last=MARKED),
 'game+folder, gone':    dict(code=FOLDER + 'return 1', game=True, last=GONE),
 'game+folder, marked':  dict(code=FOLDER + 'return 1', game=True, last=MARKED),
 'game+folder':          dict(code=FOLDER + 'return 1', game=True),
 'game+folder, emptied': dict(code=FOLDER + 'return 1', game=True, last=EMPTY),
 'a look, a game':       dict(code='return #game:GetDescendants()', game=True),
}
def more(path, at):
    with open(path, 'rb') as f: f.seek(at); return f.read().decode('utf8', 'replace')
with turn(gb={'small': 1.8, 'big': 2.4, 'town': 5.4}[which], minutes=5 if which == 'town' else 6, who='hub', core=which != 'town', one=which == 'town'), job.Studio('dirty', cap=9000, switches='fps60+norest') as s:
    log = s.log.f.name
    for name, how in WAYS.items():
        if only and name not in only: continue
        s.n += 1; s.copy = os.path.abspath(f'{job.SCRATCH}dirty-{os.getpid()}-{s.n}.rbxl')
        job.shutil.copyfile(probe.PLACES[which], s.copy)
        if how.get('lock'): open(s.copy + '.lock', 'w').write(str(os.getppid()))
        a = len(s.log.lines); t0 = now(); c = s.L.fly('open_place', studio_id=s.host, file_path=s.copy)
        said = s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Opened ' + s.copy) and re.search(r'headless session ([0-9A-F-]{36})', x), 60, c)
        if not said: print(f'{name:22} did not open: {c.wait(1)[:200]}', flush=True); continue
        s.id = said[1][1]; opened = now() - t0
        if how['code']:
            while 'not connected' in (r := s.L.lua(s.id, how['code']).wait()): time.sleep(.01)
        else: r = '-'; time.sleep(1)
        if how.get('game'):
            a = len(s.log.lines); g = s.L.fly('start_stop_play', studio_id=s.id, is_start=True)
            while 'not connected' in (g.wait(40) if g.ev.wait(40) else ''): time.sleep(.02); g = s.L.fly('start_stop_play', studio_id=s.id, is_start=True)
            s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Started a playtest of'), 40); time.sleep(1.5)
        size = os.path.getsize(s.copy); was = open(s.copy, 'rb').read()
        if how.get('before'): how['before'](s.copy)
        at = os.path.getsize(log); a = len(s.log.lines); t = now(); tries = []; first = 0
        if how.get('last'): e = s.L.lua(s.id, how['last']).wait(60); first = now() - t; r += ' emptied: ' + e[:60]
        while True:
            c = s.L.fly('close_place', studio_id=s.id)
            if s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Closed headless session ' + s.id), 20, c) or '"closed":true' in c.wait(1): break
            if not tries or tries[-1] != c.text[:300]: tries.append(c.text[:300])
            if now() - t > 6: break
            time.sleep(.05)
        took = now() - t; time.sleep(.05); text = more(log, at)
        saves = re.findall(r'\[FLog::PlaceSaver\] (save: [^\r\n]*)', text); ms = re.findall(r'saveDataModelToLocalFile (\w+) in (\d+) ms', text)
        other = [l[25:200] for l in text.splitlines() if re.search(r'(?i)read.?only|not needed|NotNeeded|fail|unsaved|dirty', l)][:4]
        gone = 'closed' if 'Closed headless session ' + s.id in more(log, at) else 'STILL OPEN'
        written = 'no file' if not os.path.exists(s.copy) else 'file as before' if open(s.copy, 'rb').read() == was else 'file written'
        print(f'{name:22} opened {opened:5.2f}  close {took:5.2f} s (emptied {first:.2f})  {gone}  saves {saves} {ms}  {written}  luau {r[:90]!r}', *(['refused: ' + ' || '.join(tries)] if tries else []), *other, sep='\n      ' if tries or other else '', flush=True)
        try: os.chmod(s.copy, stat.S_IWRITE | stat.S_IREAD)
        except OSError: pass
        if gone != 'closed':
            s.L.fly('close_place', studio_id=s.id).wait(30)
        s.id = None
        for f in (s.copy, s.copy + '.lock'):
            try: os.remove(f)
            except OSError: pass
