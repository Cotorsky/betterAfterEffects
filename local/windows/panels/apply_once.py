from pathlib import Path
import copy,json,sys,os,hashlib,time,traceback
wd=Path(__file__).resolve().parent
root=wd.parent.parent
assert root.name=='BAE' and root==Path(os.environ['LOCALAPPDATA'])/'BAE'
state=root/'State'
job=wd/'ready'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def atomic(p,b):
 tmp=p.with_name('.'+p.name+'.BAEpanel-'+str(os.getpid())+'.tmp')
 with tmp.open('xb') as f:f.write(b);f.flush();os.fsync(f.fileno())
 tmp.replace(p)
def geo(node,rect=(0,0,1,1)):
 if 'frame' in node:
  f=node['frame']
  yield tuple(f['tabs']),tuple(round(x,5) for x in rect),bool(f.get('stacked')),bool(f.get('collapsed')),bool(f.get('small_tabs'))
  return
 s=node['split'];a=int(s['axis']=='Column')
 start=rect[a];total=sum(s['sizes'])
 for c,w in zip(s['children'],s['sizes']):
  r=list(rect);r[a]=start;start+=(rect[a+2]-rect[a])*w/total;r[a+2]=start
  yield from geo(c,tuple(r))
def frames(node):
 if 'frame' in node:yield node['frame']
 else:
  for c in node['split']['children']:yield from frames(c)
def merge(source):
 old=read(wd/'backup/workspaces.json')['data']
 target=read(job/'state/workspaces.json')['data']
 new=copy.deepcopy(source)
 d=new['data']; applied=[];skipped=[]
 for k,s in target['custom'].items():
  if k not in d['custom'] or d['custom'][k]['title']!=s['title']:continue
  for group in ('custom','current','saved'):
   if k not in d[group]:continue
   was=old[group][k];now=d[group][k];newlayout=target[group][k]
   if group=='custom':was,now,newlayout=was['layout'],now['layout'],newlayout['layout']
   if now.get('floating')!=was.get('floating') or list(geo(now['root']))!=list(geo(was['root'])):
    skipped.append(group+' '+s['title']);continue
   newroot=copy.deepcopy(newlayout['root'])
   for f,g in zip(frames(now['root']),frames(was['root'])):
    if f['active']!=g['active']:
     for j in frames(newroot):
      if f['tabs'][f['active']] in j['tabs']:j['active']=j['tabs'].index(f['tabs'][f['active']])
   now['root']=newroot;applied.append(group+' '+s['title'])
 return new,applied,skipped
def install():
 flag=wd/'panels-applied.json'
 if flag.exists():return
 if (state/'bae-gui.pid').exists():return
 dest=state/'workspaces.json'
 orig=dest.read_bytes()
 new,done,skip=merge(read(dest))
 scriptdir=root/'Scripts/ScriptUI Panels'
 pairs=[]
 targets={'Explode Shape Layers','TextExploder','iExpressions3'}
 for stem in sorted(targets):
  f=job/'Scripts'/(stem+'.jsxbin')
  dst=scriptdir/f.name;original=job/'Scripts/BAE originals'/f.name
  assert sha(original)==sha(wd/'backup/Scripts/ScriptUI Panels'/f.name)
  if sha(dst) not in [sha(original),sha(f)]:raise RuntimeError('Panel changed '+f.name)
  saved=scriptdir/'BAE originals'/f.name
  if saved.exists() and sha(saved)!=sha(original):raise RuntimeError('Source conflict')
  pairs.append((dst,original,saved,f))
 if (state/'bae-gui.pid').exists() or dest.read_bytes()!=orig:return
 bak=wd/'backup/before-apply.json'
 if not bak.exists():atomic(bak,orig)
 for dst,original,saved,f in pairs:
  saved.parent.mkdir(exist_ok=True)
  if not saved.exists():atomic(saved,original.read_bytes())
  atomic(dst,f.read_bytes());assert sha(dst)==sha(f)
 if (state/'bae-gui.pid').exists() or dest.read_bytes()!=orig:raise RuntimeError('Workspace in use')
 atomic(dest,json.dumps(new,ensure_ascii=False,indent=2).encode('utf8'))
 assert read(dest)==new
 atomic(flag,json.dumps(dict(time=time.strftime('%Y-%m-%d %H:%M:%S'),applied=done,kept=skip,sha256=sha(dest)),ensure_ascii=False,indent=2).encode('utf8'))
if __name__=='__main__':
 try:install()
 except Exception:
  (wd/'launch-warning.txt').write_text(traceback.format_exc(),encoding='utf-8')
  sys.exit(1)
