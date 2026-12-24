"""Many agents call kit.exe; calls and hubs are killed at random. Counted from outside: from the place files and the answers the agents read.

    python -I -X utf8 lab/lost/calls.py <kit.exe> <home, new> <seconds> <agents> <s between kills> [seed]

Needs a kit built with a stand-in for Studio that keeps places as text (`add w` in an edit part puts the word w into the place).
Every agent adds one new word after the other to its own place, some agents share one place. For each word:
  its answer is OK        the word is in the file, once
  its answer is not OK    the word is not in the file
  no answer               may not happen: a call that dies is sent again, as an agent does it
Jobs with a window change nothing, and a Studio plays several of them in a row: each must show the place as it lay on the disk.
And nobody's word may go again: a file only grows, except where another agent's save was refused."""
import json, os, random, re, socketserver, subprocess, sys, threading, time
from pathlib import Path

EXE, HOME, SEC, AGENTS, GAP = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), float(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5])
SEED = int(sys.argv[6]) if len(sys.argv) > 6 else int(time.time())
WORK = HOME.with_name(HOME.name + "-work")  # kit saves nothing into its own folder
(HOME / "line").mkdir(parents=True)  # must be new
WORK.mkdir()
ROBLOX = socketserver.TCPServer(("127.0.0.1", 0), socketserver.BaseRequestHandler)  # kit asks it whether Roblox answers: nothing leaves this PC
threading.Thread(target=ROBLOX.serve_forever, daemon=True).start()
ENV = {**os.environ, "KIT_HOME": str(HOME), "KIT_ROBLOX": f"127.0.0.1:{ROBLOX.server_address[1]}"}
NICE = subprocess.BELOW_NORMAL_PRIORITY_CLASS | subprocess.CREATE_NO_WINDOW
until, lock = time.time() + SEC, threading.Lock()
said, wrong, count, live, times = [], [], {}, {}, []


def tick(what):
    with lock:
        count[what] = count.get(what, 0) + 1


def call(agent, args):
    """One call of the agent; None: it was killed (it may have been answered, nobody read it)."""
    p = subprocess.Popen([str(EXE), *args], env={**ENV, "ROOM_THREAD_ID": f"agent{agent}"}, cwd=WORK, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=NICE)
    with lock:
        live[p.pid] = p
    out = p.communicate()[0].decode("utf8", "replace")
    with lock:
        del live[p.pid]
    return out or None  # killed after its text was out: the agent has read it


def ask(me, args):
    """As an agent does it: a call that died is sent again, WAIT is asked again."""
    for n in range(40):
        out = call(me, args)
        if out and not re.search(r"^\d+ .*WAIT", out):
            return out
        tick("same call sent again")


def words(place):
    for _ in range(50):
        try:
            return (WORK / place).read_text().split()
        except OSError:  # a save is just going in
            time.sleep(0.02)
    raise OSError(place)


def agent(me):
    dice, n = random.Random(SEED * 1000 + me), 0
    place = f"p{me - me % 4 if me % 4 < 2 else me}.rbxl"  # two of four share one
    while time.time() < until:
        n += 1
        if dice.random() < 0.25:  # only reads a place, needs no Studio: the hub then opens that place ahead, and nobody may notice
            out = ask(me, ["do", dice.choice([place, "p0.rbxl", "p3.rbxl"]), f"--@ save look{me}x{n}.rbxl"])
            tick("look OK" if out and out.startswith("1 OK") else f"look: {(out or '')[:200]!r}")
            time.sleep(dice.choice([0, 0.2]))
        if dice.random() < 0.2:
            looked = dice.choice([place, "p0.rbxl", "p3.rbxl"])
            was = words(looked)
            out = ask(me, ["do", looked, f"--@ game size={dice.choice(['800x600', '390x844'] * 10 + ['1x1'])}\n--@ client\n-- fake: slow {dice.choice([1, 400])}\nreturn {n}"]) or ""
            v = next((v for v in ("OK", "FAIL", "BROKEN") if v in out.split("\n")[0].split()), "NONE")
            shown = out.split()
            if v == "NONE" or v == "OK" and not (set(was[-3:]) <= set(shown) and {w for w in shown if re.fullmatch(r"w\d+x\d+[ab]?", w)} <= set(words(looked))):
                with lock:
                    wrong.append(f"a window at {looked}, whose end was {was[-3:]}: {out[-300:]!r}")
            tick(f"window {v}")
        word, kind = f"w{me}x{n}", dice.choice(["", "", "", "slow 300", "slow 40", "die", "stays", "helper 4", "error", "keep", "stop", "on", "on", "pair"])
        code = f"--@ edit\nadd {word}\n"
        if kind.startswith("slow") or kind == "stop":
            code += f"-- fake: {kind if kind != 'stop' else 'slow 700'}\n"
        elif kind in ("die", "stays", "helper 4"):
            code += f"-- fake: {kind}\n"
        elif kind == "error":
            code += "error\n"
        code += "--@ save\n" + ("--@ server\nreturn 1\n--@ keep\n" if kind == "keep" else "")
        args = ["do", place, code]
        if kind == "on":  # one job makes and keeps, the next one saves; between them the game may go, or the hub
            first = ask(me, ["do", place, f"--@ edit\nadd {word}\n--@ server\nreturn 1\n--@ keep\n"])
            job = re.search(r"^(j\d+) OK", first or "", re.M)
            if not job:
                tick("on: first part not OK")
                continue
            time.sleep(dice.choice([0, 0, 1]))
            args = ["do", job[1], "--@ save"]
        if kind == "pair":  # two jobs of one call go for one file: at most one gets it
            two = [word + "a", word + "b"]
            out = ask(me, ["do", place, "".join(f"--@ job {w}\n--@ edit\nadd {w}\n--@ save\n" for w in two)])
            for w in two:
                v = re.search(rf"^j\d+ ([A-Z]+) {w}", out or "", re.M)
                with lock:
                    said.append((place, w, v[1] if v else "NONE", out))
                tick(f"pair {v[1] if v else 'NONE'}")
            continue
        began = time.time()
        if kind == "stop":
            threading.Timer(dice.random() * 0.8, stop, [me]).start()
        out = ask(me, args)
        verdict = next((v for v in ("OK", "FAIL", "BROKEN", "BAD") if out and v in out.split("\n")[0].split()), "NONE")
        with lock:
            said.append((place, word, verdict, out))
            times.append(time.time() - began)
        tick(f"{kind.split()[0] if kind else 'plain'} {verdict}")


def stop(me):
    """`kit stop` of whatever this agent has in the line."""
    for j in (HOME / "line").iterdir():
        try:
            if json.loads((HOME / "jobs" / j.name / "call.json").read_bytes())["chat"] == f"agent{me}":
                call(me, ["stop", f"j{j.name}"])
        except (OSError, ValueError):
            pass


def hub():
    try:
        return json.loads((HOME / "now.json").read_bytes())["pid"]
    except (OSError, ValueError):
        return None


def kill(pid):
    """Our own children, or the hub that the file in our own new home names."""
    import ctypes
    from ctypes import wintypes as w
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.OpenProcess.restype = w.HANDLE
    h = k.OpenProcess(0x1001, False, pid)
    if not h:
        return False
    name, size = ctypes.create_unicode_buffer(600), w.DWORD(600)
    k.QueryFullProcessImageNameW(w.HANDLE(h), 0, name, ctypes.byref(size))
    ours = Path(name.value).parent == HOME or Path(name.value) == EXE
    done = ours and k.TerminateProcess(w.HANDLE(h), 77)
    k.CloseHandle(w.HANDLE(h))
    return bool(done)


def attacker():
    dice = random.Random(SEED)
    while time.time() < until:
        time.sleep(dice.expovariate(1 / GAP))
        if dice.random() < 0.5:
            if (p := hub()) and kill(p):
                tick("killed hub")
        else:
            with lock:
                pids = list(live)
            if pids and kill(dice.choice(pids)):
                tick("killed call")


for i in range(AGENTS):
    if not (WORK / f"p{i}.rbxl").exists():
        (WORK / f"p{i}.rbxl").write_text("base")
crew = [threading.Thread(target=agent, args=(i,)) for i in range(AGENTS)]
threading.Thread(target=attacker, daemon=True).start()
[t.start() for t in crew]
[t.join(SEC + 90) for t in crew]
if any(t.is_alive() for t in crew):
    wrong.append("an agent still waits for an answer")

files = {f.name: f.read_text().split() for f in WORK.glob("p*.rbxl")}
for place, word, verdict, out in said:
    there = files[place].count(word)
    if there != (verdict == "OK") or verdict in ("NONE", "BAD"):
        wrong.append(f"{word} {verdict}, {there} times in {place}: {out!r}")
for name, words in files.items():
    if words[0] != "base":
        wrong.append(f"{name} lost its beginning")
left = [j.name for j in (HOME / "line").iterdir()]
if left:
    wrong.append(f"still in the line: {left}")
for j in (HOME / "jobs").iterdir():  # an ended link helper costs a job no try, five times at most
    died = (j / "died").read_text().splitlines() if (j / "died").exists() else []
    if 3 <= len(died) <= 5 and all("link helper has ended" in d for d in died) and '"BROKEN"' in (j / "answer.json").read_text("utf8"):
        wrong.append(f"job {j.name} paid for the end of the link helper: {died}")
kill(hub() or 0)
times.sort()
begun = sum(len((j / "tries").read_bytes()) > 1 for j in (HOME / "jobs").iterdir() if (j / "tries").exists())
print(f"seed {SEED}: {len(said)} jobs of {AGENTS} agents, {begun} begun more than once, middle {times[len(times) // 2]:.2f} s, slowest {times[-1]:.2f} s. WRONG: {len(wrong)}")
print("  ", dict(sorted(count.items())))
for w in wrong[:12]:
    print("   WRONG", w[:600])
sys.exit(bool(wrong))
