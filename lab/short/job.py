# One job in a warm windowless Studio, the fastest way found: a place file and a text of parts, one answer with its time line.
#   python -I -X utf8 job.py <place.rbxl> <job.luau>...        several jobs run one after the other in the same Studio
# Why it is fast (numbers in REPORT.md): Studio's own log says when a place is open and when it is closed, 0.35 s before the link does;
# the parts for the running game travel inside the place, as scripts, and their answers come back as lines of that log, 1.5 s before the
# link reaches the game; the answer goes out before the place is closed; the next clean copy opens behind the answer.
import sys, os, re, json, time, base64, ctypes, glob, shutil, threading
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import raw
from link import Job, Link, w
from turn import turn
from urllib.parse import unquote
now = time.perf_counter
SCRATCH = 'C:/tmp/kit-new/short/'

# ---------------------------------------------------------------- the text of a job
class Bad(Exception): "the job itself is wrong; nothing ran"
class Broken(Exception): "Studio failed; the job may run again elsewhere"
GAME = ('server', 'client', 'wait')
def parse(text):
    "[part]: kind, line (of its --@), src, max seconds, and per kind: until, seconds, name"
    parts = []
    for n, l in enumerate(text.splitlines(), 1):
        if m := re.match(r'--@\s*(\w+)\s*(.*)', l):
            kind, rest = m.groups(); p = {'kind': kind, 'line': n, 'src': '', 'max': 30.0, 'now': False, 'until': ''}
            if kind not in GAME + ('edit', 'shot', 'save'): raise Bad(f'line {n}: no such part: {kind}')
            if u := re.search(r'\buntil\s+(.+)$', rest): p['until'] = u[1]; rest = rest[:u.start()]
            if u := re.search(r'\bmax=([\d.]+)s?\b', rest): p['max'] = float(u[1]); rest = rest.replace(u[0], '')
            if re.search(r'\bnow\b', rest): p['now'] = True; rest = re.sub(r'\bnow\b', '', rest)
            p['arg'] = rest.strip()
            if kind == 'wait':
                if not (u := re.fullmatch(r'([\d.]+)s?', p['arg'])): raise Bad(f'line {n}: wait needs seconds, like: --@ wait 3s')
                p['seconds'] = float(u[1]); p['max'] = p['seconds'] + 10
            elif kind == 'save' and not p['arg']: raise Bad(f'line {n}: save needs a file')
            elif p['arg'] and kind in ('edit', 'server', 'client'): raise Bad(f'line {n}: not understood: {p["arg"]}')
            parts.append(p)
        elif parts: parts[-1]['src'] += l + '\n'
        elif l.strip() and not l.startswith('--'): raise Bad(f'line {n}: code before the first --@ line')
    if not parts: raise Bad('no part in it; a part begins with a line like: --@ edit')
    return parts

def lit(s): "a Luau string"; return '"' + re.sub(r'[\\"\r\n\0]', lambda m: {'\\': '\\\\', '"': '\\"', '\r': '\\r', '\n': '\\n', '\0': '\\0'}[m[0]], s) + '"'
def lua(v): "a Python value as Luau"; return '{' + ','.join(f'[{lua(k)}]={lua(x)}' for k, x in (v.items() if isinstance(v, dict) else enumerate(v, 1))) + '}' if isinstance(v, (dict, list)) else str(v).lower() if isinstance(v, bool) else lit(v) if isinstance(v, str) else repr(v)
def fill(text, **v): "puts values in for $NAME$, in one pass, so nothing inside a value is replaced"; return re.sub(r'\$([A-Z]+)\$', lambda m: v[m[1]], text)
def chunk(p, src): "a part as a function whose line numbers are those of the job's own text"; return '\n' * p['line'] + src

# ---------------------------------------------------------------- what runs inside Studio
# show(...): every value a part returns, as one JSON list. what(e): an error with the lines it came through.
SHOW = r'''
local HS = game:GetService("HttpService")
local function one(v, seen)
	local t = typeof(v)
	if v == nil then return "null" elseif t == "boolean" then return tostring(v)
	elseif t == "number" then return v ~= v and "NaN" or v == math.huge and "Infinity" or v == -math.huge and "-Infinity" or tostring(v)
	elseif t == "table" then
		if seen[v] then return '"<the same table again>"' end
		seen[v] = true local out, n = {}, #v
		local list = n > 0 for k in v do if type(k) ~= "number" or k < 1 or k > n or k % 1 ~= 0 then list = false break end end
		if list then for i = 1, n do out[i] = one(v[i], seen) end
		else for k, x in v do table.insert(out, one(typeof(k) == "Instance" and k:GetFullName() or tostring(k), seen) .. ":" .. one(x, seen)) end table.sort(out) end
		seen[v] = nil return list and "[" .. table.concat(out, ",") .. "]" or "{" .. table.concat(out, ",") .. "}"
	end
	local s = t == "string" and v or t == "Instance" and v:GetFullName() or tostring(v)
	return HS:JSONEncode(utf8.len(s) and s or (string.gsub(s, "[\128-\255]", function(c) return string.format("\\x%02X", string.byte(c)) end)))
end
local function show(...) local v, out = table.pack(...), {} for i = 1, v.n do out[i] = one(v[i], {}) end return "[" .. table.concat(out, ",") .. "]" end
local function what(e) return show((typeof(e) == "string" and e or one(e, {})) .. "\n" .. debug.traceback(nil, 2)) end
'''
# In Edit, one call: look at the spelling of every part before anything runs, run the edit parts, put the game's parts into the place.
EDIT = SHOW + r'''
local PARTS, GAME, N, SAVE = $PARTS$, $GAME$, "$N$", $SAVE$
for _, p in PARTS do local f, e = loadstring(p.src, "job") if not f then return HS:JSONEncode({bad = e}) end p.f = f end
for _, p in GAME do for _, s in {p.src, p.till} do local f, e = loadstring(s, "job") if not f then return HS:JSONEncode({bad = e}) end end end
local out = {}
for _, p in PARTS do
	local t = os.clock() local ok, text = xpcall(function() return show(p.f()) end, what)
	table.insert(out, {i = p.i, ok = ok, text = text, s = os.clock() - t})
	if not ok then return HS:JSONEncode({out = out}) end
end
if SAVE then Instance.new("Folder", workspace):Destroy() end      -- else a save after a change of attributes only writes nothing (F114)
if #GAME > 0 then
	local function put(class, name, parent, src) local s = Instance.new(class) s.Name = name if src then s.Source = src end s.Parent = parent return s end
	local box = put("Folder", N, game:GetService("ReplicatedStorage")) put("RemoteFunction", "ask", box)
	local server = put("Script", N, nil, SERVER)
	for _, p in GAME do
		local home = p.kind == "client" and box or server
		put("ModuleScript", "p" .. p.i, home, p.src) if p.till ~= "" then put("ModuleScript", "u" .. p.i, home, p.till) end
	end
	local client = put("Script", "client", nil, CLIENT) client.RunContext = Enum.RunContext.Client client.Parent = box
	server.Parent = game:GetService("ServerScriptService")
end
return HS:JSONEncode({out = out})'''
# One part with its time limit and its `until`; the same on both sides.
LIMIT = r'''
local function part(p, home)
	local t0, done, ok, text = os.clock(), false, false, nil
	local function late() return os.clock() - t0 > p.max end
	local th = task.spawn(function()
		if p.till ~= "" then
			local f, good, v = require(home["u" .. p.i])
			repeat good, v = pcall(f) if not (good and v) then task.wait() end until good and v
		end
		local f = require(home["p" .. p.i])
		ok, text = xpcall(function() return show(f()) end, what) done = true
	end)
	while not done and not late() do task.wait() end
	if not done then pcall(task.cancel, th) return false, show("no end after " .. p.max .. " s" .. (p.till ~= "" and ", or its until never became true" or "")) end
	return ok, text
end
'''
# On the server of the game: goes through the parts in their order and says each answer as lines of the log, at most 800 letters each (the log cuts at about 1,000).
SERVER = SHOW + LIMIT + r'''
local PARTS, N = $PARTS$, "$N$"
local Players, box = game:GetService("Players"), game:GetService("ReplicatedStorage"):WaitForChild(N)
local function say(i, word, text)
	text = string.gsub(text, "[%%%c\127-\255]", function(c) return string.format("%%%02X", string.byte(c)) end)
	local n = math.max(1, math.ceil(#text / 800))
	for k = 1, n do print(table.concat({"KIT" .. N, i, word, k, n, string.sub(text, k * 800 - 799, k * 800)}, "|")) end
end
local ready = false
for _, p in PARTS do
	if not p.now and not ready and p.kind ~= "wait" then      -- the player is in, and stands there if this game gives characters by itself
		local t = os.clock()
		while os.clock() - t < 10 do
			local me = Players:GetPlayers()[1]
			if me and (not Players.CharacterAutoLoads or me.Character and me.Character.Parent) then break end
			task.wait()
		end
		ready = true
	end
	say(p.i, "begin", tostring(time()))
	local ok, text = true, "[]"
	if p.kind == "server" then ok, text = part(p, script)
	elseif p.kind == "wait" then task.wait(p.seconds)
	elseif p.kind == "client" then
		local got = nil
		task.spawn(function() local me = Players:GetPlayers()[1] or Players.PlayerAdded:Wait() got = table.pack(pcall(box.ask.InvokeClient, box.ask, me, p.i)) end)
		local t = os.clock() while not got and os.clock() - t < p.max + 5 do task.wait() end
		if not got then ok, text = false, show("the player's side does not answer") elseif not got[1] then ok, text = false, show(tostring(got[2])) else ok, text = got[2], got[3] end
	else while script:GetAttribute("go") ~= p.i do script:GetAttributeChangedSignal("go"):Wait() end text = nil end      -- a part that the program outside does
	if text then say(p.i, ok and "ok" or "error", text) end
	if not ok then break end
end
say(0, "end", "")'''
CLIENT = SHOW + LIMIT + r'''
local PARTS, box, Players = $PARTS$, script.Parent, game:GetService("Players")
if not game:IsLoaded() then game.Loaded:Wait() end
if Players.CharacterAutoLoads and not Players.LocalPlayer.Character then Players.LocalPlayer.CharacterAdded:Wait() end
local by = {} for _, p in PARTS do by[p.i] = p end
box.ask.OnClientInvoke = function(i) return part(by[i], box) end'''

# ---------------------------------------------------------------- the link, and Studio's log
class Call:
    "a call on its way; .t1 when it was answered"
    def __init__(s): s.t1 = None; s.ev = threading.Event()
    def wait(s, t=60):
        if not s.ev.wait(t): raise Broken(f'the link gave no answer in {t} s')
        return s.text
    def got(s, d, t): s.content = d.get('result', {}).get('content', []); s.text = ' '.join(c.get('text', '') for c in s.content) or 'ERR ' + json.dumps(d.get('error'))[:300]; s.t1 = t; s.ev.set()
class Fly(Link):
    "lab/link.py's Link, but calls may overlap"
    def __init__(s, x): s.lock = threading.Lock(); s.flying = {}; super().__init__(x)
    def send(s, o):
        with s.lock: super().send(o)
    def read(s):
        for l in s.p.stdout:
            t = now()
            try: d = json.loads(l)
            except ValueError: continue
            if c := s.flying.pop(d.get('id'), None): c.got(d, t)
            else:
                with s.ev: s.got[d.get('id')] = d; s.ev.notify_all()
    def fly(s, tool, **a):
        with s.ev: s.n += 1; i = s.n
        c = s.flying[i] = Call(); s.send({'jsonrpc': '2.0', 'id': i, 'method': 'tools/call', 'params': {'name': tool, 'arguments': a}}); return c
    def lua(s, i, code, world='Edit'): return s.fly('execute_luau', studio_id=i, datamodel_type=world, code=code)
class RMP(ctypes.Structure): _fields_ = [('pid', w.DWORD), ('t', w.FILETIME), ('app', w.WCHAR * 256), ('svc', w.WCHAR * 64), ('kind', ctypes.c_int), ('st', w.ULONG), ('ses', w.DWORD), ('re', w.BOOL)]
def holders(f):
    "the processes that have file f open, asked from Windows' Restart Manager (it only looks)"
    R = ctypes.WinDLL('rstrtmgr'); h = w.DWORD(); key = ctypes.create_unicode_buffer(33); R.RmStartSession(ctypes.byref(h), 0, key)
    try:
        R.RmRegisterResources(h, 1, (w.LPCWSTR * 1)(f), 0, None, 0, None); need = w.UINT(); n = w.UINT(8); a = (RMP * 8)(); why = w.DWORD()
        return {a[i].pid for i in range(n.value)} if not R.RmGetList(h, ctypes.byref(need), ctypes.byref(n), a, ctypes.byref(why)) else set()
    finally: R.RmEndSession(h)
class Log:
    "Studio's own log, read as it grows (a line is there about 5 ms after it was said). Only lines of the kinds we use are kept"
    KEEP = re.compile(rb'\[FLog::(HeadlessMcp|CreatorOutput|CreatorError|CreatorWarning|Error)\] (.*)')
    def __init__(s, path): s.f = open(path, 'rb'); s.f.seek(0, 2); s.lines = []; s.ev = threading.Condition(); threading.Thread(target=s.follow, daemon=True).start()
    def follow(s):
        rest = b''
        while True:
            b = s.f.read()
            if not b: time.sleep(.004); continue
            *ls, rest = (rest + b).split(b'\n'); t = now()
            with s.ev: s.lines += [(t, m[1].decode(), m[2].decode('utf8', 'replace').rstrip('\r')) for l in ls if (m := s.KEEP.search(l))]; s.ev.notify_all()
    def find(s, start, want, t, other=None):
        "the first line from number `start` on for which want(kind, text) is true: (when, that value). None when `other`, a call, was answered first, or after t seconds"
        end = now() + t; k = start
        with s.ev:
            while True:
                while k < len(s.lines):
                    a, kind, x = s.lines[k]; k += 1
                    if v := want(kind, x): return a, v
                if other and other.ev.is_set() or now() > end: return None
                s.ev.wait(.02)

# ---------------------------------------------------------------- a warm Studio and its jobs
class Studio:
    def __init__(s, name, cap=3500, minutes=6): s.name = name; s.cap = cap; s.minutes = minutes; s.n = 0; s.id = None; s.behind = None; s.ready = None; s.why = []
    def __enter__(s):
        t = time.time(); s.J = Job(s.cap, minutes=s.minutes); s.L = Fly(s.J.x)
        try:
            s.host = s.J.empty(s.L, 'short-' + s.name); s.pid = s.J.pids()[0]
            s.log = Log(next(f for f in glob.glob(raw.LOGS + r'\*Studio*.log') if os.path.getctime(f) > t - 1 and s.pid in holders(f)))
        except BaseException: s.__exit__(); raise
        return s
    def __exit__(s, *a):
        if s.behind: s.behind.join(20)
        s.J.end(); s.L.end()
    def open(s, place):
        "a private copy of `place` is open; s.id is its number"
        s.n += 1; s.copy = os.path.abspath(f'{SCRATCH}{s.name}-{os.getpid()}-{s.n}.rbxl'); s.ready = None
        s.stamp = stamp(place); shutil.copyfile(place, s.copy); a = len(s.log.lines); c = s.L.fly('open_place', studio_id=s.host, file_path=s.copy)
        said = s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Opened ' + s.copy) and re.search(r'headless session ([0-9A-F-]{36})', x), 60, c)
        if said: s.id = said[1][1]
        else:
            try: s.id = json.loads(c.wait(1))['studio_id']
            except (ValueError, KeyError): raise Broken('the place did not open: ' + c.text[:300])
        while True:      # the new number may need a moment: a refused call did nothing
            r = s.L.lua(s.id, 'return 42').wait()
            if r.strip() == '42': break
            if 'not connected' not in r: raise Broken('the open place answers: ' + r[:300])
            time.sleep(.005)
        s.ready = os.path.abspath(place), s.stamp
    def close(s):
        if not s.id: return
        a = len(s.log.lines); i, s.ready = s.id, None; end = now() + 60
        while True:      # refused while the game is still being started
            c = s.L.fly('close_place', studio_id=i)
            if s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Closed headless session ' + i), 60, c) or '"closed":true' in c.wait(1): break
            s.why.append(c.text[:200])
            if now() > end: raise Broken('the place did not close: ' + c.text[:300])
            time.sleep(.05)
        s.id = None
        for f in (s.copy, s.copy + '.lock'):
            try: os.remove(f)
            except OSError: pass
    def run(s, place, text, again=True):
        """the answer of one job: {'word': OK FAIL BAD BROKEN, 'parts': [...], 'log': [...], 'line': [(ms, what)]}.
        again: behind the answer the next clean copy of this place is opened"""
        t = now(); line = []; answer = {'word': 'OK', 'parts': [], 'log': [], 'line': line}
        def at(x, when=None): line.append((round(((when or now()) - t) * 1000), x))
        try:
            parts = parse(text)
            if s.behind: s.behind.join(); s.behind = None
            if s.ready == (os.path.abspath(place), stamp(place)): at('the place lay ready')
            else: s.close(); s.open(place); at('place open')
            s.do(parts, answer, at)
        except Bad as e: answer.update(word='BAD', why=str(e))
        except Broken as e: answer.update(word='BROKEN', why=str(e))
        at('ANSWER')
        def after():
            try: s.close(); again and s.open(place)
            except Broken as e: s.id = s.ready = None; s.fault = str(e)
        if answer['word'] != 'BAD' or s.ready is None: s.behind = threading.Thread(target=after, daemon=True); s.behind.start()
        return answer
    def do(s, parts, answer, at):
        for i, p in enumerate(parts, 1): p['i'] = i
        first = next((k for k, p in enumerate(parts) if p['kind'] in GAME), len(parts)); before, game = parts[:first], parts[first:]
        N = os.urandom(6).hex(); save = next((p for p in parts if p['kind'] == 'save'), None); done = {}
        def result(p, ok, text, sec=None):
            v = json.loads(text); done[p['i']] = 1; answer['parts'].append({'i': p['i'], 'kind': p['kind'], 'ok': ok, 'value': v, **({} if ok else {'line': where(v[0], p)}), **({'s': round(sec, 3)} if sec is not None else {})})
            if not ok: answer['word'] = 'FAIL'
            at(f"part {p['i']} {p['kind']}: {'ok' if ok else 'error'}")
            return ok
        # 1. everything before the game, and the game's parts put into the place, in as few calls as its pictures allow
        pack = lambda p: {'i': p['i'], 'kind': p['kind'], 'max': p['max'], 'now': p['now'], 'seconds': p.get('seconds', 0), 'till': ''}
        inside = [p for p in game if p['kind'] in GAME]
        modules = [{**pack(p), 'src': chunk(p, 'return function() ' + p['src'] + '\nend'), 'till': p['until'] and '\n' * (p['line'] - 1) + f"return function() return ({p['until']}) end"} for p in inside]
        order = [{**pack(p), 'till': p['until']} for p in game]
        while True:
            k = next((k for k, p in enumerate(before) if p['kind'] != 'edit'), len(before)); edits, before = before[:k], before[k:]
            if edits or not before:
                edit = [{'i': p['i'], 'src': chunk(p, p['src'])} for p in edits]
                code = f'local SERVER, CLIENT = {lit(fill(SERVER, PARTS=lua(order), N=N))}, {lit(fill(CLIENT, PARTS=lua(order)))}\n' if game and not before else ''
                r = json.loads(s.L.lua(s.id, code + fill(EDIT, PARTS=lua(edit), GAME=lua(modules if not before else []), N=N, SAVE=lua(bool(save)))).wait())
                if 'bad' in r: raise Bad(spelled(r['bad']))
                by = {p['i']: p for p in edits}
                if not all([result(by[o['i']], o['ok'], o['text'], o['s']) for o in r['out']]): return
            if not before: break
            p = before.pop(0)
            if p['kind'] == 'shot': s.shot(p, 'Edit', answer, at); done[p['i']] = 1
            if not before and not game: break
        # 2. the game: its parts run by themselves, their answers come through the log
        if game: s.play(parts, N, answer, at, result, done, save)
        elif save: s.save(save, at)
        if answer['word'] == 'OK' and save: keep(s.copy, save['arg']); at('kept ' + save['arg'])
        left = [p['i'] for p in parts if p['i'] not in done and p['kind'] != 'save']
        if answer['word'] == 'OK' and left: raise Broken(f'no answer of part {left}')
    def play(s, parts, N, answer, at, result, done, save):
        a = len(s.log.lines); go = s.L.fly('start_stop_play', studio_id=s.id, is_start=True); at('game asked'); got = {}; k = a; by = {p['i']: p for p in parts}; limit = 15.0; saver = None
        if save: saver = threading.Thread(target=s.save, args=(save, at, N)); saver.start()
        while True:
            hit = s.log.find(k, lambda kind, x: x.startswith('KIT' + N) and x, limit)
            if not hit: raise Broken(f'nothing heard from the game for {limit:.0f} s')
            k = next(j for j in range(k, len(s.log.lines)) if s.log.lines[j][2] == hit[1]) + 1
            _, i, word, n, of, x = hit[1].split('|', 5); i = int(i); got.setdefault((i, word), {})[int(n)] = x
            if len(got[i, word]) < int(of): continue
            x = unquote(''.join(got[i, word][j] for j in range(1, int(of) + 1)))
            if word == 'end': break
            if word == 'begin':
                p = by[i]; limit = p['max'] + 20
                if len([1 for g in got if g[1] == 'begin']) == 1: at(f'first part of the game begins (game clock {float(x):.2f} s)', hit[0])
                if p['kind'] not in GAME: s.outside(p, N, answer, at, done, save)
            else: result(by[i], word == 'ok', x)
        if saver: saver.join()
        answer['log'] = [(kind, x) for _, kind, x in s.log.lines[a:] if kind != 'HeadlessMcp' and not x.startswith('KIT')]
    def outside(s, p, N, answer, at, done, save):
        "a part that this program does while the game waits for it"
        if p['kind'] == 'shot': s.shot(p, 'Client', answer, at)
        elif p['kind'] == 'edit':
            r = json.loads(s.L.lua(s.id, fill(EDIT, PARTS=lua([{'i': p['i'], 'src': chunk(p, p['src'])}]), GAME='{}', N=N, SAVE='false')).wait());
            if 'bad' in r: raise Bad(spelled(r['bad']))
            o = r['out'][0]; answer['parts'].append({'i': p['i'], 'kind': 'edit', 'ok': o['ok'], 'value': json.loads(o['text'])}); answer['word'] = answer['word'] if o['ok'] else 'FAIL'
        done[p['i']] = 1; s.linked(f'game:GetService("ServerScriptService")["{N}"]:SetAttribute("go", {p["i"]}) return 42', 'Server')
    def linked(s, code, world, t=15):
        "a call into the running game, as soon as the link reaches it: until then it is refused and does nothing"
        end = now() + t
        while (r := s.L.lua(s.id, code, world).wait()).strip() != '42':
            if 'not available' not in r and 'not connected' not in r or now() > end: raise Broken('the running game answers: ' + r[:300])
            time.sleep(.01)
    def shot(s, p, world, answer, at):
        if world == 'Client': s.linked('return 42', world)
        c = s.L.fly('screen_capture', studio_id=s.id, datamodel_type=world, capture_id=f'k{p["i"]}'); c.wait()
        d = next((x for x in c.content if x.get('type') == 'image'), None)
        if not d: raise Broken('no picture: ' + c.text[:300])
        f = p['arg'] or f'{s.copy[:-5]}-{p["i"]}.' + d['mimeType'].split('/')[1]; b = base64.b64decode(d['data']); open(f, 'wb').write(b)
        answer['parts'].append({'i': p['i'], 'kind': 'shot', 'ok': True, 'value': [f, len(b)]}); at(f'part {p["i"]} shot')
    def save(s, p, at, N=None):
        "the edited place is in its private file; takes effect only when the whole job has passed"
        if N: s.L.lua(s.id, f'for _, x in {{"ReplicatedStorage", "ServerScriptService"}} do local b = game:GetService(x):FindFirstChild("{N}") if b then b:Destroy() end end return 42').wait()
        a = os.stat(s.copy).st_mtime_ns; r = s.L.fly('save_place', studio_id=s.id).wait()
        if '"Saved"' not in r or os.stat(s.copy).st_mtime_ns == a: p['fault'] = r[:300]
        at('saved into the private file')
def stamp(f): q = os.stat(f); return q.st_mtime_ns, q.st_size
def keep(src, dst): "whole or not at all"; shutil.copyfile(src, dst + '.new'); os.replace(dst + '.new', dst)
def where(text, p): "the line of the job's own text an error came from"; m = re.search(r'(?:job"\]|[.\w]*\.p\d+|[.\w]*\.u\d+):(\d+)', text); return int(m[1]) if m else p['line']
def spelled(e): m = re.search(r':(\d+): (.*)', e); return f'line {m[1]}: {m[2]}' if m else e

def tell(a):
    "the answer as a reader sees it"
    print(a['word'], a.get('why', ''))
    for p in a['parts']: print(f"  {p['i']} {p['kind']:6} {'' if p['ok'] else 'line ' + str(p.get('line')) + ': '}{json.dumps(p['value'], ensure_ascii=False)[:300]}")
    errors = [x for k, x in a['log'] if 'Error' in k]; print(f"  log: {len(errors)} errors, {len(a['log']) - len(errors)} other lines", *errors[:3], sep='\n    ')
    print('  time line:', ' · '.join(f'{ms} {x}' for ms, x in a['line']), flush=True)
if __name__ == '__main__':
    with turn(gb=1.8, minutes=3, who='short'), Studio('job', minutes=3) as S:
        for f in sys.argv[2:]: tell(S.run(sys.argv[1], open(f, encoding='utf8').read())); S.behind and S.behind.join(); S.why and print('  close refused:', len(S.why), S.why[0]); S.why = []
