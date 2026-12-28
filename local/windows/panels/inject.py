from pathlib import Path
from xml.etree import ElementTree as ET
import re,os
wd=Path(__file__).parent
root=wd/'lab/data/CEP/extensions'
for folder in root.iterdir():
 meta=ET.parse(folder/'CSXS/manifest.xml')
 entry='index.html' if folder.name.startswith('mattetool') else meta.findtext('.//DispatchInfoList/Extension/DispatchInfo/Resources/MainPath')
 page=(folder/entry).resolve()
 original=Path(os.environ['CommonProgramFiles(x86)'])/'Adobe/CEP/extensions'/folder.name/entry
 assert not folder.is_symlink() and page.is_relative_to(root) and original.is_file()
 assert not page.with_name("BAE-compat.js").is_symlink()
 h=original.read_bytes()
 tag=b'<script src="./BAE-compat.js"></script>'
 m=re.search(rb'<head(?:\s[^>]*)?>', h, re.I)
 assert m and h.count(tag)==0
 page.write_bytes(h[:m.end()]+tag+h[m.end():])
 out=page.parent/'BAE-compat.js'
 out.write_bytes((wd/'BAE-compat.js').read_bytes())
 print(folder.name,page.name)
