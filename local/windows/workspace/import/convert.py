from read_ae import *
import json,hashlib,copy
from collections import Counter
wd=Path(__file__).parent
state=Path(os.environ['LOCALAPPDATA'])/'BAE/State'
file=state/'workspaces.json'
scriptdir=state.parent/'Scripts/ScriptUI Panels'
basecfg=json.loads((wd/'before/workspaces.json').read_text(encoding='utf-8'))
raw=json.loads(file.read_text(encoding='utf8'))
d=raw['data']
assert set(d['custom'])=={'user:1','user:2','user:3','user:4'} or not d['custom']
assert d['keymaps']==basecfg['data']['keymaps']
raw=copy.deepcopy(basecfg)
d=raw['data']
assert raw['kind']=='bae-workspaces' and raw['version']==1
labels=['Cotorsky - WUHD','Cotorsky - WUHD 2','Cotorsky - 4K','Cotorsky - Laptop']
assert all(k not in d['custom'] or d['custom'][k]['title']==labels[i] for i,k in enumerate(['user:1','user:2','user:3','user:4']))
assert not (state/'bae-gui.pid').exists()
mapping={
 'AEGP_PropertiesPal':'properties','AE Effects Palette':'effects','AEGP_BrushPalette':'brushes',
 'AEGP_PaintPal':'paint','AE Effect Controls':'effect_controls','AEGP_Capsules':'essential_graphics',
 'AEGP_Filler':'content_aware_fill','AE Lumetri Scopes':'lumetri_scopes','AEGP_CharacterPalette':'character',
 'AEGP_Align':'align','AEGP_ParagraphPalette':'paragraph','AE Timeline':'timeline',
 'AE Render Queue':'render_queue','AE Composition':'composition','AE Layer':'layer','AE Footage':'footage',
 'AEGP_Info':'info','AEGP_TimePal':'preview','AEGP_AudioPal':'audio','AE Project':'project',
 'AE CEP Extension-com.aemcpbridge.panel':'agent_activity',
}
issues=set(json.loads((wd/'skip.json').read_text(encoding='utf8')))
def resolve(name):
 if name in mapping:return mapping[name]
 if name.startswith('Adobe Scripting-'):
  script=name.removeprefix('Adobe Scripting-')
  assert (scriptdir/script).is_file()
  if script in issues:return
  return 'scriptui.'+script.encode().hex()
 if name.startswith('AE CEP Extension-'):
  eid=name.removeprefix('AE CEP Extension-')
  if eid in issues:return
  return 'cep.'+eid.encode().hex()
 if name in ['Plexus Object Panel','ConsolePanel']:return
 raise RuntimeError(name)
def scan(x):
 if 'Frame' in x:
  frame=x['Frame']
  if not frame.get('Vis'):return
  tabs=frame['TabIDs'];active=tabs[frame['CurrTab']]
  dest=[]
  for name in tabs:
   t=resolve(name)
   if not t:
    dropped.add(name);continue
   if t in dest:continue
   assert t not in seen,t
   seen.add(t);dest.append(t)
  if not dest:return
  # Keep CEP tabs in their AE split, with a working native tab in front.
  if all(t.startswith('cep.') for t in dest):
   preferred={'mattetool':'mask_interpolation','com.rendertom.flow':'smoother','com.mtmograph.motion-next':'history'}
   chosen=preferred[bytes.fromhex(dest[0][4:]).decode()]
   assert chosen not in seen
   seen.add(chosen);dest.append(chosen)
   active='native:'+chosen
  chosen=resolve(active) if not active.startswith('native:') else chosen
  if chosen not in dest:chosen=dest[0]
  entries.append((active,chosen,dest))
  return {'frame':dict(id=len(entries),tabs=dest,active=dest.index(chosen),stacked=False,collapsed=False,stack_height=None,small_tabs=False,expanded_panels=None)}
 if 'Splitter' in x:
  s=x['Splitter']
  a,b=[scan(s[k]) if s.get(k+'Vis') else None for k in ('Sub1','Sub2')]
  if a is None or b is None:return a or b
  r=s['Place'];assert 0<r<1
  return {'split':dict(axis='Row' if s['Orient'] else 'Column',children=[a,b],sizes=[r,round(1-r,9)])}
 assert 'FrameProxy' in x
ids=[];results={}
for i,(f,xml) in enumerate(trees()):
 name=xml['UserName'];assert name==labels[i]
 key='user:'+str(i+1);ids.append(key)
 entries=[];dropped=set();seen=set()
 layout=dict(root=scan(xml['TopLevelFrame-0']),floating=[])
 assert {'project','composition','timeline','effect_controls','render_queue','info','character','align','properties','paragraph','preview','lumetri_scopes'}<=seen
 d['custom'][key]=dict(title=name,keymap='ae',layout=layout)
 d['current'][key]=copy.deepcopy(layout)
 d['saved'][key]=copy.deepcopy(layout)
 print(key,name,len(entries),'groups,',len(seen),'tabs')
 results[name]={'source':str(f),'id':key,'groups':len(entries),'tabs':len(seen),'excluded':sorted(dropped),'details':entries}
d['order']=ids+[x for x in d['order'] if x not in ids]
d['active']=ids[0]
assert d['keymaps']==basecfg['data']['keymaps']
for k,v in basecfg['data']['current'].items():assert v==d['current'][k]
(wd/'conversion.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf8')
out=json.dumps(raw,ensure_ascii=False,indent=2)
(wd/'imported-workspaces.json').write_text(out,encoding='utf8')
temp=file.with_suffix('.cotorsky.tmp')
assert not temp.exists()
temp.write_text(out,encoding='utf8');temp.replace(file)
