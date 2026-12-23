# One job in a warm windowless Studio, the fastest way found: a place file and a text of parts, one answer with its time line.
#   python -I -X utf8 job.py <place.rbxl> <job.luau>...        several jobs run one after the other in the same Studio
# Why it is fast (numbers in REPORT.md): Studio's own log says when a place is open and when it is closed, 0.35 s before the link does;
# the parts for the running game travel inside the place, as scripts, and their answers come back as lines of that log, 1.5 s before the
# link reaches the game; the answer goes out before the place is closed; the next clean copy opens behind the answer.
import sys, os, re, json, time, base64, ctypes, glob, shutil, threading
LAB = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path[:0] = [LAB, LAB + '/fit']
import raw, flags
from link import Job, Link, w
from turn import turn
from urllib.parse import unquote
now = time.perf_counter
SCRATCH = 'C:/tmp/kit-new/short/'

# ---------------------------------------------------------------- the text of a job
class Bad(Exception): "the job itself is wrong; nothing ran"
class Broken(Exception): "Studio failed; the job may run again elsewhere"
class Hang(Exception): "(part, why): code of the job never lets Studio go on; only a new Studio helps"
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
# show(...): every value a part returns, as one JSON list. part(p, f, till): runs it with its `until` and its time limit.
RUN = r'''
local HS = game:GetService("HttpService")
local function one(v, seen)
	local t = typeof(v)
	if v == nil then return "null" elseif t == "boolean" then return tostring(v)
	elseif t == "number" then return v ~= v and "NaN" or v == math.huge and "Infinity" or v == -math.huge and "-Infinity" or tostring(v)
	elseif t == "table" then
		if seen[v] then return '"<the same table again>"' end
		seen[v] = true local out, n, count = {}, #v, 0
		for _ in v do count += 1 end
		if n > 0 and count == n then for i = 1, n do out[i] = one(v[i], seen) end
		else for k, x in v do table.insert(out, one(typeof(k) == "Instance" and k:GetFullName() or tostring(k), seen) .. ":" .. one(x, seen)) end table.sort(out) end
		seen[v] = nil return n > 0 and count == n and "[" .. table.concat(out, ",") .. "]" or "{" .. table.concat(out, ",") .. "}"
	end
	local s = t == "string" and v or t == "Instance" and v:GetFullName() or tostring(v)
	return HS:JSONEncode(utf8.len(s) and s or (string.gsub(s, "[\128-\255]", function(c) return string.format("\\x%02X", string.byte(c)) end)))
end
local function show(...) local v, out = table.pack(...), {} for i = 1, v.n do out[i] = one(v[i], {}) end return "[" .. table.concat(out, ",") .. "]" end
local function what(e) return show((typeof(e) == "string" and e or one(e, {})) .. "\n" .. debug.traceback(nil, 2)) end
local function part(p, f, till)
	local t0, done, ok, text, met = os.clock(), false, false, nil, till == nil
	local th = task.spawn(function()
		while not met do local good, v = pcall(till) met = good and v if not met then task.wait() end end
		ok, text = xpcall(function() return show(f()) end, what) done = true
	end)
	while not done and os.clock() - t0 < p.max do task.wait() end
	if not done then pcall(task.cancel, th) return false, show(met and "no end after " .. p.max .. " s" or "its until was never true in " .. p.max .. " s") end
	return ok, text, os.clock() - t0
end
'''
# In Edit, one call: look at the spelling of every part before anything runs, run the edit parts, put the two scripts of the game's parts into the place.
EDIT = RUN + r'''
local PARTS, SPELL, PUT = $PARTS$, $SPELL$, $PUT$
local function finish(r) print("KIT$N$|0|end|1|1|") return HS:JSONEncode(r) end
for _, src in SPELL do local f, e = loadstring(src, "job") if not f then return finish({bad = e}) end end
local out = {}
for _, p in PARTS do
	local ok, text, sec = part(p, loadstring(p.src, "job")) table.insert(out, {i = p.i, ok = ok, text = text, s = sec})
	if not ok then return finish({out = out}) end
end
if $DIRTY$ then Instance.new("Folder", workspace):Destroy() end      -- else a save after a change of attributes only writes nothing (F114)
for _, x in PUT do local s = Instance.new("Script") s.Name = "$N$" .. x.side s.Source = x.src s.RunContext = Enum.RunContext[x.side] s.Parent = game:GetService("$HOME$") end
return finish({out = out})'''
# The game's parts stand at the top of a script, each on the lines it has in the job's text, so an error names the right line; this follows below them.
# The server goes through all parts in their order and says each answer as lines of the log, at most 800 letters each (the log cuts at about 940).
SERVER = RUN + r'''
local PARTS, Players = $PARTS$, game:GetService("Players")
local ask = Instance.new("RemoteFunction") ask.Name = "$N$ask" ask.Parent = script.Parent
local function say(i, word, text)
	text = string.gsub(text, "[%%%c\127-\255]", function(c) return string.format("%%%02X", string.byte(c)) end)
	local n = math.max(1, math.ceil(#text / 800))
	for k = 1, n do print(table.concat({"KIT$N$", i, word, k, n, string.sub(text, k * 800 - 799, k * 800)}, "|")) end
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
	if p.kind == "server" then ok, text = part(p, KITF[p.i], KITU[p.i])
	elseif p.kind == "wait" then task.wait(p.seconds)
	elseif p.kind == "client" then
		local got = nil
		task.spawn(function() local me = Players:GetPlayers()[1] or Players.PlayerAdded:Wait() got = table.pack(pcall(ask.InvokeClient, ask, me, p.i)) end)
		local t = os.clock() while not got and os.clock() - t < p.max + 12 do task.wait() end
		if not got then ok, text = false, show("the player's side does not answer") elseif not got[1] then ok, text = false, show(tostring(got[2])) else ok, text = got[2], got[3] end
	else while script:GetAttribute("go") ~= p.i do script:GetAttributeChangedSignal("go"):Wait() end text = nil end      -- a part that the program outside does
	if text then say(p.i, ok and "ok" or "error", text) end
	if not ok then break end
end
say(0, "end", "")'''
CLIENT = RUN + r'''
local PARTS, Players = $PARTS$, game:GetService("Players")
local ask = script.Parent:WaitForChild("$N$ask", 60)
if not game:IsLoaded() then game.Loaded:Wait() end
local t = os.clock() while Players.CharacterAutoLoads and not Players.LocalPlayer.Character and os.clock() - t < 10 do task.wait() end
local by = {} for _, p in PARTS do by[p.i] = p end
ask.OnClientInvoke = function(i) return part(by[i], KITF[i], KITU[i]) end'''
HOME = 'TestService'      # where the two scripts live: a service that games do not look through
def script(side, parts, below):
    "the source of one side: its parts on their own lines, then `below`"
    src = 'local KITF, KITU = {}, {} '; n = 1
    for p in parts:
        if p['kind'] != side: continue
        till = f"KITU[{p['i']}] = function() return ({p['until']}) end " if p['until'] else ''
        src += '\n' * (p['line'] - n) + f"{till}KITF[{p['i']}] = function(...)\n{p['src']}end "; n = p['line'] + 1 + p['src'].count('\n')
    return src + below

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
    def lua(s, i, code, world='Edit'): return s.fly('execute_luau', studio_id=i, datamodel_type=world, code=code, timeout=900)      # its own limit would also kill what the code has started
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
    def __init__(s, name, cap=3500, minutes=6, switches='fps60'):
        "switches: Roblox's own, in our copy of Studio's folder (lab/fit/flags.py)"
        s.name = name; s.switches = switches; s.cap = cap; s.minutes = minutes; s.n = 0; s.id = None; s.behind = None; s.ready = None; s.why = []
    def __enter__(s):
        for k in range(3):      # refused when somebody else's Studio came onto the list in the same moment
            try: s.start(); return s
            except OSError:
                if k == 2: raise
    def __exit__(s, *a):
        if s.behind: s.behind.join(60)
        s.end()
    def start(s):
        t = time.time(); s.J = Job(s.cap, minutes=s.minutes); s.J.x = flags.exe(s.switches); s.L = Fly(s.J.x); s.id = s.ready = s.log = None
        try:
            s.host = s.J.empty(s.L, 'short-' + s.name); pid = s.J.pids()[0]
            s.log = Log(next(f for f in glob.glob(raw.LOGS + r'\*Studio*.log') if os.path.getctime(f) > t - 1 and pid in holders(f)))
        except BaseException: s.end(); raise
    def end(s):
        if n := s.log and len(re.findall(rb'^(?!.*FFlag).*TexturePack', open(s.log.f.name, 'rb').read(), re.M)): print(f"!!!!!! {n} LINES ABOUT TEXTURE PACKS in this Studio's log: it may have uploaded something. Tell the lead", flush=True)
        s.log = None; s.J.end(); s.L.end()
    def open(s, place):
        "a private copy of `place` is open; s.id is its number"
        while True:      # a copy taken while somebody writes the place would be half of each
            s.n += 1; s.copy = os.path.abspath(f'{SCRATCH}{s.name}-{os.getpid()}-{s.n}.rbxl'); was = stamp(place); shutil.copyfile(place, s.copy)
            if stamp(place) == was: break
        a = len(s.log.lines); c = s.L.fly('open_place', studio_id=s.host, file_path=s.copy)
        said = s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Opened ' + s.copy) and re.search(r'headless session ([0-9A-F-]{36})', x), 60, c)
        if said: s.id = said[1][1]
        else:
            try: s.id = json.loads(c.wait(1))['studio_id']
            except (ValueError, KeyError): raise Broken('the place did not open: ' + c.text[:300])
        while (r := s.L.lua(s.id, 'return 42').wait()).strip() != '42':      # the new number may need a moment: a refused call did nothing
            if 'not connected' not in r: raise Broken('the open place answers: ' + r[:300])
            time.sleep(.005)
        s.ready = os.path.abspath(place), was
    def close(s):
        if not s.id: return
        a = len(s.log.lines); s.ready = None; end = now() + 60
        while True:      # refused while a game is still being started
            c = s.L.fly('close_place', studio_id=s.id)
            if s.log.find(a, lambda k, x: k == 'HeadlessMcp' and x.startswith('Closed headless session ' + s.id), 60, c) or '"closed":true' in c.wait(1): break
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
        t = now(); line = []; answer = {'word': 'OK', 'parts': [], 'log': [], 'line': line}; lost = False
        def at(x, when=None): line.append((round(((when or now()) - t) * 1000), x))
        try:
            parts = parse(text)
            if s.behind: s.behind.join(); s.behind = None
            if s.ready == (os.path.abspath(place), stamp(place)): at('the place lay ready')
            else: s.close(); s.open(place); at('place open')
            s.do(parts, answer, at)
        except Bad as e: answer.update(word='BAD', why=str(e))
        except Hang as e: p, why = e.args; lost = True; answer.update(word='FAIL', why=f"line {p['line']}: {why}")
        except (Broken, OSError) as e: lost = True; answer.update(word='BROKEN', why=str(e))
        at('ANSWER')
        def after():
            for new in (lost, True):      # a Studio that failed is thrown away, and one that fails here too
                try:
                    if new: s.end(); s.start()
                    s.close(); again and s.open(place); return
                except (Broken, OSError) as e: s.why.append('thrown away: ' + str(e))
        if answer['word'] != 'BAD' or not s.ready: s.behind = threading.Thread(target=after, daemon=True); s.behind.start()
        return answer
    def do(s, parts, answer, at):
        for i, p in enumerate(parts, 1): p['i'] = i
        first = next((k for k, p in enumerate(parts) if p['kind'] in GAME), len(parts)); game = [p for p in parts[first:] if p['kind'] != 'save']; before = [p for p in parts[:first] if p['kind'] != 'save']
        save = next((p for p in parts if p['kind'] == 'save'), None); late = any(p['kind'] == 'edit' for p in game)      # the game cannot change the place, so without a later edit the save goes first
        N = os.urandom(6).hex(); start = len(s.log.lines)
        def result(p, ok, text, when=None):
            v = json.loads(text); one = {'i': p['i'], 'kind': p['kind'], 'ok': ok, 'value': v}; answer['parts'].append(one)
            if not ok: answer['word'] = 'FAIL'; one['value'], one['line'] = plain(v[0], N, p)
            at(f"part {p['i']} {p['kind']}: {'ok' if ok else 'error'}", when); return ok
        def edit(edits, spell=(), put=(), dirty=False):
            "one call into the place; False when a part failed"
            code = fill(EDIT, PARTS=lua([{'i': p['i'], 'max': p['max'], 'src': chunk(p, p['src'])} for p in edits]), SPELL=lua(list(spell)), PUT=lua(list(put)), DIRTY=lua(dirty), N=N, HOME=HOME)
            c = s.L.lua(s.id, code); t = sum(p['max'] for p in edits) + 10
            if not c.ev.wait(t): raise Hang(edits[0], f'Studio hangs in this part or a later one: no answer in {t:.0f} s. Code that never yields?')
            try: r = json.loads(c.text)
            except ValueError: raise Broken('the place answers: ' + c.text[:300])
            if 'bad' in r: m = re.search(r':(\d+): (.*)', r['bad']); raise Bad(f'line {m[1]}: {m[2]}' if m else r['bad'])
            by = {p['i']: p for p in edits}; return all([result(by[o['i']], o['ok'], o['text']) for o in r['out']])
        s.edit = edit
        # 1. before the game, in as few calls as its pictures allow. Every part is looked at before the first one runs
        spell = [chunk(p, p['src']) for p in parts if p['kind'] in ('edit', 'server', 'client')] + ['\n' * (p['line'] - 1) + f"return ({p['until']})" for p in parts if p['until']]
        head = [{k: p.get(k) or 0 for k in ('i', 'kind', 'max', 'seconds')} | {'now': p['now']} for p in game]
        put = [{'side': k.title(), 'src': script(k, game, fill(below, PARTS=lua(head), N=N))} for k, below in (('server', SERVER), ('client', CLIENT))] if game else []
        while True:
            k = next((k for k, p in enumerate(before) if p['kind'] == 'shot'), len(before)); edits, shot, before = before[:k], before[k:k + 1], before[k + 1:]; last = not before and not shot
            if (edits or spell or last and (put or save)) and not edit(edits, spell, put if last and not save else (), bool(save)): return
            spell = ()
            if shot: s.shot(shot[0], 'Edit', answer, at)
            if last: break
        if save and not late:
            s.save(save, at)
            if put: edit([], (), put)
        # 2. the game: its parts run by themselves, their answers come through the log
        if game: s.play(game, N, answer, at, result)
        else: s.log.find(start, lambda k, x: x.startswith('KIT' + N), 5)      # so the job's own prints are all here
        answer['log'] = [(k, x) for _, k, x in s.log.lines[start:] if k != 'HeadlessMcp' and not x.startswith('KIT')]
        if answer['word'] != 'OK': return
        if save and late: s.L.lua(s.id, f'for _, x in {{"Server", "Client"}} do local b = game:GetService("{HOME}"):FindFirstChild("{N}" .. x) if b then b:Destroy() end end Instance.new("Folder", workspace):Destroy() return 42').wait(); s.save(save, at)
        left = {p['i'] for p in parts if p['kind'] != 'save'} - {p['i'] for p in answer['parts']}
        if left: raise Broken(f'no answer of part {sorted(left)}')
        if save: os.replace(save['arg'] + '.new', save['arg']); at('kept ' + save['arg'])
    def play(s, game, N, answer, at, result):
        k = len(s.log.lines); s.L.fly('start_stop_play', studio_id=s.id, is_start=True); at('game asked'); got = {}; by = {p['i']: p for p in game}; now_in = None
        while True:
            limit = now_in['max'] + 17 if now_in else 20      # a client part may first wait 10 s for its character
            hit = s.log.find(k, lambda kind, x: x.startswith('KIT' + N) and x, limit)
            if not hit: raise Hang(now_in, f'nothing heard from the game for {limit:.0f} s. Code that never yields?') if now_in else Broken(f'the game said nothing in {limit} s')
            k = next(j for j in range(k, len(s.log.lines)) if s.log.lines[j][2] == hit[1]) + 1
            _, i, word, n, of, x = hit[1].split('|', 5); i = int(i); got.setdefault((i, word), {})[int(n)] = x
            if len(got[i, word]) < int(of): continue
            x = unquote(''.join(got[i, word][j] for j in range(1, int(of) + 1)))
            if word == 'end': return
            if word == 'begin':
                if not now_in: at(f'first part of the game begins, {float(x):.2f} s into the game', hit[0])
                now_in = by[i]
                if now_in['kind'] in GAME: continue
                if now_in['kind'] == 'shot': s.shot(now_in, 'Client', answer, at)
                elif not s.edit([now_in]): return
                s.linked(f'game:GetService("{HOME}")["{N}Server"]:SetAttribute("go", {i}) return 42', 'Server')
            else: result(by[i], word == 'ok', x, hit[0])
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
    def save(s, p, at):
        "the edited place goes into its private file and from there beside the target; it takes the target's place only when the whole job has passed"
        a = os.stat(s.copy).st_mtime_ns; r = s.L.fly('save_place', studio_id=s.id).wait()
        if '"Saved"' not in r or os.stat(s.copy).st_mtime_ns == a: raise Broken('not saved: ' + r[:300])
        shutil.copyfile(s.copy, p['arg'] + '.new'); at('saved beside the target')
def stamp(f): q = os.stat(f); return q.st_mtime_ns, q.st_size, q.st_ino
def plain(text, N, p):
    "an error in the job's own words: (text, line); Studio's names for our scripts become `line`, and our own lines leave the trace"
    end = p['line'] + p['src'].count('\n'); mine = r'(?:\[string "job"\]|[\w.]*' + N + r'\w*):(\d+)'; first, *trace = text.split('\n')
    keep = [l for l in trace if (m := re.search(mine, l)) and p['line'] <= int(m[1]) <= end or l and not re.search(mine, l)]
    m = re.search(mine, first) or next((m for l in keep if (m := re.search(mine, l))), None)
    return re.sub(mine + ':?', r'line \1', '\n'.join([first] + keep)).strip(), int(m[1]) if m else p['line']

def tell(a):
    "the answer as a reader sees it"
    print(a['word'], a.get('why', ''))
    for p in a['parts']: print(f"  {p['i']} {p['kind']:6} {'' if p['ok'] else 'line ' + str(p.get('line')) + ': '}{json.dumps(p['value'], ensure_ascii=False)[:300]}")
    errors = [x for k, x in a['log'] if 'Error' in k]; print(f"  log: {len(errors)} errors, {len(a['log']) - len(errors)} other lines", *errors[:3], sep='\n    ')
    print('  time line:', ' · '.join(f'{ms} {x}' for ms, x in a['line']), flush=True)
if __name__ == '__main__':
    with turn(gb=1.8, minutes=3, who='short'), Studio('job', minutes=3) as S:
        for f in sys.argv[2:]: tell(S.run(sys.argv[1], open(f, encoding='utf8').read())); S.behind and S.behind.join(); S.why and print('  behind the answer:', len(S.why), 'times', S.why[0]); S.why = []
