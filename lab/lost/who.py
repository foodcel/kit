# who owns the link's port, and which programs have a Studio or a helper open? usage: who.py [seconds to watch]
import sys,os; sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from link import *
import psutil
def rows(): return len(list(tcp()))
def up(p):
    try: q=psutil.Process(p); return f'{p} {q.name()} <- {q.ppid()} {psutil.Process(q.ppid()).name() if psutil.pid_exists(q.ppid()) else "dead"} born {time.strftime("%H:%M:%S",time.localtime(q.create_time()))}'
    except psutil.Error: return f'{p} gone'
last=None; end=time.time()+float((sys.argv+['0'])[1])
while True:
    now=(owner(),frozenset(on_port()))
    if now!=last: print(time.strftime('%H:%M:%S'),'owner',up(now[0]),'| Studios on the port',len(now[1]),"| rows in the table",rows(),flush=True); last=now
    if time.time()>=end: break
    time.sleep(.2)
print('helpers:',[up(p.pid) for p in psutil.process_iter(['name']) if p.info['name']=='StudioMCP.exe'])
