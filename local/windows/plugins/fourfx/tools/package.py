"""Build a local, non-redistributable installation and rollback folder."""

import argparse
import json
import shutil
from pathlib import Path

import blake3
from install import FILES, digest, require, safe


def freeze(target, original_plugins, original_host, built, new_host):
    source = Path(__file__).resolve().parent
    builds = json.loads((source.parent / "builds.json").read_text(encoding="utf8"))
    require(not target.exists(), "Use a new release directory")
    target.mkdir(parents=True)
    receipt = {"format": 1, "files": {}}
    for tag, rel in FILES.items():
        if tag == "host":
            a, b = original_host, new_host
        else:
            a = safe(original_plugins, rel)
            b = safe(built, tag + "/" + Path(rel).name)
            require(
                blake3.blake3(a.read_bytes()).hexdigest() == builds[tag]["blake3"],
                f"Vendor build changed: {tag}",
            )
            require(
                digest(a)
                == digest(safe(built, tag + "/" + Path(rel).name + ".vendor")),
                f"Candidate backend changed: {tag}",
            )
        hashes = {"file": rel, "original": digest(a), "accelerated": digest(b)}
        require(hashes["original"] != hashes["accelerated"], f"Same binaries: {tag}")
        for side, path in (("original", a), ("accelerated", b)):
            dest = target / side / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, dest)
            require(digest(dest) == hashes[side], f"Failed to stage {tag} {side}")
        receipt["files"][tag] = hashes
    (target / "manifest.json").write_text(
        json.dumps(receipt, indent=2) + "\n", encoding="utf8"
    )
    shutil.copy2(source / "install.py", target / "install.py")
    return receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", type=Path)
    parser.add_argument("--original-plugins", type=Path, required=True)
    parser.add_argument("--original-host", type=Path, required=True)
    parser.add_argument("--built", type=Path, required=True)
    parser.add_argument("--new-host", type=Path, required=True)
    print(json.dumps(freeze(**vars(parser.parse_args())), indent=2))
