# THE CRASH PLAYER: the rules of lab/lost/RULES.md on paper, with a trouble at every step. No Studio, no file, no clock.
# Every kind of job with every pair of troubles at every step, then many runs with three to six. After each run it looks from outside: is anybody's work gone,
# something saved or sent twice or never, an answer a lie, a refusal without a reason, a call without an answer?
# Each line between two `yield`s is one move on the disk; between two moves anything can happen. Not in it: a full disk, a file somebody holds, whether the real program keeps the rules (lost/calls.py and lost/night.py ask that).
# usage: crash.py [seconds for the many runs, default 12]     the rules as they are: must find nothing
#        crash.py teeth [rule ...]                            leaves out one rule after the other: must find something each time, or that rule is not needed
import sys,time,random,multiprocessing as mp
from collections import Counter
RULES={
 'promise':'a job counts from one move on: its file in line/, made when its folder is whole',
 'same':'the same call finds the job whose answer nobody has read yet, and puts it into the line again',
 'read':'an answer that was printed gives the key back: the same call after it is a new job',
 'late':'a call that had begun before that answer was read gets it too, no new job',
 'own key':'a call takes away only the key of its own job',
 'older':'the job was found, but the place is neither as the job saw it nor as it left it: the answer says that it is from before the change',
 'left':'"as it left it": what its own save made is no change by somebody else',
 'line':'off the line only when the answer lies there',
 'copy':'what a save may replace are the bytes of the job\'s own copy, not what lies at the place a moment later',
 'look':'a save goes only onto exactly these bytes',
 'one move':'the file and the answer are one move: both or none',
 'first':'the first answer stands: a job that has one saves nothing any more',
 'letter':'a letter on the disk before each beginning, three at most',
 'once':'a mark before anything that leaves the copy; found there and no answer, it is not done again',
 'note':'what has been played is written down before it goes on without a Studio, and what went out behind each part',
 'stop':'`kit stop` leaves its mark before it looks what may have gone out, and a job looks for that mark after it has made its own',
 'lock':'one hub at a time',
 'fresh':'each beginning has a fresh copy of the copy',
 'goes on':'a job that goes on with another: the file has to be as THAT job left it',
 'asks':'what goes live waits for the owner\'s yes',
 'print':'his yes names what it is for, and counts once',
}
OFF=set(); on=lambda r:r not in OFF
KINDS={ # target, how often it publishes, reaches the web, fails
 'save':('a',0,0,0),'a new file':('n',0,0,0),'over another file':('b',0,0,0),'fails':('a',0,0,1),'web, then save':('a',0,1,0),'publish and save':('a',1,0,0),'only publish':('',1,0,0),'web, then publish':('',1,1,0),'to two live places':('',2,0,0),
 'goes on':('a',0,0,0),'twice on purpose':('a',0,0,0),'two jobs, one file':('a',0,0,0),'two jobs, one live place':('',1,0,0)}
TWO=[k for k in KINDS if k[:3]=='two']
TROUBLES={'kill':'the hub is killed','studio':'Studio dies','x':'somebody saves the place','y':'somebody saves the other or new file','again':'the agent\'s shell dies, it sends the same call again','twin':'the same call comes a second time while the first still runs',
 'fix':'the shell dies, the agent repairs the place and sends again','stop':'the agent stops its job','hub':'a second hub is started','switch':'the other job goes on','yes':'the owner says yes; the next time he clicks once more on the same old page'}
class Call:
    def __init__(c,text,must=(),on=None,more=False,wish=0): c.text=text; c.wish=wish or object(); c.must=must; c.on=on; c.more=more; c.job=c.answer=None; c.older=False; c.read=c.born=0
class World:
    def __init__(w,kind,yes,lost):
        w.kind=kind; w.no=not yes; w.lost=lost; w.disk={'a':('old',),'b':('old b',)}; w.jobs={}; w.same={}; w.line={}                                    # the disk
        w.live=[]; w.web=Counter(); w.runs=Counter(); w.calls=[Call('tree',more=kind=='twice on purpose')]+([Call('bush')] if kind in TWO else []); w.gone=[]; w.hubs=[Hub(w)]; w.n=w.now=0; w.last={}; w.turn=w.dead=False
        w.theirs=[]; w.newest={}; w.kills=0; w.bad=[]; w.may=Counter(tree=1,bush=1); w.asked=[]; w.saw=None; w.was=set(); w.stopped=False; w.open=set(); w.doubt=set()    # only the judge and the owner read these
    def someone(w,t,word):
        if w.disk.get(t) in w.theirs: w.theirs.remove(w.disk[t])                                       # what people overwrite themselves is not the tool's doing
        w.n+=1; c=w.disk.get(t,())+(f'{word}{w.n}',); w.disk[t]=w.newest[t]=c; w.theirs.append(c); return c
    def sees(w):
        w.saw=next(((j,J['asks']) for j,J in w.jobs.items() if 'asks' in J and 'yes' not in J and 'answer' not in J),None); return w.saw
    def says(w):
        j,q=w.saw; w.jobs[j]['yes']='no' if w.no else q; w.asked.append((j,q))
    def happens(w,e):
        c=next((c for c in w.calls if c.answer is None),None)
        if e in('kill','studio'): w.kills+=1; w.doubt|=w.open
        if e=='kill': w.hubs=[Hub(w)]
        elif e=='studio': w.dead=True
        elif e=='hub' and not on('lock'): w.hubs.append(Hub(w))                                        # with the lock it goes at once
        elif e=='x': w.someone('a','x')
        elif e=='y': w.someone('n' if w.kind=='a new file' else 'b','y')
        elif e=='switch': w.turn=True
        elif e=='yes':
            if w.saw: w.says(); w.saw=None
            elif w.sees(): w.says()
        elif e=='stop' and c and c.job: w.stopped=True; w.calls.append(stop(w,c.job))
        elif e=='twin' and c: w.calls.append(Call(c.text,c.must,c.on,wish=c.wish))
        elif e in('again','fix') and c: w.calls.remove(c); w.gone.append(c); w.calls.append(Call(c.text,w.someone('a','fix') if e=='fix' else c.must,c.on,c.more,c.wish))
def answer(w,j,says,**more):
    "makes the answer file; it can be made only once"
    J=w.jobs[j]
    if 'answer' in J and on('first'): return False
    J['answer']=says; J.update(more); w.open.discard(j); return True
def doubt(J): return ', may be out' if J['once'] else ''
def agent(w,c):
    "one call: makes the job or finds it, waits, prints"
    target,pub,out,_=KINDS[w.kind]; j=1+max(w.jobs,default=0); J=w.jobs[j]={'text':c.text,'marks':(f'{c.text} {j}',),'tries':0,'once':set()}
    if not on('promise'): w.line[j]=1; yield
    J['copy']=w.disk['a']; yield
    over=J['copy'] if on('copy') else w.disk['a']
    if c.on: O=w.jobs[c.on]; J['copy'],J['marks']=O['copy'],O['marks']+J['marks']; over=O.get('left',O['copy']) if on('goes on') else O['copy']
    J['over']=over if target in('a','') else w.disk.get(target); yield
    late=on('late') and w.last.get(c.text,(0,0))[1]>=c.born                                             # somebody read that answer while this call was on its way
    if on('same') and (c.text in w.same or late):
        old=w.last[c.text][0] if late else w.same[c.text]; del w.jobs[j]; w.line.pop(j,0); O=w.jobs[old]
        if 'answer' not in O: w.line[old]=1
        c.older=on('older') and not c.on and J['copy'] not in(O['copy'],O.get('left') if on('left') and target=='a' else None); j,J=old,O
    else:
        its={o.job for o in w.calls+w.gone if o.wish is c.wish}
        if any(0<o.read<c.born and o.job in its for o in w.calls+w.gone): w.may[c.text]+=1                      # somebody has read its answer before this one came: a new wish
        w.same[c.text]=j; yield
        w.line[j]=1
    c.job=j; yield
    while 'answer' not in J: yield 'wait'
    c.answer=J['answer']; yield
    if on('read') and (w.same.get(c.text)==j or not on('own key')): w.same.pop(c.text,0); w.last[c.text]=j,w.now
    c.read=w.now
    if c.older: w.may[c.text]+=1; w.calls.append(Call(c.text,c.must,c.on))                              # it was told: from before your change. So it sends again
    if c.more: w.may[c.text]+=1; w.calls.insert(0,Call(c.text)); w.calls[0].after=j           # quicker than a twin that still prints
class stop:
    "`kit stop`: a program of its own beside the hub"
    text='stop'; wish=None; must=(); on=None; more=older=read=False; born=1; job=None; answer='-'
    def __init__(s,w,j): s.road=s.go(w,j)
    def go(s,w,j):
        J=w.jobs[j]
        if on('stop'): J['stop']=1; yield
        out=doubt(J); yield
        answer(w,j,'FAIL, stopped'+out); yield
        J['stop']=1; w.line.pop(j,0)
def play(w,j):
    "the hub's side of one job"
    J=w.jobs[j]; target,pubs,out,fails=KINDS[w.kind]; place=None
    def end(says,**more):
        if not on('line'): w.line.pop(j,0); yield
        answer(w,j,says,**more); yield
        w.line.pop(j,0)
    if 'answer' in J: w.line.pop(j,0); return
    if 'over' not in J: yield from end('FAIL, its folder is not whole'); return
    while 'played' not in J or not on('note'):
        if 'answer' in J: return
        if 'web' in J['once'] and on('once'): yield from end('BROKEN, may be out'); return
        if J['tries']>=3: yield from end('BROKEN'); return
        if on('letter'): J['tries']+=1
        yield
        if place is None or on('fresh'): place=J['copy']
        w.runs[j]+=1; w.dead=False; place=place+J['marks']; yield
        if w.dead: continue
        if out:
            J['once'].add('web'); w.open.add(j); yield
            if 'stop' in J and on('stop'): yield from end('FAIL, stopped'); return
            w.web[j]+=1; yield
        if w.dead: continue
        if fails: yield from end('FAIL'); return
        if pubs: J['played']=place; w.open.discard(j); yield
        break
    place=J.get('played',place)
    for q in range(pubs):
        if (q,'went') in J and on('note'): continue
        while on('asks') and q not in J['once']:
            if J.get('asks')!=q: J['asks']=q; J.pop('yes',0); yield
            if 'answer' in J: return
            if J.get('yes')=='no': yield from end('FAIL, the owner said no'+doubt(J)); return
            if J.get('yes')==q or 'yes' in J and not on('print'): break
            J.pop('yes',0); yield 'idle'
        if q in J['once'] and on('once'): yield from end('FAIL, it went out before, may be out'); return
        J['once'].add(q); w.open.add(j); yield
        if 'stop' in J and on('stop'): yield from end('FAIL, stopped'); return
        J.pop('asks',0); J.pop('yes',0); yield
        w.live.append((j,q,place)); yield
        if w.lost: w.lost=False; yield from end('FAIL, no word from Roblox, may be out'); return
        J[(q,'went')]=1; w.open.discard(j); yield
    if 'answer' in J and on('first'): return
    if target and w.disk.get(target)!=J['over'] and on('look'): yield from end('FAIL, somebody changed the file'+doubt(J)); return
    if target: w.disk[target]=place; w.was.add(j)
    if not on('one move'): yield
    yield from end('OK',left=place)
def Hub(w):
    "one life of the hub"
    roads={}
    while True:
        for j in sorted(w.line):
            if j not in roads and j in w.jobs: roads[j]=play(w,j)
        if w.turn and len(roads)>1: j=next(iter(roads)); roads[j]=roads.pop(j)
        w.turn=busy=False
        for j in list(roads):
            r=next(roads[j],'over')
            if r=='over': del roads[j]
            if r!='idle': busy=True; break
        yield '' if busy else 'idle'
def judge(w):
    bad=w.bad; target,pubs,out,fails=KINDS[w.kind]; there={*w.disk.values(),*(J.get('copy') for J in w.jobs.values())}|{J.get('over') for J in w.jobs.values()}
    if any(x not in there for x in w.theirs): bad.append('somebody\'s work is gone')
    for t,c in w.newest.items():
        if (w.disk.get(t) or ())[:len(c)]!=c and not(target not in('a','') and any(w.jobs[j]['over']==c for j in w.was)): bad.append('somebody\'s newest save is not at its place')
    calm=not fails and not w.newest and not w.stopped and not w.no and not w.lost_one
    if calm and w.kills<(1 if out or pubs else 3) and not any(J.get('answer')=='OK' and J['text']!='old one' for J in w.jobs.values()): bad.append('refused, and nobody had touched anything')
    if any(n>3 for n in w.runs.values()): bad.append('a job that kills the tool runs again and again')
    for text in ('tree','bush'):
        js=[j for j,J in w.jobs.items() if J['text']==text]
        if any(sum(x.split()[0]==text for x in c)>w.may[text] for c in w.disk.values()): bad.append('saved twice, and nobody asked for it')
        if sum(w.web[j] for j in js)>w.may[text]: bad.append('the web was asked twice')
        for q in range(pubs):
            if sum(k in js and p==q for k,p,_ in w.live)>w.may[text]: bad.append('sent live twice, and nobody asked for it')
    for j,J in w.jobs.items():
        o=J.get('answer'); up=[(p,c) for k,p,c in w.live if k==j]
        if o is None:
            if any(c.job==j for c in w.calls): bad.append('a job without an answer')
            continue
        if o=='OK' and target and j not in w.was: bad.append('OK, but not saved')
        if o=='OK' and target and J.get('left')!=J['copy']+J['marks']: bad.append('OK, but what was saved is not the copy with its edits')
        if o=='OK' and len(up)!=pubs: bad.append('OK, but not sent')
        if o!='OK' and j in w.was: bad.append(o+': but it is saved')
        if o!='OK' and (up or w.web[j] and not fails) and 'may be out' not in o: bad.append(o+': but something went out')
        if o[:6]=='BROKEN' and w.kills<3 and j not in w.doubt: bad.append('BROKEN, and nothing had stood open')
        if any(c!=J['copy']+J['marks'] for _,c in up): bad.append('another file than the tested one went live')
        if any((j,p) not in w.asked or w.no for p,_ in up): bad.append('live without the owner\'s yes')
    for c in w.calls+[c for c in w.gone if c.answer]:
        if c.answer is None: bad.append('an agent without an answer'); continue
        if c.job is None: continue
        J=w.jobs[c.job]
        if c.older and c.must==() and not w.newest and w.was<={c.job}: bad.append('says somebody changed the place, but that was the job\'s own save')
        if not c.older and c.answer=='OK' and not c.on and J['copy'][:len(c.must)]!=c.must: bad.append('OK for the state before the repair')
        if c.job==getattr(c,'after',0): bad.append('asked again on purpose, and nothing was done')
    return bad
def play_all(kind,yes,lost,events):
    w=World(kind,yes,lost); ev=list(events); n=0; w.lost_one=lost
    if kind=='goes on':                                                                                 # its first call is over: it changed the place, saved it and was kept. Now another one goes on with it
        w.jobs[1]={'text':'old one','marks':('old one 1',),'tries':1,'once':set(),'copy':('old',),'over':('old',),'answer':'OK','left':('old','old one 1')}; w.disk['a']=('old','old one 1'); w.was.add(1); w.calls=[Call('tree',(),1)]
    while n<400:
        while ev and ev[0][0]<=n: w.happens(ev.pop(0)[1])
        n+=1; w.now=n; busy=False
        for c in w.calls: c.born=c.born or n
        for c in list(w.calls):                                                                         # the calls go first: they are quicker than Studio
            if not hasattr(c,'road'): c.road=agent(w,c)
            r=next(c.road,'over')
            if r=='over' and c in w.calls: w.calls.remove(c); w.gone.append(c)
            if r!='wait': busy=True; break
        if not busy:
            for h in list(w.hubs):
                r=next(h,'left')
                if r=='left': w.hubs.remove(h)
                elif r!='idle': busy=True
        if busy: continue
        if ev: n=ev[0][0]
        elif w.sees(): w.says(); w.saw=None                                                                # nothing moves any more: the owner looks at the board
        else: return judge(w),n
    return ['it never ends'],n

STOP=None                                                                                               # one of the six has found something: enough for `teeth`
def six(stop): global STOP; STOP=stop
def cases(): return [(k,yes,lost) for k,(_,p,*_) in KINDS.items() for yes in ((True,False) if p else (True,)) for lost in ((False,True) if p else (False,))]
def troubles(kind): return [e for e in TROUBLES if (e!='y' or KINDS[kind][0] in('b','n')) and (e!='switch' or kind in TWO) and (e!='yes' or KINDS[kind][1])]
def pairs(a):
    "every pair of troubles at every step of one case; the second also in the steps that only exist because of the first"
    (kind,yes,lost),off,first=a; OFF.clear(); OFF.update(off); E=troubles(kind); runs=0; found={}
    def go(ev):
        nonlocal runs; bad,n=play_all(kind,yes,lost,ev); runs+=1
        for b in bad: found.setdefault(b,(kind,yes,lost,ev)); first and STOP.set()
        return n
    for s in range(go([])+1):
        for e in E:
            for s2 in range(s,go([(s,e)])+1):
                for e2 in E:
                    if first and STOP.is_set(): return runs,found
                    go([(s,e),(s2,e2)])
    return runs,found
def many(a):
    "runs with three to six troubles, drawn by lot; what goes wrong is cut down to the troubles it needs"
    seed,sec,off,first=a; OFF.clear(); OFF.update(off); R=random.Random(seed); C=cases(); runs=0; found={}; t=time.time()
    while time.time()-t<sec and not(first and STOP.is_set()):
        k,yes,lost=R.choice(C); E=troubles(k); s=0; ev=[]
        if R.random()<.2: E=[R.choice(E)]                                                                  # the same trouble again and again: only this finds a job that is begun for ever
        for _ in range(R.randint(3,6)): s+=R.choice((0,0,1,1,2,3,5,8)); ev.append((s,R.choice(E)))
        runs+=1; bad=play_all(k,yes,lost,ev)[0]
        while bad:
            less=next((x for x in (ev[:i]+ev[i+1:] for i in range(len(ev))) if play_all(k,yes,lost,x)[0]),None)
            if less is None: break
            ev=less; bad=play_all(k,yes,lost,ev)[0]
        for b in bad: found.setdefault(b,(k,yes,lost,ev)); first and STOP.set()
    return runs,found
def show(found):
    for b,(k,yes,lost,ev) in found.items(): print(f'      {b}: "{k}"{"" if yes else ", the owner says no"}{", an answer lost" if lost else ""}; '+('; '.join(f'step {s}: {TROUBLES[e]}' for s,e in ev) or 'without any trouble'))
if __name__=='__main__':
    t=time.time(); C=cases(); teeth=sys.argv[1:2]==['teeth']; none=0
    stop=mp.Event()
    with mp.Pool(6,six,(stop,)) as Q:
        for r in (sys.argv[2:] or RULES if teeth else []):
            f={}; stop.clear()
            for _,g in Q.imap_unordered(pairs,[(c,(r,),True) for c in C]): f={**g,**f}
            for _,g in ([] if f else Q.map(many,[(i,3,(r,),True) for i in range(6)])): f={**g,**f}
            f=dict(sorted(f.items(),key=lambda x:len(x[1][3])))
            print(('caught ' if f else 'NOTHING')+f'  without "{r}": {RULES[r]}'); show(dict(list(f.items())[:1])); none+=not f; sys.stdout.flush()
        if teeth: print(f'{none} rules that nobody would miss, {time.time()-t:.0f} s'); sys.exit(bool(none))
        res=Q.map(pairs,[(c,(),False) for c in C],1); more=Q.map(many,[(i,float((sys.argv+['12'])[1]),(),False) for i in range(6)])
    f={k:v for _,g in more+res for k,v in g.items()}; print(f'{sum(r for r,_ in res):,} runs with up to two troubles, all there are; {sum(r for r,_ in more):,} with three to six; {time.time()-t:.0f} s. Found: {len(f) or "nothing"}'); show(f); sys.exit(bool(f))
