from pathlib import Path
import os,sys,xml.etree.ElementTree as ET
base=Path(os.environ['APPDATA'])/'Adobe/After Effects/27.0/ModifiedWorkspaces'
def read(el):
 t=el.tag
 if t=='prop.map':return read(el[0])
 if t=='prop.list':return {x[0].text:read(x[1]) for x in el if x.tag=='prop.pair'}
 if t=='array':return [read(x) for x in el if x.tag!='array.type']
 if t in ('true','false'):return t=='true'
 if t=='int':return int(el.text)
 if t=='float':return float(el.text)
 return el.text or ''
def trees():
 for n in [4,5,3,1]:
  f=base/('UserWorkspace_%d.xml'%n)
  d=read(ET.parse(f).getroot())
  yield f,d
def show(x,indent=''):
 if 'Frame' in x:
  a=x['Frame']; print(indent,a.get('CurrTab'),a.get('TabIDs'),a.get('Vis'),[k for k in a if 'Hid' in k and 'State' not in k])
 elif 'Splitter' in x:
  a=x['Splitter'];print(indent,'LR' if a.get('Orient') else 'TB',round(a.get('Place',0),4),a.get('Sub1Vis'),a.get('Sub2Vis'))
  for n in ['Sub1','Sub2']:
   if n in a:show(a[n],indent+'  ')
 else:print(indent,'?',list(x)[:6])
if __name__=='__main__':
 for f,d in trees():
  print(f.name,[(k,str(v)[:65]) for k,v in d.items() if not k.startswith('TopLevelFrame')])
  for k,v in d.items():
   if k.startswith('TopLevelFrame-'):
    print(k, v.get('SzPos'),list(v)[:12]);show(v)
