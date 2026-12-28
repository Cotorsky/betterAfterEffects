import os, json
from pathlib import Path
import hashlib,shutil,ctypes
wd=Path(__file__).parent
root=Path(os.environ['LOCALAPPDATA'])/'BAE'
meta=json.loads((wd/'package.json').read_text())
libdir=wd/'verified'
for name,expected in meta['files'].items():
 if not (libdir/name).is_file() or hashlib.sha256((libdir/name).read_bytes()).hexdigest()!=expected:
  raise ValueError('Unverified library or license')
dlls=[]
for name,version in [('avutil',60),('swresample',6),('avcodec',62),('avformat',62)]:
 p=libdir/'bin'/(name+'-'+str(version)+'.dll')
 dll=ctypes.WinDLL(str(p),winmode=0x900)
 dlls.append(dll)
 v=getattr(dll,name+'_version')()
 assert v>>16==version
 print(name,v>>16,(v>>8)&255,v&255)
def check(dest):
 for f,h in meta['files'].items():assert hashlib.sha256((dest/f).read_bytes()).hexdigest()==h
check(libdir)
for parent in [root/'Decoders',root/'data/Decoders']:
 assert parent.resolve()==parent and parent.parent.resolve() in (root,root/'data')
 dest=parent/'ffmpeg'
 if dest.exists():check(dest)
 else:
  parent.mkdir(exist_ok=True)
  tmp=parent/'stage-0.2.5-20261228-0048'
  assert not tmp.exists()
  shutil.copytree(libdir,tmp);check(tmp)
  assert tmp.resolve().parent==parent and dest.resolve().parent==parent and not dest.exists()
  tmp.rename(dest)
 check(dest)
 print('Verified',dest)
