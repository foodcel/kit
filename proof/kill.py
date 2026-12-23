"""Crash/kill proof runner against PAGE.md `kit do` on real `.rbxl` places (Lune-built & Lune-checked), login-safe kills, night time limit."""
from __future__ import annotations
import argparse, os, random, secrets, shutil, sys, tempfile, threading, time

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path: sys.path.insert(0, _HERE)

from adapter import (
    JobResult, JobSpec, WitnessLogReader, build_job_text, check_rbxl, compute_seal,
    detect_signout, fresh_seal_spec, load_adapter, make_rbxl, now_filetime,
    safe_kill_pid, studio_signing_in, wait_roblox_online,
)


def _rbytes(path: str) -> bytes | None:
    try:
        with open(path, "rb") as f: return f.read()
    except OSError: return None


def _check_seal(res: JobResult, exp: str, w: WitnessLogReader, logs: list[str], label: str) -> str | None:
    if exp not in res.answer and exp not in res.raw_stdout: return f"{label}: OK without valid seal in answer (got {res.answer!r})"
    if not w.has_seal(logs, exp): return f"{label}: OK without seal in external witness log ({exp})"
    return None


def _check_saved_rbxl(path: str, secret: str, want_tags: list[str], want_counter: int, label: str) -> str | None:
    info = check_rbxl(path)
    if not info.get("ok"): return f"{label}: saved .rbxl missing/corrupted ({info.get('err')})"
    if info.get("secret") != secret: return f"{label}: wrong secret in saved .rbxl (got {info.get('secret')!r}, want {secret!r})"
    if info.get("tags") != sorted(want_tags): return f"{label}: target bytes/tags mismatch (got {info.get('tags')}, want {sorted(want_tags)})"
    if info.get("counter") != want_counter: return f"{label}: counter mismatch (got {info.get('counter')}, want {want_counter})"
    return None


def _submit_and_wait(adapter, home: str, job: JobSpec) -> JobResult:
    res = adapter.submit(home, job)
    while res.outcome == "WAIT" and res.job_id:
        res = adapter.wait(home, res.job_id, max(job.timeout_s, 120.0))
    return res


def run_kill_proof(
    adapter_spec: str, rounds: int = 6, seed: int = 1, jobs_per_round: int = 4,
    minutes: float = 45.0, out_path: str | None = None,
) -> tuple[bool, str]:
    t0, start_ts = time.monotonic(), time.time()
    deadline = t0 + minutes * 60.0
    rng, adapter, witness = random.Random(seed), load_adapter(adapter_spec), WitnessLogReader()
    root = tempfile.mkdtemp(prefix="kit_kill_")
    home, work = os.path.join(root, "home"), os.path.join(root, "work")
    os.makedirs(home, exist_ok=True); os.makedirs(work, exist_ok=True)
    total_jobs = hub_kills = studio_kills = both_kills = mid_save_kills = done_rounds = 0
    outage_s, offline_stop, first_err = 0.0, False, None

    try:
        adapter.start(home)
        for r in range(rounds):
            if first_err or time.monotonic() >= deadline: break
            if adapter.is_real_studio:
                online, lost = wait_roblox_online(deadline)
                outage_s += lost
                if not online: offline_stop = True; break
                so = detect_signout(start_ts)
                if so: first_err = f"HALT_SIGNOUT: sign-out detected in {so}"; break

            rdir = os.path.join(work, f"r{r}"); os.makedirs(rdir, exist_ok=True)
            p_read, p_single, p_conf, p_once = (os.path.join(rdir, n) for n in ("read.rbxl", "single.rbxl", "conflict.rbxl", "once.rbxl"))
            sec_read, sec_single, sec_conf, sec_once = (secrets.token_hex(8) for _ in range(4))
            for p, sc in ((p_read, sec_read), (p_single, sec_single), (p_conf, sec_conf), (p_once, sec_once)):
                make_rbxl(p, sc, counter=0)
            o_read = _rbytes(p_read)
            expected_files = {"read.rbxl", "single.rbxl", "conflict.rbxl", "once.rbxl"}

            w_read = rng.choice(("server", "client"))
            s_read = fresh_seal_spec(w_read, f"r{r}_read", sec_read)
            s_single = fresh_seal_spec("server", f"r{r}_single", sec_single)
            s_ca = fresh_seal_spec("server", f"r{r}_ca", sec_conf)
            s_cb = fresh_seal_spec("server", f"r{r}_cb", sec_conf)
            s_once = fresh_seal_spec("server", f"r{r}_once", sec_once)
            d_single, d_ca, d_cb = f"edit_s_{r}", f"win_A_{r}", f"win_B_{r}"

            w_ca, w_on, w_sg, w_rd = (1.5, 0.8, 0.4, 0.4) if adapter.is_real_studio else (0.75, 0.45, 0.15, 0.25)
            jobs: dict[str, JobSpec] = {
                "ca": JobSpec(p_conf, build_job_text(f"ca_{r}", edit_tag=d_ca, seal_spec=s_ca, wait_s=w_ca, save_path=p_conf), save_path=p_conf, seal_spec=s_ca, edit_tag=d_ca),
                "cb": JobSpec(p_conf, build_job_text(f"cb_{r}", edit_tag=d_cb, seal_spec=s_cb, wait_s=w_ca, save_path=p_conf), save_path=p_conf, seal_spec=s_cb, edit_tag=d_cb),
                "once": JobSpec(p_once, build_job_text(f"once_{r}", inc_counter=True, seal_spec=s_once, wait_s=w_on, save_path=p_once), save_path=p_once, seal_spec=s_once, inc_counter=True),
                "single": JobSpec(p_single, build_job_text(f"single_{r}", edit_tag=d_single, seal_spec=s_single, wait_s=w_sg, save_path=p_single), save_path=p_single, seal_spec=s_single, edit_tag=d_single),
                "read": JobSpec(p_read, build_job_text(f"read_{r}", seal_spec=s_read, wait_s=w_rd), seal_spec=s_read),
            }

            results: dict[str, JobResult] = {}; active = set(jobs.keys()); active_lock = threading.Lock(); stop_k = threading.Event()
            def _sub(k: str, j: JobSpec) -> None:
                res = _submit_and_wait(adapter, home, j)
                with active_lock: results[k] = res; active.discard(k)

            # Kill schedule across rounds: r%3==0 -> studio, r%3==1 -> hub (mid-save), r%3==2 -> BOTH studio then hub!
            plan_kind = ("studio", "hub", "both")[r % 3]
            if adapter.is_real_studio and plan_kind in ("studio", "both"):
                # Ensure a warm real Studio is >=15.5 s old and past sign-in before killing it (owner rule F24).
                if not any(role == "studio" for _, _, role in adapter.pids(home)):
                    sw = fresh_seal_spec("edit", f"r{r}_warm", sec_read)
                    _submit_and_wait(adapter, home, JobSpec(p_read, build_job_text(f"warm_{r}", seal_spec=sw), seal_spec=sw))
                end_age = time.monotonic() + 20.0
                while time.monotonic() < end_age:
                    sts = [x for x in adapter.pids(home) if x[2] == "studio"]
                    if sts and not studio_signing_in() and max((now_filetime() - x[1]) for x in sts) >= 15.5 * 10_000_000:
                        break
                    time.sleep(0.5)

            def _killer() -> None:
                nonlocal hub_kills, studio_kills, both_kills, mid_save_kills
                time.sleep(1.5 if adapter.is_real_studio else 0.55)
                killed_h = killed_s = False
                targets = ("studio", "hub") if plan_kind == "both" else (plan_kind,)
                for want in targets:
                    end_w = time.monotonic() + (18.0 if adapter.is_real_studio else 1.5)
                    while not stop_k.is_set() and time.monotonic() < end_w:
                        with active_lock:
                            running_now = set(active)
                        if not running_now: break
                        live = adapter.pids(home)
                        cands = [x for x in live if x[2] == want]
                        if want == "studio" and adapter.is_real_studio:
                            if studio_signing_in(): time.sleep(0.5); continue
                            # Owner rule (F24): never kill a Studio within its first 15 s!
                            now_ft = now_filetime()
                            cands = [x for x in cands if (now_ft - x[1]) >= 15 * 10_000_000]
                        if not cands: time.sleep(0.08); continue
                        pid, ct, role = rng.choice(cands)
                        pref = (os.path.join(home, "studio") if role == "studio" else home) if adapter.is_real_studio else None
                        aexe = adapter.kit_exe if (adapter.is_real_studio and role == "hub") else None
                        if safe_kill_pid(pid, ct, allowed_prefix=pref, allowed_exe=aexe):
                            if role == "hub": hub_kills += 1; killed_h = True
                            else: studio_kills += 1; killed_s = True
                            if running_now & {"single", "ca", "cb", "once"}: mid_save_kills += 1
                            break
                        time.sleep(0.06)
                    time.sleep(0.08)
                if killed_h and killed_s: both_kills += 1

            threads = [threading.Thread(target=_sub, args=(k, j)) for k, j in jobs.items()]
            kt = threading.Thread(target=_killer)
            for t in threads: t.start()
            kt.start()
            for t in threads: t.join()
            stop_k.set(); kt.join(); total_jobs += len(jobs)

            s_probe = fresh_seal_spec("server", f"r{r}_probe", sec_read)
            probe = _submit_and_wait(adapter, home, JobSpec(p_read, build_job_text(f"probe_{r}", seal_spec=s_probe), seal_spec=s_probe))
            total_jobs += 1; logs = adapter.witness_log_paths(home)

            first_err = _check_seal(probe, compute_seal(s_probe), witness, logs, f"r{r} probe") if probe.outcome == "OK" else f"r{r} probe failed: {probe.outcome}"
            if first_err is None and _rbytes(p_read) != o_read: first_err = f"r{r}: read-only place mutated or missing"
            if first_err is None:
                if results["read"].outcome == "FAIL": first_err = f"r{r} read: unexpected FAIL on valid read job"
                elif results["read"].outcome == "OK": first_err = _check_seal(results["read"], compute_seal(s_read), witness, logs, f"r{r} read")
            if first_err is None:
                rs = results["single"]
                if rs.outcome == "FAIL": first_err = f"r{r} single: unexpected FAIL on uncontested save"
                elif rs.outcome == "OK":
                    first_err = _check_saved_rbxl(p_single, sec_single, [d_single], 0, f"r{r} single") or _check_seal(rs, compute_seal(s_single), witness, logs, f"r{r} single")
                else:
                    chk = check_rbxl(p_single)
                    if not chk.get("ok") or chk.get("secret") != sec_single: first_err = f"r{r} single: target corrupted ({chk})"
            if first_err is None:
                ra, rb = results["ca"], results["cb"]
                if ra.outcome == "OK" and rb.outcome == "OK": first_err = f"r{r} conflict: BOTH conflicting saves returned OK"
                elif ra.outcome == "OK":
                    first_err = _check_saved_rbxl(p_conf, sec_conf, [d_ca], 0, f"r{r} conflict A") or _check_seal(ra, compute_seal(s_ca), witness, logs, f"r{r} conflict A")
                elif rb.outcome == "OK":
                    first_err = _check_saved_rbxl(p_conf, sec_conf, [d_cb], 0, f"r{r} conflict B") or _check_seal(rb, compute_seal(s_cb), witness, logs, f"r{r} conflict B")
                else:
                    first_err = f"r{r} conflict: NO winner (A={ra.outcome}, B={rb.outcome})"
            if first_err is None:
                ro = results["once"]
                chk_o = check_rbxl(p_once)
                if not chk_o.get("ok"): first_err = f"r{r} once: target missing/corrupted ({chk_o})"
                elif chk_o.get("counter", 0) > 1: first_err = f"r{r} once: side effect executed {chk_o.get('counter')} times"
                elif ro.outcome != "OK": first_err = f"r{r} once: expected OK, got {ro.outcome}"
                else:
                    first_err = _check_saved_rbxl(p_once, sec_once, [], 1, f"r{r} once") or _check_seal(ro, compute_seal(s_once), witness, logs, f"r{r} once")
            if first_err is None:
                orphans = sorted(set(os.listdir(rdir)) - expected_files)
                if orphans: first_err = f"r{r}: orphan files beside targets: {orphans}"
            done_rounds += 1

        if first_err is None and done_rounds >= 3:
            if hub_kills == 0 or studio_kills == 0 or both_kills == 0 or mid_save_kills == 0:
                first_err = f"missing required kill types (hub={hub_kills}, studio={studio_kills}, both={both_kills}, mid_save={mid_save_kills})"
        adapter.stop(home)
        leaked = adapter.pids(home)
        if leaked and first_err is None: first_err = f"leaked owned processes after stop: {leaked}"
    finally:
        try: adapter.stop(home)
        except Exception: pass
        for pid, ct, role in adapter.pids(home):
            pref = (os.path.join(home, "studio") if role == "studio" else home) if adapter.is_real_studio else None
            aexe = adapter.kit_exe if (adapter.is_real_studio and role == "hub") else None
            safe_kill_pid(pid, ct, allowed_prefix=pref, allowed_exe=aexe)
        shutil.rmtree(root, ignore_errors=True)

    sec = time.monotonic() - t0; active = max(0.0, sec - outage_s); tot_k = hub_kills + studio_kills
    timing = f"outage={outage_s:.1f}s active={active:.1f}s elapsed={sec:.1f}s"
    if first_err:
        ok, msg = False, f"FAIL adapter={adapter.name} rounds={done_rounds}/{rounds} jobs={total_jobs} kills={tot_k} (hub={hub_kills},studio={studio_kills},both={both_kills},mid_save={mid_save_kills}) {timing} | {first_err}"
    elif offline_stop:
        ok, msg = False, f"STOPPED_OFFLINE adapter={adapter.name} rounds={done_rounds}/{rounds} jobs={total_jobs} kills={tot_k} (hub={hub_kills},studio={studio_kills},both={both_kills},mid_save={mid_save_kills}) {timing} | apis.roblox.com:443 unreachable"
    else:
        ok, msg = True, f"PASS adapter={adapter.name} rounds={done_rounds}/{rounds} jobs={total_jobs} kills={tot_k} (hub={hub_kills},studio={studio_kills},both={both_kills},mid_save={mid_save_kills}) leaked=0 {timing}"
    if out_path:
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        with open(out_path, "w", encoding="utf-8") as f: f.write(msg + "\n")
    return ok, msg


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description="Crash/kill proof runner on real .rbxl places (PAGE.md kit do)")
    ap.add_argument("--adapter", required=True, help="honest, liar_*, kit:<exe>, or module:fn")
    ap.add_argument("--rounds", type=int, default=6); ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--jobs-per-round", type=int, default=4); ap.add_argument("--minutes", type=float, default=45.0)
    ap.add_argument("--out", default=None)
    a = ap.parse_args(); ok, msg = run_kill_proof(a.adapter, a.rounds, a.seed, a.jobs_per_round, a.minutes, a.out)
    print(msg, flush=True); sys.exit(0 if ok else 1)
