# THE CRASH PLAYER: the rules of lab/lost/RULES.md on paper, with a trouble at every step. No Studio, no file, no clock.
# Every kind of job with every pair of troubles at every step, then many runs with three to six. After each run it looks from outside: is anybody's work gone,
# something saved or sent twice or never, an answer a lie, a refusal without a reason, a call without an answer?
# Each line between two `yield`s is one move on the disk; between two moves anything can happen. Not in it: a full disk, a file somebody holds, whether the real program keeps the rules (lost/hurt.py asks that).
# usage: crash.py [seconds for the many runs, default 12]     the rules as they are: must find nothing
#        crash.py teeth                                       leaves out one rule after the other: must find something each time, or that rule is not needed
import sys,time,random,multiprocessing as mp
from collections import Counter
RULES={
 'promise':'the job counts from one move on: the promise in line/, made when copy and stamps are all there',
 'name':'the promise is named after chat, text and place and can be made only once: the same call finds the job that is there',
 'copy':'the stamp is that of the job\'s own copy, not of the file a moment later',
 'older':'the same call, but the place is neither as the job found it nor as it left it: that job is stopped, the call hears what it did and that this was before the change; nothing new runs',
 'left':'"as it left it": what its own save made is no change by somebody else',
 'look':'a save goes only onto the bytes the call saw',
 'one move':'the file, the answer and the question to the owner are one move: all or nothing',
 'once':'the first answer stands: a job that has one saves nothing any more',
 'letter':'a letter on the disk before each beginning, three at most',
 'outside':'a job that can reach outside its copy begins once',
 'lock':'one hub at a time',
 'fresh':'each beginning has a fresh copy of the copy',
 'goes on':'a job that goes on with another: the file has to be as THAT job left it',
 'asks':'a place that is not on the owner\'s list waits for his yes',
 'yes':'his yes names the job it is for',
 'sent':'what goes up is moved from ask/ to sent/ first; found there without an answer it goes back to the owner, never up again by itself',
 'newest':'one file per live place in ask/: a newer one takes the older one\'s place, also when that comes back from sent/',
 'stored':'what goes up is the tested file, not what lies at its place by then',
}
OFF=set(); on=lambda r:r not in OFF
KINDS={ # target, publish, reaches outside, fails
 'save':('a','',0,0),'a new file':('n','',0,0),'over another file':('b','',0,0),'fails':('a','',0,1),'web, then save':('a','',1,0),'to a test place':('a','listed',0,0),'to a live place':('a','asks',0,0),'only publish':('','asks',0,0),
 'goes on':('a','',0,0),'two jobs, one file':('a','',0,0),'two jobs, one test place':('','listed',0,0),'two jobs, one live place':('','asks',0,0)}
TWO=[k for k in KINDS if k[:3]=='two']
TROUBLES={'kill':'the hub is killed','studio':'Studio dies','x':'somebody saves the place','y':'somebody saves the other or new file','again':'the agent\'s shell dies, it sends the same call again','twin':'the same call comes a second time while the first still runs',
 'fix':'the shell dies, the agent repairs the place and sends again','stop':'the agent stops its job','hub':'a second hub is started','switch':'the other job goes on','yes':'the owner says yes to what he sees'}
class Call:
    def __init__(c,text,must=(),on=None): c.text=text; c.must=must; c.on=on; c.job=c.answer=None; c.older=False; c.road=None
class World:
    def __init__(w,kind,yes,lost):
        w.kind=kind; w.no=not yes; w.lost=lost; w.disk={'a':('old',),'b':('old b',)}; w.jobs={}; w.line={}; w.ask=w.sent=w.yes=None                      # the disk
        w.live=[]; w.web=Counter(); w.runs=Counter(); w.calls=[Call('tree')]+([Call('bush')] if kind in TWO else []); w.hubs=[Hub(w)]; w.n=0; w.turn=w.dead=False
        w.theirs=[]; w.newest={}; w.kills=0; w.bad=[]; w.knew=Counter(); w.asked=[]; w.was=set(); w.stopped=False                                         # only the judge reads these
    def someone(w,t,word):
        if w.disk.get(t) in w.theirs: w.theirs.remove(w.disk[t])                                       # what people overwrite themselves is not the tool's doing
        w.n+=1; c=w.disk.get(t,())+(f'{word}{w.n}',); w.disk[t]=w.newest[t]=c; w.theirs.append(c); return c
    def happens(w,e):
        c=next((c for c in w.calls if c.answer is None),None)
        if e=='kill': w.kills+=1; w.hubs=[Hub(w)]
        elif e=='studio': w.kills+=1; w.dead=True
        elif e=='hub': w.hubs.append(Hub(w))
        elif e=='x': w.someone('a','x')
        elif e=='y': w.someone('n' if w.kind=='a new file' else 'b','y')
        elif e=='switch': w.turn=True
        elif e=='yes' and w.ask: w.yes=w.ask[0]; w.asked.append(w.ask[0])
        elif e=='stop' and c and c.job: w.stopped=True; answer(w,c.job,'FAIL, stopped')
        elif e=='twin' and c: w.calls.append(Call(c.text,c.must,c.on))
        elif e in('again','fix') and c: w.calls.remove(c); w.calls.append(Call(c.text,w.someone('a','fix') if e=='fix' else c.must,c.on))
def answer(w,j,says,**more):
    "makes the answer file; it can be made only once"
    J=w.jobs[j]
    if 'answer' in J and on('once'): return False
    J['answer']=says; J.update(more); return True
def agent(w,c):
    "one call: makes the job or finds it, waits, prints"
    target,pub,out,_=KINDS[w.kind]; key=c.text
    while True:
        j=w.line.get(key)
        if j is None:
            j=1+max(w.jobs,default=0); J=w.jobs[j]={'text':c.text,'marks':(f'{c.text} {j}',),'tries':0}; J['copy']=w.disk['a']; yield
            J['found']=J['copy'] if on('copy') else w.disk['a']; J['over']=J['found'] if target in('a','') else w.disk.get(target); yield
            if c.on:
                O=w.jobs[c.on]; J['copy'],J['marks']=O['copy'],O['marks']+J['marks']
                if on('goes on'): J['over']=J['found']=O.get('left',O['over'])
            if on('name') and key in w.line: continue                                                 # another one was quicker
            w.line[key if on('name') else (key,j)]=j; yield
        J=w.jobs[j]; c.job=j; now=w.disk.get('a')
        if not c.on and now!=J['found'] and not(on('left') and target=='a' and now==J.get('left')) and on('older') and J['text']==c.text and j not in c.__dict__.get('mine',()) and c.came!=j:
            answer(w,j,'FAIL, a newer call'); c.older=True; w.knew[c.text]+=1; c.answer='WAIT, from before the change: '+J['answer']; w.line={k:v for k,v in w.line.items() if v!=j}; w.calls.append(Call(c.text,c.must,c.on)); return
        while 'answer' not in J: yield 'wait'
        c.answer=J['answer']; yield
        w.line={k:v for k,v in w.line.items() if v!=j}; return
def play(w,j):
    "the hub's side of one job"
    J=w.jobs[j]; target,pub,out,fails=KINDS[w.kind]; place=None
    while 'answer' not in J:
        if J['tries']>=(1 if out and on('outside') else 3): answer(w,j,'BROKEN'); return
        if on('letter'): J['tries']+=1
        yield
        if place is None or on('fresh'): place=J.get('copy',('a job without a place',))
        w.runs[j]+=1; w.dead=False; place=place+J['marks']; yield
        if out: w.web[j]+=1; yield
        if w.dead: continue
        if fails: answer(w,j,'FAIL'); yield; return
        if 'answer' in J and on('once'): return
        if target and w.disk.get(target)!=J.get('over') and on('look'): answer(w,j,'FAIL, somebody changed the file'); yield; return
        if target: w.disk[target]=place; w.was.add(j)
        if not on('one move'): yield
        if pub and (on('newest') or not w.ask): w.ask=(j,place,False); w.jobs[j]['wants']=True
        elif pub: w.jobs[j]['wants']=True; w.queue=getattr(w,'queue',[])+[(j,place,False)]
        J.update(says=1); answer(w,j,'OK',left=place); yield; return
def upload(w):
    "one thing at a time goes up"
    pub=KINDS[w.kind][1]
    def back():
        s,w.sent=w.sent,None
        if not w.ask or not on('newest'): w.ask=(s[0],s[1],True)
        else: w.jobs[s[0]]['published']='may be live, a newer one waits'
    if w.sent: back(); yield
    while True:
        if not w.ask and getattr(w,'queue',None): w.ask=w.queue.pop()
        if not w.ask or w.sent: yield 'idle'; continue
        j,file,opened=w.ask; go=pub=='listed' and not opened or not on('asks') or (w.yes==j if on('yes') else w.yes)
        if not go: yield 'idle'; continue
        w.yes=None
        if w.no and (opened or pub=='asks') and on('asks'): w.jobs[j]['published']='may be live' if opened else 'the owner said no'; w.ask=None; yield; continue
        if on('sent'): w.sent,w.ask=w.ask,None; yield
        w.live.append((j,file if on('stored') else w.disk.get('a'))); yield
        if w.lost:                                                                                      # its answer never comes
            w.lost=False
            if w.sent: back()
            yield; continue
        w.jobs[j]['published']='live'; w.sent=None
        if not on('sent'): w.ask=None
        yield
def Hub(w):
    "one life of the hub"
    if on('lock') and getattr(w,'hubs',None): return
    roads={}; up=upload(w)
    while True:
        for j in list(w.line.values()) if on('promise') else list(w.jobs):
            if j not in roads and 'answer' not in w.jobs[j]: roads[j]=play(w,j)
        if w.turn and len(roads)>1: j=next(iter(roads)); roads[j]=roads.pop(j)
        busy=False
        for j in list(roads):
            if next(roads[j],'over')=='over': del roads[j]; continue
            busy=True; break
        if not busy: busy=next(up)!='idle'
        yield '' if busy else 'idle'
def judge(w):
    bad=w.bad; target,pub,out,fails=KINDS[w.kind]; there={*w.disk.values(),*(J.get('copy') for J in w.jobs.values())}|({J.get('over') for J in w.jobs.values()} if target=='b' else set())
    if any(x not in there for x in w.theirs): bad.append('somebody\'s work is gone')
    for t,c in w.newest.items():
        if (w.disk.get(t) or ())[:len(c)]!=c: bad.append('somebody\'s newest save is not at its place')
    if w.kills<(1 if out else 3) and not fails and not w.newest and not w.stopped and not any(J.get('answer')=='OK' for J in w.jobs.values()): bad.append('refused, and nobody had touched anything')
    if any(n>3 for n in w.runs.values()): bad.append('a job that kills the tool runs again and again')
    for text in ('tree','bush'):
        js=[j for j,J in w.jobs.items() if J['text']==text]; may=1+w.knew[text]
        if any(sum(x.split()[0]==text for x in c)>may for c in w.disk.values()): bad.append('saved twice, and nobody asked for it')
        if sum(w.web[j] for j in js)>may: bad.append('the web was asked twice')
    for j,J in w.jobs.items():
        o=J.get('answer'); mine=[x for x in w.disk.values() if J['marks'][-1] in x]; up=[c for k,c in w.live if k==j]
        if o is None:
            if any(c.job==j for c in w.calls): bad.append('a job without an answer')
            continue
        if o=='OK' and target and j not in w.was: bad.append('OK, but not saved')
        if o=='OK' and target and J['left']!=J['copy']+J['marks']: bad.append('OK, but what was saved is not the copy with its edits')
        if o!='OK' and (j in w.was or up): bad.append(o[:6]+', but it is saved or live')
        if any(c!=J.get('left') for c in up): bad.append('another file than the tested one went live')
        if len(up)>1+sum(k==j for k in w.asked): bad.append('sent up twice, and nobody asked for it')
        if up and pub=='asks' and (w.no or j not in w.asked): bad.append('live without the owner\'s yes')
        p=J.get('published')
        if o=='OK' and pub and not up and p!='the owner said no' and not any(k>j and J2.get('wants') for k,J2 in w.jobs.items()): bad.append('OK, but never sent up')
    ups=[w.order[j] for j,_ in w.live]
    if ups!=sorted(ups): bad.append('an older state went live after a newer one')
    for c in w.calls:
        if c.answer is None: bad.append('an agent without an answer'); continue
        J=w.jobs[c.job]
        if c.older and c.must==() and not w.newest: bad.append('says somebody changed the place, but that was the job\'s own save')
        if not c.older and c.answer=='OK' and not c.on and J['copy'][:len(c.must)]!=c.must: bad.append('OK for the state before the repair')
    return bad
def play_all(kind,yes,lost,events):
    w=World(kind,yes,lost); ev=list(events); n=0; w.order={}
    if kind=='goes on':                                                                                 # its first call is over: it changed the place, saved it and was kept. Now two more go on with it
        w.jobs[1]={'text':'old one','marks':('old one 1',),'tries':1,'copy':('old',),'found':('old',),'over':('old',),'answer':'OK','left':('old','old one 1')}; w.disk['a']=('old','old one 1'); w.was.add(1); w.calls=[Call('tree',(),1)]
    for c in w.calls: c.came=None
    while n<300:
        while ev and ev[0][0]<=n: w.happens(ev.pop(0)[1])
        n+=1; busy=False
        for c in list(w.calls):                                                                         # the calls go first: they are quicker than Studio
            if c.answer is not None and c.road is None: continue
            if c.road is None: c.came=None; c.road=agent(w,c)
            r=next(c.road,'over')
            if r=='over': c.road=None
            if c.job: c.came=c.job
            if r!='wait': busy=True; break
        if not busy:
            for h in list(w.hubs):
                r=next(h,'left')
                if r=='left': w.hubs.remove(h)
                elif r!='idle': busy=True
        for j,J in w.jobs.items():
            if J.get('wants') and j not in w.order: w.order[j]=len(w.order)
        if busy: continue
        if ev: n=ev[0][0]
        elif w.ask and w.yes is None: w.yes=w.ask[0]; w.asked.append(w.ask[0])                          # nothing moves any more: the owner looks at the board
        else: return judge(w),n
    return ['it never ends'],n

def cases(): return [(k,yes,lost) for k,(_,p,*_) in KINDS.items() for yes in ((True,False) if p else (True,)) for lost in ((False,True) if p else (False,))]
def troubles(kind): return [e for e in TROUBLES if (e!='y' or KINDS[kind][0] in('b','n')) and (e!='switch' or kind in TWO) and (e!='yes' or KINDS[kind][1])]
def pairs(a):
    "every pair of troubles at every step of one case; the second also in the steps that only exist because of the first"
    (kind,yes,lost),off,first=a; OFF.clear(); OFF.update(off); E=troubles(kind); runs=0; found={}
    def go(ev):
        nonlocal runs; bad,n=play_all(kind,yes,lost,ev); runs+=1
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
    "runs with three to six troubles, drawn by lot; what goes wrong is cut down to the troubles it needs"
    seed,sec,off,first=a; OFF.clear(); OFF.update(off); R=random.Random(seed); C=cases(); runs=0; found={}; t=time.time()
    while time.time()-t<sec and not(first and found):
        k,yes,lost=R.choice(C); E=troubles(k); s=0; ev=[]
        for _ in range(R.randint(3,6)): s+=R.choice((0,0,1,1,2,3,5,8)); ev.append((s,R.choice(E)))
        runs+=1; bad=play_all(k,yes,lost,ev)[0]
        while bad:
            less=next((x for x in (ev[:i]+ev[i+1:] for i in range(len(ev))) if play_all(k,yes,lost,x)[0]),None)
            if less is None: break
            ev=less; bad=play_all(k,yes,lost,ev)[0]
        for b in bad: found.setdefault(b,(k,yes,lost,ev))
    return runs,found
def show(found):
    for b,(k,yes,lost,ev) in found.items(): print(f'      {b}: "{k}"{"" if yes else ", the owner says no"}{", an answer lost" if lost else ""}; '+('; '.join(f'step {s}: {TROUBLES[e]}' for s,e in ev) or 'without any trouble'))
if __name__=='__main__':
    t=time.time(); C=cases(); teeth=sys.argv[1:2]==['teeth']; none=0
    with mp.Pool(6) as Q:
        for r in (RULES if teeth else []):
            f={}
            for _,g in Q.imap_unordered(pairs,[(c,(r,),True) for c in C]): f={**g,**f}
            for _,g in ([] if f else Q.map(many,[(i,3,(r,),True) for i in range(6)])): f={**g,**f}
            f=dict(sorted(f.items(),key=lambda x:len(x[1][3])))
            print(('caught ' if f else 'NOTHING')+f'  without "{r}": {RULES[r]}'); show(dict(list(f.items())[:1])); none+=not f; sys.stdout.flush()
        if teeth: print(f'{none} rules that nobody would miss, {time.time()-t:.0f} s'); sys.exit(bool(none))
        res=Q.map(pairs,[(c,(),False) for c in C],1); more=Q.map(many,[(i,float((sys.argv+['12'])[1]),(),False) for i in range(6)])
    f={k:v for _,g in more+res for k,v in g.items()}; print(f'{sum(r for r,_ in res):,} runs with up to two troubles, all there are; {sum(r for r,_ in more):,} with three to six; {time.time()-t:.0f} s. Found: {len(f) or "nothing"}'); show(f); sys.exit(bool(f))
