# drives one Studio through the installed kit and samples its memory; every run ends with a close
import subprocess,json,sys,threading,time,re,ctypes,os
from ctypes import wintypes as w
K=ctypes.WinDLL('kernel32',use_last_error=True); PS=ctypes.WinDLL('psapi')
class PMC(ctypes.Structure): _fields_=[('cb',w.DWORD),('pf',w.DWORD)]+[(n,ctypes.c_size_t) for n in('pws','ws','qpp','qp','qnp','qn','pfu','ppfu','priv')]
K.OpenProcess.restype=w.HANDLE; PS.GetProcessMemoryInfo.argtypes=[w.HANDLE,ctypes.POINTER(PMC),w.DWORD]
class MS(ctypes.Structure): _fields_=[('l',w.DWORD),('load',w.DWORD)]+[(n,ctypes.c_ulonglong) for n in('tp','ap','tpf','apf','tv','av','x')]
def free():
    m=MS(); m.l=ctypes.sizeof(m); K.GlobalMemoryStatusEx(ctypes.byref(m)); return m.ap/2**30
class Sampler:
    def __init__(s,pid): s.h=K.OpenProcess(0x1010,False,pid); s.on=True; s.ws=s.pv=0; s.last=(0,0); threading.Thread(target=s.go,daemon=True).start()
    def go(s):
        while s.on:
            p=PMC(); p.cb=ctypes.sizeof(p)
            if PS.GetProcessMemoryInfo(s.h,ctypes.byref(p),p.cb): s.last=(p.ws/2**20,p.priv/2**20); s.ws=max(s.ws,s.last[0]); s.pv=max(s.pv,s.last[1])
            time.sleep(.1)
    def phase(s,name): r=f"   mem {name}: peak ws {s.ws:.0f} MB, now ws {s.last[0]:.0f}, private now {s.last[1]:.0f}, private peak {s.pv:.0f} MB | PC free {free():.1f} GB"; s.ws=s.pv=0; return r
env=dict(os.environ,KIT_OWNER='kitfinal-lab')
def kit(steps,t=100):
    f=f'C:/tmp/kit-final/lab/_s{os.getpid()}.json'; json.dump(steps,open(f,'w'))
    a=time.time(); r=subprocess.run(['kit','--steps',f],capture_output=True,text=True,encoding='utf-8',errors='replace',env=env,timeout=t); return (r.stdout+r.stderr).strip(),time.time()-a
def opened(path,id,mode='headless'):
    o,t=kit([{"action":"open","new":True,"id":id,"mode":mode,"ramWaitS":15,**({"path":path} if path else {})}])
    m=re.search(r'pid=(\d+)',o); print(f'open {t:.1f}s',o.splitlines()[-2][:200] if m else o[-600:]); 
    if not m: sys.exit(1)
    return int(m.group(1))
class FT(ctypes.Structure): _fields_=[('l',w.DWORD),('h',w.DWORD)]
K.GetProcessTimes.argtypes=[w.HANDLE]+[ctypes.POINTER(FT)]*4
def cpu(S):
    a=[FT() for _ in range(4)]; K.GetProcessTimes(S.h,*[ctypes.byref(x) for x in a]); return sum((x.h<<32|x.l)/1e7 for x in a[2:])
def cores(S,name,sec=4):
    c=cpu(S); t=time.time(); time.sleep(sec); print(f'   cpu {name}: {(cpu(S)-c)/(time.time()-t):.2f} cores')
