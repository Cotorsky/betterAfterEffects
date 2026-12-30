"""Import into a new BAE profile or prepare the existing layout repair."""
import copy
import json
import os
from pathlib import Path

from read_ae import trees

mapping={
 'AEGP_PropertiesPal':'properties','AE Effects Palette':'effects','AEGP_BrushPalette':'brushes',
 'AEGP_PaintPal':'paint','AE Effect Controls':'effect_controls','AEGP_Capsules':'essential_graphics',
 'AEGP_Filler':'content_aware_fill','AE Lumetri Scopes':'lumetri_scopes','AEGP_CharacterPalette':'character',
 'AEGP_Align':'align','AEGP_ParagraphPalette':'paragraph','AE Timeline':'timeline',
 'AE Render Queue':'render_queue','AE Composition':'composition','AE Layer':'layer','AE Footage':'footage',
 'AEGP_Info':'info','AEGP_TimePal':'preview','AEGP_AudioPal':'audio','AE Project':'project',
 'AE CEP Extension-com.aemcpbridge.panel':'agent_activity',
}

def convert(wd, staged=False):
 state=wd/'ready/state' if staged else Path(os.environ['LOCALAPPDATA'])/'BAE/State'
 file=state/'workspaces.json'
 scriptdir=(wd/'backup' if staged else state.parent)/'Scripts/ScriptUI Panels'
 saved=wd/('backup' if staged else 'before')/'workspaces.json'
 basecfg=json.loads(saved.read_bytes())
 raw=copy.deepcopy(basecfg)
 d=raw['data']
 current=json.loads(file.read_bytes())['data']
 assert raw['kind']=='bae-workspaces' and raw['version']==1
 labels=['Cotorsky - WUHD','Cotorsky - WUHD 2','Cotorsky - 4K','Cotorsky - Laptop']
 assert set(current['custom'])=={'user:1','user:2','user:3','user:4'} or not current['custom']
 assert current['keymaps']==d['keymaps']
 assert all(k not in d['custom'] or d['custom'][k]['title']==labels[i] for i,k in enumerate(['user:1','user:2','user:3','user:4']))
 assert not (state/'bae-gui.pid').exists()
 # The native CEP host can open these tabs directly. Keep the source's active tab.
 issues=set(json.loads((wd/'skip.json').read_bytes())) if not staged else {'FX Console.jsx','AutoSway.jsxbin','iExpressions3.jsxbin'}
 def resolve(name):
  if name in mapping:return mapping[name]
  if name.startswith('Adobe Scripting-'):
   script=name.removeprefix('Adobe Scripting-')
   if script in issues:return
   assert (scriptdir/script).is_file()
   return 'scriptui.'+script.encode().hex()
  if name.startswith('AE CEP Extension-'):
   eid=name.removeprefix('AE CEP Extension-')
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
   chosen=resolve(active)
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
 if not staged:
  d['order']=ids+[x for x in d['order'] if x not in ids]
  d['active']=ids[0]
 assert d['keymaps']==basecfg['data']['keymaps']
 for k,v in basecfg['data']['current'].items():assert (staged and k in ids) or v==d['current'][k]
 (wd/'conversion.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf8')
 out=json.dumps(raw,ensure_ascii=False,indent=2)
 (wd/'imported-workspaces.json').write_text(out,encoding='utf8')
 temp=file.with_suffix('.cotorsky.tmp')
 assert not temp.exists()
 temp.write_text(out,encoding='utf8');temp.replace(file)

if __name__=='__main__':
 convert(Path(__file__).parent)
