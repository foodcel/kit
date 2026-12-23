# THE CRASH PLAYER. DESIGN part 3 on paper: how a job saves, publishes, survives the tool's death and is sent twice. No Studio, no file, no clock.
# Every kind of job, with every pair of troubles at every step (TROUBLES), then many runs with three to six. After each run it looks from outside, like the exam:
# is anybody's work gone, something saved or sent twice or never, an answer a lie, a refusal without a reason, a file left behind?
# Not in it: a full disk, a file another program holds, two hubs with two homes, whether the real program keeps these rules. The exam asks those (rows 11 to 15 and 23).
# usage: crash.py [seconds for the many runs, default 15]     the rules as they are: must find nothing
#        crash.py teeth [first] [last]                        leaves out one rule after the other: must find something each time, or that rule is not needed
import sys,time,random,multiprocessing as mp
from collections import Counter
RULES={
 'copy':'the place\'s fingerprint is taken from the copy the job works on, not from the file a moment later',
 'once':'a line before a part that reaches outside; after a death such a job is not run again',
 'clean':'files beside a target that belong to no commit are taken away at the next start',
 'commit':'all new files lie beside their targets, then one line names them all: from then on the job is finished, never run again',
 'unchanged':'a target whose new bytes are the old ones is left out of the commit',
 'look':'after each replace: is what Windows pushed aside what we expected?',
 'two moves':'a replace is two moves; a death between them leaves no file at all, so the next start makes the second move',
 'no overwriting':'the second move never overwrites: somebody may have saved in the gap',
 'back':'the decision to take everything back is a line of its own, before the first file goes back',
 'newest':'somebody saved while we were taking ours out: his stays, not the older one',
 'saved':'a line when all are in and looked at: from then on the targets are not touched again',
 'stop':'after the commit line a stop comes too late for the files; it only takes back a publish that has not been sent',
 'one at a time':'while one commit is open nobody else commits, and nobody copies a place',
 'goes on':'after a death behind `saved` the publish in the job\'s text still happens; giving the answer is not enough',
 'stored':'what goes live is the tested file from the job\'s folder, not what lies at its place by then',
 'asks':'a place that is not on the owner\'s list waits for his yes',
 'sent':'a line before each upload; without an answer nobody sends it again but the owner',
 'newest wins':'to one place one upload at a time; once a newer one has asked or been sent, an older one is not asked for or sent any more',
 'three deaths':'a job that has seen the tool die three times before its commit ends as BROKEN',
 'number':'a call that waits while the tool dies asks the next one by the job\'s number',
 'own save':'the same text sent again joins its job when the place is as the job found it OR as its own save left it',
 'same content':'and only then',
 'newer call':'on changed content an older job that has done nothing outside its copy is ended',
 'not twice':'one that has is not repeated: the call gets that one\'s answer, marked as older than the change; only the next call runs it again',
 'kept: first one':'a kept job that goes on compares its target with the place as its FIRST call found it, not as it lies there now',
 'kept: own save':'and from the moment its own save has passed, with what that save left',
 'kept: own file':'each call of a kept job leaves its place in a file of its own: one that dies starts again from what the call BEFORE it left',
}
OFF=set(); on=lambda r:r not in OFF
KINDS={ # targets, publish, web, fails, targets it leaves as they are
 'save':(('a',),'',0,0,()),'a new file':(('n',),'',0,0,()),'two files':(('a','b'),'',0,0,()),'two files, one unchanged':(('a','b'),'',0,0,('a',)),'to a test place':(('a',),'listed',0,0,()),
 'to a live place':(('a',),'asks',0,0,()),'only publish':((),'asks',0,0,()),'only to a test place':((),'listed',0,0,()),'web, then save':(('a',),'',1,0,()),'fails':(('a',),'',0,1,()),
 'a kept job goes on, twice':(('a',),'',0,0,()),'two jobs, one file':(('a',),'',0,0,()),'two jobs, one test place':((),'listed',0,0,()),'two jobs, one live place':((),'asks',0,0,())}
TWO=[k for k in KINDS if k[:8]=='two jobs']; KEPT='a kept job goes on, twice'          # its first call is over: it changed the place and saved nothing. Now `kit do j0` with a save, and once more
TROUBLES={'kill':'the tool is killed','x':'somebody saves the place','y':'somebody saves the second or new file','undo':'somebody puts the old place back','again':'the agent\'s shell dies, it sends the job again',
 'fix':'the shell dies, the agent repairs the place and sends again','stop':'the agent stops its job','switch':'the other job goes on'}

class Call:
    "an agent that waits for an answer. must: the state of the place that the answer has to be about"
    def __init__(c,text,must=(),again=False): c.text=text; c.must=must; c.again=again; c.num=c.job=c.answer=c.saw=None; c.asks=True; c.older=False
class World:
    "a, b, n: files of the owner. a~1.new, .old, .out: what job 1 has beside a. A state is the list of what was done to it"
    def __init__(w,kind,yes,lost):
        w.kind=kind; w.lost=lost; w.disk={'a':('old',),'b':('old b',)}; w.last=dict(w.disk); w.folder={}; w.log={}; w.live=[]; w.web=Counter(); w.taken=set(); w.stops=set()
        w.calls=[Call('tree')]+([Call('bush')] if kind in TWO else []); w.turn=False; w.forget()
        w.kills=0; w.n=0; w.theirs=[]; w.newest={}; w.again=Counter(); w.knew=Counter(); w.was=set(); w.bad=[]; w.said={}; w.runs=Counter()                    # only the judge reads these
    def forget(w): w.owner={}; w.parked=set(); w.mem={}                                                                # lives in the tool's memory only
    def writes(w,t,c):
        if w.disk.get(t) in w.theirs: w.theirs.remove(w.disk[t])                                                       # what people overwrite themselves is not the tool's doing
        w.disk[t]=w.newest[t]=c; w.theirs.append(c); return c
    def someone(w,t,word):
        if t not in w.disk: w.free()
        w.n+=1; return w.writes(t,(w.disk.get(t) or w.last.get(t,()))+(f'{word}{w.n}',))
    def free(w):
        for c in w.calls: c.must=()                                                                                    # somebody put an older state over the agent's repair
    def happens(w,e):
        c=next((c for c in w.calls if c.answer is None),None)
        if e=='x': w.someone('a','x')
        elif e=='y': w.someone('n' if w.kind=='a new file' else 'b','y')
        elif e=='undo': w.writes('a',('old',)); w.free()
        elif e=='switch': w.turn=True
        elif e=='stop':
            if c and c.job and not c.older: w.stops.add(c.job)                                                        # a call of its own, that asks again when the tool dies
        elif c: w.calls.remove(c); w.calls.append(Call(c.text,w.someone('a','fix') if e=='fix' else c.must,True))
def end(w,j,o):
    if 'end' in w.log[j]: w.bad.append('two ends')
    w.log[j]['end']=o; yield
def left(w,j):
    "what the calls of a kept job before j have left: its place, and what lies in the file as far as this job knows"
    place,found=('old','first 0'),('old',)
    for k in sorted(w.log):
        if k<j and w.log[k].get('end') in('OK','FAIL'):
            place=w.folder[k,'live']
            if 'saved' in w.log[k]: found=place
    return place,found
def mine(w,j): return [n for n in w.disk if f'~{j}.' in n]
def is_open(L): return 'commit' in L and not {'saved','end'}&set(L)
def others_commit(w,j): return on('one at a time') and any(is_open(L) for k,L in w.log.items() if k!=j)

def put(w,j,t,old,new):
    "our new file to its target t; True: it is in, and nobody's work was pushed aside"
    N,O=f'{t}~{j}.new',f'{t}~{j}.old'
    if N in w.disk and O in w.disk and t not in w.disk and not on('two moves'): return False
    if N in w.disk and O not in w.disk:
        if w.disk.get(t)!=old: return False
        yield                                                       # between this look and the move somebody may save
        if old is not None:
            if t not in w.disk: return False
            w.disk[O]=w.disk.pop(t); yield                          # move 1. A death here: no file at its place
    if N in w.disk:
        if t in w.disk and on('no overwriting'): return False
        w.disk[t]=w.disk.pop(N); w.was.add((j,t)); yield            # move 2
    return w.disk.get(O)==old or not on('look')
def undo(w,j,t,new):
    "takes ours out again; at t then lies somebody's newest, or what was there before"
    N,O,T=(f'{t}~{j}.{x}' for x in ('new','old','out'))
    if N not in w.disk and T not in w.disk and w.disk.get(t)==new:
        yield
        if t in w.disk: w.disk[T]=w.disk.pop(t); yield
    if t not in w.disk and on('two moves'):
        b=next((x for x in ((T,O) if on('newest') else (O,T)) if w.disk.get(x) not in (None,new)),None)
        if b: w.disk[t]=w.disk.pop(b); yield
def tidy(w,j):
    for n in mine(w,j): w.folder[j,n]=w.disk.pop(n); yield
def clean(w,j):
    for n in mine(w,j): del w.disk[n]; yield
def ask(w,j):
    "waits for the owner; None: nobody wants it any more"
    w.parked.add(j)
    while j not in w.owner and not over(w,j): yield 'park'
    w.parked.discard(j); return None if over(w,j) else w.owner.pop(j,None)
def over(w,j):
    "why this publish is not wanted any more"
    L=w.log[j]
    if on('newest wins') and any(K.get('order',0)>L['order'] and {'asks','sent'}&set(K) for K in w.log.values()): return 'a newer one'
    return 'stopped' if j in w.stops and on('stop') and 'sent' not in L else ''
def publish(w,j):
    L=w.log[j]; p=KINDS[w.kind][1]
    if not p: yield from end(w,j,'OK'); return
    while True:
        opened='sent' in L; so='may be live' if opened else 'not published'                   # opened: sent before, and nobody knows whether it landed
        if over(w,j): yield from end(w,j,f'OK, {so}: {over(w,j)}'); return
        if opened or p=='asks' and on('asks'):
            if not opened and 'asks' not in L: L['asks']=1; yield
            yes=yield from ask(w,j)
            if not yes: yield from end(w,j,f'OK, {so}: {"the owner said no" if yes is False else over(w,j)}'); return
            if opened: w.again[j]+=1
        while on('newest wins') and any('sent' in K and 'end' not in K and k!=j and k not in w.parked for k,K in w.log.items()): yield 'wait'
        if over(w,j): continue
        if on('sent'): L['sent']=1; yield
        w.live.append((j,w.folder[j,'live'] if on('stored') else w.disk.get('a'))); yield
        if not w.lost: break
        w.lost=False                                                # its answer never comes
    yield from end(w,j,'OK')
def road(w,j):
    "the life of one job. After a death it starts at the top again and reads on the disk how far it came"
    targets,_,web,fails,same=KINDS[w.kind]; L=w.log.get(j,{}); kept=w.kind==KEPT
    if 'commit' not in L:
        if 'once' in L or L.get('deaths',0)>2: yield from end(w,j,'BROKEN'); return
        if not L:
            while 'a' not in w.disk or others_commit(w,j): yield 'wait'
            w.folder[j,'copy'],w.folder[j,'found']=left(w,j) if kept else (w.disk['a'],)*2; yield
            f={t:w.disk.get(t) for t in targets}
            if 'a' in f and on('kept: first one' if kept else 'copy'): f['a']=w.folder[j,'found'] if on('kept: own save') or not kept else ('old',)
            L=w.log[j]={'text':w.mem[j],'begin':f}; yield
        new=w.folder[j,'live']=(w.folder[j,'copy'] if on('kept: own file') else w.folder.get((0,'one file'),w.folder[j,'copy']))+(f'{L["text"]} {j}',); w.runs[j]+=1; yield
        if kept and not on('kept: own file'): w.folder[0,'one file']=new; yield
        if web:
            if on('once'): L['once']=1; yield
            w.web[j]+=1; yield
        if fails: yield from end(w,j,'FAIL'); return
    C=L.get('commit') or {t:(L['begin'][t],L['begin'][t] if t in same else w.folder[j,'live']) for t in targets if not(t in same and on('unchanged'))}
    if 'commit' not in L:
        for t,(_,new) in C.items(): w.disk[f'{t}~{j}.new']=new; yield
        while others_commit(w,j): yield 'wait'
        L['order']=1+max(K.get('order',0) for K in w.log.values())
        if on('commit'): L['commit']=C; yield
    if not {'saved','back'}&set(L):
        ok=all(w.disk.get(t)==old for t,(old,_) in C.items() if f'{t}~{j}.new' in w.disk and f'{t}~{j}.old' not in w.disk)     # first look at all, then touch the first
        for t,(old,new) in C.items(): ok=ok and (yield from put(w,j,t,old,new))
        if ok and on('saved'): L['saved']=1; yield
        if not ok and on('back'): L['back']=1; yield
    else: ok='saved' in L
    if not ok:
        for t,(_,new) in C.items(): yield from undo(w,j,t,new)
        yield from tidy(w,j); yield from end(w,j,'FAIL'); return
    yield from tidy(w,j); L['commit']=C
    if j in w.born and not on('goes on') and not {'asks','sent'}&set(L): yield from end(w,j,'OK'); return
    yield from publish(w,j)
def submit(w,c,roads):
    "which job does this call get?"
    if c.num in w.log and on('number'): return c.num
    for j in sorted(set(w.log)|set(w.mem),reverse=True):
        L=w.log.get(j,{'text':w.mem.get(j)})
        if L['text']!=c.text: continue
        if j in w.taken: break
        now=w.disk.get('a'); its=w.folder.get((j,'found'))
        if its is None or now is None or now==its or not on('same content') or (on('own save') and now==L.get('commit',{}).get('a',(0,0))[1]): return j
        if {'commit','once'}&set(L):
            if on('not twice'): c.older=True; c.saw=now; return j
        elif on('newer call'):
            roads.pop(j,None)
            if j in w.log and 'end' not in L: L['end']='FAIL, a newer call'; roads[j]=clean(w,j)
        break
    j=1+max([0,*w.log,*w.mem]); w.mem[j]=c.text; return j
def answers(w):
    "one step after a job has ended (or waits for the owner, when the call is about a newer state) its answer goes out"
    for c in list(w.calls):
        L=w.log.get(c.job,{})
        if c.answer is None and ('end' in L or c.older and c.job in w.parked):
            c.answer=L.get('end','asks'); w.taken.add(c.job)
            if w.kind==KEPT and c.text=='tree' and not c.older: w.calls.append(Call('bush'))                            # the same agent's next call
            if c.older: w.knew[c.text]+=1; c.answer='WAIT, from before the change: '+c.answer; w.calls.append(Call(c.text,c.must,True))       # now the agent knows, and sends it once more
            return True
def life(w):
    "one life of the tool: what is unfinished on the disk, and what the calls want"
    roads={j:road(w,j) for j in sorted(w.log,key=lambda j:(not is_open(w.log[j]),j)) if 'end' not in w.log[j]}; w.born=set(roads)
    for j,L in w.log.items():
        if 'commit' in L: continue
        if 'end' not in L and on('three deaths'): L['deaths']=L.get('deaths',0)+1
        if on('clean'): yield from clean(w,j)
    while True:
        for c in w.calls:
            if c.asks:
                c.asks=False; c.job=submit(w,c,roads)
                if c.job not in roads and 'end' not in w.log.get(c.job,()): roads[c.job]=road(w,c.job)
        for j in w.stops&(set(w.log)|set(w.mem)):
            L=w.log.get(j)
            if L is None: L=w.log[j]={'text':w.mem[j],'begin':{}}; w.folder.setdefault((j,'copy'),()); w.folder.setdefault((j,'found'),())
            if 'end' not in L and ('commit' not in L or not on('stop')): L['end']='FAIL, stopped'; roads[j]=clean(w,j)
        if w.turn and len(roads)>1: j=next(iter(roads)); roads[j]=roads.pop(j)
        w.turn=False; busy=answers(w)
        for j in () if busy else list(roads):
            r=next(roads[j],'over')
            if r=='over': del roads[j]
            if r not in('park','wait'): busy=True; break
        yield '' if busy or any(c.asks for c in w.calls) else 'idle'

def judge(w):
    bad=w.bad; there={*w.disk.values(),*w.folder.values()}; targets,pub,web,fails,_=KINDS[w.kind]
    if any(x not in there for x in w.theirs): bad.append('somebody\'s work is gone')
    if not {'a','b'}<=set(w.disk): bad.append('a file is gone from its place')
    if any('~' in n for n in w.disk): bad.append('a file is left beside a target')
    for t,c in w.newest.items():
        if (w.disk.get(t) or ())[:len(c)]!=c and (t=='a' or not any(L.get('end','')[:2]=='OK' and L['begin'].get(t)==c for L in w.log.values())): bad.append('somebody\'s newest save is not at its place')
    want=0 if fails or w.newest or w.stops or w.kills>=(1 if web else 3) else 2 if w.kind==KEPT or w.kind in TWO and pub else 1
    if sum(L.get('end','')[:2]=='OK' for L in w.log.values())<want: bad.append('refused, and nobody had touched anything')
    for text in ('tree','bush'):
        js=[j for j in w.log if w.log[j]['text']==text]; may=1+w.knew[text]; ups=[j for j,_ in w.live if j in js]
        if sum(x.split()[0]==text for x in w.disk.get('a',()))>may: bad.append('saved twice, and nobody asked for it')
        if sum(w.web[j] for j in js)>may: bad.append('the web was asked twice')
        if len(ups)>may+sum(w.again[j] for j in js): bad.append('published twice')
    ups=[w.log[j]['order'] for j,_ in w.live]
    if ups!=sorted(ups): bad.append('an older state went live after a newer one')
    if any(n>3 for n in w.runs.values()): bad.append('a job that kills the tool runs again and again')
    for j,L in w.log.items():
        o=L.get('end'); new=w.folder.get((j,'live')); up=[c for k,c in w.live if k==j]; T=[t for t,(old,x) in L.get('commit',{}).items() if old!=x]; said=w.said.get(j,[])
        if len(up)>sum(said)+(pub=='listed'): bad.append('live without the owner\'s yes')
        if o and 'said no' in o and said[-1:]!=[False]: bad.append('the answer says he said no, but he did not')
        if not o: bad.append('a job without an end'); continue
        if o[:2]=='OK':
            if any((j,t) not in w.was for t in T): bad.append('OK, but not saved')
            if pub and o=='OK' and not up: bad.append('OK, but never published')
            if any(c!=new for c in up): bad.append('another file than the tested one went live')
            if any(w.folder.get((j,f'{t}~{j}.old'))!=(w.folder[j,'found'] if t=='a' else L['begin'][t]) for t in T): bad.append('OK, but somebody\'s save was pushed aside')
        elif up or any(w.disk.get(t)==new for t in T if new): bad.append(o[:4]+', but it is saved or live')
    for c in w.calls:
        if c.answer is None: bad.append('an agent without an answer')
        elif c.older and not c.again: bad.append('an agent that only waited hears that its job is too old')
        elif c.older and c.saw==w.folder[c.job,'live']: bad.append('says somebody changed the place, but that was the job\'s own save')
        elif c.answer[:2]=='OK' and w.folder[c.job,'copy'][:len(c.must)]!=c.must and not any(v[:len(c.must)]==c.must for (_,n),v in w.folder.items() if n[-4:] in('.old','.out')): bad.append('OK for the state before the repair')
    return bad
def play(kind,yes,lost,events):
    w=World(kind,yes,lost); t=life(w); n=0; ev=list(events)
    while n<400:
        while ev and ev[0][0]<=n:
            e=ev.pop(0)[1]
            if e!='kill': w.happens(e); continue
            w.kills+=1; w.forget(); t=life(w)
            for c in w.calls:
                if c.answer is None: c.asks=True; c.num=c.job if c.job in w.log else None; c.older=c.older and c.num is not None     # a waiting call keeps what it was told
        r=next(t); n+=1; w.last.update({k:v for k,v in w.disk.items() if '~' not in k})
        if r!='idle': continue
        if w.parked: j=max(w.parked); w.owner[j]=yes; w.said.setdefault(j,[]).append(yes)                                 # the newest question first: the worst order
        elif ev: n=ev[0][0]
        else: return judge(w),n
    return ['it never ends'],n

def cases(): return [(k,yes,lost) for k,(_,p,*_) in KINDS.items() for yes in ((True,False) if p else (True,)) for lost in ((False,True) if p else (False,))]
def troubles(kind): return [e for e in TROUBLES if (e!='y' or kind[:9] in('two files','a new fil')) and (e!='switch' or kind in TWO)]
def pairs(a):
    "every pair of troubles at every step of one case; the second also in the steps that only exist because of the first"
    (kind,yes,lost),off,first=a; OFF.clear(); OFF.update(off); E=troubles(kind); runs=0; found={}
    def go(ev):
        nonlocal runs; bad,n=play(kind,yes,lost,ev); runs+=1
        for b in bad: found.setdefault(b,(kind,yes,lost,ev))
        return n
    for s in range(go([])+1):
        for e in E:
            for s2 in range(s,go([(s,e)])+1):
                for e2 in E:
                    if first and found: return runs,found
                    go([(s,e),(s2,e2)])
    return runs,found
def many(a):
    "runs with three to six troubles, drawn by lot"
    seed,sec,off,first=a; OFF.clear(); OFF.update(off); R=random.Random(seed); C=cases(); runs=0; found={}; t=time.time()
    while time.time()-t<sec and not(first and found):
        k,yes,lost=R.choice(C); E=troubles(k); s=0; ev=[]
        for _ in range(R.randint(3,6)): s+=R.choice((0,0,1,1,2,3,5,8)); ev.append((s,R.choice(E)))
        runs+=1; bad=play(k,yes,lost,ev)[0]
        while first and bad:                                        # leave out one trouble after the other, as long as it still goes wrong
            less=next((x for x in (ev[:i]+ev[i+1:] for i in range(len(ev))) if play(k,yes,lost,x)[0]),None)
            if less is None: break
            ev=less; bad=play(k,yes,lost,ev)[0]
        for b in bad: found.setdefault(b,(k,yes,lost,ev))
    return runs,found
def show(found):
    for b,(k,yes,lost,ev) in found.items(): print(f'      {b}: "{k}"{"" if yes else ", the owner says no"}{", an answer lost" if lost else ""}; '+('; '.join(f'step {s}: {TROUBLES[e]}' for s,e in ev) or 'without any trouble'))
if __name__=='__main__':
    t=time.time(); C=cases(); teeth=sys.argv[1:2]==['teeth']; none=0
    with mp.Pool(6) as P:
        for r in (list(RULES)[slice(*(int(x) for x in (sys.argv+['0',str(len(RULES))])[2:4]))] if teeth else []):
            f={}
            for _,g in P.map(many,[(i,3,(r,),True) for i in range(6)]): f={**g,**f}
            for _,g in ([] if f else P.imap_unordered(pairs,[(c,(r,),True) for c in C])): f={**g,**f}
            f=dict(sorted(f.items(),key=lambda x:len(x[1][3])))
            print(('caught ' if f else 'NOTHING')+f'  without "{r}": {RULES[r]}'); show(dict(list(f.items())[:1])); none+=not f; sys.stdout.flush()
        if teeth: print(f'{none} rules that nobody would miss, {time.time()-t:.0f} s'); sys.exit(bool(none))
        res=P.map(pairs,[(c,(),False) for c in C],1); more=P.map(many,[(i,float((sys.argv+['15'])[1]),(),False) for i in range(6)])
    f={k:v for _,g in res+more for k,v in g.items()}; print(f'{sum(r for r,_ in res):,} runs with up to two troubles, all there are; {sum(r for r,_ in more):,} with three to six; {time.time()-t:.0f} s. Found: {len(f) or "nothing"}'); show(f); sys.exit(bool(f))
