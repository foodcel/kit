import subprocess,sys,os,re
k=int(sys.argv[1]); D=f'/tmp/mut{k}'; ONLY=eval(sys.argv[2])
M=[
('pull.rs','self.ignore.truncate(before);','let _ = before;'),
('place.rs','    keep_case(&mut dom, &names);','    let _ = (&names, keep_case);'),
('surfaces.rs','if !before.contains(&pair(&maps, &pack))','if false && !before.contains(&pair(&maps, &pack))'),
('pull.rs','if changed > made {','if false && changed > made {'),
('surfaces.rs','if name == ATTRIBUTES && noted(rest)','if false && noted(rest)'),
('pull.rs','&& old.is_none() && was_folder','&& old.is_none() && was_folder && false'),
('place.rs','            && name != "Name"','            && name == "Name"'),
('pull.rs','if had_it && let','if had_it && false && let'),
('pull.rs','key(program)?.0 == key','key(program)?.0 != key + 1'),
('pull.rs','out.left.extend(place::list("left", &[&built, place])?);','let _ = place::list("left", &[&built, place])?;'),
('finish.rs','                        files.clear();\n',''),
('surfaces.rs','if new.keys().any(|n| plain(n) == plain(&name))','if false && new.contains_key(&name)'),
('tree.rs','if end.is_empty() { "_".into() } else { end.into() }','let _ = end; name'),
('place.rs','return Err(format!("this place is damaged: {name:?} is no name"));','{}'),
]
env=dict(os.environ,CARGO_TARGET_DIR=D+'/target')
for n,(f,a,b) in enumerate(M):
    if n not in ONLY: continue
    p=f'{D}/src/{f}'; s=open(p).read(); assert s.count(a)==1,(n,a,s.count(a)); open(p,'w').write(s.replace(a,b))
    r=subprocess.run('cargo test --bin kit -- surfaces 2>&1; timeout 40 cargo test --test files 2>&1',shell=True,cwd=D,env=env,capture_output=True,text=True).stdout
    open(f'/tmp/mutlog{n}','w').write(r); red=re.findall(r'^test (\S+) \.\.\. FAILED',r,re.M); print(n,f,a.strip()[:45],'->', 'BUILD '+r[-300:] if 'could not compile' in r else red or '!!! GREEN',flush=True)
    open(p,'w').write(s)
