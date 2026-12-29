"""Build locally from user-supplied effect registrations. Never install or replace originals."""
import argparse
import ctypes as ct
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parent
sys.path.insert(0, str(BASE / "fourfx" / "tools"))
import build as resources


def descriptor(file):
    handle = resources.load(str(file), None, 0x22)
    if not handle:
        raise OSError(file)
    try:
        resource = resources.find(handle, 16000, "PiPL")
        if not resource:
            raise ValueError(f"No unique PiPL 16000 in {file.name}")
        return ct.string_at(
            resources.lock(resources.loadr(handle, resource)), resources.size(handle, resource)
        )
    finally:
        resources.release(handle)


def native_descriptor(props, entry):
    # Use our own callbacks, version and supported flags for independent implementations.
    props = dict(props)
    props["8664"] = entry.encode("ascii") + bytes(1)
    for key, val in (("eVER", 0x00118001), ("eGLO", 0x02000000), ("eGL2", 0x08001408)):
        props[key] = struct.pack("<I", val)
    out = struct.pack("<HII", 1, 0, len(props))
    for key, val in props.items():
        out += struct.pack("<4s4sII", b"MIB8", key.encode()[::-1], 0, len(val))
        out += val + bytes(-len(val) % 4)
    return out


def build(args):
    import blake3

    base = BASE / args.mode
    manifest = json.loads(args.manifest.read_text("utf-8-sig"))
    root = args.media.resolve(strict=True)
    dest = args.output.resolve()
    if dest.is_relative_to(root) or dest.exists() or not manifest:
        raise ValueError("Use a new output directory outside MediaCore and a nonempty manifest")
    records = []
    seen = set()
    pins = []
    for r in manifest:
        rel = Path(r["file"])
        src = root / rel
        if (rel.is_absolute() or ".." in rel.parts or src.resolve() != src
                or not src.is_relative_to(root) or src.suffix.lower() != ".aex"
                or src.name.lower() in seen or not src.is_file()):
            raise ValueError(rel)
        seen.add(src.name.lower())
        raw = src.read_bytes()
        if hashlib.sha256(raw).hexdigest() != r["sha256"].lower():
            raise ValueError(f"Unexpected original: {rel}")
        props = resources.properties(src)
        key = props["eMNA"][1:1 + props["eMNA"][0]].decode("utf8")
        if key != r["match"]:
            raise ValueError(f"Wrong registration: {rel}")
        if args.mode == "ignite":
            entry = {"com.FXHOME.HitFilm.WitnessProtection": "BaeWitness",
                     "com.FXHOME.HitFilm.WitnessProte": "BaeWitness",
                     "com.FXHOME.HitFilm.Dehaze": "BaeDehaze"}[key]
            payload = native_descriptor(props, entry)
        else:
            if props["8664"].rstrip(bytes(1)) != (
                b"mainB" if args.mode == "revision" else b"EntryPointFunc"
            ):
                raise ValueError(f"Unexpected x64 entry point: {rel}")
            pin = src.name+"\t"+blake3.blake3(raw).hexdigest()
            if args.mode == "revision":
                pin+="\t"+str(int(r["index"]))
            pins.append(pin)
            payload = descriptor(src)
        records.append((rel, payload))
    dest.mkdir(parents=True)
    if pins:
        (base / "inputs").mkdir(exist_ok=True)
        (base / "inputs/files.tsv").write_text("\n".join(sorted(pins))+"\n", encoding="utf8")
    env = os.environ.copy()
    env["RUSTFLAGS"] = (env.get("RUSTFLAGS","")+" -C link-arg=/Brepro -C link-arg=/NOLOGO").strip()
    subprocess.run(["cargo", "build", "--release", "--locked", "--target-dir", str(dest/"target")],
                   cwd=base, env=env, check=True)
    lib = {"ignite":"ae_ignite_compat","ignite-sequence":"ignite_sequence",
           "revision":"rv_coordinator"}[args.mode]
    for rel, payload in records:
        result = dest/"adapters"/rel
        result.parent.mkdir(exist_ok=True, parents=True)
        shutil.copy2(dest/"target/release"/(lib+".dll"), result)
        resources.write_resource(result, payload)
        if descriptor(result) != payload:
            raise ValueError(result)
        print(rel, hashlib.sha256(result.read_bytes()).hexdigest())


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["ignite","ignite-sequence","revision"])
    for arg in ["manifest","media","output"]:
        parser.add_argument(arg,type=Path)
    build(parser.parse_args())
