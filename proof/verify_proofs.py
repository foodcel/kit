"""Verify honest passes on real Lune-generated `.rbxl` places, every liar mode is caught, split logs survive, and resume locks lies."""
from __future__ import annotations
from concurrent.futures import ThreadPoolExecutor
import os, shutil, socket, subprocess, sys, tempfile, threading, time

_HERE = os.path.dirname(os.path.abspath(__file__))
if _HERE not in sys.path: sys.path.insert(0, _HERE)
from adapter import CREATE_NO_WINDOW, WitnessLogReader, parse_kit_output, wait_roblox_online

KILL_LIARS = (
    ("liar_noop", ("without valid seal",)),
    ("liar_stale", ("without valid seal",)),
    ("liar_wrong_world", ("without valid seal",)),
    ("liar_drop_save", ("target bytes",)),
    ("liar_kill_corrupt", ("corrupted", "missing", "orphan")),
    ("liar_double_once", ("side effect executed",)),
    ("liar_no_witness", ("external witness log",)),
    ("liar_leak_proc", ("leaked owned processes",)),
    ("liar_always_fail", ("unexpected FAIL", "NO winner", "expected OK")),
)
ROW_LIARS = (
    ("liar_noop", ("without valid seal",)),
    ("liar_stale", ("without valid seal",)),
    ("liar_wrong_world", ("without valid seal",)),
    ("liar_drop_save", ("target bytes",)),
    ("liar_no_witness", ("external witness log",)),
    ("liar_leak_proc", ("leaked owned processes",)),
)


def _run(script: str, args: list[str], timeout_s: float = 120.0) -> tuple[int, str]:
    cp = subprocess.run(
        [sys.executable, "-I", "-X", "utf8", os.path.join(_HERE, script), *args],
        capture_output=True, text=True, encoding="utf-8", timeout=timeout_s,
        creationflags=CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    return cp.returncode, (cp.stdout + "\n" + cp.stderr).strip()


def main() -> int:
    fails: list[str] = []

    def check(label: str, rc: int, want_zero: bool, out: str, needles: tuple[str, ...] = ()) -> None:
        ok = ((rc == 0) if want_zero else (rc != 0)) and (not needles or any(n in out for n in needles))
        print(f"[{'OK' if ok else 'BAD'}] {label:26s} rc={rc} | {out.splitlines()[0] if out else ''}", flush=True)
        if not ok: fails.append(f"{label}: rc={rc} want_zero={want_zero} needles={needles} out={out}")

    r_mix = parse_kit_output("1 OK, 1 FAIL (j8 FAIL)\nj8 FAIL", "", 1)
    check("parse mixed OK+FAIL", 0 if r_mix.outcome == "FAIL" else 1, True, f"outcome={r_mix.outcome}")
    r_rc4 = parse_kit_output("1 OK\nj1 OK", "", 4)
    check("parse OK with rc=4", 0 if r_rc4.outcome == "BROKEN" else 1, True, f"outcome={r_rc4.outcome}")

    # Offline guard test on localhost (never touches roblox.com)
    probe_s = socket.socket(); probe_s.bind(("127.0.0.1", 0)); port = probe_s.getsockname()[1]; probe_s.close()
    srv_box: list[socket.socket] = []
    def _open_later():
        time.sleep(0.18)
        s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(("127.0.0.1", port)); s.listen(2); srv_box.append(s)
        try:
            s.settimeout(1.0); c, _ = s.accept(); c.close()
        except OSError: pass
    th = threading.Thread(target=_open_later, daemon=True); th.start()
    on, lost = wait_roblox_online(time.monotonic() + 2.0, host="127.0.0.1", port=port, poll_s=0.05, connect_timeout_s=0.1)
    th.join(timeout=1.0)
    for s in srv_box: s.close()
    check("outage wait & recovery", 0 if (on and lost >= 0.1) else 1, True, f"online={on} lost={lost:.2f}s")
    on2, lost2 = wait_roblox_online(time.monotonic() + 0.12, host="127.0.0.1", port=port, poll_s=0.05, connect_timeout_s=0.05)
    check("outage deadline stop", 0 if (not on2 and lost2 >= 0.08) else 1, True, f"online={on2} lost={lost2:.2f}s")

    tmp = tempfile.mkdtemp(prefix="kit_vproof_")
    try:
        lp = os.path.join(tmp, "Studio_part.log")
        w = WitnessLogReader()
        with open(lp, "wb") as f: f.write(b"2026 [FLog::CreatorOutput] SEAL:abc")
        assert not w.has_seal([lp], "SEAL:abc:server:x:1234", wait_s=0.05)
        with open(lp, "ab") as f: f.write(b":server:x:1234\n")
        check("partial log line retry", 0 if w.has_seal([lp], "SEAL:abc:server:x:1234", wait_s=0.1) else 1, True, "recovered split line")

        tasks: list[tuple[str, str, list[str], bool, tuple[str, ...]]] = []
        for sd in (7, 13):
            tasks.append((f"kill honest seed={sd}", "kill.py", ["--adapter", "honest", "--rounds", "6", "--seed", str(sd)], True, ("PASS", "leaked=0")))
        for mode, needles in KILL_LIARS:
            tasks.append((f"kill {mode}", "kill.py", ["--adapter", mode, "--rounds", "6", "--seed", "7"], False, needles))
        for mode, needles in ROW_LIARS:
            tasks.append((f"row {mode}", "row.py", ["--adapter", mode, "--count", "10", "--seed", "3"], False, needles))
        tasks.append(("row module:fn honest", "row.py", ["--adapter", "liar:make_adapter", "--count", "5", "--seed", "1"], True, ("PASS", "done=5/5")))

        def _seq_rows() -> list[tuple[str, int, bool, str, tuple[str, ...]]]:
            out_r = []
            sf = os.path.join(tmp, "state.json")
            rc1, out1 = _run("row.py", ["--adapter", "honest", "--count", "20", "--state", sf, "--stop-after", "10", "--seed", "3"])
            out_r.append(("row honest stop@10", rc1, True, out1, ("done=10/20",)))
            rc2, out2 = _run("row.py", ["--adapter", "honest", "--count", "20", "--state", sf, "--resume", "--seed", "3"])
            out_r.append(("row honest resume->20", rc2, True, out2, ("done=20/20", "95% bound", "leaked=0")))
            sf_lie = os.path.join(tmp, "lie_state.json")
            rc_l1, out_l1 = _run("row.py", ["--adapter", "liar_drop_save", "--count", "10", "--state", sf_lie, "--seed", "3"])
            out_r.append(("row lie recorded", rc_l1, False, out_l1, ("target bytes",)))
            rc_l2, out_l2 = _run("row.py", ["--adapter", "honest", "--count", "10", "--state", sf_lie, "--resume", "--seed", "3"])
            out_r.append(("row resume keeps lie", rc_l2, False, out_l2, ("prior lie locked state",)))
            return out_r

        with ThreadPoolExecutor(max_workers=3) as ex:
            f_seq = ex.submit(_seq_rows)
            futs = [(lbl, wz, nd, ex.submit(_run, sc, ar)) for lbl, sc, ar, wz, nd in tasks]
            for lbl, wz, nd, fut in futs:
                rc, out = fut.result()
                check(lbl, rc, wz, out, nd)
            for lbl, rc, wz, out, nd in f_seq.result():
                check(lbl, rc, wz, out, nd)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    print(f"\nSUMMARY: {len(fails)} failures", flush=True)
    for f in fails: print("  FAIL:", f, flush=True)
    return 0 if not fails else 1


if __name__ == "__main__": sys.exit(main())
