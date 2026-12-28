from pathlib import Path
import json,os,hashlib,ast,subprocess,tomllib,sys
from xml.etree import ElementTree
root=Path(__file__).resolve().parent
state=Path(os.environ["LOCALAPPDATA"])/"BAE"
app=state.parent/"Programs/BAE"
def read(f):
    return json.loads(f.read_text(encoding="utf-8-sig"))
def expect(condition,label):
    if not condition: raise RuntimeError(label)
def check(f,expected):
    with f.open("rb") as stream:
        result=hashlib.file_digest(stream,"sha256").hexdigest()
    expect(result.lower()==expected.lower(),f.name)
cfg=read(state/"State/workspaces.json")["data"]
snapshot=read(root/"workspace/cotorsky.json")
for key in ("custom","current","saved"):
    for name,value in snapshot[key].items():
        expect(cfg[key][name]==value,"workspace "+key+" "+name)
print("Recorded layouts match:",len(snapshot["custom"]),"Active:",cfg["custom"].get(cfg["active"],{}).get("title","other"))
profiles=read(root/"launch/entries.json")
for name,sha in profiles["launchers"].items():
    check(Path(os.path.expandvars(profiles["entry"])) if name=="entry" else app/name,sha)
check(root/"gpu/BAE-Staged.cmd.in",profiles["launchers"]["entry"])
for name,target in profiles["junctions"].items():
    expect((state/name).resolve()==Path(os.path.expandvars(target)).resolve(),name)
config=tomllib.loads((Path.home()/".codex/config.toml").read_text(encoding="utf-8-sig"))["mcp_servers"]
saved=read(root/"launch/mcp.json")["BAE"]
expect("AfterEffectsMCP" in config,"AE connection")
for key,value in saved.items():
    if key=="command":expect(Path(config["BAE"][key])==Path(os.path.expandvars(value)),"BAE command")
    else:expect(config["BAE"][key]==value,key)
expect(read(state/"config/preferences.json")["data"]["agent.mcp_endpoint"],"agent connection disabled")
print("Launcher hashes, profile mappings and both MCP entries checked")
scripts=read(root/"panels/scriptui-sha256.json")
for name,sha in scripts.items():check(state/"Scripts/ScriptUI Panels"/name,sha)
for f in (root/"panels/loaders").glob("*.jsx"):check(f,scripts[f.stem+".jsxbin"])
cep=read(root/"panels/cep.json")
for name,data in cep.items():
    folder=state/"data/CEP/extensions"/name
    if data["manifest"]:check(folder/"CSXS/manifest.xml",data["manifest"])
    if "compat" in data:
        check(folder/data["compat"],data["compat_sha256"])
        check(folder/data["html"],data["entry_sha256"])
        expect((folder/data["compat"]).read_text().strip()==(root/"panels/BAE-compat.js").read_text().strip(),"CEP bridge")
print("ScriptUI files:",len(scripts),"CEP manifests:",len(cep),"bridges:",sum("compat" in x for x in cep.values()))
for name,sha in read(root/"decoder/package.json")["files"].items():
    for path in ("Decoders","data/Decoders"):check(state/path/"ffmpeg"/name,sha)
print("Both decoder locations match")
data=read(root/"deploy/cuda.json")
for name,sha in data["installed"].items():check(app/name,sha)
for path in root.rglob("*.py"):ast.parse(path.read_text(encoding="utf8"))
print("CUDA Bokeh runner and parallel host confirmed")
