"""Build a local SmartFX adapter from the installed effect's registration metadata."""

import argparse
import ctypes as ct
import hashlib
import json
import os
import shutil
import struct
import subprocess
from ctypes import wintypes as win
from pathlib import Path

base = Path(__file__).resolve().parents[1]
k = ct.WinDLL("kernel32", use_last_error=True)
P = ct.c_void_p
W = ct.c_wchar_p


def fn(name, ret, *a):
    f = getattr(k, name)
    f.argtypes = a
    f.restype = ret
    return f


load = fn("LoadLibraryExW", P, W, P, win.DWORD)
release = fn("FreeLibrary", win.BOOL, P)
find = fn("FindResourceW", P, P, P, W)
size = fn("SizeofResource", win.DWORD, P, P)
loadr = fn("LoadResource", P, P, P)
lock = fn("LockResource", P, P)
cb = ct.WINFUNCTYPE(win.BOOL, P, W, P, ct.c_ssize_t)
enum = fn("EnumResourceNamesW", win.BOOL, P, W, cb, ct.c_ssize_t)
begin = fn("BeginUpdateResourceW", P, W, win.BOOL)
change = fn("UpdateResourceW", win.BOOL, P, W, P, win.WORD, P, win.DWORD)
end = fn("EndUpdateResourceW", win.BOOL, P, win.BOOL)


def properties(path):
    h = load(str(path), None, 0x22)
    if not h:
        raise ct.WinError(ct.get_last_error())
    resources = []

    @cb
    def get(h, t, n, _):
        r = find(h, n, t)
        if r:
            resources.append(ct.string_at(lock(loadr(h, r)), size(h, r)))
        return 1

    try:
        enum(h, "PiPL", get, 0)
    finally:
        release(h)
    if len(resources) != 1:
        raise ValueError("expected one effect descriptor")
    data = resources[0]
    props = {}
    pos = 10
    for i in range(struct.unpack_from("<I", data, 6)[0]):
        maker, key, ident, count = struct.unpack_from("<4s4sII", data, pos)
        assert maker == b"MIB8" and ident == 0
        pos += 16
        props[key[::-1].decode()] = data[pos : pos + count]
        pos += (count + 3) & ~3
    return props


def descriptor(path):
    metadata = properties(path)
    assert metadata["kind"] == b"TKFe"
    entry = metadata["8664"].split(b"\x00")[0].decode()
    assert entry in ["EntryPointFunc", "entryPointFunc", "EffectMain"]
    fields = [
        "kind",
        "name",
        "catg",
        "8664",
        "ePVR",
        "eSVR",
        "eVER",
        "eINF",
        "eGLO",
        "eGL2",
        "eMNA",
        "aeFL",
        "eURL",
    ]
    pairs = []
    for field in fields:
        if field not in metadata:
            continue
        value = b"FourFxMain\x00" if field == "8664" else metadata[field]
        if field == "eGL2":
            value = struct.pack("<I", struct.unpack_from("<I", value)[0] | 0x00200000)
        pad = value + b"\x00" * (-len(value) % 4)
        pairs.append(
            struct.pack("<4s4sII", b"MIB8", field.encode()[::-1], 0, len(pad)) + pad
        )
    return entry, struct.pack("<HII", 1, 0, len(pairs)) + b"".join(pairs)


def write_resource(binary, data):
    h = begin(str(binary), 0)
    if not h:
        raise ct.WinError(ct.get_last_error())
    ok = change(h, "PiPL", 16000, 0, data, len(data))
    if not end(h, int(not ok)) or not ok:
        raise ct.WinError(ct.get_last_error())


def compile_cuda(tag, target):
    folder = Path(os.environ["CUDA_PATH"]) / "bin/x64"
    with os.add_dll_directory(str(folder)):
        rtc = ct.WinDLL(str(folder / "nvrtc64_130_0.dll"))
        prg = P()

        def check(code):
            if code:
                raise RuntimeError("NVRTC " + str(code))

        data = (
            (base / "kernels/common.cuh").read_bytes()
            + b"\n"
            + (base / "kernels" / (tag + ".cu")).read_bytes()
        )
        check(rtc.nvrtcCreateProgram(ct.byref(prg), data, b"fx.cu", 0, None, None))
        try:
            opts = (ct.c_char_p * 2)(b"--gpu-architecture=sm_120", b"--std=c++17")
            status = rtc.nvrtcCompileProgram(prg, len(opts), opts)
            n = ct.c_size_t()
            check(rtc.nvrtcGetProgramLogSize(prg, ct.byref(n)))
            buf = ct.create_string_buffer(n.value)
            check(rtc.nvrtcGetProgramLog(prg, buf))
            if buf.value:
                print(buf.value.decode(errors="replace"))
            check(status)
            check(rtc.nvrtcGetCUBINSize(prg, ct.byref(n)))
            code = ct.create_string_buffer(n.value)
            check(rtc.nvrtcGetCUBIN(prg, code))
            assert code.raw.startswith(b"\x7fELF")
            target.write_bytes(code.raw)
        finally:
            rtc.nvrtcDestroyProgram(ct.byref(prg))


def build(tag, vendor, target, mode):
    import blake3

    vendor = vendor.resolve(strict=True)
    key = blake3.blake3(vendor.read_bytes()).hexdigest()
    known = json.loads((base / "builds.json").read_text(encoding="utf8"))
    if known[tag]["blake3"] != key:
        raise ValueError("unvalidated plug-in build")
    entry, header = descriptor(vendor)
    if entry != known[tag]["entry"]:
        raise ValueError("unexpected effect entry")
    filename = known[tag]["filename"]
    target = target.resolve()
    target.mkdir(exist_ok=True, parents=True)
    new = target / filename
    if (
        target == vendor.parent
        or new == vendor
        or new.is_symlink()
        or Path(str(new) + ".vendor").is_symlink()
    ):
        raise ValueError("staging cannot overwrite installed plug-ins")
    cust = base / "target" / "kernels"
    cust.mkdir(exist_ok=True, parents=True)
    kernel = cust / (tag + ".cubin")
    compile_cuda(tag, kernel)
    env = os.environ.copy()
    env["RUSTFLAGS"] = (
        env.get("RUSTFLAGS", "") + " -C link-arg=/Brepro -C link-arg=/NOLOGO"
    ).strip()
    mode_key = hashlib.sha256(
        kernel.read_bytes()
        + (base.parent / "resources.rs").read_bytes()
        + b"".join(f.read_bytes() for f in sorted((base / "src").glob("*.rs")))
    ).hexdigest()
    env.update(
        FOURFX_KEY=mode_key,
        FOURFX_ORIGINAL=key,
        FOURFX_ENTRY=entry,
        FOURFX_TAG=tag,
        FOURFX_KERNEL=str(kernel),
    )
    opts = ["cargo", mode, "--offline", "--locked", "--release"]
    if mode == "clippy":
        opts += ["--all-targets", "--", "-D", "warnings"]
    subprocess.run(opts, cwd=base, env=env, check=True)
    if mode != "build":
        return
    backend = target / (filename + ".vendor")
    if backend.exists() and backend.read_bytes() != vendor.read_bytes():
        raise ValueError("original changed")
    if not backend.exists():
        shutil.copy2(vendor, backend)
    shutil.copy2(base / "target/release/cotorsky_fourfx.dll", new)
    write_resource(new, header)
    a, b = properties(vendor), properties(new)
    assert (
        int.from_bytes(b["eGL2"], "little")
        == int.from_bytes(a["eGL2"], "little") | 0x00200000
    )
    for v in ("kind", "eGLO", "eVER", "name", "catg", "eMNA"):
        assert a[v].rstrip(b"\x00") == b[v].rstrip(b"\x00")
    print(
        tag,
        new.stat().st_size,
        hashlib.sha256(new.read_bytes()).hexdigest(),
        flush=True,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("tag")
    p.add_argument("vendor", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--mode", choices=["build", "test", "clippy"], default="build")
    a = p.parse_args()
    build(a.tag, a.vendor, a.output, a.mode)
