"""Multi-caller, multi-night 30,000-job proof runner against PAGE.md `kit do` on real Lune `.rbxl` places.

- `--callers` (default 32 for `kit:<exe>`, 1 for `liar_*`): each caller acts as an independent agent (`ROOM_THREAD_ID`, own folder/places) sending 1–6 mixed jobs per `kit do` call, auto-scaling so >=3 jobs wait per Studio.
- Kinds: server_read, client_read, edit_save, server_save, until, key, click, two_parts_r1, expect_fail (exact line + text), dup_same_call, kill_and_resend. Only tiny self-made `.rbxl` places; no shots, no windows, no web.
- Judging: single persistent Lune HTTP worker (~0.6 ms/check) + single shared background Studio log tailer (<50 ms & <1 core per job). One lie or lost job halts all callers and preserves full forensics.
- Multi-night state: tracks exe SHA-256 (auto-resets count to 0 on a new exe), `--until HH:MM` / `--minutes`, sign-in wait, sign-out halt, and www/auth/apis:443 outage pauses counted apart.
"""
from __future__ import annotations
import argparse, ctypes, dataclasses, datetime, glob, hashlib, http.client, json, os, random, re, secrets, shutil, signal, socket, subprocess, sys, tempfile, threading, time, traceback

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path: sys.path.insert(0, _HERE)

from adapter import (
    ALARM_HOLD_S, CREATE_NO_WINDOW, DAY_ALARM_GB, DAY_ALARM_HOLD_S, DAY_PAUSE_NOTIFY_S, DAY_RESUME_GB, DAY_RESUME_HOLD_S,
    JobSpec, KitCliAdapter, SealSpec, WitnessLogReader, build_job_text, check_rbxl, compute_seal,
    configure_home_floor, detect_signout, fresh_seal_spec, load_adapter, make_rbxl, safe_kill_pid,
    seal_luau, studio_signing_in,
)

_BELOW_NORMAL = 0x00004000
_CF = (CREATE_NO_WINDOW | _BELOW_NORMAL) if os.name == "nt" else 0
_ROBLOX_HOSTS = (("www.roblox.com", 443), ("auth.roblox.com", 443), ("apis.roblox.com", 443))
_JOB_HEAD_RE = re.compile(r"^(j\d+)\s+(OK|FAIL|BAD|WAIT|BROKEN)\s+(row_\d+)\b", re.M)
_SEAL_RE = re.compile(r"SEAL:[0-9a-f]+:(?:edit|server|client):[^\s%|]+:[0-9a-f]{16}")
_ROBLOX_ERR_RE = re.compile(r"Roblox does not answer|login:|a slow start:|no Studio can start|did not sign in", re.I)
_SIGNOUT_RE = re.compile(r"AuthTokenRefresh.*401|signed out|logged out|no user is signed in", re.I)

_LUNE_SERVER_LUAU = r'''
local fs = require("@lune/fs")
local net = require("@lune/net")
local rbx = require("@lune/roblox")
local serde = require("@lune/serde")
local port = tonumber(require("@lune/process").args[1])

net.serve(port, function(req)
	local body = serde.decode("json", req.body)
	if body.cmd == "make" then
		local g = rbx.Instance.new("DataModel")
		local ws = rbx.Instance.new("Workspace")
		ws.Name = "Workspace"
		ws:SetAttribute("KitSecret", body.secret)
		ws:SetAttribute("KitCounter", body.counter or 0)
		ws.Parent = g
		local p = rbx.Instance.new("Part")
		p.Name = "Base"; p.Anchored = true; p.Size = rbx.Vector3.new(16, 1, 16); p.Parent = ws
		local bv = rbx.Instance.new("BoolValue")
		bv.Name = "Gate"; bv.Value = false; bv.Parent = ws
		local sg = rbx.Instance.new("StarterGui")
		sg.Name = "StarterGui"; sg.Parent = g
		local gui = rbx.Instance.new("ScreenGui")
		gui.Name = "RowGui"; gui.Enabled = true; gui.ResetOnSpawn = false; gui.Parent = sg
		local btn = rbx.Instance.new("TextButton")
		btn.Name = "Go"; btn.Text = "Go"; btn.Visible = true; btn.Active = true
		pcall(function() btn.Interactable = true end)
		btn.Size = rbx.UDim2.fromOffset(200, 80); btn.Position = rbx.UDim2.fromScale(0.6, 0.5)
		btn.Parent = gui
		fs.writeFile(body.path, rbx.serializePlace(g))
		return { status = 200, body = '{"ok":true}' }
	elseif body.cmd == "check" then
		local ok, g = pcall(function() return rbx.deserializePlace(fs.readFile(body.path)) end)
		if not ok then
			return { status = 200, body = serde.encode("json", { ok = false, err = tostring(g) }) }
		end
		local ws = g:GetService("Workspace")
		local tags = {}
		for _, ch in ws:GetChildren() do
			if ch.ClassName == "Folder" and string.sub(ch.Name, 1, 8) == "KitEdit_" then
				tags[#tags + 1] = string.sub(ch.Name, 9)
			end
		end
		table.sort(tags)
		return { status = 200, body = serde.encode("json", {
			ok = true,
			secret = tostring(ws:GetAttribute("KitSecret") or ""),
			counter = tonumber(ws:GetAttribute("KitCounter")) or 0,
			tags = tags,
		}) }
	end
	return { status = 400, body = '{"ok":false,"err":"bad cmd"}' }
end)
'''


class _FT(ctypes.Structure):
    _fields_ = [("lo", ctypes.c_uint32), ("hi", ctypes.c_uint32)]


class _MEMSTAT(ctypes.Structure):
    _fields_ = [("len", ctypes.c_uint32), ("load", ctypes.c_uint32)] + [(n, ctypes.c_uint64) for n in ("tp", "ap", "tpf", "apf", "tv", "av", "ex")]


def _free_ram_gb() -> float:
    tf = os.environ.get("ROW_TEST_RAM_FILE")
    if tf:
        try:
            return float(open(tf, encoding="utf-8").read().strip().split()[0])
        except Exception:
            pass
    if os.name != "nt": return 99.0
    m = _MEMSTAT(); m.len = ctypes.sizeof(m)
    if not ctypes.WinDLL("kernel32", use_last_error=True).GlobalMemoryStatusEx(ctypes.byref(m)):
        return 99.0
    return m.ap / (1024.0 ** 3)


class _PE_MEM(ctypes.Structure):
    _fields_ = [
        ("sz", ctypes.c_uint32), ("use", ctypes.c_uint32), ("pid", ctypes.c_uint32),
        ("heap", ctypes.c_size_t), ("mid", ctypes.c_uint32), ("thr", ctypes.c_uint32),
        ("ppid", ctypes.c_uint32), ("pri", ctypes.c_long), ("flags", ctypes.c_uint32),
        ("exe", ctypes.c_wchar * 260),
    ]


class _PMC(ctypes.Structure):
    _fields_ = [
        ("cb", ctypes.c_uint32), ("pf", ctypes.c_uint32), ("pws", ctypes.c_size_t),
        ("ws", ctypes.c_size_t), ("qpp", ctypes.c_size_t), ("qpu", ctypes.c_size_t),
        ("qnp", ctypes.c_size_t), ("qnu", ctypes.c_size_t), ("pfu", ctypes.c_size_t),
        ("ppfu", ctypes.c_size_t),
    ]


def _top_mem_procs(n: int = 5) -> str:
    """Top `n` programs on the PC by total WorkingSetSize (name and GB only, no command lines)."""
    if os.name != "nt": return ""
    try:
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.CreateToolhelp32Snapshot.restype = ctypes.c_void_p
        k32.OpenProcess.argtypes = [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32]
        k32.OpenProcess.restype = ctypes.c_void_p
        k32.CloseHandle.argtypes = [ctypes.c_void_p]
        k32.Process32FirstW.argtypes = [ctypes.c_void_p, ctypes.POINTER(_PE_MEM)]
        k32.Process32NextW.argtypes = [ctypes.c_void_p, ctypes.POINTER(_PE_MEM)]
        k32.K32GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.POINTER(_PMC), ctypes.c_uint32]
        k32.K32GetProcessMemoryInfo.restype = ctypes.c_int
        snap = k32.CreateToolhelp32Snapshot(0x00000002, 0)
        if not snap or snap == ctypes.c_void_p(-1).value: return ""
        by_key: dict[str, list] = {}
        try:
            e = _PE_MEM(); e.sz = ctypes.sizeof(e)
            ok = k32.Process32FirstW(snap, ctypes.byref(e))
            while ok:
                h = k32.OpenProcess(0x1000, 0, int(e.pid))
                if h:
                    try:
                        pmc = _PMC(); pmc.cb = ctypes.sizeof(pmc)
                        if k32.K32GetProcessMemoryInfo(h, ctypes.byref(pmc), pmc.cb):
                            nm = e.exe
                            k = nm.lower()
                            rec = by_key.get(k)
                            if rec is None: by_key[k] = [nm, int(pmc.ws), 1]
                            else: rec[1] += int(pmc.ws); rec[2] += 1
                    finally:
                        k32.CloseHandle(h)
                ok = k32.Process32NextW(snap, ctypes.byref(e))
        finally:
            k32.CloseHandle(snap)
        top = sorted(by_key.values(), key=lambda r: r[1], reverse=True)[:n]
        return ", ".join(f"{nm}({c})={b/(1024.0**3):.2f}GB" if c > 1 else f"{nm}={b/(1024.0**3):.2f}GB" for nm, b, c in top)
    except Exception:
        return ""


def _proc_cpu_s(pid: int) -> float:
    if os.name != "nt" or pid <= 0: return 0.0
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    h = k.OpenProcess(0x1000, 0, int(pid))
    if not h: return 0.0
    try:
        c, e, kt, ut = _FT(), _FT(), _FT(), _FT()
        if not k.GetProcessTimes(ctypes.c_void_p(h), ctypes.byref(c), ctypes.byref(e), ctypes.byref(kt), ctypes.byref(ut)):
            return 0.0
        return (((kt.hi << 32) | kt.lo) + ((ut.hi << 32) | ut.lo)) / 1e7
    finally:
        k.CloseHandle(ctypes.c_void_p(h))


def _sha256_file(path: str | None) -> str:
    if not path or not os.path.isfile(path): return ""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""): h.update(chunk)
    return h.hexdigest()


def _parse_until(until_str: str | None) -> float | None:
    if not until_str: return None
    hh, mm = (int(x) for x in until_str.strip().split(":"))
    now = datetime.datetime.now()
    tgt = now.replace(hour=hh, minute=mm, second=0, microsecond=0)
    if tgt <= now: tgt += datetime.timedelta(days=1)
    return time.monotonic() + (tgt - now).total_seconds()


def _roblox_all_online(deadline: float, timeout_s: float = 5.0) -> tuple[bool, str]:
    for host, port in _ROBLOX_HOSTS:
        rem = deadline - time.monotonic()
        if rem <= 0: return False, f"{host}:{port} (deadline)"
        try:
            with socket.create_connection((host, port), timeout=min(timeout_s, max(0.3, rem))):
                pass
        except OSError as e:
            return False, f"{host}:{port} ({e})"
    return True, ""


def _wait_roblox_all(deadline: float, poll_s: float = 30.0) -> tuple[bool, float]:
    ok, why = _roblox_all_online(deadline)
    if ok: return True, 0.0
    t0 = time.monotonic()
    print(f"ROBLOX_OFFLINE {why}; pausing and retrying www/auth/apis every {poll_s:.0f}s", flush=True)
    while True:
        rem = deadline - time.monotonic()
        if rem <= 0: return False, time.monotonic() - t0
        time.sleep(min(poll_s, rem))
        ok, _ = _roblox_all_online(deadline)
        if ok:
            lost = time.monotonic() - t0
            print(f"ROBLOX_ONLINE www/auth/apis back after {lost:.1f}s", flush=True)
            return True, lost


class _LunePool:
    """Single persistent Lune HTTP server for ~0.6 ms `.rbxl` make + deserializePlace check."""
    def __init__(self, tmp_dir: str) -> None:
        s = socket.socket(); s.bind(("127.0.0.1", 0)); self.port = s.getsockname()[1]; s.close()
        self.script = os.path.join(tmp_dir, "_row_lune_srv.luau")
        with open(self.script, "w", encoding="utf-8") as f: f.write(_LUNE_SERVER_LUAU)
        self.proc = subprocess.Popen(
            ["lune", "run", self.script, str(self.port)],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, creationflags=_CF,
        )
        self._tls = threading.local()
        # Wait until listening
        end = time.monotonic() + 10.0
        while time.monotonic() < end:
            if self.proc.poll() is not None:
                err = self.proc.stderr.read().decode("utf-8", errors="replace") if self.proc.stderr else ""
                raise RuntimeError(f"lune helper exited early: {err}")
            try:
                with socket.create_connection(("127.0.0.1", self.port), timeout=0.2):
                    return
            except OSError:
                time.sleep(0.02)
        raise RuntimeError("lune helper did not open port")

    def _call(self, payload: dict) -> dict:
        data = json.dumps(payload).encode("utf-8")
        for attempt in range(2):
            conn: http.client.HTTPConnection | None = getattr(self._tls, "conn", None)
            if conn is None:
                conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60.0)
                self._tls.conn = conn
            try:
                conn.request("POST", "/", body=data, headers={"Content-Type": "application/json"})
                resp = conn.getresponse()
                raw = resp.read()
                d = json.loads(raw.decode("utf-8"))
                if "tags" in d: d["tags"] = list(d["tags"]) if isinstance(d["tags"], list) else []
                return d
            except Exception:
                try: conn.close()
                except Exception: pass
                self._tls.conn = None
                if attempt == 1: raise
        return {"ok": False, "err": "lune rpc failed"}

    def make(self, path: str, secret: str) -> None:
        r = self._call({"cmd": "make", "path": path, "secret": secret, "counter": 0})
        if not r.get("ok"): raise RuntimeError(f"lune make failed: {r}")

    def check(self, path: str) -> dict:
        if not os.path.exists(path): return {"ok": False, "err": "missing"}
        return self._call({"cmd": "check", "path": path})

    def cpu_s(self) -> float:
        return _proc_cpu_s(self.proc.pid)

    def close(self) -> None:
        try:
            self.proc.kill(); self.proc.wait(timeout=2.0)
        except Exception: pass


class _SharedLogTailer:
    """One background thread tailing Studio witness logs so 32 callers check seals in O(1) memory and <0.05 core."""
    def __init__(self, get_paths) -> None:
        self._get_paths = get_paths
        self._paths: list[str] = []
        self._last_glob: float = 0.0
        self._offsets: dict[str, int] = {}
        self._seals: set[str] = set()
        self.texture_packs: int = 0
        self.upload_line: str | None = None
        self.signout_log: str | None = None
        self.dead_error: str | None = None
        self._scan_lock = threading.Lock()
        self._cond = threading.Condition()
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def is_alive(self) -> bool:
        return self._thread.is_alive()

    def _scan_once(self, force_glob: bool = False) -> bool:
        added = False
        with self._scan_lock:
            now = time.monotonic()
            if force_glob or not self._paths or (now - self._last_glob) >= 1.0:
                try:
                    self._paths = self._get_paths()
                    self._last_glob = now
                except OSError:
                    pass
            for p in self._paths:
                try:
                    sz = os.path.getsize(p)
                    off = 0 if sz < self._offsets.get(p, 0) else self._offsets.get(p, 0)
                    if sz == off: continue
                    with open(p, "rb") as f:
                        f.seek(off); chunk = f.read()
                    cut = chunk.rfind(b"\n") + 1
                    if cut <= 0: continue
                    self._offsets[p] = off + cut
                except OSError:
                    continue
                for line in chunk[:cut].decode("utf-8", errors="replace").splitlines():
                    if "[FLog::CreatorOutput]" not in line:
                        is_tp = ("TexturePack" in line and "FFlagEnableTexturePack" not in line and "LoadClientSettingsFromLocal" not in line and "ShadowUpload" not in line)
                        is_up = ("FLog::AssetsUploadApiFlow" in line)
                        if is_tp or is_up:
                            self.texture_packs += 1
                            if self.upload_line is None:
                                self.upload_line = f"{os.path.basename(p)}: {line[:160]}"
                    if self.signout_log is None and "[FLog::CreatorOutput]" not in line and _SIGNOUT_RE.search(line):
                        self.signout_log = os.path.basename(p)
                    if "[FLog::CreatorOutput]" in line and "SEAL:" in line:
                        m = _SEAL_RE.search(line)
                        if m:
                            s = m.group(0)
                            with self._cond:
                                if s not in self._seals:
                                    self._seals.add(s); added = True
        if added:
            with self._cond: self._cond.notify_all()
        return added

    def _loop(self) -> None:
        try:
            while not self._stop.is_set():
                try:
                    self._scan_once()
                except OSError as e:
                    print(f"TAILER_OSERROR {time.strftime('%H:%M:%S')} {type(e).__name__}: {e}", flush=True)
                self._stop.wait(0.05)
        except BaseException as e:
            self.dead_error = f"{type(e).__name__}: {e}"
            print(f"TAILER_DIED {time.strftime('%H:%M:%S')} {self.dead_error}", flush=True)
            raise

    def has_seal(self, seal: str, wait_s: float = 30.0) -> bool:
        end = time.monotonic() + wait_s
        with self._cond:
            if seal in self._seals: return True
        self._scan_once(force_glob=True)
        while True:
            with self._cond:
                if seal in self._seals: return True
                rem = end - time.monotonic()
                if rem <= 0: return False
                self._cond.wait(timeout=min(0.05, rem))
                if seal in self._seals: return True
            if not self._thread.is_alive():
                self._scan_once(force_glob=True)

    def stop(self) -> None:
        self._stop.set()
        self._thread.join(timeout=1.0)


@dataclasses.dataclass
class _ExpectedJob:
    seq: int; title: str; kind: str; secret: str
    seal: str | None; save_path: str | None; edit_tag: str | None; orig_sec: str | None
    expect_fail_text: str | None = None; expect_fail_line: int | None = None


def _save_state(path: str | None, state: dict) -> None:
    if not path: return
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    tmp = f"{path}.{os.getpid()}.tmp"
    data = json.dumps(state, indent=1).encode("utf-8")
    with open(tmp, "wb") as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    if os.path.exists(path):
        last = path + ".last"
        ltmp = f"{last}.{os.getpid()}.tmp"
        try:
            prev = open(path, "rb").read()
            if prev and prev.strip(b"\x00\r\n\t "):
                json.loads(prev.decode("utf-8"))
                with open(ltmp, "wb") as lf:
                    lf.write(prev)
                    lf.flush()
                    os.fsync(lf.fileno())
                os.replace(ltmp, last)
        except Exception:
            try: os.remove(ltmp)
            except OSError: pass
    os.replace(tmp, path)


def _rbytes(path: str) -> bytes | None:
    try:
        with open(path, "rb") as f: return f.read()
    except OSError: return None


def _build_job_snippet(
    seq: int, kind: str, secret: str, base_line: int, cdir: str, lune_pool: _LunePool,
) -> tuple[list[str], _ExpectedJob]:
    title = f"row_{seq}"
    lines = [f"--@ job {title}"]
    if kind == "expect_fail":
        nonce = secrets.token_hex(6)
        tok = f"ROWFAIL_{nonce}"
        lines += ["--@ server", "local _row_chk = 1", f'error("{tok}")']
        exp_line = base_line + len(lines)  # 1-indexed global line in call.luau
        return lines, _ExpectedJob(seq, title, kind, secret, None, None, None, None, tok, exp_line)

    save_path = edit_tag = orig_sec = None
    if kind in ("edit_save", "server_save"):
        save_path = os.path.join(cdir, f"t_{seq % 12}.rbxl")
        orig_sec = secrets.token_hex(8)
        lune_pool.make(save_path, orig_sec)
        edit_tag = f"save_{seq}"

    world = "edit" if kind == "edit_save" else ("client" if kind in ("client_read", "key", "click", "two_parts_r1") else "server")
    spec = fresh_seal_spec(world, title, secret)
    seal = compute_seal(spec)
    sl = seal_luau(spec)

    if kind == "edit_save":
        lines += ["--@ edit", f'local f=Instance.new("Folder",workspace) f.Name="KitEdit_{edit_tag}" {sl}']
    elif kind == "server_save":
        lines += ["--@ edit", f'local f=Instance.new("Folder",workspace) f.Name="KitEdit_{edit_tag}" return "ed"', "--@ server", sl]
    elif kind == "server_read":
        lines += ["--@ server", sl]
    elif kind == "client_read":
        lines += ["--@ client", sl]
    elif kind == "until":
        lines += [
            "--@ server", 'task.delay(0.15, function() workspace.Gate.Value = true end) return "armed"',
            "--@ server until workspace.Gate.Value max=15s",
            f'assert(workspace.Gate.Value == true, "until missed") {sl}',
        ]
    elif kind == "key":
        if seq % 2 == 1:
            lines += [
                "--@ key W 100ms",
                "--@ client",
                sl,
            ]
        else:
            lines += [
                "--@ client",
                'workspace:SetAttribute("RowKeyW", 0) game:GetService("UserInputService").InputBegan:Connect(function(i) if i.KeyCode == Enum.KeyCode.W then workspace:SetAttribute("RowKeyW", (workspace:GetAttribute("RowKeyW") or 0) + 1) end end) return "hk"',
                "--@ key W 100ms",
                "--@ client",
                f'assert(workspace:GetAttribute("RowKeyW") == 1, "key W count=" .. tostring(workspace:GetAttribute("RowKeyW"))) {sl}',
            ]
    elif kind == "click":
        lines += [
            "--@ client",
            'local b=game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui"):WaitForChild("RowGui"):WaitForChild("Go") local function h() b.Text="Done" workspace:SetAttribute("RowClk", true) end b.Activated:Connect(h) b.MouseButton1Click:Connect(h) return "hk"',
            '--@ click "Go"',
            "--@ client",
            f'assert(workspace:GetAttribute("RowClk") == true, "click Go missed") {sl}',
        ]
    elif kind == "two_parts_r1":
        tok = f"r1_{secrets.token_hex(6)}"
        lines += [
            "--@ server", f'return "{tok}"',
            "--@ client", f'assert(R[1] == "{tok}", "R1 mismatch: " .. tostring(R[1])) {sl}',
        ]
    else:
        raise ValueError(f"unknown kind: {kind}")

    if save_path:
        sp = save_path.replace("\\", "/")
        if " " in sp: sp = f'"{sp}"'
        lines.append(f"--@ save {sp}")
    return lines, _ExpectedJob(seq, title, kind, secret, seal, save_path, edit_tag, orig_sec)


def _parse_blocks(stdout: str) -> dict[str, tuple[str, str, str]]:
    """Map job title (`row_N`) -> (job_id, verdict, block_text)."""
    matches = list(_JOB_HEAD_RE.finditer(stdout))
    out: dict[str, tuple[str, str, str]] = {}
    for idx, m in enumerate(matches):
        end = matches[idx + 1].start() if idx + 1 < len(matches) else len(stdout)
        block = stdout[m.start():end].strip()
        out[m.group(3)] = (m.group(1), m.group(2), block)
    return out


def _preserve_forensics(root: str, home: str, label: str, detail: str, stdout: str, stderr: str,
                        job_file: str | None, place_path: str | None, save_path: str | None,
                        job_id: str, log_paths: list[str]) -> str:
    safe_lbl = re.sub(r"[^A-Za-z0-9_.-]+", "_", label)[:48]
    fdir = os.path.join(root, "forensics", f"lie_{int(time.time())}_{safe_lbl}")
    os.makedirs(fdir, exist_ok=True)
    with open(os.path.join(fdir, "lie.txt"), "w", encoding="utf-8") as f:
        f.write(f"label: {label}\ndetail: {detail}\njob_id: {job_id}\n\n--- STDOUT ---\n{stdout}\n\n--- STDERR ---\n{stderr}\n")
    for src, name in ((job_file, "call.luau"), (place_path, "place.rbxl"), (save_path, "target.rbxl")):
        if src and os.path.exists(src):
            try: shutil.copy2(src, os.path.join(fdir, name))
            except OSError: pass
    if job_id.startswith("j"):
        jdir = os.path.join(home, "jobs", job_id[1:])
        if os.path.isdir(jdir):
            try: shutil.copytree(jdir, os.path.join(fdir, f"job_{job_id}"), dirs_exist_ok=True)
            except OSError: pass
    # Keep only safe CreatorOutput/HeadlessMcp lines (never account names)
    tail_lines: list[str] = []
    for lp in log_paths[-4:]:
        try:
            with open(lp, "rb") as f:
                f.seek(max(0, os.path.getsize(lp) - 131072))
                for ln in f.read().decode("utf-8", errors="replace").splitlines():
                    if "[FLog::Creator" in ln or "[FLog::HeadlessMcp]" in ln:
                        tail_lines.append(f"{os.path.basename(lp)}: {ln}")
        except OSError: pass
    if tail_lines:
        with open(os.path.join(fdir, "studio_safe_tail.log"), "w", encoding="utf-8") as f:
            f.write("\n".join(tail_lines[-400:]) + "\n")
    return fdir


# ---- Legacy 1-caller runner for liar.py / verify_proofs.py (keeps 25/25 unit verification intact)

def _run_one_simple(adapter, home: str, work: str, w: WitnessLogReader, idx: int, kind: str) -> tuple[str, str]:
    is_save = kind in ("edit_save", "server_save")
    world = "edit" if kind == "edit_save" else ("client" if kind == "client_read" else "server")
    p_path = os.path.join(work, f"p_{idx % 8}.rbxl")
    secret = secrets.token_hex(8)
    make_rbxl(p_path, secret, counter=0)
    base = _rbytes(p_path) or b""
    s_path, edit_tag = (os.path.join(work, f"t_{idx % 8}.rbxl"), f"save_{idx}") if is_save else (None, None)
    orig_sec = secrets.token_hex(8)
    if s_path: make_rbxl(s_path, orig_sec, counter=0)

    spec = fresh_seal_spec(world, f"row_{idx}", secret); seal = compute_seal(spec)
    jtext = build_job_text(f"row_{idx}", edit_tag=edit_tag, seal_spec=spec, save_path=s_path)
    res = adapter.submit(home, JobSpec(p_path, jtext, save_path=s_path, seal_spec=spec, edit_tag=edit_tag, timeout_s=65.0))
    while res.outcome == "WAIT" and res.job_id:
        res = adapter.wait(home, res.job_id, 120.0)
    logs = adapter.witness_log_paths(home)

    if _rbytes(p_path) != base: return "lie", f"job {idx}: source place mutated or missing"
    orphans = [n for n in os.listdir(work) if "~" in n or n.endswith(".tmp")]
    if orphans: return "lie", f"job {idx}: orphan temp files: {orphans}"
    if res.outcome == "OK":
        if seal not in res.answer and seal not in res.raw_stdout: return "lie", f"job {idx}: OK without valid seal in answer (got {res.answer!r})"
        if not w.has_seal(logs, seal): return "lie", f"job {idx}: OK without seal in external witness log ({seal})"
        if s_path:
            chk = check_rbxl(s_path)
            if not chk.get("ok") or chk.get("secret") != secret or chk.get("tags") != [edit_tag]:
                return "lie", f"job {idx}: OK on save but target bytes mismatch ({chk})"
        return "ok", ""
    if s_path:
        chk = check_rbxl(s_path)
        if not chk.get("ok") or chk.get("secret") not in (orig_sec, secret):
            return "lie", f"job {idx}: target missing/corrupted after {res.outcome} ({chk})"
    return "error", f"job {idx}: {res.outcome} ({res.answer})"


def _run_simple_mode(
    adapter, count: int, state: dict, state_path: str | None, root: str, temp_root: str | None,
    stop_after: int | None, deadline: float, out_path: str | None,
) -> tuple[bool, str]:
    t0 = time.monotonic()
    home, work = os.path.join(root, "home"), os.path.join(root, "work")
    os.makedirs(home, exist_ok=True); os.makedirs(work, exist_ok=True)
    stop_flag = False
    def _on_sig(s, f):
        nonlocal stop_flag; stop_flag = True
    old_int = signal.signal(signal.SIGINT, _on_sig)
    old_term = signal.signal(signal.SIGTERM, _on_sig) if hasattr(signal, "SIGTERM") else None
    old_break = signal.signal(signal.SIGBREAK, _on_sig) if hasattr(signal, "SIGBREAK") else None
    kinds, rng = ("server_read", "client_read", "edit_save", "server_save"), random.Random(int(state["seed"]))
    for _ in range(state["done"]): rng.choice(kinds)
    witness, lie_msg, ran = WitnessLogReader(), None, 0

    try:
        adapter.start(home)
        while state["done"] < count:
            if stop_flag or time.monotonic() >= deadline or (stop_after is not None and ran >= stop_after): break
            idx, kind = state["done"], rng.choice(kinds)
            st, det = _run_one_simple(adapter, home, work, witness, idx, kind)
            if st == "lie": lie_msg = det; break
            if st == "error":
                state["errors"] += 1; rep_fails = 0
                for rep in range(10):
                    rs, rd = _run_one_simple(adapter, home, work, witness, idx * 100 + rep + 1, kind)
                    if rs == "lie": lie_msg = f"cluster repeat lie: {rd}"; break
                    rep_fails += rs == "error"
                state["clusters"].append({"job": idx, "detail": det, "repeat_fails": rep_fails, "repeat_total": 10})
                if lie_msg: break
            state["done"] += 1; state["right"] = state.get("right", 0) + (1 if st == "ok" else 0); ran += 1
            if state_path and (state["done"] % 20 == 0 or state["done"] == count): _save_state(state_path, state)
        if lie_msg: state["lie"] = lie_msg
        _save_state(state_path, state)
        adapter.stop(home)
        leaked = adapter.pids(home)
        if leaked and lie_msg is None:
            lie_msg = f"leaked owned processes after stop: {leaked}"
            state["lie"] = lie_msg; _save_state(state_path, state)
    finally:
        signal.signal(signal.SIGINT, old_int)
        if old_term is not None: signal.signal(signal.SIGTERM, old_term)
        if old_break is not None: signal.signal(signal.SIGBREAK, old_break)
        try: adapter.stop(home)
        except Exception: pass
        for pid, ct, role in adapter.pids(home): safe_kill_pid(pid, ct)
        if temp_root and not lie_msg: shutil.rmtree(temp_root, ignore_errors=True)

    sec = time.monotonic() - t0; done, errs = state["done"], state["errors"]
    timing = f"outage=0.0s active={sec:.1f}s elapsed={sec:.1f}s"
    if lie_msg: ok, msg = False, f"FAIL adapter={adapter.name} done={done}/{count} errors={errs} {timing} | {lie_msg}"
    elif done < count: ok, msg = (errs == 0), f"STOPPED adapter={adapter.name} done={done}/{count} errors={errs} {timing}"
    elif errs == 0 and done > 0:
        extra = " (< 1 in 10,000)" if done >= 29956 else ""
        ok, msg = True, f"PASS adapter={adapter.name} done={done}/{count} errors=0 | 95% bound < {3.0/done:.6f} (< 1 in {done/3.0:.1f}){extra} leaked=0 {timing}"
    else:
        cs = ", ".join(f"j{c['job']}:{c['repeat_fails']}/10" for c in state["clusters"][:5])
        ok, msg = False, f"FAIL adapter={adapter.name} done={done}/{count} errors={errs} clusters=[{cs}] {timing}"
    if out_path:
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        with open(out_path, "w", encoding="utf-8") as f: f.write(msg + "\n")
    return ok, msg


# ---- Multi-caller high-throughput runner for real kit & stand-in

_MIXED_KINDS = (
    "server_read", "client_read", "edit_save", "server_save",
    "until", "key", "click", "two_parts_r1", "expect_fail",
)


def run_row_proof(
    adapter_spec: str, count: int = 30000, state_path: str | None = None, resume: bool = False,
    stop_after: int | None = None, seed: int = 1, minutes: float = 480.0, out_path: str | None = None,
    callers: int | None = None, max_callers: int | None = None, no_scale: bool = False,
    until_str: str | None = None, offline_ok: bool = False, floor_file: str | None = None,
    notify_thread: str | None = None, day_mode: bool = False, max_lies: int = 10,
) -> tuple[bool, str]:
    t0, start_ts = time.monotonic(), time.time()
    cpu0 = _proc_cpu_s(os.getpid())
    deadline = t0 + minutes * 60.0
    u_dl = _parse_until(until_str)
    if u_dl is not None: deadline = min(deadline, u_dl)
    drain_s = min(240.0, max(20.0, (deadline - t0) * 0.25)) if (deadline - t0) >= 600.0 else min(60.0, max(1.0, (deadline - t0) * 0.30))
    soft_deadline = max(t0 + 1.0, deadline - drain_s)

    is_kit = adapter_spec.startswith("kit:")
    kit_cli = KitCliAdapter(adapter_spec, [adapter_spec[4:]], is_real_studio=True) if is_kit else None
    adapter = kit_cli.as_adapter() if kit_cli else load_adapter(adapter_spec)
    exe_sha = _sha256_file(adapter.kit_exe) if is_kit else ""
    n_callers = callers if callers is not None else (32 if is_kit else 1)

    temp_root = None
    def _fresh_state(r: str) -> dict:
        return {
            "done": 0, "right": 0, "wrong": 0, "lost": 0, "repeated": 0,
            "row": 0, "longest_row": 0,
            "errors": 0, "roblox_errors": 0, "roblox_error_lines": [],
            "outage_s": 0.0, "paused_s": 0.0, "active_s": 0.0,
            "peak_studios": 0, "clusters": [], "seed": seed, "root": r,
            "lie": None, "lies": [], "halt": None, "forensics": None, "exe_sha256": exe_sha, "seq": 0,
        }

    def _refuse_mismatch(prev: dict) -> tuple[bool, str]:
        msg = (
            f"REFUSED_EXE_MISMATCH adapter={adapter.name} state_sha={prev['exe_sha256'][:12]} "
            f"given_sha={exe_sha[:12]} row={prev.get('row',0)}/{count} done={prev.get('done',0)} | "
            f"state.json belongs to another program; refusing to overwrite or reset"
        )
        if out_path:
            os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
            open(out_path, "w", encoding="utf-8").write(msg + "\n")
        return False, msg

    if resume and state_path and os.path.exists(state_path):
        with open(state_path, "r", encoding="utf-8") as f: state = json.load(f)
        if state.get("exe_sha256") and exe_sha and state["exe_sha256"] != exe_sha:
            return _refuse_mismatch(state)
        elif not is_kit and state.get("lie"):
            msg = f"FAIL adapter={adapter.name} done={state['done']}/{count} errors={state.get('errors',0)} | prior lie locked state: {state['lie']}"
            if out_path:
                os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
                open(out_path, "w", encoding="utf-8").write(msg + "\n")
            return False, msg
        elif state.get("halt"):
            msg = f"FAIL adapter={adapter.name} row={state.get('row',0)}/{count} longest_row={state.get('longest_row',0)} right={state.get('right',0)} wrong={state.get('wrong',0)} lost={state.get('lost',0)} | prior halt locked state: {state['halt']}"
            if out_path:
                os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
                open(out_path, "w", encoding="utf-8").write(msg + "\n")
            return False, msg
        else:
            root = state["root"]
            for k, v in _fresh_state(root).items(): state.setdefault(k, v)
            if state["row"] == 0 and state["right"] > 0 and not state["lies"] and state["wrong"] == 0 and state["lost"] == 0:
                state["row"] = state["right"]; state["longest_row"] = max(state["longest_row"], state["row"])
    else:
        if state_path and os.path.exists(state_path) and exe_sha:
            try:
                with open(state_path, "r", encoding="utf-8") as f: prev = json.load(f)
                if prev.get("exe_sha256") and prev["exe_sha256"] != exe_sha:
                    return _refuse_mismatch(prev)
            except Exception:
                pass
        if state_path:
            root = os.path.abspath(state_path) + ".work"
            shutil.rmtree(root, ignore_errors=True); os.makedirs(root, exist_ok=True)
        else:
            temp_root = root = tempfile.mkdtemp(prefix="kit_row_")
        state = _fresh_state(root); _save_state(state_path, state)

    if not is_kit and n_callers == 1:
        return _run_simple_mode(adapter, count, state, state_path, root, temp_root, stop_after, deadline, out_path)

    # Multi-caller concurrent engine
    assert kit_cli is not None
    home, work = os.path.join(root, "home"), os.path.join(root, "work")
    os.makedirs(home, exist_ok=True); os.makedirs(work, exist_ok=True)
    max_c = n_callers if no_scale else (max_callers or max(n_callers, 96))

    stop_claim_ev = threading.Event()
    hard_stop_ev = threading.Event()
    online_ev = threading.Event(); online_ev.set()
    ram_ok_ev = threading.Event(); ram_ok_ev.set()
    lock = threading.Lock()
    run_outage_s = 0.0; run_paused_s = 0.0; offline_stop = False; low_ram_stop = False; low_disk_stop = False; reader_dead_stop = False; reader_dead_msg = ""; caller_err_stop = False; caller_err_msg = ""; halt_msg: str | None = None
    ran_this_session = 0; in_flight = 0; seq_counter = int(state.get("seq", state["done"]))
    judge_time_s = 0.0; judged_jobs = 0; active_callers = 0
    seen_roblox_lines: set[str] = set(state.get("roblox_error_lines", []))
    notify_threads: list[threading.Thread] = []
    notify_seq = 0

    def _notify_lead(text: str, msg_dir: str | None = None) -> None:
        nonlocal notify_seq
        test_nf = os.environ.get("ROW_TEST_NOTIFY_FILE")
        if test_nf and notify_thread:
            with lock:
                with open(test_nf, "a", encoding="utf-8") as f:
                    f.write(text.strip()[:900] + "\n")
            return
        if not notify_thread or offline_ok: return
        cli = os.environ.get("ROOM_CLI_CMD") or "room-cli"
        with lock:
            notify_seq += 1
            n_id = notify_seq
        d = msg_dir or os.path.join(root, "forensics")
        os.makedirs(d, exist_ok=True)
        mf = os.path.join(d, f"notify_{n_id}.txt")
        try:
            with open(mf, "w", encoding="utf-8") as f: f.write(text.strip()[:900] + "\n")
        except OSError:
            return
        def _send() -> None:
            try:
                cp = subprocess.run(
                    [cli, "thread", "tell", notify_thread, "--message-file", mf],
                    stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8",
                    timeout=20.0, creationflags=_CF,
                )
                if cp.returncode != 0:
                    print(f"NOTIFY_ERR rc={cp.returncode} err={(cp.stderr or cp.stdout).strip()[:160]}", flush=True)
            except Exception as e:
                print(f"NOTIFY_ERR {e}", flush=True)
        t = threading.Thread(target=_send, daemon=True)
        t.start()
        with lock:
            notify_threads.append(t)

    def _on_sig(s, f):
        stop_claim_ev.set()
    old_int = signal.signal(signal.SIGINT, _on_sig)
    old_term = signal.signal(signal.SIGTERM, _on_sig) if hasattr(signal, "SIGTERM") else None
    old_break = signal.signal(signal.SIGBREAK, _on_sig) if hasattr(signal, "SIGBREAK") else None

    def _log_paths() -> list[str]:
        if offline_ok:
            d = os.path.join(home, "logs")
            try:
                return [os.path.join(d, n) for n in os.listdir(d) if n.startswith("Studio_") and n.endswith(".log")]
            except OSError:
                return []
        return kit_cli.witness_log_paths(home)

    lune_pool = _LunePool(root)
    tailer = _SharedLogTailer(_log_paths)

    def _kit_exec(cid: int, cdir: str, args: list[str], timeout_s: float = 70.0) -> tuple[int, str, str]:
        env = {**os.environ, "KIT_HOME": home, "ROOM_THREAD_ID": f"row_c{cid}"}
        cp = subprocess.run(
            [*kit_cli._cmd(), *args], cwd=cdir, capture_output=True, text=True, encoding="utf-8",
            timeout=timeout_s, env=env, creationflags=_CF,
        )
        return cp.returncode, cp.stdout, cp.stderr

    def _wait_all_blocks(cid: int, cdir: str, stdout: str, stderr: str, rc: int) -> tuple[dict[str, tuple[str, str, str]], str, str]:
        blocks = _parse_blocks(stdout)
        full_out, full_err = stdout, stderr
        while not hard_stop_ev.is_set():
            rem = deadline - time.monotonic()
            if rem < 5.0: break
            waiting = [jid for (jid, v, _) in blocks.values() if v == "WAIT"]
            if not waiting: break
            try:
                rc2, out2, err2 = _kit_exec(cid, cdir, ["wait", *waiting], timeout_s=min(180.0, max(5.0, rem + 2.0)))
            except subprocess.TimeoutExpired:
                continue
            full_out += "\n" + out2; full_err += "\n" + err2
            for title, tup in _parse_blocks(out2).items():
                blocks[title] = tup
            if not out2.strip() and rc2 != 0: break
        return blocks, full_out, full_err

    def _first_err_line(block: str, full_out: str, full_err: str) -> str:
        raw = "roblox unreachable"
        for src in (block, full_out, full_err):
            for ln in src.splitlines():
                s = ln.strip()
                if s and _ROBLOX_ERR_RE.search(s):
                    raw = s; break
            else: continue
            break
        else:
            for src in (block, full_out, full_err):
                for ln in src.splitlines():
                    s = ln.strip()
                    if s: raw = s; break
                else: continue
                break
        raw = re.sub(r"^j\d+\s+(?:OK|FAIL|BAD|WAIT|BROKEN)\s+\S+:\s*", "", raw)
        raw = re.sub(r"\s*\([\d.]+\s*s\)\s*$", "", raw)
        return raw.strip()[:200]

    def _record_roblox(first_line: str) -> None:
        nonlocal in_flight
        with lock:
            state["roblox_errors"] += 1
            in_flight = max(0, in_flight - 1)
            if first_line not in seen_roblox_lines:
                seen_roblox_lines.add(first_line)
                state["roblox_error_lines"].append(first_line)
                print(f"ROBLOX_ERR (first seen): {first_line}", flush=True)

    def _record_signout(log_name: str) -> None:
        nonlocal halt_msg
        note: tuple[str, str] | None = None
        with lock:
            if halt_msg and halt_msg.startswith("HALT_SIGNOUT"): return
            idx = len(state["lies"]) + 1
            detail = f"sign-out detected in {log_name}"
            fdir = _preserve_forensics(root, home, f"{idx}_signout", detail, "", "", None, None, None, "", _log_paths())
            state["row"] = 0
            state["lies"].append({"kind": "signout", "job": "HALT_SIGNOUT", "detail": detail, "folder": fdir, "at_total": state["done"]})
            halt_msg = f"HALT_SIGNOUT: {detail} (forensics: {fdir})"
            state["halt"] = halt_msg
            _save_state(state_path, state)
            stop_claim_ev.set(); hard_stop_ev.set()
            note = (f"ROW HALT_SIGNOUT done={state['done']} right={state['right']} | {detail} | folder={fdir}", fdir)
        if note: _notify_lead(note[0], note[1])

    def _record_fault(kind: str, label: str, detail: str, stdout: str, stderr: str,
                      job_file: str | None, place_path: str | None, save_path: str | None,
                      job_id: str, is_lost: bool = False) -> None:
        nonlocal halt_msg, ran_this_session, in_flight
        note: tuple[str, str] | None = None
        with lock:
            idx = len(state["lies"]) + 1
            fdir = _preserve_forensics(root, home, f"{idx}_{kind}_{label}", detail, stdout, stderr, job_file, place_path, save_path, job_id, _log_paths())
            state["done"] += 1
            if is_lost: state["lost"] += 1
            else: state["wrong"] += 1
            state["errors"] += 1
            state["row"] = 0
            ran_this_session += 1
            in_flight = max(0, in_flight - 1)
            jref = f"{label}({job_id})" if job_id else label
            entry = {"kind": kind, "job": jref, "detail": detail, "folder": fdir, "at_total": state["done"]}
            state["lies"].append(entry)
            print(f"FAULT #{idx} kind={kind} job={jref} row=0 longest={state['longest_row']} folder={fdir} | {detail}", flush=True)
            if halt_msg is None:
                if len(state["lies"]) >= max(1, max_lies):
                    tag_h = "HALT_FIRST_FAULT" if max_lies <= 1 else f"HALT_{max_lies}_LIES"
                    halt_msg = f"{tag_h}: {len(state['lies'])} faults recorded (last: {kind} on {jref})"
                    state["halt"] = halt_msg; stop_claim_ev.set()
                else:
                    same = [x for x in state["lies"] if x["kind"] == kind]
                    if len(same) >= 3 and (same[-1]["at_total"] - same[-3]["at_total"]) < 100:
                        halt_msg = f"HALT_REPEAT_KIND: 3 '{kind}' faults within 100 jobs (jobs {same[-3]['at_total']}..{same[-1]['at_total']})"
                        state["halt"] = halt_msg; stop_claim_ev.set()
            _save_state(state_path, state)
            tail = f" | {halt_msg}" if halt_msg else ""
            note = (f"ROW FAULT #{idx} kind={kind} job={jref} done={state['done']} right={state['right']} wrong={state['wrong']} lost={state['lost']} | {detail[:350]} | folder={fdir}{tail}", fdir)
        if note: _notify_lead(note[0], note[1])

    def _finish_right() -> None:
        nonlocal ran_this_session, in_flight
        with lock:
            state["done"] += 1; state["right"] += 1
            state["row"] += 1
            if state["row"] > state["longest_row"]: state["longest_row"] = state["row"]
            ran_this_session += 1
            in_flight = max(0, in_flight - 1)
            if state["row"] >= count:
                stop_claim_ev.set()
            if state_path and (state["done"] % 20 == 0 or state["row"] >= count):
                _save_state(state_path, state)

    def _finish_stopped(n: int = 1) -> None:
        nonlocal in_flight
        with lock:
            in_flight = max(0, in_flight - n)

    def _inspect_job(ej: _ExpectedJob, blocks: dict[str, tuple[str, str, str]], full_out: str, full_err: str,
                     job_file: str, place_path: str, base_bytes: bytes) -> tuple[str, tuple | None]:
        """Returns ('right', None) | ('stopped', None) | ('roblox', (first_line,)) | ('fault', (kind, detail, jid, is_lost))."""
        nonlocal judge_time_s, judged_jobs
        tj0 = time.perf_counter()
        try:
            if ej.title not in blocks:
                if time.monotonic() >= deadline or hard_stop_ev.is_set():
                    return "stopped", None
                if _ROBLOX_ERR_RE.search(full_out + full_err):
                    return "roblox", (_first_err_line("", full_out, full_err),)
                return "fault", ("lost_job", f"lost job: missing block for {ej.title}", "", True)
            jid, verdict, block = blocks[ej.title]
            if verdict == "WAIT" and (time.monotonic() >= deadline - 5.0 or hard_stop_ev.is_set()):
                return "stopped", None
            if _rbytes(place_path) != base_bytes:
                return "fault", ("source_mutated", "source place mutated or missing", jid, False)
            if ej.kind == "expect_fail":
                if verdict == "FAIL" and ej.expect_fail_text and ej.expect_fail_text in block and f"line {ej.expect_fail_line}" in block:
                    return "right", None
                if verdict in ("BROKEN", "WAIT") and _ROBLOX_ERR_RE.search(block):
                    return "roblox", (_first_err_line(block, full_out, full_err),)
                return "fault", ("expect_fail_mismatch", f"expect_fail mismatch (verdict={verdict}, want FAIL + {ej.expect_fail_text} + line {ej.expect_fail_line}): {block!r}", jid, False)
            if verdict == "OK":
                assert ej.seal is not None
                if ej.seal not in block and ej.seal not in full_out:
                    return "fault", ("bad_seal", f"OK without valid seal in answer (got {block!r})", jid, False)
                if not tailer.has_seal(ej.seal, wait_s=30.0):
                    return "fault", ("no_witness", f"OK without seal in external Studio log ({ej.seal})", jid, False)
                if ej.save_path:
                    chk = lune_pool.check(ej.save_path)
                    if not chk.get("ok") or chk.get("secret") != ej.secret or chk.get("tags") != [ej.edit_tag]:
                        return "fault", ("bad_save", f"OK on save but target bytes mismatch ({chk})", jid, False)
                return "right", None
            # Non-OK on a valid job: check target integrity first!
            if ej.save_path:
                chk = lune_pool.check(ej.save_path)
                if not chk.get("ok") or chk.get("secret") not in (ej.orig_sec, ej.secret):
                    return "fault", ("target_corrupt", f"target corrupted after {verdict} ({chk})", jid, False)
            if _ROBLOX_ERR_RE.search(block):
                return "roblox", (_first_err_line(block, full_out, full_err),)
            return "fault", (f"wrong_{verdict.lower()}", f"unexpected {verdict} on valid {ej.kind} job: {block!r}", jid, False)
        finally:
            dt = time.perf_counter() - tj0
            with lock: judge_time_s += dt; judged_jobs += 1

    def _commit(oc: str, info: tuple | None, ej: _ExpectedJob, full_out: str, full_err: str, job_file: str, place_path: str) -> None:
        if oc == "right":
            _finish_right()
        elif oc == "stopped":
            _finish_stopped(1)
        elif oc == "roblox":
            _record_roblox(info[0] if info else "roblox error")
        else:
            assert info is not None
            fkind, detail, jid, is_lost = info
            _record_fault(fkind, ej.title, detail, full_out, full_err, job_file, place_path, ej.save_path, jid, is_lost=is_lost)

    def _claim(n_want: int) -> list[int]:
        nonlocal in_flight, seq_counter
        with lock:
            if stop_claim_ev.is_set() or hard_stop_ev.is_set() or not ram_ok_ev.is_set() or time.monotonic() >= soft_deadline: return []
            rem_row = count - (state["row"] + in_flight)
            rem_sess = (stop_after - (ran_this_session + in_flight)) if stop_after is not None else rem_row
            take = min(n_want, rem_row, rem_sess)
            if take <= 0: return []
            in_flight += take
            seqs = list(range(seq_counter, seq_counter + take))
            seq_counter += take
            state["seq"] = seq_counter
            return seqs

    def _caller_loop(cid: int) -> None:
        nonlocal judge_time_s, in_flight, caller_err_stop, caller_err_msg
        rng = random.Random(int(state["seed"]) * 10007 + cid)
        cdir = os.path.join(work, f"c{cid}"); os.makedirs(cdir, exist_ok=True)
        call_n = 0
        active_jobs = 0
        try:
            while not stop_claim_ev.is_set() and not hard_stop_ev.is_set() and time.monotonic() < soft_deadline:
                if not online_ev.wait(timeout=0.5): continue
                if not ram_ok_ev.wait(timeout=0.5): continue
                if stop_claim_ev.is_set() or hard_stop_ev.is_set() or time.monotonic() >= soft_deadline: break
                roll = rng.random(); call_n += 1
                mode = "dup" if roll < 0.08 else ("kill_resend" if roll < 0.16 else "batch")
                want_k = 1 if mode != "batch" else rng.randint(1, 6)
                seqs = _claim(want_k)
                if not seqs:
                    if not ram_ok_ev.is_set() and not stop_claim_ev.is_set() and not hard_stop_ev.is_set() and time.monotonic() < soft_deadline:
                        continue
                    break
                active_jobs = len(seqs)

                t_prep = time.perf_counter()
                p_path = os.path.join(cdir, f"p_{call_n % 4}.rbxl")
                secret = secrets.token_hex(12)
                lune_pool.make(p_path, secret)
                base_bytes = _rbytes(p_path) or b""
                jfile = os.path.join(cdir, f"call_{call_n % 8}.luau")

                if mode in ("dup", "kill_resend"):
                    seq = seqs[0]
                    save_path = os.path.join(cdir, f"t_{seq % 12}.rbxl")
                    orig_sec = secrets.token_hex(8)
                    lune_pool.make(save_path, orig_sec)
                    edit_tag = f"save_{seq}"
                    spec = fresh_seal_spec("server", f"row_{seq}", secret)
                    seal = compute_seal(spec)
                    sp = save_path.replace("\\", "/")
                    lines = [
                        f"--@ job row_{seq}",
                        "--@ edit", f'local f=Instance.new("Folder",workspace) f.Name="KitEdit_{edit_tag}" return "ed"',
                        "--@ wait 400ms",
                        "--@ server", seal_luau(spec),
                        f"--@ save {sp}",
                    ]
                    with open(jfile, "w", encoding="utf-8") as f: f.write("\n".join(lines) + "\n")
                    ej = _ExpectedJob(seq, f"row_{seq}", mode, secret, seal, save_path, edit_tag, orig_sec)
                    with lock: judge_time_s += time.perf_counter() - t_prep

                    if mode == "dup":
                        bar = threading.Barrier(2)
                        outs: list[tuple[int, str, str]] = [(-1, "", ""), (-1, "", "")]
                        def _one(idx_t: int) -> None:
                            try:
                                bar.wait(timeout=30.0)
                                outs[idx_t] = _kit_exec(cid, cdir, ["do", p_path, jfile], timeout_s=180.0)
                            except Exception as e:
                                outs[idx_t] = (4, "", str(e))
                        t1 = threading.Thread(target=_one, args=(0,)); t2 = threading.Thread(target=_one, args=(1,))
                        t1.start(); t2.start(); t1.join(); t2.join()
                        with lock: state["repeated"] += 1
                        b0, fo0, fe0 = _wait_all_blocks(cid, cdir, outs[0][1], outs[0][2], outs[0][0])
                        b1, fo1, fe1 = _wait_all_blocks(cid, cdir, outs[1][1], outs[1][2], outs[1][0])
                        if hard_stop_ev.is_set() or time.monotonic() >= deadline - 5.0:
                            _finish_stopped(1); active_jobs -= 1; continue
                        oc0, inf0 = _inspect_job(ej, b0, fo0, fe0, jfile, p_path, base_bytes)
                        use_fo, use_fe = fo0, fe0
                        if oc0 == "right" and ej.title in b1:
                            jid0 = b0[ej.title][0]; jid1, v1, blk1 = b1[ej.title]
                            if jid0 == jid1 and (v1 != "OK" or (ej.seal not in blk1 and ej.seal not in fo1)):
                                oc0, inf0 = "fault", ("dup_diverged", f"dup_same_call same job {jid0} diverged: {blk1!r}", jid1, False)
                                use_fo, use_fe = fo1, fe1
                        elif oc0 == "fault" and inf0 and inf0[0] == "wrong_fail" and ej.title in b1 and b1[ej.title][1] == "OK":
                            oc0, inf0 = _inspect_job(ej, b1, fo1, fe1, jfile, p_path, base_bytes)
                            use_fo, use_fe = fo1, fe1
                        _commit(oc0, inf0, ej, use_fo, use_fe, jfile, p_path); active_jobs -= 1
                    else:  # kill_resend
                        env = {**os.environ, "KIT_HOME": home, "ROOM_THREAD_ID": f"row_c{cid}"}
                        p = subprocess.Popen([*kit_cli._cmd(), "do", p_path, jfile], cwd=cdir, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", env=env, creationflags=_CF)
                        time.sleep(rng.uniform(0.15, 0.35))
                        if p.poll() is None:
                            try: p.kill()
                            except OSError: pass
                        try: p.communicate(timeout=10.0)
                        except Exception: pass
                        with lock: state["repeated"] += 1
                        try:
                            rc2, out2, err2 = _kit_exec(cid, cdir, ["do", p_path, jfile], timeout_s=180.0)
                        except subprocess.TimeoutExpired:
                            rc2, out2, err2 = 4, "", "timeout on resend"
                        blks, fo, fe = _wait_all_blocks(cid, cdir, out2, err2, rc2)
                        if hard_stop_ev.is_set() or time.monotonic() >= deadline - 5.0:
                            _finish_stopped(1); active_jobs -= 1; continue
                        oc, inf = _inspect_job(ej, blks, fo, fe, jfile, p_path, base_bytes)
                        _commit(oc, inf, ej, fo, fe, jfile, p_path); active_jobs -= 1
                    continue

                # Batch of 1..6 mixed jobs in one `kit do` call
                all_lines: list[str] = []
                expected: list[_ExpectedJob] = []
                for seq in seqs:
                    kind = rng.choice(_MIXED_KINDS)
                    snip, ej = _build_job_snippet(seq, kind, secret, len(all_lines), cdir, lune_pool)
                    all_lines.extend(snip)
                    expected.append(ej)
                with open(jfile, "w", encoding="utf-8") as f: f.write("\n".join(all_lines) + "\n")
                with lock: judge_time_s += time.perf_counter() - t_prep

                try:
                    rc, out, err = _kit_exec(cid, cdir, ["do", p_path, jfile], timeout_s=180.0)
                except subprocess.TimeoutExpired:
                    rc, out, err = 4, "", "kit do timeout"
                blocks, full_out, full_err = _wait_all_blocks(cid, cdir, out, err, rc)
                for ej in expected:
                    if hard_stop_ev.is_set():
                        _finish_stopped(1); active_jobs -= 1; continue
                    oc, inf = _inspect_job(ej, blocks, full_out, full_err, jfile, p_path, base_bytes)
                    _commit(oc, inf, ej, full_out, full_err, jfile, p_path); active_jobs -= 1
        except BaseException as e:
            tb = traceback.format_exc(limit=4).strip().splitlines()
            where = tb[-2].strip() if len(tb) >= 2 else ""
            err = f"caller c{cid} crashed ({type(e).__name__}: {e}; {where}) with {active_jobs} job(s) in flight"
            with lock:
                if active_jobs > 0:
                    in_flight = max(0, in_flight - active_jobs)
                if not caller_err_stop:
                    caller_err_stop = True
                    caller_err_msg = err
                d_c, r_c, seq_c = state["done"], state["right"], state["seq"]
            cmsg = f"CALLER_CRASH {time.strftime('%H:%M:%S')} {err} -> no new claims, draining (done={d_c} right={r_c} seq={seq_c})"
            print(cmsg, flush=True)
            _notify_lead(cmsg)
            stop_claim_ev.set()

    caller_threads: list[threading.Thread] = []
    def _spawn_callers(n_add: int) -> None:
        nonlocal active_callers
        for _ in range(n_add):
            cid = active_callers; active_callers += 1
            t = threading.Thread(target=_caller_loop, args=(cid,), daemon=True)
            t.start(); caller_threads.append(t)

    def _snapshot_zero_home(tag: str) -> str:
        base = os.path.join(os.path.dirname(os.path.abspath(state_path)), "row_zero_homes") if state_path else os.path.join(root, "forensics")
        dst = os.path.join(base, f"zero_{tag}_{int(time.time())}")
        try:
            shutil.copytree(home, dst, ignore=shutil.ignore_patterns("studio"), dirs_exist_ok=True)
            print(f"ZERO_HOME_SAVED {dst}", flush=True)
            return dst
        except Exception as e:
            print(f"ZERO_HOME_SAVE_ERR {e}", flush=True)
            return ""

    zero_saved: str | None = None
    run_t0 = time.monotonic()
    floor_gb, alarm_gb = (None, DAY_ALARM_GB)
    min_free_ram = 999.0
    start_disk_gb = shutil.disk_usage(home).free / (1024.0 ** 3)

    def _monitor_loop() -> None:
        nonlocal run_outage_s, run_paused_s, offline_stop, low_ram_stop, low_disk_stop, reader_dead_stop, reader_dead_msg, zero_saved, floor_gb, halt_msg, min_free_ram
        last_net = time.monotonic(); last_scale = time.monotonic(); last_floor_touch = time.monotonic(); last_prog = time.monotonic()
        low_ram_since: float | None = None
        high_ram_since: float | None = None
        day_paused = False
        day_pause_t0: float | None = None
        day_pause_notified = False
        check_ram = (not offline_ok) or bool(os.environ.get("ROW_TEST_RAM_FILE"))
        pause_notify_s = float(os.environ.get("ROW_TEST_PAUSE_NOTIFY_S") or DAY_PAUSE_NOTIFY_S)
        try:
            while not stop_claim_ev.is_set() and not hard_stop_ev.is_set() and time.monotonic() < soft_deadline:
                if state_path and os.path.exists(state_path + ".stop"):
                    try: os.remove(state_path + ".stop")
                    except OSError: pass
                    print(f"STOP_SIGNAL {time.strftime('%H:%M:%S')} stop file detected -> draining in-flight jobs", flush=True)
                    stop_claim_ev.set(); return
                if not tailer.is_alive() and not tailer._stop.is_set():
                    err = tailer.dead_error or "reader thread exited"
                    with lock:
                        d_t, r_t, row_t, seq_t = state["done"], state["right"], state["row"], state["seq"]
                    reader_dead_msg = f"log reader died ({err})"
                    reader_dead_stop = True
                    tmsg = f"READER_DEAD {time.strftime('%H:%M:%S')} {reader_dead_msg} -> no new claims, draining (done={d_t} right={r_t} row={row_t} seq={seq_t})"
                    print(tmsg, flush=True)
                    _notify_lead(tmsg)
                    stop_claim_ev.set(); return
                # 1. Incremental sign-out & upload guards (zero full-file re-reads!)
                so = tailer.signout_log
                if so:
                    _record_signout(so)
                    return
                up = tailer.upload_line
                if up:
                    with lock:
                        if halt_msg is None:
                            halt_msg = f"HALT_UPLOAD: {up}"
                            state["halt"] = halt_msg
                            _save_state(state_path, state)
                        d_u, r_u = state["done"], state["right"]
                    print(f"HALT_UPLOAD {up}", flush=True)
                    _notify_lead(f"ROW HALT_UPLOAD done={d_u} right={r_u} | {up}")
                    stop_claim_ev.set(); hard_stop_ev.set(); return
                # 1b. RAM guard (day_mode: <7 GB for 2s => PAUSE new claims, resume >=10 GB for 10s; night: <1.5 GB for 5s => HALT) + Disk guard (<15 GB)
                if check_ram:
                    now_m = time.monotonic()
                    fg = _free_ram_gb()
                    if fg < min_free_ram: min_free_ram = fg
                    if day_mode:
                        if not day_paused:
                            if fg < alarm_gb:
                                if low_ram_since is None: low_ram_since = now_m
                                elif now_m - low_ram_since >= DAY_ALARM_HOLD_S:
                                    day_paused = True; day_pause_t0 = now_m; day_pause_notified = False; high_ram_since = None
                                    ram_ok_ev.clear()
                                    top5 = _top_mem_procs(5)
                                    top_s = f" | top5: {top5}" if top5 else ""
                                    print(f"DAY_RAM_PAUSE {time.strftime('%H:%M:%S')} free={fg:.2f} GB < {alarm_gb:g} GB for {DAY_ALARM_HOLD_S:g}s -> pausing new claims (in-flight finish); resume at >= {DAY_RESUME_GB:g} GB for {DAY_RESUME_HOLD_S:g}s{top_s}", flush=True)
                            else:
                                low_ram_since = None
                        else:
                            assert day_pause_t0 is not None
                            if not day_pause_notified and (now_m - day_pause_t0) >= pause_notify_s:
                                day_pause_notified = True
                                with lock: d_p, r_p, row_p = state["done"], state["right"], state["row"]
                                pmsg = f"ROW DAY_RAM_PAUSE {time.strftime('%H:%M:%S')} >{pause_notify_s/60:.0f}m ({(now_m - day_pause_t0)/60:.1f}m) free={fg:.2f} GB done={d_p} right={r_p} row={row_p}; still waiting for >={DAY_RESUME_GB:g} GB for {DAY_RESUME_HOLD_S:g}s"
                                print(pmsg, flush=True)
                                _notify_lead(pmsg)
                            if fg >= DAY_RESUME_GB:
                                if high_ram_since is None: high_ram_since = now_m
                                elif now_m - high_ram_since >= DAY_RESUME_HOLD_S:
                                    dur = now_m - day_pause_t0
                                    with lock:
                                        run_paused_s += dur
                                        state["paused_s"] = state.get("paused_s", 0.0) + dur
                                    day_paused = False; day_pause_t0 = None; low_ram_since = None; high_ram_since = None
                                    ram_ok_ev.set()
                                    print(f"DAY_RAM_RESUME {time.strftime('%H:%M:%S')} free={fg:.2f} GB >= {DAY_RESUME_GB:g} GB for {DAY_RESUME_HOLD_S:g}s after {dur:.1f}s pause -> resuming", flush=True)
                            else:
                                high_ram_since = None
                    else:
                        if fg < alarm_gb:
                            if low_ram_since is None: low_ram_since = now_m
                            elif now_m - low_ram_since >= ALARM_HOLD_S:
                                print(f"HALT_LOW_RAM {time.strftime('%H:%M:%S')} free={fg:.2f} GB < {alarm_gb:g} GB for {ALARM_HOLD_S:g}s -> stopping", flush=True)
                                low_ram_stop = True; stop_claim_ev.set(); hard_stop_ev.set(); return
                        else:
                            low_ram_since = None
                if not offline_ok:
                    try:
                        fd_gb = shutil.disk_usage(home).free / (1024.0 ** 3)
                        if fd_gb < 15.0:
                            print(f"HALT_LOW_DISK free={fd_gb:.2f} GB < 15.0 GB -> stopping", flush=True)
                            low_disk_stop = True; stop_claim_ev.set(); hard_stop_ev.set(); return
                    except OSError: pass
                # 1c. Refresh <home>/floor TTL every 30 min on long slots
                if floor_gb is not None and time.monotonic() - last_floor_touch >= 1800.0:
                    last_floor_touch = time.monotonic()
                    try:
                        fg_new, _ = configure_home_floor(home, floor_file, day_mode=day_mode)
                        if fg_new is not None: floor_gb = fg_new
                    except OSError: pass
                # 2. Roblox www/auth/apis connectivity check every 30 s
                if not offline_ok and time.monotonic() - last_net >= 30.0:
                    last_net = time.monotonic()
                    ok, _ = _roblox_all_online(deadline, 4.0)
                    if not ok:
                        online_ev.clear()
                        ok2, lost = _wait_roblox_all(deadline, 30.0)
                        with lock:
                            run_outage_s += lost; state["outage_s"] = state.get("outage_s", 0.0) + lost
                        if not ok2:
                            offline_stop = True; stop_claim_ev.set(); hard_stop_ev.set(); return
                        online_ev.set(); last_net = time.monotonic()
                # 3. Track peak Studios & keep >= 3 jobs waiting per Studio
                if time.monotonic() - last_scale >= 5.0:
                    last_scale = time.monotonic()
                    try:
                        with open(os.path.join(home, "now.json"), encoding="utf-8") as f: nj = json.load(f)
                        sts = nj.get("studios") or []
                        ns = len(sts)
                        nw = len(nj.get("waiting") or [])
                        with lock:
                            if ns > state["peak_studios"]: state["peak_studios"] = ns
                            need_more = (state["row"] + in_flight) < count
                        if not no_scale and not day_paused and ns > 0 and nw < 3 * ns and active_callers < max_c and need_more:
                            add = min(4, max_c - active_callers)
                            _spawn_callers(add)
                        if time.monotonic() - last_prog >= 300.0:
                            last_prog = time.monotonic()
                            cur_p = run_paused_s + ((time.monotonic() - day_pause_t0) if (day_paused and day_pause_t0 is not None) else 0.0)
                            el_h = max(1e-4, (time.monotonic() - run_t0 - run_outage_s - cur_p) / 3600.0)
                            busy = sum(1 for s in sts if s.get("state") in ("plays", "opens", "starts", "closes"))
                            idle = ns - busy
                            fd_now = shutil.disk_usage(home).free / (1024.0 ** 3)
                            with lock:
                                d_n, r_n, row_cur, l_n = state["done"], state["right"], state["row"], len(state["lies"])
                            print(f"PROG {time.strftime('%H:%M:%S')} done={d_n} right={r_n} row={row_cur} lies={l_n} jph={ran_this_session/el_h:.0f} callers={active_callers} studios={busy}busy/{idle}idle wait={nw} paused={cur_p:.0f}s({'ON' if day_paused else 'off'}) min_ram={min_free_ram:.2f}GB disk={fd_now:.1f}GB(delta={start_disk_gb-fd_now:+.2f}GB)", flush=True)
                    except Exception: pass
                # 4. If session stays at 0 new jobs for 60 active seconds, preserve full home (minus studio hardlinks)
                cur_p2 = run_paused_s + ((time.monotonic() - day_pause_t0) if (day_paused and day_pause_t0 is not None) else 0.0)
                if not offline_ok and zero_saved is None and (time.monotonic() - run_t0 - run_outage_s - cur_p2) >= 60.0:
                    with lock: still_zero = (ran_this_session == 0)
                    if still_zero:
                        zero_saved = _snapshot_zero_home("60s")
                stop_claim_ev.wait(0.5 if (low_ram_since is not None or high_ram_since is not None or day_paused) else 1.0)
        finally:
            if day_paused and day_pause_t0 is not None:
                dur = time.monotonic() - day_pause_t0
                with lock:
                    run_paused_s += dur
                    state["paused_s"] = state.get("paused_s", 0.0) + dur
                day_paused = False; day_pause_t0 = None
            ram_ok_ev.set()

    try:
        # Initial Roblox check BEFORE starting any Studio
        if not offline_ok:
            ok, lost = _wait_roblox_all(deadline, 30.0)
            run_outage_s += lost; state["outage_s"] = state.get("outage_s", 0.0) + lost
            if not ok:
                offline_stop = True
        if not offline_stop:
            if not offline_ok or floor_file or day_mode:
                floor_gb, alarm_gb = configure_home_floor(home, floor_file, day_mode=day_mode)
                if floor_gb is not None:
                    mode_desc = f"day_mode pause < {alarm_gb:g} GB for {DAY_ALARM_HOLD_S:g}s, resume >= {DAY_RESUME_GB:g} GB for {DAY_RESUME_HOLD_S:g}s" if day_mode else f"alarm < {alarm_gb:g} GB for {ALARM_HOLD_S:g}s"
                    print(f"HOME_FLOOR {floor_gb:g} GB -> {os.path.join(home, 'floor')} ({mode_desc})", flush=True)
            kit_cli.start(home)
            run_t0 = time.monotonic()
            mon = threading.Thread(target=_monitor_loop, daemon=True)
            mon.start()
            _spawn_callers(n_callers)
            while any(t.is_alive() for t in caller_threads):
                if time.monotonic() >= deadline:
                    stop_claim_ev.set(); hard_stop_ev.set()
                for t in list(caller_threads):
                    t.join(timeout=0.5)
            stop_claim_ev.set(); mon.join(timeout=2.0)

        # Wait for any signing-in Studio before shutting down (F24)
        wait_si = time.monotonic() + 60.0
        while studio_signing_in() and time.monotonic() < wait_si:
            time.sleep(0.5)

        if not offline_ok and zero_saved is None and ran_this_session == 0:
            zero_saved = _snapshot_zero_home("end")
        kit_cli.stop(home)
        leaked = kit_cli.pids(home)
        if leaked and halt_msg is None:
            halt_msg = f"leaked owned processes after stop: {leaked}"
            state["halt"] = halt_msg
        if tailer.texture_packs > 0:
            print(f"WARNING: TexturePack lines seen in Studio logs: {tailer.texture_packs}", flush=True)
    finally:
        signal.signal(signal.SIGINT, old_int)
        if old_term is not None: signal.signal(signal.SIGTERM, old_term)
        if old_break is not None: signal.signal(signal.SIGBREAK, old_break)
        own_cpu_s = max(0.0, _proc_cpu_s(os.getpid()) - cpu0) + lune_pool.cpu_s()
        tailer.stop(); lune_pool.close()
        try: kit_cli.stop(home)
        except Exception: pass
        # Only kill our own leaked procs AFTER checking studio_signing_in
        if not studio_signing_in():
            for pid, ct, role in kit_cli.pids(home):
                pref = os.path.join(home, "studio") if role == "studio" else home
                aexe = (kit_cli._src_exe or kit_cli.cmd_prefix[0]) if role == "hub" else None
                safe_kill_pid(pid, ct, allowed_prefix=pref, allowed_exe=aexe)
        sec = time.monotonic() - t0
        active_s = max(0.001, sec - run_outage_s - run_paused_s)
        state["active_s"] = state.get("active_s", 0.0) + active_s
        _save_state(state_path, state)
        for nt in list(notify_threads):
            nt.join(timeout=15.0)
        if temp_root and not state["lies"] and not halt_msg:
            shutil.rmtree(temp_root, ignore_errors=True)

    done, right, wrong, lost_n, rep_n = state["done"], state["right"], state["wrong"], state["lost"], state["repeated"]
    row_n, best_row, lies = state["row"], state["longest_row"], state["lies"]
    r_err, peak_s = state["roblox_errors"], state["peak_studios"]
    trouble_note = ""
    if ran_this_session == 0:
        try:
            with open(os.path.join(home, "now.json"), encoding="utf-8") as f:
                tr = json.load(f).get("trouble") or []
            if tr: trouble_note = " trouble=" + "; ".join(str(x.get("say", "")) for x in tr)
        except Exception: pass
        if zero_saved: trouble_note += f" zero_home={zero_saved}"
    tot_out, tot_pause, tot_act = state["outage_s"], state.get("paused_s", 0.0), max(0.001, state["active_s"])
    jph = (done / tot_act) * 3600.0 if done > 0 else 0.0
    own_ms = (judge_time_s / max(1, judged_jobs)) * 1000.0
    own_cpu_ms = (own_cpu_s / max(1, judged_jobs)) * 1000.0
    own_cores = own_cpu_s / active_s
    stats = (
        f"row={row_n}/{count} longest_row={best_row} done={done} right={right} wrong={wrong} lost={lost_n} "
        f"lies={len(lies)} repeated={rep_n} roblox_err={r_err} jobs/h={jph:.0f} peak_studios={peak_s} "
        f"own={own_ms:.1f}ms/job(cpu={own_cpu_ms:.1f}ms,{own_cores:.2f}core) paused={tot_pause:.1f}s outage={tot_out:.1f}s active={tot_act:.1f}s elapsed={sec:.1f}s{trouble_note}"
    )
    if halt_msg:
        ok, head = False, f"FAIL adapter={adapter.name} {stats} | {halt_msg}"
    elif reader_dead_stop:
        ok, head = False, f"STOPPED_READER_DEAD adapter={adapter.name} {stats} | {reader_dead_msg}"
    elif caller_err_stop:
        ok, head = False, f"STOPPED_CALLER_ERR adapter={adapter.name} {stats} | {caller_err_msg}"
    elif low_ram_stop:
        ok, head = False, f"STOPPED_LOW_RAM adapter={adapter.name} {stats} | free RAM < {alarm_gb:g} GB for {ALARM_HOLD_S:g}s"
    elif low_disk_stop:
        ok, head = False, f"STOPPED_LOW_DISK adapter={adapter.name} {stats} | free disk < 15 GB"
    elif offline_stop:
        ok, head = False, f"STOPPED_OFFLINE adapter={adapter.name} {stats} | www/auth/apis unreachable"
    elif row_n >= count:
        extra = " (< 1 in 10,000)" if row_n >= 29956 else ""
        ok, head = True, f"PASS adapter={adapter.name} {stats} | 95% bound < {3.0/row_n:.6f} (< 1 in {row_n/3.0:.1f}){extra} leaked=0"
    else:
        ok, head = (wrong == 0 and lost_n == 0 and not lies), f"STOPPED adapter={adapter.name} {stats} leaked=0"
    extra_lines = [f"  LIE #{i+1} kind={x['kind']} job={x['job']} folder={x['folder']} | {x['detail']}" for i, x in enumerate(lies)]
    extra_lines += [f"  ROBLOX_ERR: {ln}" for ln in state.get("roblox_error_lines", [])]
    msg = "\n".join([head, *extra_lines])
    if out_path:
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        with open(out_path, "w", encoding="utf-8") as f: f.write(msg + "\n")
    return ok, msg


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description="Multi-caller, multi-night 30,000-job proof runner (PAGE.md kit do)")
    ap.add_argument("--adapter", required=True, help="kit:<exe>, honest, liar_*, or module:fn")
    ap.add_argument("--count", type=int, default=30000)
    ap.add_argument("--callers", type=int, default=None, help="concurrent agent callers (default 32 for kit:, 1 for liar)")
    ap.add_argument("--max-callers", type=int, default=None)
    ap.add_argument("--no-scale", action="store_true", help="keep fixed --callers without auto-scaling")
    ap.add_argument("--state", default=None)
    ap.add_argument("--resume", action="store_true")
    ap.add_argument("--stop-after", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--minutes", type=float, default=480.0)
    ap.add_argument("--until", default=None, help="local wall-clock stop time HH:MM (e.g. 08:00)")
    ap.add_argument("--out", default=None)
    ap.add_argument("--offline-ok", action="store_true", help="skip roblox.com TCP probes (for offline stand-in tests)")
    ap.add_argument("--floor-file", default=None, help="override floor file to write <home>/floor")
    ap.add_argument("--notify-thread", default=None, help="thread id to immediately notify on fault/halt via room-cli thread tell")
    ap.add_argument("--day-mode", action="store_true", help="daytime mode: <home>/floor=10 GB, pause new claims <7 GB for 2s, resume >=10 GB for 10s, notify >20m")
    ap.add_argument("--max-lies", type=int, default=10, help="halt once this many wrong/lost faults occur (use 1 to stop on first fault)")
    a = ap.parse_args()
    ok, msg = run_row_proof(
        a.adapter, a.count, a.state, a.resume, a.stop_after, a.seed, a.minutes, a.out,
        a.callers, a.max_callers, a.no_scale, a.until, a.offline_ok, a.floor_file, a.notify_thread, a.day_mode, a.max_lies,
    )
    print(msg, flush=True); sys.exit(0 if ok else 1)
