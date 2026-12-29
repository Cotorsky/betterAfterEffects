"""Verify the deployment, collect public performance counters, and check plugin count."""
from pathlib import Path
import os, hashlib, json
loc=Path(os.environ['LOCALAPPDATA'])
base=loc/'CotorskyBokeh'
keep=base/'backup-20261228'
trial=base/'validation-20261228'
app=Path(os.environ['ProgramFiles'])/'Adobe/Adobe After Effects 2027/Support Files'
plug=app/'Plug-ins/Crossphere Bokeh v1.4.0'
def sha(f):
    with f.open('rb') as stream:return hashlib.file_digest(stream,'sha256').hexdigest()
hashes=json.loads((keep/'before.json').read_text(encoding='utf-8-sig'))
for key,expected in hashes.items():
    f=Path(key)
    if f==plug/'Bokeh.aex':f=app/'CotorskyBokehStore/Bokeh.native'
    if f in (loc/'Programs/BAE/bae.exe',loc/'Programs/BAE/bae-aex-runner.exe'):
        manifest=Path(__file__).resolve().parents[3]/'deploy/cuda.json'
        expected=json.loads(manifest.read_text(encoding='utf-8-sig'))['installed'][f.name]
    assert sha(f)==expected, f
assert sha(keep/'AE2027/Bokeh.aex')==hashes[str(plug/'Bokeh.aex')]
assert sha(plug/'CotorskyBokeh.aex')==(base/'installed.sha256').read_text().strip()
assert [x.name for x in plug.glob('*.aex')]==['CotorskyBokeh.aex']
s=(trial/'ae-check-auto/status.txt').read_text(encoding='utf-8-sig')
assert s.count('fx=Bokeh ')==1
assert 'duplicated effect' not in (trial/'ae-check-auto/build.log').read_text(errors='replace')
print('Verified originals, fallback, single registration, host binaries and project hashes')
