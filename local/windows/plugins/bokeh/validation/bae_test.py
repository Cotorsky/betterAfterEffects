from pathlib import Path
import os,sys,subprocess,time,json,shutil,hashlib
base=Path(__file__).parent
loc=Path(os.environ['LOCALAPPDATA'])
home=base/'home'
ae=Path(os.environ['ProgramFiles'])/'Adobe/Adobe After Effects 2027/Support Files'
common=Path(os.environ['ProgramFiles'])/'Adobe/Common/Plug-ins/7.0/MediaCore'
stage=base/'host/Support Files/Plug-ins'
program=loc/'Programs/BAE/bae.exe'
def prepare(src):
 for sub in ['config','cache','state','data']: (home/sub).mkdir(exist_ok=True,parents=True)
 for sub in ['cache/aex-plugins.json','cache/aex-learned.json','state/footage-places','data/Decoders']:
  a,b=src/sub,home/sub
  if not b.exists():
   if a.is_dir():shutil.copytree(a,b)
   else:shutil.copy2(a,b)
 k='config/preferences.json'
 p=json.loads((src/k).read_text(encoding='utf8'))
 for d in [p,*p.values()]:
  if isinstance(d,dict) and 'disk.disk_cache_folder' in d:
   d.update({'disk.disk_cache_folder':str(home/'cache'),'agent.mcp_endpoint':False,'project.auto_save_every_enabled':False,'project.auto_save_on_render_queue':False})
 (home/k).write_text(json.dumps(p,indent=2),encoding='utf8')
def sha(f):
 with f.open('rb') as h:return hashlib.file_digest(h,'sha256').hexdigest()
def render(label,project='old.bae',comp=os.environ.get('BAE_TEST_COMP', 'Main'),frames='0-1',res='full',mode='installed',options=None):
 dest=base/label
 dest.mkdir()
 env=dict(os.environ)
 for k in ['BAE_DISABLE_CUDA_BOKEH','COTORSKY_BOKEH_STOCK','BAE_AEX_ONLY_PLUGIN_PATH','BAE_AEX_PLUGIN_PATH','BAE_CUDA_KERNEL','BAE_AEX_RUNNER']:env.pop(k,None)
 env.update(BAE_HOME=str(home),BAE_AEX_STAGED='1',BAE_CUDA_BOKEH_TRACE='1',COTORSKY_BOKEH_LOG=str(dest/'events.tsv'))
 if mode=='stage':env.update(BAE_AEX_ONLY_PLUGIN_PATH='1',BAE_AEX_PLUGIN_PATH=os.pathsep.join(map(str,[stage,common,ae/'Plug-ins'])))
 env.update(options or {})
 exe=program
 cmd=[str(exe),'--log','warn,bae_aex::timing=debug,bae_aex_runner=debug','render',str(base/project),'--comp',comp,'--frames',frames,'--resolution',res,'--out',str(dest/'result_####.png'),'--json']
 before=sha(base/project)
 start=time.monotonic()
 with (dest/'out.json').open('wb') as out,(dest/'err.log').open('wb') as log:
  p=subprocess.Popen(cmd,cwd=dest,creationflags=0x08000000,env=env,stdin=subprocess.DEVNULL,stdout=out,stderr=log)
  print(label,p.pid,flush=True)
  rc=p.wait(timeout=750)
 assert sha(base/project)==before
 assert rc==0,rc
 d=json.loads((dest/'out.json').read_text(encoding='utf8'))
 print(label,'wall %.2f'%(time.monotonic()-start),'render %.2f'%(d['stages']['render_ms']/1000),[round(f['render_ms']/1000,3) for f in d['frames']],len(d['warnings']),'warnings',flush=True)
 assert not d['failed_effects'] and not d['short_effects'] and not d['failed_footage']
 assert len(d['frames'])==int(frames.split('-')[1])-int(frames.split('-')[0])+1
if __name__=='__main__':render(*json.loads(sys.argv[1]))
