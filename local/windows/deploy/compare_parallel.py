"""Compare two PNG sequence renders using the installed build.

Use a disposable project copy. This script never launches Adobe applications
and controls only its child process environment. Pillow is required.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import re
import sys
from PIL import Image

def run(program,project,comp,frames,folder,feature,enabled):
    folder.mkdir(parents=True,exist_ok=False)
    env=os.environ.copy()
    env.setdefault("BAE_HOME",str(Path(env["LOCALAPPDATA"])/"BAE"))
    flag={"pair":"BAE_DISABLE_BOKEH_PAIR","nested":"BAE_DISABLE_NESTED_MFR"}[feature]
    env.pop(flag,None)
    if not enabled:
        env[flag]="1"
    args=[program,"--log","warn,bae_aex::timing=debug","render",project,
          "--comp",comp,"--frames",frames,"--resolution","full","--out",folder/"result_####.png","--json"]
    with (folder/"out.json").open("wb") as stdout,(folder/"err.log").open("wb") as stderr:
        subprocess.run(args,env=env,stdout=stdout,stderr=stderr,stdin=subprocess.DEVNULL,
                       creationflags=subprocess.CREATE_NO_WINDOW,check=True)
    data=json.loads((folder/"out.json").read_text(encoding="utf8"))
    if data["failed_effects"] or data["failed_footage"] or data["short_effects"]:
        raise RuntimeError("Inspect failed or incomplete render in "+str(folder))
    return data

def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("copy",type=Path)
    cli.add_argument("comp")
    cli.add_argument("frames",help="Inclusive, e.g. 0-5")
    cli.add_argument("out",type=Path)
    cli.add_argument("--feature",choices=["pair","nested"],required=True)
    args=cli.parse_args()
    program=Path(os.environ["LOCALAPPDATA"])/"Programs/BAE/bae.exe"
    copy=args.copy.resolve(strict=True)
    if copy.suffix.lower()!=".bae" or not re.fullmatch(r"\d+-\d+",args.frames):
        cli.error("Supply a .bae copy and a frame range")
    lo,hi=map(int,args.frames.split("-"))
    if hi<lo:cli.error("Frame order")
    out=args.out.resolve()
    out.mkdir(parents=True,exist_ok=False)
    original=hashlib.sha256(copy.read_bytes()).digest()
    try:
        results=[run(program,copy,args.comp,args.frames,out/name,args.feature,enabled)
                 for name,enabled in [("off",False),("on",True)]]
        for result in results:
            if [f["frame"] for f in result["frames"]]!=list(range(lo,hi+1)):
                raise RuntimeError("Missing frames")
        if sorted(results[0]["warnings"])!=sorted(results[1]["warnings"]):
            raise RuntimeError("Warnings differ")
        for i in range(lo,hi+1):
            files=[out/name/("result_%04d.png"%i) for name in ["off","on"]]
            with Image.open(files[0]) as a,Image.open(files[1]) as b:
                if a.mode!="RGBA" or a.mode!=b.mode or a.size!=b.size or a.size!=(1920,1080):
                    raise RuntimeError("Unexpected size or mode")
                if a.tobytes()!=b.tobytes() or files[0].read_bytes()!=files[1].read_bytes():
                    raise RuntimeError("Unexpected pixel or file difference at frame "+str(i))
        log=(out/"on/err.log").read_text(encoding="utf8",errors="replace")
        used=log.count("parallel result consumed") if args.feature=="pair" else log.count("nested MFR")
        if not used:raise RuntimeError("No applicable task was scheduled")
        print("Exact 1080p matches",hi-lo+1,"tasks",used)
        print("Off, on (seconds)",[r["stages"]["render_ms"]/1000 for r in results])
    finally:
        if hashlib.sha256(copy.read_bytes()).digest()!=original:
            raise RuntimeError("Project copy changed")

if __name__=="__main__":
    main()
