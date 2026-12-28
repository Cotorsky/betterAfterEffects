"""Evaluate render outputs without storing any image or project in Git."""
from pathlib import Path
from PIL import Image
import numpy as np
import sys, json, re, hashlib
base=Path(sys.argv[1]).resolve()
def data(p):return json.loads(p.read_text(encoding='utf8'))
def events(p):return (p/'events.tsv').read_text(encoding='utf8').splitlines()
def elapsed(p):
    if p.name.startswith('ae-'):
        assert data(p/'stats.json')['rc']==0
        log=(p/'render.log').read_text(encoding='gb18030',errors='replace')
        assert '1920 x 1080' in log and 'Finished composition' in log
        return float(re.search(r'Total Time Elapsed: ([\d.]+) Seconds',log)[1])
    d=data(p/'out.json')
    assert not any(d[k] for k in ['failed_effects','short_effects','failed_footage'])
    return d['stages']['render_ms']/1000
def diff(f,g):
    with Image.open(f) as x, Image.open(g) as y:
        assert x.size==y.size==(1920,1080)
        assert x.mode==y.mode and x.mode in ['RGB','RGBA']
        d=np.abs(np.asarray(x,dtype=np.int16)-np.asarray(y,dtype=np.int16))
        assert x.mode!='RGBA' or not d[:,:,3].any()
        return {'file':f.name,'mae':round(float(d[:,:,:3].mean()),6),'peak':int(d.max()),'changed_pixels':int(np.count_nonzero(d.max(axis=-1)))}
def chart_data(host):
    ae=host=='ae'
    stock=base/('ae-native-v6' if ae else 'bae-native-final')
    cuda=base/(host+'-auto-v6')
    if not ae:
        assert sorted(data(stock/'out.json')['warnings'])==sorted(data(cuda/'out.json')['warnings'])
    hits=[e for e in events(cuda) if '\tcuda\t' in e and '5472x3648' in e]
    assert len(hits)>=2
    if ae:assert any('\toriginal\tnative smart render' in e for e in events(stock))
    files=sorted(cuda.glob('frame_*.tif' if ae else 'result_*.png'))
    assert [int(f.stem.split('_')[1]) for f in files]==list(range(8,14))
    rows=[]
    for f in files:
        g=stock/f.name
        rows.append(diff(f,g))
        for tag,img in [('stock',g),('cuda',f)]:
            path=base/'comparison'/f'{host}-{tag}-{int(f.stem.split("_")[1])}.png'
            path.parent.mkdir(exist_ok=True)
            with Image.open(img) as x:x.save(path,format='PNG',compress_level=3)
    before,after=elapsed(stock),elapsed(cuda)
    return {'stock_seconds':round(before,4),'cuda_seconds':round(after,4),'ratio':round(before/after,3),'cuda_calls':len(hits),
            'mae':round(sum(x['mae'] for x in rows)/len(rows),6),'peak':max(x['peak'] for x in rows),'frames':rows}
def compare_exact(name,reference,count):
    d=base/name
    files=sorted(d.glob('result_*.png'))
    assert len(files)==count
    for f in files:assert f.read_bytes()==(reference/f.name).read_bytes(),str(f)
def validate():
    for p in ['ae-check-auto','ae-check-native']:
        assert 'done' in (base/p/'status.txt').read_text(encoding='utf-8-sig')
    for label in ['Depth','Rounded','Plain']:
        for i in range(2):
            name='%s_%04d.tif'%(label,i)
            row=diff(base/'ae-check-auto'/name,base/'ae-check-native'/name)
            assert (row['peak']>0)==(label=='Plain')
    for name in ['bae-raw-aep','bae-live']:
        compare_exact(name,base/'bae-auto-v6',1)
        assert any('\tcuda\t' in e for e in events(base/name))
    b=base.parent.parent/'BAE-dev/026'
    if len(sys.argv)>2:
        compare_exact('bae-round-v6',b/'CUDA-20261228-1555/rounded-original',2)
        compare_exact('bae-depth-v6',Path(sys.argv[2])/'ref-depth',6)
        compare_exact('bae-anim-v6',b/'CUDA-20261228-1555/verified-anim',12)
        compare_exact('bae-no-v6',b/'Parallel-20261228-1318/nested-before',1)
    for name in ['bae-round-v6','bae-depth-v6','bae-no-v6']:
        assert any('\toriginal\t' in e for e in events(base/name))
        assert not any('\tcuda\t' in e for e in events(base/name))
    for f in ['old.aep','old.bae']:
        assert hashlib.sha256((base/f).read_bytes()).hexdigest() in data(base.parent/'backup-20261228/before.json').values()
    result={host:chart_data(host) for host in ['ae','bae']}
    for host,d in result.items():print(host,{k:v for k,v in d.items() if k!='frames'})
    (base/'measurements.json').write_text(json.dumps(result,indent=2),encoding='utf8')
if __name__=='__main__':validate()
