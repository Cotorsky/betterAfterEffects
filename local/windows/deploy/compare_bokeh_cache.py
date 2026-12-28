"""Run a cache-only A/B comparison on a disposable BAE project copy."""
import argparse
from collections import Counter
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time

from PIL import Image, ImageChops


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_run(folder, frame_ids):
    info = json.loads((folder / "out.json").read_text(encoding="utf-8"))
    for key in ("failed_effects", "failed_footage", "short_effects"):
        if info[key]:
            raise RuntimeError(f"{folder.name}: {key} {info[key]}")
    if [f["frame"] for f in info["frames"]] != frame_ids:
        raise ValueError("Missing or unexpected frames")
    rows = [line.split("\t") for line in
            (folder / "events.tsv").read_text(encoding="utf-8").splitlines()]
    calls = [r for r in rows if len(r) >= 3 and r[1] == "cuda"]
    summary = {
        "render_ms": round(info["stages"]["render_ms"], 3),
        "frames_ms": [round(f["render_ms"], 3) for f in info["frames"]],
        "warnings": len(info["warnings"]),
        "cuda": len(calls),
        "cuda_workers": len({r[0] for r in calls}),
        "inputs": dict(Counter(s[6:] for r in calls for s in r if s.startswith("input="))),
        "original_events": sum(r[1:2] == ["original"] for r in rows),
    }
    return summary, sorted(info["warnings"])


def compare(a, b, frame_ids, size=(1920, 1080)):
    left, wa = read_run(a, frame_ids)
    right, wb = read_run(b, frame_ids)
    if wa != wb:
        raise RuntimeError("Project warnings changed")
    frames = []
    for frame in frame_ids:
        name = f"result_{frame:04d}.png"
        x, y = a / name, b / name
        with Image.open(x) as first, Image.open(y) as second:
            if (first.mode, first.size, second.mode, second.size) != ("RGBA", size, "RGBA", size):
                raise RuntimeError(f"Unexpected size or channels: {name}")
            # Check every channel independently, including RGB at zero alpha.
            diff = ImageChops.difference(first, second)
            peak = [pair[1] for pair in diff.getextrema()]
        if any(peak):
            raise RuntimeError(f"Frame {frame} differs. RGBA peaks: {peak}")
        digest = sha(x)
        frames.append({"frame": frame, "rgba_max": peak, "sha256": digest, "file_equal": digest == sha(y)})
    return {
        "size": list(size), "before": left, "after": right,
        "speedup": round(left["render_ms"] / right["render_ms"], 4), "frames": frames,
    }


def render(program, project, comp, start, end, home, destination, enabled):
    destination.mkdir(parents=True, exist_ok=False)
    env = os.environ.copy()
    for name in ("BAE_DISABLE_LOCAL_FX_CACHE", "BAE_DISABLE_CUDA_BOKEH",
                 "COTORSKY_BOKEH_STOCK", "BAE_AEX_RUNNER", "BAE_AEX_ONLY_PLUGIN_PATH",
                 "BAE_AEX_PLUGIN_PATH", "BAE_CUDA_KERNEL"):
        env.pop(name, None)
    # The sibling scheduler also uses cache_own_layer. Hold it off on
    # both legs to isolate caching; verify the deployed default separately.
    env["BAE_DISABLE_BOKEH_PAIR"] = "1"
    if not enabled:
        env["BAE_DISABLE_LOCAL_FX_CACHE"] = "1"
    env.update(BAE_HOME=str(home), BAE_AEX_STAGED="1",
               COTORSKY_BOKEH_LOG=str(destination / "events.tsv"))
    cmd = [str(program), "--log", "warn,bae_aex::timing=debug,bae_aex_runner=info",
           "render", str(project), "--comp", comp, "--frames", f"{start}-{end}",
           "--resolution", "full", "--out", str(destination / "result_####.png"), "--json"]
    before = time.monotonic()
    with (destination / "out.json").open("wb") as out, (destination / "err.log").open("wb") as log:
        subprocess.run(cmd, cwd=destination, env=env, check=True, stdin=subprocess.DEVNULL,
                       stdout=out, stderr=log, creationflags=subprocess.CREATE_NO_WINDOW)
    print(destination.name, "wall seconds", round(time.monotonic() - before, 3), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("program", "project", "home", "out"):
        parser.add_argument("--" + key, type=lambda x: Path(x).resolve(), required=True)
    parser.add_argument("--comp", required=True)
    parser.add_argument("--start", type=int, default=8)
    parser.add_argument("--end", type=int, default=13)
    args = parser.parse_args()
    if args.end <= args.start:
        parser.error("Choose at least two consecutive frames")
    args.out.mkdir(parents=True, exist_ok=False)
    files = [args.program, args.program.with_name("bae-aex-runner.exe"), args.project]
    original = [sha(p) for p in files]
    for tag in ["off", "on"]:
        render(args.program, args.project, args.comp, args.start, args.end,
               args.home, args.out / tag, tag == "on")
        if [sha(p) for p in files] != original:
            raise RuntimeError("Binary, runner or project changed")
    result = compare(args.out / "off", args.out / "on", list(range(args.start, args.end + 1)))
    result["executable_sha256"], result["runner_sha256"], result["project_sha256"] = original
    print(json.dumps({k: v for k, v in result.items() if k != "frames"}))
    (args.out / "summary.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    if not 0 < result["after"]["cuda"] < result["before"]["cuda"]:
        raise RuntimeError("No reduction in CUDA calls")
    if result["after"]["original_events"] or result["before"]["original_events"]:
        raise RuntimeError("Expected a CUDA-only test segment")


if __name__ == "__main__":
    main()
