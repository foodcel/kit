# One link helper that outlives everybody: it holds the writing end of its own input, so its input never ends, whoever dies.
# usage: forever.py          starts it if none of ours lives, prints its number     forever.py end   ends it, if no Studio hangs on it
import sys,os,msvcrt; sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from link import *
sys.path.append(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/fit'); import flags
from turn import born
NOTE='C:/tmp/kit-new/forever.txt'
def ours():
    try: p,b=map(int,open(NOTE).read().split())
    except (OSError,ValueError): return 0
    return p if born(p)==b else 0
def start():
    if ours(): return ours()
    r,wr=os.pipe(); os.set_inheritable(r,True); os.set_inheritable(wr,True)
    os.write(wr,b'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"kit","version":"1"}}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
    a=subprocess.STARTUPINFO(); a.lpAttributeList={'handle_list':[msvcrt.get_osfhandle(r),msvcrt.get_osfhandle(wr)]}
    for flags in (0x08000000|0x01000000|0x4000,0x08000000|0x4000):          # out of the shell's job (F146); Windows may refuse that
        try: p=subprocess.Popen([os.path.join(os.path.dirname(flags.exe('fps60+nopack')),'StudioMCP.exe'),'--stdio'],stdin=r,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=flags,close_fds=True,startupinfo=a); break
        except PermissionError: print('stays in the job of this shell: Windows refuses to let it out')
    os.close(r); os.close(wr); open(NOTE,'w').write(f'{p.pid} {born(p.pid)}'); return p.pid
if __name__=='__main__':
    if sys.argv[1:]==['end']:
        p=ours()
        if p and owner()==p and on_port(): sys.exit(f'{len(on_port())} Studios hang on it: not now')
        if p: h=K.OpenProcess(0x101001,False,p); K.TerminateProcess(w.HANDLE(h),1)
        print('ended' if p else 'none')
    else: p=start(); print('forever',p,'| owner of the port',owner())
