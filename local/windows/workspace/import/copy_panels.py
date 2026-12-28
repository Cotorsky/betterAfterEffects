from read_ae import *
import shutil,hashlib,json
from collections import Counter
root=Path(os.environ['USERPROFILE'])
src=Path(os.environ['ProgramFiles'])/'Adobe/Adobe After Effects 2027/Support Files/Scripts/ScriptUI Panels'
to=Path(os.environ['LOCALAPPDATA'])/'BAE/Scripts/ScriptUI Panels'
def frames(node):
 if 'Frame' in node:yield node['Frame']
 if 'Splitter' in node:
  for sub in ('Sub1','Sub2'):
   if sub in node['Splitter'] and node['Splitter'].get(sub+'Vis'):yield from frames(node['Splitter'][sub])
names=sorted({t.removeprefix('Adobe Scripting-') for _,d in trees() for frame in frames(d['TopLevelFrame-0']) for t in frame['TabIDs'] if t.startswith('Adobe Scripting-')})
assert len(names)==10 and all(Path(t).name==t and t.endswith(('.jsx','.jsxbin')) for t in names)
files=[src/n for n in names]+[p for folder in ['AutoSway_ffx','BK_icon'] for p in (src/folder).rglob('*') if p.is_file()]
manifest=[]
for p in files:
 dst=to/p.relative_to(src); assert p.is_file() and not dst.exists()
 manifest.append({'source':str(p),'to':str(dst),'sha256':hashlib.sha256(p.read_bytes()).hexdigest()})
Path('script-manifest.json').write_text(json.dumps(manifest,indent=2),encoding='utf8')
for f in manifest:
 dst=Path(f['to']);dst.parent.mkdir(exist_ok=True,parents=True)
 shutil.copy2(f['source'],dst)
 assert hashlib.sha256(dst.read_bytes()).hexdigest()==f['sha256']
print('verified',len(manifest),'files',names)
b=json.loads(Path('before/workspaces.json').read_text())['data']
print('basis:',b.keys(),'active',b['active'],'custom',list(b['custom']),'order',b['order'],'hidden',b['hidden'])
