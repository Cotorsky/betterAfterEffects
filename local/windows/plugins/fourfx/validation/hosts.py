"""Generate a disposable AEP and compare stock/accelerated renders in both hosts."""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import uuid
from pathlib import Path

import cv2
import numpy as np
import psutil

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from install import digest, paths, require
from measure import base, cases, sample

MAKE = r"""
(function () {
    var root=__OUT__, tests=__TESTS__, frames=__FRAMES__, owned=false;
    function note(s){
        var log=new File(root+'/build.txt');
        log.encoding='UTF-8';
        if(log.open('a')){log.writeln(s);log.close();}
    }
    app.beginSuppressDialogs();
    try {
        if(app.project && (app.project.file||app.project.numItems>0||app.project.dirty))throw Error('occupied');
        owned=true;
        var p=app.project||app.newProject();p.bitsPerChannel=16;
        var list=app.effects, movie=p.items.addComp("FourFX",1920,1080,1,tests.length*frames/24,24);
        var src=p.importFile(new ImportOptions(new File(root+'/input.png')));
        var photo=p.items.addComp("Motion",1920,1080,1,1,24);
        var plane=photo.layers.add(src);
        plane.property("ADBE Transform Group").property("ADBE Scale").setValue([__SCALE__,__SCALE__]);
        var pos=plane.property("ADBE Transform Group").property("ADBE Position");
        pos.setValueAtTime(0,[926,526]);pos.setValueAtTime(1,[996,546]);
        for(var i=0;i<tests.length;i++){
            var test=tests[i], count=0, key=test.match;
            for(var j=0;j<list.length;j++)if(list[j].matchName==key)count++;
            if(count!=1)throw Error(key+' registered '+count+' times');
            var comp=p.items.addComp(test.tag,1920,1080,1,frames/24,24);
            var layer=comp.layers.add(photo);
            var effect=layer.property("ADBE Effect Parade").addProperty(key);
            if(!effect || effect.matchName!=key)throw Error('missing '+key);
            for(var k in test.controls)if(test.controls.hasOwnProperty(k)){
                effect.property(parseInt(k,10)).setValue(test.controls[k]);
            }
            note(test.tag+' '+key+' '+effect.numProperties);
            var clip=movie.layers.add(comp);clip.startTime=i*frames/24;
            clip.inPoint=i*frames/24;clip.outPoint=(i+1)*frames/24;
        }
        p.save(new File(root+'/case.aep'));note('PASS');
    } catch(e){note("ERROR "+e.toString()+" line "+e.line);}
    finally{
        if(owned && app.project)app.project.close(CloseOptions.DO_NOT_SAVE_CHANGES);
        app.endSuppressDialogs(false);
    }
    if(owned)app.quit();
})();
"""


def execute(cmd, folder, env):
    ts = time.monotonic()
    with (folder / "out.log").open("wb") as out, (folder / "err.log").open("wb") as err:
        p = subprocess.Popen(
            [str(q) for q in cmd],
            env=env,
            stdout=out,
            stderr=err,
            stdin=subprocess.DEVNULL,
            cwd=folder,
            creationflags=0x08000000,
        )
        code = p.wait(timeout=600)
    require(code == 0, "Host failed: " + str(folder))
    return round(time.monotonic() - ts, 3)


def idle():
    for _ in range(30):
        if not any(
            (p.info["name"] or "").lower()
            in ("afterfx.com", "afterfx.exe", "aerender.exe")
            for p in psutil.process_iter(["name"])
        ):
            return
        time.sleep(0.5)
    raise RuntimeError("AE is open; no active project will be touched.")


def generate(root, ae, frames, env):
    idle()
    builds = json.loads((base / "builds.json").read_text(encoding="utf8"))
    controls = cases()
    # Exercise the direct RGB pass independently of frame scheduling.
    controls["g"] = {
        2: {"Bool": False},
        187: {"Bool": True},
        189: {"Float": 14},
        197: {"Float": -5},
    }
    defs = [
        {
            "tag": tag,
            "match": builds[tag]["match"],
            "controls": {str(i): next(iter(v.values())) for i, v in params.items()},
        }
        for tag, params in controls.items()
    ]
    # Vary the synthetic scale per run to avoid unrelated on-disk renders.
    scale = 109.5 + uuid.uuid4().int % 10000 / 10000
    src = (
        MAKE.replace("__OUT__", json.dumps(root.as_posix()))
        .replace("__TESTS__", json.dumps(defs))
        .replace("__FRAMES__", str(frames))
        .replace("__SCALE__", str(scale))
    )
    (root / "case.jsx").write_text(src, encoding="utf-8-sig")
    image = np.rint(sample()[:, :, [3, 2, 1]] * (255.0 / 32768)).astype(np.uint8)
    cv2.imencode(".png", image)[1].tofile(root / "input.png")
    command = "$.evalFile(" + json.dumps((root / "case.jsx").as_posix()) + ")"
    execute([ae / "AfterFX.com", "-noui", "-m", "-s", command], root, env)
    require(
        "PASS" in (root / "build.txt").read_text(encoding="utf-8-sig"),
        "Failed to create test project",
    )
    return len(defs) * frames


def shot(host, mode, env, root, exe, count):
    folder = root / (host + "-" + mode)
    folder.mkdir()
    idle()
    project = root / "case.aep"
    sha = digest(project)
    opts = dict(
        env,
        FOURFX_TRACE=str(folder / "gpu.log"),
        FOURFX_DISABLE="all" if mode == "stock" else "",
    )
    if host == "ae":
        cmd = [
            exe,
            "-project",
            project,
            "-comp",
            "FourFX",
            "-s",
            0,
            "-e",
            count - 1,
            "-i",
            1,
            "-RStemplate",
            "Best Settings",
            "-OMtemplate",
            "TIFF Sequence with Alpha",
            "-output",
            folder / "f_[####].tif",
            "-v",
            "ERRORS_AND_PROGRESS",
        ]
    else:
        cmd = [
            exe,
            "--log",
            "warn,bae_aex::timing=debug",
            "render",
            project,
            "--comp",
            "FourFX",
            "--frames",
            "0-" + str(count - 1),
            "--resolution",
            "full",
            "--out",
            folder / "f_####.png",
            "--json",
        ]
    wall = execute(cmd, folder, opts)
    require(
        digest(project) == sha and len(list(folder.glob("f_*"))) == count,
        "Unexpected output",
    )
    log = (folder / "out.log").read_text(encoding="utf8", errors="replace")
    trace = (folder / "gpu.log").read_text(encoding="utf8", errors="replace")
    gpu = re.findall(r"(?m)^([a-z]+) pid=\d+ CUDA \d+x\d+ @", trace)
    calls = {t: gpu.count(t) for t in cases()}
    resident = 0
    if host == "bae":
        outcome = json.loads(log)
        require(
            not any(
                outcome[q]
                for q in ("failed_footage", "failed_effects", "short_effects")
            ),
            "Failed effects",
        )
        sec = outcome["stages"]["render_ms"] / 1000
        resident = (
            (folder / "err.log")
            .read_text(encoding="utf8", errors="replace")
            .count("FourFX YY_Ramp+ resident")
        )
    else:
        sec = re.findall(r"Total Time Elapsed: ([^\n]+)", log)
    if mode == "stock":
        require(not gpu and not resident, "Stock mode still drawing locally")
    else:
        missing = [t for t in cases() if not calls[t] and not (t == "yy" and resident)]
        require(not missing, "Missing GPU dispatches " + str(missing))
    print(host, mode, wall, calls, "resident", resident, flush=True)
    return {
        "wall_s": wall,
        "render": sec,
        "cuda": calls,
        "resident": resident,
        "project_sha256": sha,
    }


def compare(root, host, frames):
    paths = [
        sorted((root / (host + "-" + mode)).glob("f_*")) for mode in ("stock", "gpu")
    ]
    require(
        [p.name for p in paths[0]] == [p.name for p in paths[1]],
        "Frame indices changed",
    )
    rows = []
    for i, (p, q) in enumerate(zip(*paths, strict=True)):
        a, z = [
            cv2.imdecode(np.fromfile(f, np.uint8), cv2.IMREAD_UNCHANGED) for f in (p, q)
        ]
        require(
            a.shape == z.shape == (1080, 1920, 4) and a.dtype == z.dtype == np.uint8,
            "Expected 1080p BGRA8",
        )
        alpha = cv2.norm(a[:, :, 3], z[:, :, 3], cv2.NORM_INF)
        if host == "bae":
            # BAE writes straight RGBA. Consider both black and white backgrounds.
            def composite(image):
                mask = cv2.merge([image[:, :, 3]] * 3)
                black = cv2.multiply(image[:, :, :3], mask, scale=1.0 / 255)
                return black, cv2.add(black, cv2.bitwise_not(mask))

            x, y = composite(a)
            u, v = composite(z)
            diff = cv2.max(cv2.absdiff(x, u), cv2.absdiff(y, v))
        else:
            diff = cv2.absdiff(a[:, :, :3], z[:, :, :3])
        row = {
            "tag": list(cases())[i // frames],
            "frame": i,
            "mean": round(float(diff.mean()), 5),
            "peak": int(diff.max()),
            "alpha": alpha,
        }
        rows.append(row)
    print(
        host,
        "peak",
        max(x["peak"] for x in rows),
        "alpha",
        max(x["alpha"] for x in rows),
        flush=True,
    )
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--frames", type=int, default=6)
    args = parser.parse_args()
    require(
        3 <= args.frames <= 24 and not args.output.exists(),
        "Use a fresh folder, with 3..24 frames per effect",
    )
    plugins, app = paths()
    ae = plugins.parent
    idle()
    args.output.mkdir(parents=True)
    root = args.output.resolve(strict=True)
    home = root / "profile"
    for rel in ["config/preferences.json", "cache/aex-plugins.json"]:
        source = app.parent.parent / "BAE" / rel
        if source.is_file():
            (home / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, home / rel)
    env = dict(os.environ, BAE_HOME=str(home), BAE_AEX_STAGED="1")
    for name in [
        "BAE_AEX_ONLY_PLUGIN_PATH",
        "BAE_AEX_PLUGIN_PATH",
        "FOURFX_TRACE",
        "FOURFX_DISABLE",
    ]:
        env.pop(name, None)
    count = generate(root, ae, args.frames, env)
    results = {}
    for host, exe in (("ae", ae / "aerender.exe"), ("bae", app / "bae.exe")):
        result = {
            mode: shot(host, mode, env, root, exe, count) for mode in ["stock", "gpu"]
        }
        result["frames"] = compare(root, host, args.frames)
        results[host] = result
        (root / "result.json").write_text(
            json.dumps(results, indent=2), encoding="utf8"
        )
        require(
            all(
                r["mean"] < 1 and r["alpha"] <= 10 and r["peak"] <= 24
                for r in result["frames"]
            ),
            "Review image differences",
        )


if __name__ == "__main__":
    main()
