"""Evaluate a hex aperture model on an isolated three-frame EXR fixture.
Only the first frame is used to select the highlight gain. The other
two measure whether the change transfers to different aperture sizes.
"""
import argparse
import json
from pathlib import Path
import torch
from aperture import prepare, srgb8, load

@torch.inference_mode()
def run(source, examples, output):
    device = torch.device("cuda:0")
    x = load(source, device)
    scores = []
    calibration, *validation = examples
    def evaluate(example, gain):
        radius, destination = example
        ref = load(destination, device)
        if ref.shape != x.shape:
            raise ValueError("Inconsistent size")
        render = prepare(x.shape, radius, 6, 90, device)
        result = render(x, gain, 0.1).half().float()
        diff = (srgb8(result) - srgb8(ref)).abs()
        return {"radius": radius, "gain": gain, "mae": diff.mean().item(),
                "max_delta": diff.max().item(),
                "changed": (diff.amax(0) > 0).sum().item(),
                "exact": torch.equal(result, ref)}
    for gain in [0, 2, 4, 6, 8, 10]:
        scores.append(evaluate(calibration, gain))
    best = min(scores, key=lambda x: x["mae"])
    checks = [evaluate(example, best["gain"]) for example in validation]
    result = {"calibration": scores, "best": best, "holdout": checks}
    with output.open("x", encoding="utf8") as f:
        json.dump(result, f, indent=2)
    print("Calibration", best)
    print("Held-out results", checks)

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    a = parser.parse_args()
    samples = [(5 + (i + 2) * 0.9, a.folder/f"NestedTest{i}"/f"test_{i:04}.exr")
               for i in (0, 6, 11)]
    run(a.folder/"PhotoInput0/test_0000.exr", samples, a.output)
