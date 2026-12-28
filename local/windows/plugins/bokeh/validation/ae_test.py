from pathlib import Path
import sys,subprocess,time,os,json,hashlib
base=Path(__file__).parent
ae=Path(os.environ['ProgramFiles'])/'Adobe/Adobe After Effects 2027/Support Files'
def sha(f):
 with f.open('rb') as h:return hashlib.file_digest(h,'sha256').hexdigest()
def render(label, project='old.aep', comp=os.environ.get('BAE_TEST_COMP', 'Main'),lo=0,hi=1,extra=None,template='TIFF Sequence with Alpha'):
 dest=base/label
 dest.mkdir()
 env=dict(os.environ)
 env.update(extra or {})
 env['COTORSKY_BOKEH_LOG']=str(dest/'events.tsv')
 exe=ae/'aerender.exe'
 cmd=[str(exe),'-project',str(base/project),'-comp',comp,'-s',str(lo),'-e',str(hi),'-i','1','-RStemplate','Best Settings','-OMtemplate',template,'-output',str(dest/'frame_[####].tif'),'-v','ERRORS_AND_PROGRESS']
 now=time.monotonic()
 before=sha(base/project)
 with (dest/'render.log').open('wb') as out:
  p=subprocess.Popen(cmd,env=env,stdout=out,stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,cwd=base,creationflags=0x08000000)
  print(label,p.pid,flush=True)
  (dest/'pid').write_text(str(p.pid))
  rc=p.wait(timeout=1500)
 dt=time.monotonic()-now
 print('exit',rc,round(dt,2),flush=True)
 assert before==sha(base/project)
 (dest/'stats.json').write_text(json.dumps(dict(rc=rc,secs=dt,sha=before,frames=sorted(f.name for f in dest.glob('*.tif*'))),indent=2))
if __name__=='__main__':render(*json.loads(sys.argv[1]))
