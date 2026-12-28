"""Compare accelerated AEXs and original companions on synthetic 16-bpc input."""

import argparse
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

import blake3
import numpy as np

base = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(base / "tools"))
from install import FILES, digest, require


def cases():
    # One-based effect control positions. The values are passed via the
    # public host interface, including controls which are absent by default.
    return {
        "yy": {1: {"Point": [120, 80]}, 4: {"Point": [1730, 860]}, 13: {"Choice": 12}},
        "g": {2: {"Bool": False}, 181: {"Bool": True}, 183: {"Float": 160}},
        "dir": {1: {"Float": -28.1667}, 5: {"Int": 39}, 10: {"Int": 10}},
        "kira": {
            1: {"Choice": 2},
            2: {"Choice": 2},
            3: {"Choice": 1},
            6: {"Int": 78},
            10: {"Int": 41},
            16: {"Int": 39},
        },
        "db": {4: {"Float": 15}, 7: {"Float": 10}},
        "rgb": {1: {"Choice": 1}, 2: {"Float": 6}, 3: {"Int": 3}},
        "efx": {
            1: {"Point": [960, 540]},
            2: {"Choice": 2},
            3: {"Choice": 1},
            4: {"Float": 8},
            5: {"Choice": 1},
        },
        "sort": {
            9: {"Choice": 1},
            10: {"Choice": 7},
            11: {"Choice": 8},
            12: {"Float": 90},
            13: {"Float": 0.5},
        },
    }


def sample():
    # ARGB16 with 1.0 encoded as 32768. The width already meets 64-byte row alignment.
    y, x = np.ogrid[:1080, :1920]
    a = np.empty((1080, 1920, 4), dtype=np.uint16)
    a[:, :, 0] = 32768
    a[:, :, 1] = (
        32768 * np.clip(0.3 + 0.35 * x / 1920 + 0.2 * np.cos((x + y) / 47.0), 0, 1)
    ).round()
    a[:, :, 2] = (
        32768 * (0.21 + 0.39 * y / 1080 + 0.19 * ((x - y) % 151 < 63))
    ).round()
    a[:, :, 3] = (
        32768 * (0.1 + 0.8 * np.abs(np.cos(x / 183) * np.sin(y / 144)))
    ).round()
    a[(x - 512) ** 2 + (y - 336) ** 2 < 62**2, 1:] = 32768
    return a


def render(tmp, probe, tag, binary, mode, params, repeat):
    task = {
        "input": str(tmp / "input.bin"),
        "output": str(tmp / "output.bin"),
        "w": 1920,
        "h": 1080,
        "params": params,
        "bits": 16,
        "label": mode,
        "repeat": repeat,
    }
    req = tmp / "work.json"
    req.write_text(json.dumps([task]), encoding="utf8")
    log = tmp / (tag + "-" + mode + ".log")
    opts = dict(os.environ)
    opts["PATH"] = (
        str(
            Path(os.environ["ProgramFiles"])
            / "Adobe/Adobe After Effects 2027/Support Files"
        )
        + ";"
        + opts["PATH"]
    )
    opts["FOURFX_TRACE"] = str(log)
    opts["BAE_HOME"] = str(tmp / "home")
    opts.pop("FOURFX_DISABLE", None)
    if mode == "fallback":
        opts["CUDA_VISIBLE_DEVICES"] = "-1"
    proc = subprocess.run(
        [str(probe), str(binary), str(req)],
        cwd=tmp,
        env=opts,
        check=True,
        capture_output=True,
        timeout=360,
        creationflags=0x08000000,
    )
    line = next(
        s
        for s in proc.stdout.decode("utf-8", "replace").splitlines()
        if s.startswith(json.dumps(mode) + " [")
    )
    times = json.loads(line.split(" ", 1)[1])
    require(len(times) == repeat and min(times) > 0, "Invalid sample count")
    trace = log.read_text(encoding="utf8") if log.exists() else ""
    active = len(re.findall(r"(?m)^\w+ pid=\d+ CUDA \d+x\d+ @", trace))
    if mode == "gpu":
        require(active > 0, "No CUDA dispatch for " + tag)
    else:
        require(active == 0, "Unexpected device calls")
    data = np.fromfile(task["output"], np.uint16).reshape(1080, 1920, 4)
    return data, {
        "n": repeat,
        "first_ms": round(times[0], 3),
        "warm_ms": round(statistics.median(times[2:]), 3),
        "total_ms": round(sum(times), 3),
        "gpu": active,
        "times_ms": [round(x, 3) for x in times],
    }


def measure(probe, built, repeat):
    supported = json.loads((base / "builds.json").read_text(encoding="utf8"))
    results = {}
    with tempfile.TemporaryDirectory(prefix="fourfx-") as folder:
        tmp = Path(folder)
        (tmp / "home").mkdir()
        sample().tofile(tmp / "input.bin")
        for tag, params in cases().items():
            adapter = built / tag / Path(FILES[tag]).name
            vendor = adapter.with_name(adapter.name + ".vendor")
            require(
                blake3.blake3(vendor.read_bytes()).hexdigest()
                == supported[tag]["blake3"],
                "Wrong companion " + tag,
            )
            original = tmp / adapter.name
            shutil.copy2(vendor, original)
            ref, cold = render(tmp, probe, tag, original, "original", params, repeat)
            out, fast = render(tmp, probe, tag, adapter, "gpu", params, repeat)
            no_gpu, _disabled = render(tmp, probe, tag, adapter, "fallback", params, 3)
            require(
                np.array_equal(ref, no_gpu), "Device fallback changed pixels: " + tag
            )
            delta = np.abs(ref.astype(np.int32) - out) * 255.0 / 32768
            row = {
                "original": cold,
                "accelerated": fast,
                "adapter_sha256": digest(adapter),
                "fallback_identical": True,
                "ratio": round(cold["warm_ms"] / fast["warm_ms"], 3),
                "total_ratio": round(cold["total_ms"] / fast["total_ms"], 3),
                "mae": round(float(delta[:, :, 1:].mean()), 6),
                "peak": round(float(delta[:, :, 1:].max()), 4),
                "alpha": round(float(delta[:, :, 0].max()), 4),
            }
            results[tag] = row
            print(
                tag,
                cold["warm_ms"],
                fast["warm_ms"],
                "warm ratio",
                row["ratio"],
                "total ratio",
                row["total_ratio"],
                "peak",
                row["peak"],
                "mean",
                row["mae"],
                flush=True,
            )
            require(
                row["mae"] <= 1 and row["alpha"] <= 10,
                "Review the measured image difference",
            )
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--probe", type=Path, required=True)
    parser.add_argument("--built", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repeat", type=int, default=24)
    args = parser.parse_args()
    require(4 <= args.repeat <= 99, "Use 4 to 99 consecutive frame requests")
    require(not args.output.exists(), "Use a new report file")
    results = measure(
        args.probe.resolve(strict=True), args.built.resolve(strict=True), args.repeat
    )
    with args.output.open("x", encoding="utf8") as stream:
        json.dump(results, stream, indent=2)


if __name__ == "__main__":
    main()
