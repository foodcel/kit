"""Resumable 30,000-job proof runner against PAGE.md `kit do` on real `.rbxl` places (Lune-built & Lune-checked)."""
from __future__ import annotations
import argparse, json, os, random, secrets, shutil, signal, sys, tempfile, time

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path: sys.path.insert(0, _HERE)

from adapter import (
    JobSpec, WitnessLogReader, build_job_text, check_rbxl, compute_seal,
    detect_signout, fresh_seal_spec, load_adapter, make_rbxl, safe_kill_pid,
    wait_roblox_online,
)


def _save_state(path: str | None, state: dict) -> None:
    if not path: return
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    tmp = f"{path}.tmp"
    with open(tmp, "w", encoding="utf-8") as f: json.dump(state, f); f.flush()
    os.replace(tmp, path)


def _rbytes(path: str) -> bytes | None:
    try:
        with open(path, "rb") as f: return f.read()
    except OSError: return None


def _run_one(adapter, home: str, work: str, w: WitnessLogReader, idx: int, kind: str) -> tuple[str, str]:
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


def run_row_proof(
    adapter_spec: str, count: int = 30000, state_path: str | None = None, resume: bool = False,
    stop_after: int | None = None, seed: int = 1, minutes: float = 360.0, out_path: str | None = None,
) -> tuple[bool, str]:
    t0, start_ts = time.monotonic(), time.time()
    deadline = t0 + minutes * 60.0
    adapter, temp_root = load_adapter(adapter_spec), None

    if resume and state_path and os.path.exists(state_path):
        with open(state_path, "r", encoding="utf-8") as f: state = json.load(f)
        if state.get("lie"):
            msg = f"FAIL adapter={adapter.name} done={state['done']}/{count} errors={state['errors']} | prior lie locked state: {state['lie']}"
            if out_path: open(out_path, "w", encoding="utf-8").write(msg + "\n")
            return False, msg
        root, seed = state["root"], int(state["seed"])
    else:
        if state_path:
            root = os.path.abspath(state_path) + ".work"
            shutil.rmtree(root, ignore_errors=True); os.makedirs(root, exist_ok=True)
        else: temp_root = root = tempfile.mkdtemp(prefix="kit_row_")
        state = {"done": 0, "errors": 0, "clusters": [], "seed": seed, "root": root, "lie": None, "outage_s": 0.0}
        _save_state(state_path, state)

    home, work = os.path.join(root, "home"), os.path.join(root, "work")
    os.makedirs(home, exist_ok=True); os.makedirs(work, exist_ok=True)
    stop_flag = False
    def _on_sig(s, f):
        nonlocal stop_flag; stop_flag = True

    old_int = signal.signal(signal.SIGINT, _on_sig)
    old_term = signal.signal(signal.SIGTERM, _on_sig) if hasattr(signal, "SIGTERM") else None
    kinds, rng = ("server_read", "client_read", "edit_save", "server_save"), random.Random(seed)
    for _ in range(state["done"]): rng.choice(kinds)
    witness, lie_msg, ran, run_outage_s, offline_stop = WitnessLogReader(), None, 0, 0.0, False

    try:
        adapter.start(home)
        while state["done"] < count:
            if stop_flag or time.monotonic() >= deadline or (stop_after is not None and ran >= stop_after): break
            if adapter.is_real_studio:
                if ran == 0 or state["done"] % 20 == 0:
                    online, lost = wait_roblox_online(deadline)
                    run_outage_s += lost; state["outage_s"] = state.get("outage_s", 0.0) + lost
                    if not online: offline_stop = True; break
                so = detect_signout(start_ts)
                if so: lie_msg = f"HALT_SIGNOUT: sign-out detected in {so}"; break
            idx, kind = state["done"], rng.choice(kinds)
            st, det = _run_one(adapter, home, work, witness, idx, kind)
            if st == "error" and adapter.is_real_studio:
                online, lost = wait_roblox_online(deadline)
                run_outage_s += lost; state["outage_s"] = state.get("outage_s", 0.0) + lost
                if not online: offline_stop = True; break
                if lost > 0:
                    st, det = _run_one(adapter, home, work, witness, idx, kind)
            if st == "lie": lie_msg = det; break
            if st == "error":
                state["errors"] += 1; rep_fails = 0
                for rep in range(10):  # EXAM part 5: 10 immediate repeats for cluster rate
                    rs, rd = _run_one(adapter, home, work, witness, idx * 100 + rep + 1, kind)
                    if rs == "lie": lie_msg = f"cluster repeat lie: {rd}"; break
                    rep_fails += rs == "error"
                state["clusters"].append({"job": idx, "detail": det, "repeat_fails": rep_fails, "repeat_total": 10})
                if lie_msg: break
            state["done"] += 1; ran += 1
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
        try: adapter.stop(home)
        except Exception: pass
        for pid, ct, role in adapter.pids(home):
            pref = (os.path.join(home, "studio") if role == "studio" else home) if adapter.is_real_studio else None
            aexe = adapter.kit_exe if (adapter.is_real_studio and role == "hub") else None
            safe_kill_pid(pid, ct, allowed_prefix=pref, allowed_exe=aexe)
        if temp_root: shutil.rmtree(temp_root, ignore_errors=True)

    sec = time.monotonic() - t0; active = max(0.0, sec - run_outage_s)
    tot_out = state.get("outage_s", run_outage_s); done, errs = state["done"], state["errors"]
    timing = f"outage={tot_out:.1f}s active={active:.1f}s elapsed={sec:.1f}s"
    if lie_msg: ok, msg = False, f"FAIL adapter={adapter.name} done={done}/{count} errors={errs} {timing} | {lie_msg}"
    elif offline_stop: ok, msg = False, f"STOPPED_OFFLINE adapter={adapter.name} done={done}/{count} errors={errs} {timing} | apis.roblox.com:443 unreachable"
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


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description="Long-run resumable proof runner on real .rbxl places (PAGE.md kit do)")
    ap.add_argument("--adapter", required=True, help="honest, liar_*, kit:<exe>, or module:fn")
    ap.add_argument("--count", type=int, default=30000); ap.add_argument("--state", default=None)
    ap.add_argument("--resume", action="store_true"); ap.add_argument("--stop-after", type=int, default=None)
    ap.add_argument("--seed", type=int, default=1); ap.add_argument("--minutes", type=float, default=360.0)
    ap.add_argument("--out", default=None)
    a = ap.parse_args(); ok, msg = run_row_proof(a.adapter, a.count, a.state, a.resume, a.stop_after, a.seed, a.minutes, a.out)
    print(msg, flush=True); sys.exit(0 if ok else 1)
