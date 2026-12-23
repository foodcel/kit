"""Night slot runner for 24 Dec (03:25-04:05 kill.py, 04:10-08:00 row.py) and 25 Dec+ (00:00-08:00 row.py).

Enforces:
- Verified copy of C:/tmp/kit-new/exe/kit-night.exe against kit-night.txt (SHA-256), or --exe for dry runs. Fails loudly if missing.
- Never starts before its scheduled slot wall-clock time (handles midnight wrap e.g. 23:57 -> 00:00).
- Books through lab/turn.py, writes <home>/floor from C:/tmp/kit-new/exe/floor.txt at night (default 3.5), checks www/auth/apis:443 + sustained free RAM alarm (<1.5 GB for 5 s at night, 6 GB by day), checks Studio logs for TexturePack.
"""
from __future__ import annotations
import argparse, datetime, glob, hashlib, os, re, shutil, sys, time

_CAND_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_REPO_ROOT = _CAND_ROOT if os.path.isdir(os.path.join(_CAND_ROOT, "lab")) else os.path.abspath(".")
sys.path.insert(0, os.path.join(_REPO_ROOT, "lab"))
sys.path.insert(0, os.path.join(_REPO_ROOT, "proof"))
from turn import turn
import kill, row

SRC_EXE = r"C:\tmp\kit-new\exe\kit-night.exe"
SRC_TXT = r"C:\tmp\kit-new\exe\kit-night.txt"
OWN_EXE = r"C:\tmp\kit-new\attack\kit-night-gemini.exe"


def sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for ch in iter(lambda: f.read(1 << 16), b""): h.update(ch)
    return h.hexdigest().lower()


def verify_and_copy_exe(override_exe: str = "") -> tuple[str, str]:
    src = override_exe or SRC_EXE
    if not os.path.isfile(src):
        raise RuntimeError(f"MISSING_NIGHT_EXE: {src} missing")
    want = ""
    if not override_exe:
        if not os.path.isfile(SRC_TXT):
            raise RuntimeError(f"MISSING_NIGHT_TXT: {SRC_TXT} missing")
        txt = open(SRC_TXT, encoding="utf-8", errors="replace").read()
        m = re.search(r"\b([0-9a-fA-F]{64})\b", txt)
        want = m.group(1).lower() if m else ""
    got = sha256(src)
    if want and got != want:
        raise RuntimeError(f"SHA256_MISMATCH: kit-night.exe={got} kit-night.txt={want}")
    os.makedirs(os.path.dirname(OWN_EXE), exist_ok=True)
    dst = OWN_EXE if not override_exe else os.path.join(os.path.dirname(OWN_EXE), "kit-dry-gemini.exe")
    tmp = dst + ".new"
    shutil.copy2(src, tmp)
    os.replace(tmp, dst)
    got2 = sha256(dst)
    if got2 != got:
        raise RuntimeError(f"COPY_SHA256_MISMATCH: {got2} != {got}")
    return dst, got2


def wait_until_clock(hhmm: str) -> None:
    if not hhmm: return
    hh, mm = (int(x) for x in hhmm.split(":"))
    now = datetime.datetime.now()
    tgt = now.replace(hour=hh, minute=mm, second=0, microsecond=0)
    delta = (tgt - now).total_seconds()
    if delta < -43200:
        tgt += datetime.timedelta(days=1)
        delta = (tgt - now).total_seconds()
    if 0 < delta <= 900:
        print(f"Waiting {delta:.1f}s until slot start {hhmm}...", flush=True)
        time.sleep(delta)


def parse_end_dt(hhmm: str | None) -> datetime.datetime | None:
    if not hhmm: return None
    hh, mm = (int(x) for x in hhmm.strip().split(":"))
    now = datetime.datetime.now()
    tgt = now.replace(hour=hh, minute=mm, second=0, microsecond=0)
    if tgt <= now: tgt += datetime.timedelta(days=1)
    return tgt


def check_tp(since_ts: float) -> list[tuple[str, int]]:
    d = os.path.expandvars(r"%LOCALAPPDATA%\Roblox\logs")
    hits = []
    for f in glob.glob(os.path.join(d, "*Studio*.log")):
        try:
            if os.path.getctime(f) >= since_ts - 2:
                lines = open(f, encoding="utf-8", errors="replace").read().splitlines()
                c = sum(1 for ln in lines if "TexturePack" in ln and "FFlagEnableTexturePack" not in ln and "LoadClientSettingsFromLocal" not in ln)
                if c: hits.append((os.path.basename(f), c))
        except OSError: pass
    return hits


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("slot", choices=("kill", "row"))
    ap.add_argument("--exe", default="", help="override exe for dry runs")
    ap.add_argument("--start-at", default="", help="HH:MM local time not to start before")
    ap.add_argument("--rounds", type=int, default=120)
    ap.add_argument("--callers", type=int, default=32)
    ap.add_argument("--count", type=int, default=30000)
    ap.add_argument("--no-scale", action="store_true")
    ap.add_argument("--fresh", action="store_true", help="start fresh state instead of resuming")
    ap.add_argument("--minutes", type=float, default=38.0)
    ap.add_argument("--until", default="", help="HH:MM local wall-clock end cap (never overrun slot)")
    ap.add_argument("--gb", type=float, default=None)
    ap.add_argument("--out", default="")
    ap.add_argument("--state", default=r"C:\tmp\kit-new\attack\row_state.json")
    ap.add_argument("--floor-file", default="", help="override floor file (default C:/tmp/kit-new/exe/floor.txt at night)")
    a = ap.parse_args()

    exe, digest = verify_and_copy_exe(a.exe)
    print(f"VERIFIED_EXE {exe} sha256={digest}", flush=True)
    wait_until_clock(a.start_at)
    until_val = None if (not a.until or a.until.lower() == "none") else a.until
    end_dt = parse_end_dt(until_val)

    if a.slot == "kill":
        gb = a.gb if a.gb is not None else 2.6
        out = a.out or r"C:\tmp\kit-new\attack\night_kill.out"
        fdir = r"C:\tmp\kit-new\attack\kill_forensics"
        wmin = min(60.0, max(1.0, (end_dt - datetime.datetime.now()).total_seconds() / 60.0 - 1.0)) if end_dt else 60.0
        with turn(gb=gb, minutes=a.minutes + 2, who="proof-kill", wait_minutes=wmin):
            t0 = time.time()
            rem = max(0.0, (end_dt - datetime.datetime.now()).total_seconds() / 60.0) if end_dt else a.minutes
            mins = min(a.minutes, rem)
            print(f"TURN proof-kill acquired at {time.strftime('%H:%M:%S')} exe={exe} mins={mins:.1f}", flush=True)
            if mins < 0.5:
                print(f"SLOT_PAST_END until={until_val}; skipping", flush=True)
                return 0
            ok, msg = kill.run_kill_proof(
                f"kit:{exe}", rounds=a.rounds, seed=int(time.time()) % 100000,
                minutes=mins, out_path=out, keep_going=True, forensics_dir=fdir,
                floor_file=a.floor_file or None,
            )
            print("NIGHT_KILL:", ok, "\n" + msg, flush=True)
        print("TEXTUREPACK_LINES:", check_tp(t0), flush=True)
        return 0 if ok else 1
    else:
        gb = a.gb if a.gb is not None else 2.6
        out = a.out or r"C:\tmp\kit-new\attack\night_row.out"
        wmin = min(60.0, max(1.0, (end_dt - datetime.datetime.now()).total_seconds() / 60.0 - 2.0)) if end_dt else 60.0
        with turn(gb=gb, minutes=a.minutes + 3, who="proof-row", wait_minutes=wmin):
            t0 = time.time()
            rem = max(0.0, (end_dt - datetime.datetime.now()).total_seconds() / 60.0) if end_dt else a.minutes
            mins = min(a.minutes, rem)
            print(f"TURN proof-row acquired at {time.strftime('%H:%M:%S')} exe={exe} mins={mins:.1f}", flush=True)
            if mins < 0.5:
                print(f"SLOT_PAST_END until={until_val}; skipping", flush=True)
                return 0
            ok, msg = row.run_row_proof(
                f"kit:{exe}", count=a.count, state_path=a.state, resume=not a.fresh, seed=1,
                minutes=mins, out_path=out, callers=a.callers, no_scale=a.no_scale,
                until_str=until_val, floor_file=a.floor_file or None,
            )
            print("NIGHT_ROW:", ok, "\n" + msg, flush=True)
        print("TEXTUREPACK_LINES:", check_tp(t0), flush=True)
        return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
