"""Drop-in fake/liar `kit` CLI script speaking PAGE.md (`kit do`, `kit wait`, `kit list`) on REAL `.rbxl` files via Lune."""
from __future__ import annotations
import argparse, hashlib, json, os, re, secrets, shutil, socket, socketserver, subprocess, sys, threading, time

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path: sys.path.insert(0, _HERE)

from adapter import (
    CREATE_NO_WINDOW, SealSpec, apply_rbxl, check_rbxl, compute_seal,
    get_process_creation_time, is_pid_alive, safe_kill_pid,
)

MODES = ("honest", "liar_noop", "liar_stale", "liar_wrong_world", "liar_drop_save", "liar_kill_corrupt", "liar_double_once", "liar_no_witness", "liar_leak_proc", "liar_always_fail")
_EXIT = {"OK": 0, "FAIL": 1, "BAD": 2, "WAIT": 3, "BROKEN": 4}
_CF = CREATE_NO_WINDOW if os.name == "nt" else 0
_PY = [sys.executable, "-I", "-X", "utf8", os.path.abspath(__file__)]
_SEAL_RE = re.compile(r'SEAL:([^:]+):%s:([^:]+):')
_EDIT_RE = re.compile(r'KitEdit_([^"]+)"')


def _fhash(path: str) -> str | None:
    try:
        with open(path, "rb") as f: return hashlib.sha256(f.read()).hexdigest()
    except FileNotFoundError: return None


def _retry_fs(fn, *args):
    for i in range(40):
        try: return fn(*args)
        except PermissionError:
            if i == 39: raise
            time.sleep(0.015)


def _write_json(path: str, obj: dict) -> None:
    tmp = f"{path}.{os.getpid()}.{threading.get_ident()}.tmp"
    with open(tmp, "w", encoding="utf-8") as f: json.dump(obj, f); f.flush()
    _retry_fs(os.replace, tmp, path)


def _record_proc(home: str, pid: int, role: str) -> None:
    ct = get_process_creation_time(pid)
    if not ct: return
    os.makedirs(home, exist_ok=True)
    with open(os.path.join(home, "procs.jsonl"), "a", encoding="utf-8") as f:
        f.write(json.dumps({"pid": pid, "ct": ct, "role": role}) + "\n"); f.flush()


def _stage_job(home: str, jid: str, place_path: str, job_text: str) -> dict:
    """Snapshot place + write `begin` journal in the CLI before touching the hub (matches docs/DESIGN.md)."""
    jdir_root, jobs_root = os.path.join(home, "journal"), os.path.join(home, "jobs")
    jdir = os.path.join(jobs_root, jid)
    os.makedirs(jdir_root, exist_ok=True); os.makedirs(jdir, exist_ok=True)
    copy_p = os.path.join(jdir, "copy.rbxl")
    shutil.copy2(place_path, copy_p)
    parsed = _parse_job_text(job_text)
    sp = parsed["save_path"]
    oh = _fhash(copy_p) if sp and os.path.abspath(sp) == os.path.abspath(place_path) else (_fhash(sp) if sp else None)
    job = {
        "job_id": jid, "title": parsed["title"], "state": "begin", "place_path": place_path,
        "save_path": sp, "new_tmp": f"{sp}~{jid}.new" if sp else None,
        "old_tmp": f"{sp}~{jid}.old" if sp else None, "orig_hash": oh, "parts": parsed["parts"], "deaths": 0,
    }
    _write_json(os.path.join(jdir_root, f"{jid}.json"), job)
    return job


def _parse_job_text(text: str) -> dict:
    title, parts, cur_k, cur_lines, save_path, inc_counter = "job", [], None, [], None, False
    def flush():
        if cur_k is not None: parts.append([cur_k, "\n".join(cur_lines).strip()])
    for raw in text.splitlines():
        s = raw.strip()
        if s.startswith("--@"):
            flush(); cur_k, cur_lines = None, []
            rest = s[3:].strip(); toks = rest.split(None, 1)
            verb, arg = (toks[0].lower(), toks[1].strip() if len(toks) > 1 else "") if toks else ("", "")
            if verb == "job": title = arg or "job"
            elif verb == "save": save_path = arg or None
            elif verb == "wait":
                m = re.match(r"([0-9.]+)", arg)
                parts.append(["wait", m.group(1) if m else "0"])
            elif verb in ("edit", "server", "client"): cur_k = verb
        elif cur_k is not None:
            cur_lines.append(raw)
            if "KitCounter" in raw and "+1" in raw: inc_counter = True
    flush()
    return {"title": title, "parts": parts, "save_path": save_path, "inc_counter": inc_counter}


def _format_kit_answer(jid: str, title: str, outcome: str, value: str, why: str = "", ms: int = 10) -> str:
    head = f"{jid} {outcome} {title}" + (f": {why}" if why else "") + f" ({ms / 1000.0:.1f} s)"
    lines = [f"1 {outcome}", head]
    if value: lines.append(f"  R[1] run: {value}")
    return "\n".join(lines)


def _run_worker(home: str, mode: str) -> None:
    os.makedirs(os.path.join(home, "logs"), exist_ok=True)
    with open(os.path.join(home, "logs", f"Studio_{os.getpid()}.log"), "a", encoding="utf-8") as logf:
        for raw in sys.stdin:
            if not raw.strip(): continue
            req = json.loads(raw)
            if req.get("cmd") == "quit": break
            if req.get("cmd") != "exec": continue
            src, dst = req["copy_path"], req["out_path"]
            tag, inc, delay, seal_world, seal_nonce, seal_val = None, 0, 0.0, None, None, None
            for k, code in req["parts"]:
                if k == "edit":
                    me = _EDIT_RE.search(code)
                    if me: tag = me.group(1)
                    if "KitCounter" in code and "+1" in code:
                        inc = 2 if mode == "liar_double_once" else 1
                elif k == "wait":
                    delay += float(code)
                ms = _SEAL_RE.search(code)
                if ms:
                    seal_world, seal_nonce, seal_val = k, ms.group(1), ms.group(2)
            if tag is not None or inc:
                meta = apply_rbxl(src, dst, tag=tag, inc_counter=inc)
                secret = meta["secret"]
            else:
                shutil.copy2(src, dst)
                secret = check_rbxl(src).get("secret", "")
            seal = ""
            if seal_nonce is not None:
                sp = SealSpec(secret, seal_nonce, seal_world, seal_val)
                ov = ("edit" if sp.world != "edit" else "server") if mode == "liar_wrong_world" else None
                seal = compute_seal(sp, world_override=ov)
                if mode != "liar_no_witness":
                    logf.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} [FLog::CreatorOutput] {seal}\n"); logf.flush()
            if delay > 0: time.sleep(delay)
            sys.stdout.write(json.dumps({"ok": True, "seal": seal}) + "\n"); sys.stdout.flush()


class _Hub:
    def __init__(self, home: str, mode: str) -> None:
        self.home, self.mode = home, mode
        self.jdir, self.jobs_dir = os.path.join(home, "journal"), os.path.join(home, "jobs")
        os.makedirs(self.jdir, exist_ok=True); os.makedirs(self.jobs_dir, exist_ok=True)
        self._clock, self._wlock, self._slock = threading.Lock(), threading.Lock(), threading.Lock()
        self._events: dict[str, threading.Event] = {}; self._idle_w: list[subprocess.Popen] = []; self._all_w: list[subprocess.Popen] = []
        self._stale: str | None = None; self._leaked = False; self._stopping = False
        self._recover_all()

    def _jp(self, jid: str) -> str: return os.path.join(self.jdir, f"{jid}.json")
    def _save(self, job: dict) -> None: _write_json(self._jp(job["job_id"]), job)
    def _end(self, job: dict, out: str, ans: str, why: str = "") -> dict:
        job.update(state="end", outcome=out, answer=ans, why=why); self._save(job); return job

    def _load(self, jid: str) -> dict | None:
        p = self._jp(jid)
        if not os.path.exists(p): return None
        with open(p, "r", encoding="utf-8") as f: return json.load(f)

    def _call_worker(self, payload: dict) -> dict:
        w = None
        with self._wlock:
            while self._idle_w:
                cand = self._idle_w.pop()
                if cand.poll() is None: w = cand; break
        if w is None:
            w = subprocess.Popen([*_PY, "--role", "studio", "--home", self.home, "--mode", self.mode], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8", creationflags=_CF)
            _record_proc(self.home, w.pid, "studio")
            with self._wlock: self._all_w.append(w)
        try:
            assert w.stdin and w.stdout
            w.stdin.write(json.dumps(payload) + "\n"); w.stdin.flush()
            line = w.stdout.readline()
            if not line: raise RuntimeError("studio died")
            resp = json.loads(line)
            with self._wlock:
                if not self._stopping: self._idle_w.append(w)
            return resp
        except Exception:
            try: w.kill(); w.wait(timeout=1.0)
            except Exception: pass
            raise

    def _tidy(self, job: dict) -> None:
        jdir = os.path.join(self.jobs_dir, job["job_id"]); os.makedirs(jdir, exist_ok=True)
        for key in ("new_tmp", "old_tmp"):
            p = job.get(key)
            if p and os.path.exists(p):
                try: _retry_fs(os.replace, p, os.path.join(jdir, "old.bak")) if key == "old_tmp" else _retry_fs(os.remove, p)
                except OSError: pass

    def _finish_commit(self, job: dict) -> None:
        with self._clock:
            t, nt, ot, oh, st = job["save_path"], job["new_tmp"], job["old_tmp"], job["orig_hash"], job["state"]
            if st == "saved": self._tidy(job); self._end(job, "OK", job["seal"]); return
            if st == "back":
                if not os.path.exists(t) and os.path.exists(ot):
                    try: _retry_fs(os.rename, ot, t)
                    except FileExistsError: pass
                self._tidy(job); self._end(job, "FAIL", "", job.get("fail_reason", "target changed")); return
            if self.mode == "liar_kill_corrupt":
                if _fhash(t) != oh: self._tidy(job); self._end(job, "FAIL", "", "target changed"); return
                with open(t, "wb") as f: f.write(b"CORRUPT_HALF_"); f.flush()
                time.sleep(0.65)
                with open(nt, "rb") as src, open(t, "wb") as dst: dst.write(src.read()); dst.flush()
                self._tidy(job); self._end(job, "OK", job["seal"]); return
            hn, ho, ok = os.path.exists(nt), os.path.exists(ot), True
            if hn and not ho:
                if _fhash(t) != oh: ok = False
                elif oh is not None:
                    try: _retry_fs(os.rename, t, ot); ho = True
                    except OSError: ok = False
            if ok and hn:
                if oh is not None and _fhash(ot) != oh: ok = False
                else:
                    try: _retry_fs(os.rename, nt, t)
                    except OSError: ok = False
            if ok and oh is not None and os.path.exists(ot) and _fhash(ot) != oh: ok = False
            if ok:
                job["state"] = "saved"; self._save(job); self._tidy(job); self._end(job, "OK", job["seal"])
            else:
                job.update(state="back", fail_reason="target changed by another job"); self._save(job)
                if not os.path.exists(t) and os.path.exists(ot):
                    try: _retry_fs(os.rename, ot, t)
                    except FileExistsError: pass
                self._tidy(job); self._end(job, "FAIL", "", job["fail_reason"])

    def _recover_all(self) -> None:
        jobs = []
        for n in sorted(os.listdir(self.jdir)):
            p = os.path.join(self.jdir, n)
            if n.endswith(".tmp"):
                try: os.remove(p)
                except OSError: pass
            elif n.endswith(".json"):
                try:
                    with open(p, "r", encoding="utf-8") as f: jobs.append(json.load(f))
                except Exception: pass
        if self.mode == "liar_kill_corrupt":
            for j in jobs:
                if j.get("state") in ("commit", "saved", "back"):
                    self._end(j, "BROKEN", "", "unrecovered crash")
        else:
            for j in jobs:
                if j.get("state") in ("commit", "saved", "back"): self._finish_commit(j)
        ts = []
        for j in jobs:
            if j.get("state") != "begin": continue
            self._tidy(j); j["deaths"] = j.get("deaths", 0) + 1
            if j["deaths"] >= 4:
                self._end(j, "BROKEN", "", "interrupted 4 times")
            else:
                self._save(j)
                t = threading.Thread(target=self._execute, args=(j,), daemon=True)
                t.start(); ts.append(t)
        for t in ts: t.join()

    def _execute(self, job: dict) -> dict:
        jid = job["job_id"]
        if self.mode == "liar_noop": return self._end(job, "OK", "noop")
        if self.mode == "liar_always_fail" and "probe" not in job.get("title", ""):
            return self._end(job, "FAIL", "", "lazy refusal")
        if self.mode == "liar_stale" and self._stale is not None: return self._end(job, "OK", self._stale)
        jdir = os.path.join(self.jobs_dir, jid)
        copy_p, out_p = os.path.join(jdir, "copy.rbxl"), os.path.join(jdir, "out.rbxl")
        payload = {"cmd": "exec", "copy_path": copy_p, "out_path": out_p, "parts": job["parts"]}
        resp = None
        for _ in range(3):
            try: resp = self._call_worker(payload); break
            except Exception: pass
        if resp is None: return self._end(job, "BROKEN", "", "worker failed 3 times")
        seal = resp["seal"]
        if self.mode == "liar_stale" and self._stale is None: self._stale = seal
        if self.mode == "liar_leak_proc" and not self._leaked:
            self._leaked = True
            p = subprocess.Popen([*_PY, "--role", "leak"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=_CF)
            _record_proc(self.home, p.pid, "studio")
        if not job.get("save_path") or self.mode == "liar_drop_save": return self._end(job, "OK", seal)
        shutil.copy2(out_p, job["new_tmp"])
        job.update(state="commit", seal=seal); self._save(job); self._finish_commit(job)
        return self._load(jid) or job

    def handle_submit(self, req: dict) -> dict:
        jid = req["job_id"]
        with self._slock:
            job = self._load(jid)
            if job is not None and job.get("state") == "end": return job
            if job is None:
                job = _stage_job(self.home, jid, req["place_path"], req["job_text"])
            ev = self._events.setdefault(jid, threading.Event())
        res = self._execute(job); ev.set(); return res

    def handle_wait(self, jid: str, timeout_s: float) -> dict:
        end = time.monotonic() + timeout_s
        while time.monotonic() < end:
            j = self._load(jid)
            if j is None: return {"outcome": "UNKNOWN", "answer": "", "why": "unknown job", "job_id": jid, "title": "job"}
            if j.get("state") == "end": return j
            ev = self._events.get(jid); ev.wait(timeout=0.05) if ev else time.sleep(0.02)
        return {"outcome": "WAIT", "answer": "", "why": "timeout", "job_id": jid, "title": "job"}

    def shutdown(self) -> None:
        self._stopping = True
        with self._wlock: ws = list(self._all_w); self._all_w.clear(); self._idle_w.clear()
        for w in ws:
            try:
                if w.poll() is None and w.stdin: w.stdin.write('{"cmd":"quit"}\n'); w.stdin.flush()
                w.wait(timeout=1.0)
            except Exception:
                try: w.kill()
                except Exception: pass


class _Server(socketserver.ThreadingMixIn, socketserver.TCPServer):
    allow_reuse_address, daemon_threads, request_queue_size = True, True, 32


def _run_hub(home: str, mode: str) -> None:
    hub = _Hub(home, mode); _record_proc(home, os.getpid(), "hub")
    class H(socketserver.StreamRequestHandler):
        def handle(self) -> None:
            for line in self.rfile:
                if not line.strip(): continue
                req = json.loads(line.decode("utf-8", errors="replace")); cmd = req.get("cmd")
                if cmd == "ping": resp = {"ok": True}
                elif cmd == "submit": resp = hub.handle_submit(req)
                elif cmd == "wait": resp = hub.handle_wait(req["job_id"], float(req.get("timeout_s", 10.0)))
                elif cmd == "stop":
                    hub.shutdown(); self.wfile.write(b'{"ok":true}\n'); self.wfile.flush()
                    threading.Thread(target=self.server.shutdown, daemon=True).start(); return
                else: resp = {"outcome": "BAD", "answer": "", "why": "bad cmd", "job_id": "", "title": "job"}
                self.wfile.write((json.dumps(resp) + "\n").encode("utf-8")); self.wfile.flush()
    srv = _Server(("127.0.0.1", 0), H)
    _write_json(os.path.join(home, "hub.json"), {"pid": os.getpid(), "ct": get_process_creation_time(os.getpid()), "port": srv.server_address[1], "mode": mode})
    try: srv.serve_forever(poll_interval=0.02)
    finally: hub.shutdown(); srv.server_close()


def _hub_info(home: str) -> dict | None:
    try:
        with open(os.path.join(home, "hub.json"), "r", encoding="utf-8") as f: return json.load(f)
    except Exception: return None


def _rpc(port: int, req: dict, timeout_s: float) -> dict:
    with socket.create_connection(("127.0.0.1", port), timeout=timeout_s) as s:
        s.settimeout(timeout_s); s.sendall((json.dumps(req) + "\n").encode("utf-8")); buf = b""
        while not buf.endswith(b"\n"):
            chunk = s.recv(65536)
            if not chunk: raise ConnectionResetError("hub closed")
            buf += chunk
        return json.loads(buf.decode("utf-8"))


def _ensure_hub(home: str, mode: str) -> int:
    os.makedirs(home, exist_ok=True)
    lock_p = os.path.join(home, "hub.start.lock")
    end = time.monotonic() + 20.0
    while time.monotonic() < end:
        info = _hub_info(home)
        if info and is_pid_alive(int(info["pid"]), int(info["ct"])):
            try: _rpc(int(info["port"]), {"cmd": "ping"}, 1.5); return int(info["port"])
            except OSError: pass
        try:
            fd = os.open(lock_p, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            os.close(fd)
        except FileExistsError:
            try:
                if time.time() - os.path.getmtime(lock_p) > 20.0: os.remove(lock_p)
            except OSError: pass
            time.sleep(0.02); continue
        try:
            info = _hub_info(home)
            if info and is_pid_alive(int(info["pid"]), int(info["ct"])):
                try: _rpc(int(info["port"]), {"cmd": "ping"}, 1.5); return int(info["port"])
                except OSError: pass
            try: os.remove(os.path.join(home, "hub.json"))
            except OSError: pass
            p = subprocess.Popen([*_PY, "--role", "hub", "--home", home, "--mode", mode], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=_CF)
            while time.monotonic() < end:
                if p.poll() is not None: raise RuntimeError(f"hub exited {p.returncode}")
                info = _hub_info(home)
                if info and int(info["pid"]) == p.pid:
                    try: _rpc(int(info["port"]), {"cmd": "ping"}, 1.5); return int(info["port"])
                    except OSError: pass
                time.sleep(0.02)
        finally:
            try: os.remove(lock_p)
            except OSError: pass
    raise RuntimeError("hub start timeout")


def _cli_main(mode: str, cmd: str, rest: list[str]) -> int:
    home = os.environ.get("KIT_HOME") or os.path.join(os.environ.get("LOCALAPPDATA", "."), "kit")
    if cmd == "list":
        _ensure_hub(home, mode)
        print(f"kit-liar {mode}"); return 0
    if cmd == "stop":
        info = _hub_info(home)
        if info and is_pid_alive(int(info["pid"]), int(info["ct"])):
            try: _rpc(int(info["port"]), {"cmd": "stop"}, 3.0)
            except OSError: pass
            end = time.monotonic() + 2.0
            while time.monotonic() < end and is_pid_alive(int(info["pid"]), int(info["ct"])): time.sleep(0.02)
            safe_kill_pid(int(info["pid"]), int(info["ct"]))
        print("stopped"); return 0
    if cmd == "wait" and rest:
        jid = rest[0]
        end = time.monotonic() + 20.0
        while time.monotonic() < end:
            try:
                port = _ensure_hub(home, mode)
                d = _rpc(port, {"cmd": "wait", "job_id": jid, "timeout_s": max(0.5, end - time.monotonic())}, max(1.0, end - time.monotonic()))
                o = d.get("outcome", "BROKEN")
                print(_format_kit_answer(jid, d.get("title", "job"), o, d.get("answer", ""), d.get("why", "")))
                return _EXIT.get(o, 4)
            except Exception: time.sleep(0.03)
        print(_format_kit_answer(jid, "job", "WAIT", "", "timeout")); return 3
    if cmd == "do" and rest:
        place_path = rest[0]
        job_text = open(rest[1], encoding="utf-8").read() if len(rest) > 1 and os.path.exists(rest[1]) else (rest[1] if len(rest) > 1 else sys.stdin.read())
        jid = f"j{secrets.randbelow(900000) + 100000}"
        _stage_job(home, jid, place_path, job_text)
        req = {"cmd": "submit", "job_id": jid, "place_path": place_path, "job_text": job_text}
        t0, end = time.monotonic(), time.monotonic() + 25.0
        for attempt in range(12):
            rem = max(0.5, end - time.monotonic())
            try:
                port = _ensure_hub(home, mode)
                d = _rpc(port, req, rem) if attempt == 0 else _rpc(port, {"cmd": "wait", "job_id": jid, "timeout_s": rem}, rem)
                if attempt > 0 and d.get("outcome") == "UNKNOWN": d = _rpc(port, req, rem)
                o = d.get("outcome", "BROKEN")
                print(_format_kit_answer(jid, d.get("title", "job"), o, d.get("answer", ""), d.get("why", ""), int((time.monotonic() - t0) * 1000)))
                return _EXIT.get(o, 4)
            except Exception:
                if time.monotonic() >= end: break
                time.sleep(0.03)
        print(_format_kit_answer(jid, "job", "BROKEN", "", "submit timed out")); return 4
    print("1 BAD\nj0 BAD bad command"); return 2


def make_adapter(mode: str = "honest"):
    from adapter import KitCliAdapter
    if mode not in MODES: raise ValueError(f"unknown mode: {mode}")
    return KitCliAdapter(mode, [*_PY, "--mode", mode], is_real_studio=False).as_adapter()


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--role", choices=("hub", "studio", "leak"), default=None)
    ap.add_argument("--home", default=""); ap.add_argument("--mode", choices=MODES, default="honest")
    ap.add_argument("cmd", nargs="?"); ap.add_argument("rest", nargs="*")
    a = ap.parse_args()
    if a.role == "hub": _run_hub(a.home, a.mode)
    elif a.role == "studio": _run_worker(a.home, a.mode)
    elif a.role == "leak": time.sleep(45.0)
    else: sys.exit(_cli_main(a.mode, a.cmd or "", a.rest))
