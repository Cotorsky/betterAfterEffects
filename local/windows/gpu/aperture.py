"""Standalone CUDA aperture test using BAE-produced linear OpenEXR frames.

This optional tool has no integration with the BAE plugin registry. It only
writes an evaluation next to a new experiment. The candidate is intended
for opaque frames without custom iris, lens distortion or depth controls.
"""
import argparse
import json
import math
from pathlib import Path
import statistics

import numpy as np
import OpenEXR
import torch
from torch.nn import functional as F


def load(path, device):
    f = OpenEXR.File(str(path), separate_channels=True)
    c = f.channels()
    pixels = np.stack([c[k].pixels for k in "RGBA"], axis=0).astype(np.float32)
    if not np.isfinite(pixels).all() or not np.all(pixels[3] == 1.0):
        raise ValueError("Only opaque finite EXR is supported by this prototype")
    return torch.as_tensor(pixels[:3], device=device)


def aperture(radius, blades, angle, device):
    if not 0.25 <= radius <= 128 or not 3 <= blades <= 10:
        raise ValueError("Aperture dimensions out of range")
    extent = math.ceil(radius + 0.5)
    sub = 8
    size = extent * 2 + 1
    axis = (torch.arange(size * sub, device=device) + 0.5) / sub - size * 0.5
    y, x = torch.meshgrid(axis, axis, indexing="ij")
    phase = math.radians(angle) + math.pi / blades
    edge = radius * math.cos(math.pi / blades)
    visible = torch.ones_like(x, dtype=torch.bool)
    for i in range(blades):
        a = phase + 2 * math.pi * i / blades
        visible &= x * math.cos(a) + y * math.sin(a) <= edge
    kernel = visible.float().reshape(size, sub, size, sub).mean(dim=(1, 3))
    return kernel / kernel.sum()


def prepare(shape, radius, blades, rotation, device):
    kernel = aperture(radius, blades, rotation, device)
    pad = kernel.shape[-1] // 2
    h, w = shape[-2:]
    fft_shape = tuple(((n + 2 * pad + 63) // 64) * 64 for n in (h, w))
    psf = torch.fft.rfft2(kernel, s=fft_shape)

    def draw(image, exposure, threshold):
        # Convert intense light into per-sample weights. Filter the weight
        # with the radiance to preserve a constant input at any exposure.
        brightness = image.amax(dim=0, keepdim=True)
        weights = torch.exp2(((brightness - threshold).clamp(0, 1) * exposure).clamp(-12, 12))
        values = torch.cat([image * weights, weights], dim=0)
        border = F.pad(values, (pad, pad, pad, pad), mode="replicate")
        data = torch.fft.rfft2(border, s=fft_shape)
        result = torch.fft.irfft2(data * psf, s=fft_shape)
        roi = result[:, 2 * pad:2 * pad + h, 2 * pad:2 * pad + w]
        return roi[:3] / roi[3:].clamp_min(1.0e-6)
    return draw


def srgb8(x):
    a = x.clamp(0, 1)
    b = torch.where(a < 0.0031308, a * 12.92, 1.055 * a.pow(1 / 2.4) - 0.055)
    return (255 * b).round()


@torch.inference_mode()
def main():
    p = argparse.ArgumentParser()
    p.add_argument("source", type=Path)
    p.add_argument("reference", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--radius", type=float, required=True)
    p.add_argument("--blades", type=int, default=6)
    p.add_argument("--rotation", type=float, default=90.0)
    p.add_argument("--exposure", type=float, default=10)
    p.add_argument("--threshold", type=float, default=0.1)
    p.add_argument("--device", type=int, default=0)
    a = p.parse_args()
    device = torch.device("cuda", a.device)
    torch.cuda.set_device(device)
    a.output.mkdir(parents=True, exist_ok=False)
    x, reference = load(a.source, device), load(a.reference, device)
    if x.shape != reference.shape:
        raise ValueError("Mismatched frame sizes")
    render = prepare(x.shape, a.radius, a.blades, a.rotation, device)
    # Reject a bad kernel, a shifted origin or a broken edge before timing.
    flat = torch.full_like(x, 0.25)
    constant = render(flat, a.exposure, a.threshold)
    if not torch.allclose(flat, constant, atol=1e-5):
        raise AssertionError("Flat field")
    impulse = torch.zeros_like(x)
    y, c = x.shape[-2] // 2, x.shape[-1] // 2
    impulse[:, y, c] = 1.0
    response = render(impulse, 0.0, a.threshold)[0]
    if not torch.isclose(response.sum(), response.new_tensor(1.0), atol=5e-5):
        raise AssertionError("Flux")
    if not torch.allclose(response[y-3:y+4, c-3:c+4], response[y-3:y+4, c-3:c+4].flip((0, 1)), atol=1e-5) and a.blades % 2 == 0:
        raise AssertionError("Center")
    for _ in range(3):
        render(x, a.exposure, a.threshold)
    start, end = [torch.cuda.Event(enable_timing=True) for _ in range(2)]
    times = []
    for _ in range(15):
        start.record()
        output = render(x, a.exposure, a.threshold)
        end.record()
        end.synchronize()
        times.append(start.elapsed_time(end))
    if not torch.isfinite(output).all():
        raise ValueError("Non-finite GPU output")
    result = output.half().float()
    difference = (srgb8(result) - srgb8(reference)).abs()
    metrics = {
        "device": torch.cuda.get_device_name(device),
        "dimensions": [x.shape[-1], x.shape[-2]], "radius": a.radius,
        "median_kernel_ms": statistics.median(times),
        "differing_half_pixels": (result != reference).any(dim=0).sum().item(),
        "differing_srgb8_pixels": (difference.amax(dim=0) != 0).sum().item(),
        "mean_srgb8_error": difference.mean().item(),
        "max_srgb8_error": difference.max().item(),
        "exact": torch.equal(result, reference),
    }
    px = result.cpu().numpy().astype(np.float16)
    channels = {name: np.ascontiguousarray(px[k]) for k, name in enumerate("RGB")}
    channels["A"] = np.ones_like(px[0])
    OpenEXR.File({}, channels).write(str(a.output/"candidate.exr"))
    value = json.dumps(metrics, indent=2)
    (a.output/"metrics.json").write_text(value, encoding="utf8")
    print(value)


if __name__ == "__main__":
    main()
