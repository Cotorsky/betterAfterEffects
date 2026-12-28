"""Install or restore a verified local AE 2027 / BAE release. No network access."""

import argparse
import hashlib
import json
import os
import secrets
import shutil
import sys
from pathlib import Path

FILES = {
    "yy": "YY_Ramp/YY_Ramp+.aex",
    "g": "Glitch 7in1 v1.2.1/Glitch7in1.aex",
    "dir": "OLM/OLMDirectionalBlur.aex",
    "kira": "OLM/OLMKiraKira.aex",
    "db": "PSOFT/CelFX/P_Deband.aex",
    "rgb": "PSOFT/CelFX/P_BlurRGB.aex",
    "efx": "EFX Chromatic Aberration v2.0.0/EFXChromaticAberration64.aex",
    "sort": "Ae Pixel Sorter v2.2.1/AEPixelSorter2.aex",
    "host": "bae.exe",
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def safe(folder, rel, existing=True):
    # A signed-off table, never a path supplied by a manifest.
    root = folder.resolve(strict=True)
    file = folder / rel
    require(
        file.parent.resolve(strict=True).is_relative_to(root), f"Out of scope {file}"
    )
    for item in [file, *file.parents]:
        require(
            not item.is_symlink() and not item.is_junction(), f"Refusing link {item}"
        )
        if item == folder:
            break
    require(file.resolve().is_relative_to(root), f"Path escaped {file}")
    if existing or file.exists():
        require(file.is_file(), f"Expected regular file {file}")
    return file


def idle():
    import psutil

    watched = {
        "afterfx.com",
        "afterfx.exe",
        "aerender.exe",
        "aerendercore.exe",
        "bae.exe",
        "bae-aex-runner.exe",
    }
    busy = [
        p.info["name"]
        for p in psutil.process_iter(["name"])
        if (p.info["name"] or "").lower() in watched
    ]
    require(not busy, f"Close the hosts before changing files: {busy}")


def paths():
    return Path(
        os.environ["ProgramFiles"]
    ) / "Adobe/Adobe After Effects 2027/Support Files/Plug-ins", Path(
        os.environ["LOCALAPPDATA"]
    ) / "Programs/BAE"


def copy_replace(source, target, source_hash, expected, gate):
    tmp = target.with_name(".fourfx-" + secrets.token_hex(12) + ".tmp")
    require(
        not tmp.exists() and not tmp.is_symlink(), f"Unexpected temporary file {tmp}"
    )
    try:
        with source.open("rb") as fi, tmp.open("xb") as fo:
            shutil.copyfileobj(fi, fo)
            fo.flush()
            os.fsync(fo.fileno())
        require(digest(tmp) == source_hash, f"Copy failed {target.name}")
        gate()
        if expected is None:
            # On Windows rename fails if a file has appeared since preflight.
            require(
                not target.exists() and not target.is_symlink(),
                f"Unexpected file {target}",
            )
            os.rename(tmp, target)
        else:
            require(
                not target.is_symlink() and digest(target) == expected,
                f"Target changed {target}",
            )
            os.replace(tmp, target)
    finally:
        if tmp.exists() and not tmp.is_symlink():
            tmp.unlink()


def layout(package, plugins, app):
    manifest = json.loads(
        safe(package, "manifest.json").read_text(encoding="utf-8-sig")
    )
    require(
        manifest["format"] == 1 and set(manifest["files"]) == set(FILES),
        "Manifest layout",
    )
    rows = []
    for tag, rel in FILES.items():
        row = manifest["files"][tag]
        require(row["file"] == rel, f"Unexpected relative path for {tag}")
        slot = app if tag == "host" else plugins
        dest = safe(slot, rel)
        source = {}
        for version in ("original", "accelerated"):
            path = safe(package, version + "/" + rel)
            require(digest(path) == row[version], f"Wrong package file {path}")
            source[version] = path
        old, new = row["original"], row["accelerated"]
        current = digest(dest)
        require(
            old != new and current in (old, new),
            f"Unrecognized current version {dest}. Nothing overwritten.",
        )
        backend = safe(slot, rel + ".vendor", False) if tag != "host" else None
        if backend and backend.exists():
            require(digest(backend) == old, f"Backend changed {backend}")
        state = "original" if current == old else "accelerated"
        rows.append(
            {
                "tag": tag,
                "file": dest,
                "backend": backend,
                "source": source,
                "sha": row,
                "state": state,
                "had_backend": bool(backend and backend.exists()),
            }
        )
    return rows


def physical(row, version):
    backend = row["backend"]
    return row["state"] == version and (
        backend is None or backend.exists() == (version == "accelerated")
    )


def remove_backend(row):
    backend = row["backend"]
    if backend and backend.exists():
        require(
            not backend.is_symlink()
            and digest(backend) == row["sha"]["original"]
            and digest(row["file"]) == row["sha"]["original"],
            "Cannot remove non-original companion",
        )
        backend.unlink()


def companion(row, gate):
    backend = row["backend"]
    if backend and not backend.exists():
        copy_replace(
            row["source"]["original"], backend, row["sha"]["original"], None, gate
        )


def switch(package, plugins, app, action, gate=idle):
    rows = layout(package, plugins, app)
    if action == "check":
        for r in rows:
            print(
                r["tag"], r["state"], "OK" if physical(r, r["state"]) else "incomplete"
            )
        require(
            all(physical(r, rows[0]["state"]) for r in rows), "Partial installation"
        )
        return rows[0]["state"]
    require(action in ("install", "restore"), "Invalid action")
    wanted = "accelerated" if action == "install" else "original"
    gate()
    if all(physical(r, wanted) for r in rows):
        return wanted
    changes = []
    try:
        for r in rows:
            if wanted == "accelerated":
                companion(r, gate)
            if r["state"] != wanted:
                copy_replace(
                    r["source"][wanted],
                    r["file"],
                    r["sha"][wanted],
                    r["sha"][r["state"]],
                    gate,
                )
                changes.append(r)
            require(
                digest(r["file"]) == r["sha"][wanted],
                f"Verification failed: {r['tag']}",
            )
        gate()
        if wanted == "original":
            for r in rows:
                remove_backend(r)
        require(
            all(physical(r, wanted) for r in layout(package, plugins, app)),
            "Incomplete verification",
        )
    except BaseException as problem:
        errors = []
        for r in reversed(rows):
            try:
                if r["had_backend"]:
                    companion(r, gate)
                if r in changes:
                    first = r["state"]
                    copy_replace(
                        r["source"][first],
                        r["file"],
                        r["sha"][first],
                        r["sha"][wanted],
                        gate,
                    )
                if not r["had_backend"] and r["state"] == "original":
                    remove_backend(r)
            except (OSError, RuntimeError) as issue:
                errors.append(str(issue))
        if errors:
            raise RuntimeError(f"Recovery required: {errors}") from problem
        raise
    return wanted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["check", "install", "restore"])
    parser.add_argument("--package", type=Path, default=Path(__file__).resolve().parent)
    opts = parser.parse_args()
    require(sys.platform == "win32", "Windows only")
    print(
        "Verified state",
        switch(opts.package.resolve(strict=True), *paths(), opts.action),
    )


if __name__ == "__main__":
    main()
