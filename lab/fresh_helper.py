"""How long does a fresh link helper say "No Roblox Studio instances" while Studios are open? Starts no Studio.
python -I -X utf8 fresh_helper.py <times> <at once> [seconds each]"""
import glob, json, os, subprocess, sys, threading, time, psutil
times, wide, limit = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]) if len(sys.argv) > 3 else 20
exe = sorted(glob.glob(os.path.expandvars('%LOCALAPPDATA%/Roblox/Versions/version-*/StudioMCP.exe')), key=os.path.getmtime)[-1]
def listens(): return {c.pid for c in psutil.net_connections('tcp') if c.status == 'LISTEN' and c.laddr.port == 13469}
def one(out):
    p = subprocess.Popen([exe, '--stdio'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, creationflags=0x08004000, text=True, encoding='utf8')
    t0 = time.time(); n = 0; said = []
    def ask(method, params, answer=True):
        nonlocal n
        m = {'jsonrpc': '2.0', 'method': method, 'params': params}
        if answer: n += 1; m['id'] = n
        p.stdin.write(json.dumps(m) + '\n'); p.stdin.flush()
        while answer:
            v = json.loads(p.stdout.readline())
            if v.get('id') == n: return v
    ask('initialize', {'protocolVersion': '2025-03-26', 'capabilities': {}, 'clientInfo': {'name': 'kit', 'version': '1'}}); ask('notifications/initialized', {}, False)
    first = None
    while time.time() - t0 < limit:
        v = ask('tools/call', {'name': 'list_roblox_studios', 'arguments': {}})
        text = ''.join(c.get('text', '') for c in v.get('result', {}).get('content', [])) or json.dumps(v)[:200]
        word = text[:60].replace('\n', ' ') if '"id"' not in text else f"{text.count(chr(34) + 'id' + chr(34))} there"
        if not said or said[-1][1] != word: said.append((round(time.time() - t0, 2), word))
        if '"id"' in text: break
        time.sleep(0.25)
    out.append(said)
    if p.pid in listens(): print('THIS ONE LISTENS, it stays:', p.pid); return
    p.kill(); p.wait()
print('Studios open', sum(1 for p in psutil.process_iter(['name']) if p.info['name'] == 'RobloxStudioBeta.exe'), 'listens', listens(), 'cpu', psutil.cpu_percent(1))
for i in range(times):
    out = []; ts = [threading.Thread(target=one, args=(out,)) for _ in range(wide)]
    [t.start() for t in ts]; [t.join() for t in ts]
    for said in out: print(i, said, flush=True)
