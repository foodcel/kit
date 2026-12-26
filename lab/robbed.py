"""Another Roblox program takes away what a Studio's game made at run time (F390): does the game go on?
python -I -X utf8 robbed.py <exe> <empty folder>      about 20 s, 1.6 GB. Touches only the folder of its own Studio.
Does what a player does a minute after its start, but ten times a second: deletes each file that can be deleted. Red when Studio needs a second
try, or when one of 200 meshes that a script made is not the same any more when it is read again: then Roblox no longer knows our switch."""
import glob, json, os, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here = sys.argv[1], os.path.abspath(sys.argv[2]); home = here + '/home'
JOB = '''--@ job robbed
--@ server max=60s
local assets, all = game:GetService("AssetService"), Instance.new("Folder")
all.Name, all.Parent = "Made", workspace
for i = 1, 200 do
	local mesh = assets:CreateEditableMesh()
	local corners = table.create(i + 2)
	for k = 1, i + 2 do corners[k] = mesh:AddVertex(Vector3.new(math.sin(k), math.cos(k), k / 50) * 4) end
	for k = 3, i + 2 do mesh:AddTriangle(corners[1], corners[k - 1], corners[k]) end
	local result, kept = assets:CreateDataModelContentAsync(Content.fromObject(mesh))
	mesh:Destroy()
	assert(result == Enum.CreateContentResult.Success, result)
	local part = assets:CreateMeshPartAsync(kept, { CollisionFidelity = Enum.CollisionFidelity.Box })
	part.Name, part.Anchored, part.Position, part.Parent = tostring(i), true, Vector3.new(i % 20 * 8, 6, i // 20 * 8), all
	if i % 10 == 0 then task.wait() end
end
return #all:GetChildren()
--@ wait 5s
--@ server max=60s
local same = 0
for _, part in workspace.Made:GetChildren() do
	local mesh = game:GetService("AssetService"):CreateEditableMeshAsync(part.MeshContent)
	if #mesh:GetFaces() == tonumber(part.Name) then same += 1 end
	mesh:Destroy()
end
return same .. " are the same"
'''
def read(path):
    try: return json.load(open(path, encoding='utf-8'))
    except (OSError, ValueError): return {}
assert not os.path.exists(home), 'an empty folder, please'
os.makedirs(home); shutil.copy2(exe, here + '/kit.exe'); env = {**os.environ, 'KIT_HOME': home, 'ROOM_THREAD_ID': 'robbed'}
def kit(*a, **k): return subprocess.Popen([here + '/kit.exe', *a], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8', **k)
with turn(gb=2, minutes=3, who='robbed', core=True):
    t0 = time.time(); gone = 0; stay = set(); tries = ''
    try:
        ask = kit('do', 'blank', stdin=subprocess.PIPE); ask.stdin.write(JOB); ask.stdin.close()
        while not os.path.exists(home + '/jobs/1/answer.json') and len(tries) < 2 and time.time() - t0 < 150:
            for s in read(home + '/now.json').get('studios', []):
                for f in glob.glob(f"{os.environ['LOCALAPPDATA']}/Roblox/rbx-storage-sc/{s['pid']}/**/*", recursive=True) if s.get('job') else []:
                    try: os.path.isfile(f) and (os.remove(f), gone := gone + 1)
                    except OSError: stay.add(os.path.basename(f))
            tries = open(home + '/jobs/1/tries').read().strip() if os.path.exists(home + '/jobs/1/tries') else ''
            time.sleep(0.1)
    finally:
        kit('stop', 'j1').wait(60); open(home + '/pause', 'w').close()
a = read(home + '/jobs/1/answer.json'); good = a.get('verdict') == 'OK' and len(tries) == 1 and '200 are the same' in json.dumps(a)
print(f"{time.time() - t0:.0f} s, {a.get('verdict')}, try {tries}: {a.get('why') or [p['value'] for p in a.get('parts', [])]}\n{gone} files taken away, not deletable: {sorted(stay)}\n{'ALL RIGHT' if good else 'WRONG'}")
sys.exit(not good)
