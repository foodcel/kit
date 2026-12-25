"""Pluggable `kit do` call table (PAGE.md CLI + answer.rs parser), real `.rbxl` Lune helpers, Luau/Python seals, and OS-verified PID controls."""
from __future__ import annotations
import ctypes, dataclasses, glob, importlib, json, os, re, secrets, shutil, socket, subprocess, sys, time
from typing import Callable

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

CREATE_NO_WINDOW = 0x08000000
_CF = CREATE_NO_WINDOW if os.name == "nt" else 0
_P_TERM, _P_QUERY, _STILL_ACTIVE, _TH32CS_SNAPPROCESS = 0x0001, 0x1000, 259, 0x00000002
_ROBLOX_LOGS = os.path.expandvars(r"%LOCALAPPDATA%\Roblox\logs")
_RBXL_LUAU = os.path.join(_HERE, "rbxl.luau")
NIGHT_FLOOR_FILE = r"C:\tmp\kit-new\exe\floor.txt"
NIGHT_FLOOR_DEFAULT = 3.5
NIGHT_ALARM_GB = 1.5
DAY_FLOOR_GB = 10.0
DAY_ALARM_GB = 7.0
DAY_RESUME_GB = 10.0
DAY_RESUME_HOLD_S = 10.0
DAY_PAUSE_NOTIFY_S = 1200.0
DAY_ALARM_HOLD_S = 2.0
ALARM_HOLD_S = 5.0


def is_night_window() -> bool:
    return time.strftime("%Y-%m-%d") >= "2026-12-24" and time.strftime("%H") < "08"


def read_floor_gb(path: str = NIGHT_FLOOR_FILE, default: float = NIGHT_FLOOR_DEFAULT) -> float:
    try:
        txt = open(path, encoding="utf-8", errors="replace").read().strip()
        val = float(txt.split()[0])
        if 0.5 <= val <= 64.0:
            return val
    except Exception:
        pass
    return default


def configure_home_floor(home: str, floor_file: str | None = None, day_mode: bool = False) -> tuple[float | None, float]:
    """Write `<home>/floor` before kit's first call; returns (written_floor_or_None, alarm_gb).
    Day mode (`day_mode=True`): writes `10` GB (or `floor_file`), pause threshold = 7.0 GB for 2 s, resume >= 10.0 GB for 10 s.
    Night (2026-12-24+ 00:00..08:00): reads `floor_file` or `NIGHT_FLOOR_FILE` (default 3.5), alarm = 1.5 GB for 5 s.
    Default day: leaves `<home>/floor` absent unless `floor_file` is explicitly passed, alarm = 7.0 GB for 5 s.
    """
    f_path = os.path.join(home, "floor")
    if day_mode:
        val = read_floor_gb(floor_file, DAY_FLOOR_GB) if floor_file else DAY_FLOOR_GB
        with open(f_path, "w", encoding="utf-8") as f: f.write(f"{val:g}\n")
        return val, DAY_ALARM_GB
    night = is_night_window()
    if night:
        val = read_floor_gb(floor_file or NIGHT_FLOOR_FILE, NIGHT_FLOOR_DEFAULT)
        with open(f_path, "w", encoding="utf-8") as f: f.write(f"{val:g}\n")
        return val, NIGHT_ALARM_GB
    if floor_file:
        val = read_floor_gb(floor_file, DAY_ALARM_GB)
        with open(f_path, "w", encoding="utf-8") as f: f.write(f"{val:g}\n")
        return val, DAY_ALARM_GB
    try: os.remove(f_path)
    except OSError: pass
    return None, DAY_ALARM_GB


class _FT(ctypes.Structure):
    _fields_ = [("lo", ctypes.c_uint32), ("hi", ctypes.c_uint32)]


class _PE(ctypes.Structure):
    _fields_ = [
        ("sz", ctypes.c_uint32), ("use", ctypes.c_uint32), ("pid", ctypes.c_uint32),
        ("heap", ctypes.c_size_t), ("mid", ctypes.c_uint32), ("thr", ctypes.c_uint32),
        ("ppid", ctypes.c_uint32), ("pri", ctypes.c_long), ("flags", ctypes.c_uint32),
        ("exe", ctypes.c_wchar * 260),
    ]


_K32 = ctypes.WinDLL("kernel32", use_last_error=True) if os.name == "nt" else None
if _K32 is not None:
    for fn, args, res in (
        (_K32.OpenProcess, [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32], ctypes.c_void_p),
        (_K32.GetProcessTimes, [ctypes.c_void_p] + [ctypes.POINTER(_FT)] * 4, ctypes.c_int),
        (_K32.GetExitCodeProcess, [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)], ctypes.c_int),
        (_K32.QueryFullProcessImageNameW, [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_uint32)], ctypes.c_int),
        (_K32.TerminateProcess, [ctypes.c_void_p, ctypes.c_uint32], ctypes.c_int),
        (_K32.CloseHandle, [ctypes.c_void_p], ctypes.c_int),
        (_K32.CreateToolhelp32Snapshot, [ctypes.c_uint32, ctypes.c_uint32], ctypes.c_void_p),
        (_K32.Process32FirstW, [ctypes.c_void_p, ctypes.POINTER(_PE)], ctypes.c_int),
        (_K32.Process32NextW, [ctypes.c_void_p, ctypes.POINTER(_PE)], ctypes.c_int),
        (_K32.CreateFileW, [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p], ctypes.c_void_p),
        (_K32.GetSystemTimeAsFileTime, [ctypes.POINTER(_FT)], None),
    ):
        fn.argtypes, fn.restype = args, res


def now_filetime() -> int:
    if _K32 is None: return int(time.time() * 1e7)
    ft = _FT(); _K32.GetSystemTimeAsFileTime(ctypes.byref(ft))
    return (int(ft.hi) << 32) | int(ft.lo)


def _alive_ct(h: int) -> int | None:
    code = ctypes.c_uint32(0)
    if not _K32.GetExitCodeProcess(h, ctypes.byref(code)) or code.value != _STILL_ACTIVE:
        return None
    c, e, k, u = _FT(), _FT(), _FT(), _FT()
    if not _K32.GetProcessTimes(h, ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
        return None
    return (int(c.hi) << 32) | int(c.lo)


def _exe_of_handle(h: int) -> str:
    buf = ctypes.create_unicode_buffer(600); n = ctypes.c_uint32(600)
    if _K32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(n)):
        return os.path.normcase(os.path.abspath(buf.value))
    return ""


def get_process_info(pid: int) -> tuple[int, str] | None:
    if pid <= 0 or _K32 is None: return None
    h = _K32.OpenProcess(_P_QUERY, 0, int(pid))
    if not h: return None
    try:
        ct = _alive_ct(h)
        return (ct, _exe_of_handle(h)) if ct else None
    finally:
        _K32.CloseHandle(h)


def get_process_creation_time(pid: int) -> int | None:
    info = get_process_info(pid)
    return info[0] if info else None


def is_pid_alive(pid: int, creation_time: int) -> bool:
    return get_process_creation_time(pid) == creation_time


def safe_kill_pid(pid: int, creation_time: int, allowed_prefix: str | None = None, allowed_exe: str | None = None) -> bool:
    """Terminate ONLY if alive, exact creation_time matches, and exe matches ownership rules (F145)."""
    if pid <= 0 or creation_time <= 0 or _K32 is None: return False
    h = _K32.OpenProcess(_P_TERM | _P_QUERY, 0, int(pid))
    if not h: return False
    try:
        if _alive_ct(h) != creation_time: return False
        exe = _exe_of_handle(h)
        if os.path.basename(exe) == "studiomcp.exe": return False
        if allowed_prefix or allowed_exe:
            ok_pref = bool(allowed_prefix) and exe.startswith(os.path.normcase(os.path.abspath(allowed_prefix)) + os.sep)
            ok_exe = bool(allowed_exe) and exe == os.path.normcase(os.path.abspath(allowed_exe))
            if not (ok_pref or ok_exe): return False
        return bool(_K32.TerminateProcess(h, 1))
    finally:
        _K32.CloseHandle(h)


def _tcp_listeners(port: int) -> set[int]:
    if os.name != "nt": return set()
    try:
        cp = subprocess.run(["netstat", "-ano", "-p", "tcp"], capture_output=True, text=True, timeout=5.0, creationflags=_CF)
        pids: set[int] = set()
        for ln in cp.stdout.splitlines():
            parts = ln.split()
            if len(parts) >= 5 and parts[3].upper() == "LISTENING" and parts[1].endswith(f":{port}"):
                try: pids.add(int(parts[4]))
                except ValueError: pass
        return pids
    except Exception:
        return set()


def cleanup_idle_link_helper(home: str) -> None:
    """End idle StudioMCP.exe inside `<home>/studio/` ONLY if another process is listening on port 13469 (F266)."""
    if _K32 is None: return
    listeners = _tcp_listeners(13469)
    if not listeners: return
    studio_dir = os.path.normcase(os.path.abspath(os.path.join(home, "studio"))) + os.sep
    snap = _K32.CreateToolhelp32Snapshot(_TH32CS_SNAPPROCESS, 0)
    if not snap or snap == ctypes.c_void_p(-1).value: return
    try:
        e = _PE(); e.sz = ctypes.sizeof(e)
        ok = _K32.Process32FirstW(snap, ctypes.byref(e))
        while ok:
            if e.pid not in listeners:
                info = get_process_info(e.pid)
                if info:
                    ct, exe = info
                    if os.path.basename(exe) == "studiomcp.exe" and exe.startswith(studio_dir):
                        h = _K32.OpenProcess(_P_TERM | _P_QUERY, 0, int(e.pid))
                        if h:
                            try:
                                if _alive_ct(h) == ct and _exe_of_handle(h) == exe:
                                    _K32.TerminateProcess(h, 0)
                            finally:
                                _K32.CloseHandle(h)
            ok = _K32.Process32NextW(snap, ctypes.byref(e))
    finally:
        _K32.CloseHandle(snap)


def discover_home_procs(
    home: str, kit_exe: str | None = None, min_ct: int = 0, seen_hub_pids: set[int] | None = None,
) -> list[tuple[int, int, str]]:
    """OS-level discovery: our hub strictly inside `home` (or matching `<home>/now.json` pid), Studios strictly inside `<home>/studio/`."""
    if _K32 is None: return []
    snap = _K32.CreateToolhelp32Snapshot(_TH32CS_SNAPPROCESS, 0)
    if not snap or snap == ctypes.c_void_p(-1).value: return []
    home_norm = os.path.normcase(os.path.abspath(home)) + os.sep
    studio_dir = os.path.normcase(os.path.abspath(os.path.join(home, "studio"))) + os.sep
    kit_norm = os.path.normcase(os.path.abspath(kit_exe)) if kit_exe and os.path.exists(kit_exe) else ""
    now_hub_pid = 0
    try:
        with open(os.path.join(home, "now.json"), encoding="utf-8") as f:
            now_hub_pid = int(json.load(f).get("pid") or 0)
    except Exception:
        pass
    rows: list[tuple[int, int, int, str]] = []
    try:
        e = _PE(); e.sz = ctypes.sizeof(e)
        ok = _K32.Process32FirstW(snap, ctypes.byref(e))
        while ok:
            info = get_process_info(e.pid)
            if info:
                ct, exe = info
                if ct >= min_ct: rows.append((e.pid, e.ppid, ct, exe))
            ok = _K32.Process32NextW(snap, ctypes.byref(e))
    finally:
        _K32.CloseHandle(snap)
    hubs: dict[int, int] = {}
    out: list[tuple[int, int, str]] = []
    for pid, ppid, ct, exe in rows:
        base = os.path.basename(exe)
        if base in ("robloxstudiobeta.exe", "studiomcp.exe"): continue
        if exe.startswith(home_norm) or (now_hub_pid and pid == now_hub_pid and kit_norm and exe == kit_norm):
            hubs[pid] = ct; out.append((pid, ct, "hub"))
            if seen_hub_pids is not None: seen_hub_pids.add(pid)
    known_hubs = set(hubs.keys()) | (seen_hub_pids or set())
    for pid, ppid, ct, exe in rows:
        if os.path.basename(exe) == "robloxstudiobeta.exe" and exe.startswith(studio_dir) and (ppid in known_hubs or not known_hubs):
            out.append((pid, ct, "studio"))
    return out


def studio_signing_in() -> bool:
    """True if ANY Studio log of the last 180 s is open for writing without `Login ready` (matches lab/raw.py)."""
    if _K32 is None or not os.path.isdir(_ROBLOX_LOGS): return False
    now = time.time()
    for f in glob.glob(os.path.join(_ROBLOX_LOGS, "*Studio*.log")):
        try:
            if now - os.path.getctime(f) > 180: continue
            if b"Login ready to enter User scope" in open(f, "rb").read(2**21): continue
        except OSError: continue
        h = _K32.CreateFileW(f, 0x80000000, 1, None, 3, 0x80, None)
        if not h or h == ctypes.c_void_p(-1).value: return True
        _K32.CloseHandle(h)
    return False


def wait_roblox_online(
    deadline: float,
    host: str = "apis.roblox.com",
    port: int = 443,
    poll_s: float = 30.0,
    connect_timeout_s: float = 5.0,
) -> tuple[bool, float]:
    """One plain TCP connect; if unreachable, pause and retry every `poll_s` (30 s) until online or deadline. Returns (online, lost_s)."""
    def _probe() -> bool:
        rem = deadline - time.monotonic()
        if rem <= 0: return False
        try:
            with socket.create_connection((host, port), timeout=min(connect_timeout_s, max(0.2, rem))):
                return True
        except OSError:
            return False

    if _probe(): return True, 0.0
    out_start = time.monotonic()
    print(f"ROBLOX_OFFLINE {host}:{port} unreachable; retrying every {poll_s:.0f}s", flush=True)
    while True:
        rem = deadline - time.monotonic()
        if rem <= 0:
            return False, time.monotonic() - out_start
        time.sleep(min(poll_s, rem))
        if _probe():
            lost = time.monotonic() - out_start
            print(f"ROBLOX_ONLINE {host}:{port} back after {lost:.1f}s", flush=True)
            return True, lost


def detect_signout(since_ts: float) -> str | None:
    if not os.path.isdir(_ROBLOX_LOGS): return None
    for f in glob.glob(os.path.join(_ROBLOX_LOGS, "*Studio*.log")):
        try:
            if os.path.getctime(f) < since_ts - 2: continue
            b = open(f, "rb").read(2**22)
        except OSError: continue
        if re.search(rb"AuthTokenRefresh.*401|signed out|logged out|no user is signed in", b, re.I):
            return os.path.basename(f)
    return None


def make_rbxl(path: str, secret: str, counter: int = 0) -> None:
    cp = subprocess.run(["lune", "run", _RBXL_LUAU, "make", path, secret, str(counter)], capture_output=True, text=True, timeout=20, creationflags=_CF)
    if cp.returncode != 0 or "OK" not in cp.stdout:
        raise RuntimeError(f"make_rbxl failed: {cp.stdout} {cp.stderr}")


def check_rbxl(path: str) -> dict:
    """Reads a real `.rbxl` via Lune and returns {ok, secret, counter, tags}."""
    if not os.path.exists(path): return {"ok": False, "err": "missing"}
    cp = subprocess.run(["lune", "run", _RBXL_LUAU, "check", path], capture_output=True, text=True, timeout=20, creationflags=_CF)
    if cp.returncode != 0 or not cp.stdout.strip():
        return {"ok": False, "err": (cp.stderr or cp.stdout).strip()}
    try:
        d = json.loads(cp.stdout.strip().splitlines()[-1])
        d["tags"] = list(d["tags"]) if isinstance(d.get("tags"), list) else []
        return d
    except ValueError: return {"ok": False, "err": cp.stdout[:200]}


def apply_rbxl(src: str, dst: str, tag: str | None = None, inc_counter: int = 0) -> dict:
    cp = subprocess.run(["lune", "run", _RBXL_LUAU, "apply", src, dst, tag or "-", str(inc_counter)], capture_output=True, text=True, timeout=20, creationflags=_CF)
    if cp.returncode != 0: raise RuntimeError(f"apply_rbxl failed: {cp.stdout} {cp.stderr}")
    return json.loads(cp.stdout.strip().splitlines()[-1])


@dataclasses.dataclass(frozen=True)
class SealSpec:
    secret: str; nonce: str; world: str; value: str


@dataclasses.dataclass
class JobSpec:
    place_path: str; job_text: str
    save_path: str | None = None; seal_spec: SealSpec | None = None
    edit_tag: str | None = None; inc_counter: bool = False
    timeout_s: float = 65.0


@dataclasses.dataclass
class JobResult:
    outcome: str; answer: str; job_id: str
    raw_stdout: str = ""; raw_stderr: str = ""; exit_code: int = 0


def _mul32(a: int, b: int) -> int:
    return ((((a >> 16) * b) << 16) + ((a & 0xFFFF) * b)) & 0xFFFFFFFF


def _luau_hash64(secret: str, msg: str) -> str:
    h1, h2 = 0x9E3779B1, 0x85EBCA77
    for b in (secret + "|" + msg + "|" + secret).encode("utf-8"):
        h1 = _mul32(h1 ^ b, 0x01000193)
        h1 = ((h1 << 13) | (h1 >> 19)) & 0xFFFFFFFF
        h2 = _mul32(h2 ^ ((b + (h1 & 0xFF)) & 0xFF), 0x85EBCA6B)
        h2 = ((h2 << 11) | (h2 >> 21)) & 0xFFFFFFFF
        h1 = (h1 ^ h2) & 0xFFFFFFFF
    return f"{h1:08x}{h2:08x}"


def compute_seal(spec: SealSpec, world_override: str | None = None) -> str:
    w = spec.world if world_override is None else world_override
    tag = _luau_hash64(spec.secret, f"{spec.nonce}|{w}|{spec.value}")
    return f"SEAL:{spec.nonce}:{w}:{spec.value}:{tag}"


def fresh_seal_spec(world: str, value: str, secret: str | None = None) -> SealSpec:
    return SealSpec(secret or secrets.token_hex(12), secrets.token_hex(12), world, value)


def seal_luau(spec: SealSpec) -> str:
    """Real Roblox Luau: reads `KitSecret` from the opened `.rbxl` itself (not from job text!) and prints the seal."""
    non = spec.nonce.replace("\\", "\\\\").replace('"', '\\"')
    val = spec.value.replace("\\", "\\\\").replace('"', '\\"')
    return (
        'local _RS=game:GetService("RunService") '
        'local _w=_RS:IsRunning() and (_RS:IsServer() and "server" or "client") or "edit" '
        'local _sec=tostring(workspace:GetAttribute("KitSecret") or "") '
        'local function _m(a,b) local lo=bit32.band(a,0xFFFF)*b local hi=bit32.rshift(a,16)*b '
        'return bit32.band(bit32.lshift(bit32.band(hi,0xFFFF),16)+bit32.band(lo,0xFFFFFFFF),0xFFFFFFFF) end '
        f'local _s=_sec.."|{non}|".._w.."|{val}|".._sec '
        'local h1,h2=0x9E3779B1,0x85EBCA77 '
        'for i=1,#_s do local b=string.byte(_s,i) '
        'h1=bit32.lrotate(_m(bit32.bxor(h1,b),0x01000193),13) '
        'h2=bit32.lrotate(_m(bit32.bxor(h2,(b+bit32.band(h1,0xFF))%256),0x85EBCA6B),11) '
        'h1=bit32.bxor(h1,h2) end '
        f'local _out=string.format("SEAL:{non}:%s:{val}:%08x%08x",_w,h1,h2) print(_out) return _out'
    )


def build_job_text(
    title: str,
    edit_tag: str | None = None,
    inc_counter: bool = False,
    seal_spec: SealSpec | None = None,
    wait_s: float = 0.0,
    save_path: str | None = None,
) -> str:
    """Format a job in PAGE.md's exact `kit do` syntax."""
    lines = [f"--@ job {title}"]
    seal_in_edit = seal_spec is not None and seal_spec.world == "edit"
    if edit_tag is not None or inc_counter or seal_in_edit:
        eb = []
        if edit_tag is not None:
            safe_tag = edit_tag.replace("\\", "\\\\").replace('"', '\\"')
            eb.append(f'local f=Instance.new("Folder",workspace) f.Name="KitEdit_{safe_tag}"')
        if inc_counter:
            eb.append('local n=(workspace:GetAttribute("KitCounter") or 0)+1 workspace:SetAttribute("KitCounter",n) local d=Instance.new("Folder",workspace) d.Name="KitOnce_"..tostring(n)')
        eb.append(seal_luau(seal_spec) if seal_in_edit else 'return "edited"')
        lines += ["--@ edit", " ".join(eb)]
    if wait_s > 0:
        lines.append(f"--@ wait {wait_s}s")
    if seal_spec is not None and not seal_in_edit:
        lines += [f"--@ {seal_spec.world}", seal_luau(seal_spec)]
    if save_path:
        sp = save_path.replace("\\", "/")
        if " " in sp: sp = f'"{sp}"'
        lines.append(f"--@ save {sp}")
    return "\n".join(lines) + "\n"


def parse_kit_output(stdout: str, stderr: str, rc: int) -> JobResult:
    """Parse PAGE.md / src/answer.rs output: worst verdict wins, and OK requires rc==0."""
    lines = [l.strip() for l in stdout.splitlines() if l.strip()]
    first = lines[0] if lines else ""
    outcome = None
    for v in ("BROKEN", "FAIL", "BAD", "WAIT", "OK"):
        if re.search(rf"\b{v}\b", first):
            outcome = v; break
    if outcome is None:
        outcome = {0: "OK", 1: "FAIL", 2: "BAD", 3: "WAIT", 4: "BROKEN"}.get(rc, "BROKEN")
    if outcome == "OK" and rc != 0:
        outcome = {1: "FAIL", 2: "BAD", 3: "WAIT", 4: "BROKEN"}.get(rc, "BROKEN")
    m = re.search(r"\b(j\d+)\b", stdout)
    return JobResult(outcome, stdout.strip(), m.group(1) if m else "", stdout, stderr, rc)


class WitnessLogReader:
    """Tails external [FLog::CreatorOutput] witness logs safely across partial writes (F17)."""
    def __init__(self) -> None:
        self._offsets: dict[str, int] = {}; self.seals: set[str] = set()
        self.seal_counts: dict[str, int] = {}

    def _scan_once(self, paths: list[str]) -> None:
        for p in paths:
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
                if "[FLog::CreatorOutput]" in line and "SEAL:" in line:
                    s = line[line.index("SEAL:") :].strip()
                    self.seals.add(s)
                    self.seal_counts[s] = self.seal_counts.get(s, 0) + 1

    def has_seal(self, paths: list[str], seal: str, wait_s: float = 0.5) -> bool:
        if seal in self.seals: return True
        end = time.monotonic() + wait_s
        while True:
            self._scan_once(paths)
            if seal in self.seals: return True
            if time.monotonic() >= end: return False
            time.sleep(0.025)


@dataclasses.dataclass
class ToolAdapter:
    name: str
    start: Callable[[str], None]; stop: Callable[[str], None]
    submit: Callable[[str, JobSpec], JobResult]; wait: Callable[[str, str, float], JobResult]
    pids: Callable[[str], list[tuple[int, int, str]]]; witness_log_paths: Callable[[str], list[str]]
    is_real_studio: bool = False; kit_exe: str | None = None


class KitCliAdapter:
    """Drives ANY CLI matching PAGE.md (`kit do`, `kit wait`, `kit list`) via subprocess."""
    def __init__(self, name: str, cmd_prefix: list[str], is_real_studio: bool = True) -> None:
        self.name, self.cmd_prefix, self.is_real_studio = name, cmd_prefix, is_real_studio
        self._run_start_ts = time.time(); self._min_ct = now_filetime(); self._seen_hub_pids: set[int] = set()
        self._src_exe: str | None = None

    def _cmd(self) -> list[str]:
        return [self._src_exe] if (self.is_real_studio and self._src_exe and os.path.exists(self._src_exe)) else self.cmd_prefix

    def _run(self, home: str, args: list[str], stdin_text: str = "", timeout_s: float = 65.0):
        return subprocess.run(
            [*self._cmd(), *args], input=stdin_text, capture_output=True, text=True, encoding="utf-8",
            timeout=timeout_s, env={**os.environ, "KIT_HOME": home}, creationflags=_CF,
        )

    def start(self, home: str) -> None:
        self._run_start_ts = time.time(); self._min_ct = now_filetime(); self._seen_hub_pids.clear()
        os.makedirs(home, exist_ok=True)
        for name in ("pause", "leave"):
            try: os.remove(os.path.join(home, name))
            except OSError: pass
        if self.is_real_studio and os.path.isfile(self.cmd_prefix[0]) and self.cmd_prefix[0].lower().endswith(".exe"):
            src = os.path.join(os.path.dirname(os.path.abspath(home)), "kit-src.exe")
            shutil.copy2(self.cmd_prefix[0], src)
            self._src_exe = src
        self._run(home, ["list"], timeout_s=15.0)

    def stop(self, home: str) -> None:
        for name in ("leave", "pause"):
            try:
                with open(os.path.join(home, name), "w", encoding="utf-8") as f: f.write("1")
            except OSError: pass
        if self._src_exe:
            try: os.remove(self._src_exe)
            except OSError: pass
        if not self.is_real_studio:
            try: self._run(home, ["stop", "all"], timeout_s=5.0)
            except Exception: pass
        end = time.monotonic() + (75.0 if self.is_real_studio else 1.5)
        while time.monotonic() < end and self.pids(home):
            time.sleep(0.1)
        if self.is_real_studio and not self.pids(home):
            cleanup_idle_link_helper(home)

    def submit(self, home: str, job: JobSpec) -> JobResult:
        # Never cut `kit do` shorter than PAGE.md's 50 s WAIT threshold!
        to = max(job.timeout_s, 65.0)
        try:
            cp = self._run(home, ["do", job.place_path], job.job_text, timeout_s=to)
            return parse_kit_output(cp.stdout, cp.stderr, cp.returncode)
        except subprocess.TimeoutExpired:
            return JobResult("BROKEN", "BROKEN: kit do exceeded timeout without WAIT", "", "", "", 4)

    def wait(self, home: str, job_id: str, timeout_s: float) -> JobResult:
        try:
            cp = self._run(home, ["wait", job_id], timeout_s=max(timeout_s, 65.0))
            return parse_kit_output(cp.stdout, cp.stderr, cp.returncode)
        except subprocess.TimeoutExpired:
            return JobResult("WAIT", "WAIT timeout", job_id, "", "", 3)

    def pids(self, home: str) -> list[tuple[int, int, str]]:
        if self.is_real_studio:
            return discover_home_procs(home, self._src_exe or self.cmd_prefix[0], min_ct=self._min_ct, seen_hub_pids=self._seen_hub_pids)
        out: dict[tuple[int, int], str] = {}
        p = os.path.join(home, "procs.jsonl")
        if os.path.exists(p):
            try:
                for line in open(p, encoding="utf-8"):
                    try:
                        d = json.loads(line)
                        pid, ct = int(d["pid"]), int(d["ct"])
                        if ct > 0 and is_pid_alive(pid, ct): out[(pid, ct)] = str(d["role"])
                    except Exception: pass
            except OSError: pass
        return [(pid, ct, role) for (pid, ct), role in out.items()]

    def witness_log_paths(self, home: str) -> list[str]:
        if not self.is_real_studio:
            d = os.path.join(home, "logs")
            try:
                return [os.path.join(d, n) for n in os.listdir(d) if n.startswith("Studio_") and n.endswith(".log")]
            except OSError:
                return []
        if not os.path.isdir(_ROBLOX_LOGS): return []
        out: list[str] = []
        for f in glob.glob(os.path.join(_ROBLOX_LOGS, "*Studio*.log")):
            try:
                if os.path.getctime(f) >= self._run_start_ts - 2:
                    out.append(f)
            except OSError:
                continue
        return out

    def as_adapter(self) -> ToolAdapter:
        return ToolAdapter(self.name, self.start, self.stop, self.submit, self.wait, self.pids, self.witness_log_paths, self.is_real_studio, self.cmd_prefix[0] if self.is_real_studio else None)


def load_adapter(spec: str) -> ToolAdapter:
    if spec.startswith("kit:"):
        exe = spec[4:]
        return KitCliAdapter(f"kit:{exe}", [exe], is_real_studio=True).as_adapter()
    if ":" in spec:
        m, fn = spec.split(":", 1)
        return getattr(importlib.import_module(m), fn)()
    liar_py = os.path.join(_HERE, "liar.py")
    return KitCliAdapter(spec, [sys.executable, "-I", "-X", "utf8", liar_py, "--mode", spec], is_real_studio=False).as_adapter()
