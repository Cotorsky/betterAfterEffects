import os,ctypes as ct,winreg as reg,sys,json
from ctypes import wintypes as W
from pathlib import Path
base=Path(os.environ['LOCALAPPDATA'])/'Programs/BAE'
real=base/'bae.exe'
launcher=base/'OpenWith/bae.exe'
wd=Path(__file__).parent
backup=wd/'registry-before.json'
commands=[
 r'Software\Classes\BAE.AEProject\shell\open\command',
 r'Software\Classes\BAE.ProjectFile\shell\open\command',
 r'Software\Classes\BAE.Project\shell\baeopen\command',
]
appkey=r'Software\Classes\Applications\bae.exe'
def get(k,name='',root=reg.HKEY_CURRENT_USER):
 try:
  with reg.OpenKey(root,k) as key:return reg.QueryValueEx(key,name)[0]
 except FileNotFoundError:return None
def kind(k,root=reg.HKEY_CURRENT_USER):
 try:
  with reg.OpenKey(root,k) as key:return reg.QueryInfoKey(key)[:2]
 except FileNotFoundError:return None
def query(name,flags=0x1000,which=1):
 func=ct.WinDLL('shlwapi').AssocQueryStringW
 func.argtypes=[W.DWORD,W.DWORD,W.LPCWSTR,W.LPCWSTR,W.LPWSTR,ct.POINTER(W.DWORD)]
 size=W.DWORD(2048);buf=ct.create_unicode_buffer(2048)
 rc=func(flags,which,name,None,buf,ct.byref(size))
 return buf.value if rc==0 else 'unresolved'
def notify():
 ct.WinDLL('shell32').SHChangeNotify(0x08000000,0x0000,None,None)
def observe():
 return {'commands':{k:get(k) for k in commands},'aepDefault':get('.aep','',reg.HKEY_CLASSES_ROOT),'userChoice':get(r'Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.aep\UserChoice','ProgId'),'defaultCommand':query('.aep',0),'resolvedHandlers':{e:query(e,0,20) for e in ('.aep','.bae','.baez')},'adobeAE27command':query('Adobe.AfterEffects.Project.27',0),'openWith':query('BAE.AEProject'),'byExe':query('bae.exe',2),'application':kind(appkey),'applicationGlobal':kind(r'Applications\bae.exe',reg.HKEY_CLASSES_ROOT)}
def main():
 before=observe()
 if sys.argv[1]=='inspect':
  print(json.dumps(before,ensure_ascii=False,indent=1));return
 old='"'+str(real)+'" "%1"'; new='"'+str(launcher)+'" "%1"'
 if sys.argv[1]=='install':
  assert launcher.is_file() and real.is_file() and (base/'BAE-Panels.exe').exists()
  assert all(v==old for v in before['commands'].values())
  assert not backup.exists()
  assert before['application'] is None and before['applicationGlobal'] is None
  backup.write_text(json.dumps(before,ensure_ascii=False,indent=2),encoding='utf8')
  for key in commands:
   with reg.OpenKey(reg.HKEY_CURRENT_USER,key,0,reg.KEY_SET_VALUE) as h:reg.SetValueEx(h,'',0,reg.REG_SZ,new)
  # Explorer's existing OpenWithList for .aep names bae.exe as well as its registered ProgID.
  with reg.CreateKey(reg.HKEY_CURRENT_USER,appkey) as h:reg.SetValueEx(h,'FriendlyAppName',0,reg.REG_SZ,'BAE')
  with reg.CreateKey(reg.HKEY_CURRENT_USER,appkey+r'\shell\open\command') as h:reg.SetValueEx(h,'',0,reg.REG_SZ,new)
  with reg.CreateKey(reg.HKEY_CURRENT_USER,appkey+r'\SupportedTypes') as h:
   for ext in ('.aep','.bae','.baez'):reg.SetValueEx(h,ext,0,reg.REG_SZ,'')
  notify()
 elif sys.argv[1]=='restore':
  orig=json.loads(backup.read_text(encoding='utf8'))
  assert orig['application'] is None and all(v==new for v in before['commands'].values()) and get(appkey+r'\shell\open\command')==new
  assert get(appkey,'FriendlyAppName')=='BAE'
  for suf,counts in [('',(2,1)),(r'\shell',(1,0)),(r'\shell\open',(1,0)),(r'\shell\open\command',(0,1)),(r'\SupportedTypes',(0,3))]:
   assert kind(appkey+suf)==counts, 'BAE registration was subsequently changed'
  assert all(get(appkey+r'\SupportedTypes',ext)=='' for ext in ['.aep','.bae','.baez'])
  for key in commands:
   with reg.OpenKey(reg.HKEY_CURRENT_USER,key,0,reg.KEY_SET_VALUE) as h:reg.SetValueEx(h,'',0,reg.REG_SZ,orig['commands'][key])
  for k in [r'\SupportedTypes',r'\shell\open\command',r'\shell\open',r'\shell','']:
   path=appkey+k
   if kind(path) and kind(path)[0]==0:reg.DeleteKey(reg.HKEY_CURRENT_USER,path)
  notify();return
 elif sys.argv[1]!='verify':raise ValueError()
 after=observe()
 orig=json.loads(backup.read_text(encoding='utf8'))
 print(json.dumps(after,ensure_ascii=False,indent=1))
 assert all(after[k]==orig[k] for k in ('aepDefault','userChoice','resolvedHandlers','adobeAE27command'))
 assert all(v==new for v in after['commands'].values()) and get(appkey+r'\shell\open\command')==new
 assert str(launcher).lower() in after['openWith'].lower()
 assert after['defaultCommand']==(new if orig['defaultCommand']==old else orig['defaultCommand'])
 (wd/'registry-verified.json').write_text(json.dumps(after,ensure_ascii=False,indent=2),encoding='utf8')
if __name__=='__main__':main()
