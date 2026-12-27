"""Stamp only the disposable build checkout, using the pushed tag as source of truth."""

import os
import re
import tomllib
from pathlib import Path


def version(tag):
    if not re.fullmatch(r"v(?:0|[1-9][0-9]{0,4})(?:\.(?:0|[1-9][0-9]{0,4})){2}", tag):
        raise ValueError("Use a version tag such as v1.2.3")
    if any(int(p) > 65535 for p in tag[1:].split(".")):
        raise ValueError("Windows version component out of range")
    return tag[1:]


if __name__ == "__main__":
    manifest = Path("Cargo.toml")
    current = tomllib.loads(manifest.read_text(encoding="utf8"))["package"]["version"]
    release = (
        version(os.environ["GITHUB_REF_NAME"])
        if os.environ.get("GITHUB_REF_TYPE") == "tag"
        else version(os.environ.get("TEST_TAG") or "v" + current)
    )
    for path in [manifest, Path("Cargo.lock")]:
        text = path.read_text(encoding="utf8")
        marker = f'name = "md2gov"\nversion = "{current}"'
        if text.count(marker) != 1:
            raise ValueError(f"Cannot stamp {path}")
        path.write_text(
            text.replace(marker, marker.replace(current, release)), encoding="utf8"
        )
    rc = Path("ui/windows.rc")
    text = rc.read_text(encoding="utf8")
    text = re.sub(
        r"(?m)^((?:FILE|PRODUCT)VERSION )\d+,\d+,\d+,\d+$",
        lambda m: m[1] + release.replace(".", ",") + ",0",
        text,
    )
    text = re.sub(
        r'("(?:File|Product)Version", ")\d+\.\d+\.\d+"',
        lambda m: m[1] + release + '"',
        text,
    )
    rc.write_text(text, encoding="utf8")
    with open(os.environ["GITHUB_ENV"], "a", encoding="utf8") as env:
        print(f"MD2GOV_VERSION={release}", file=env)
    print("Building", release)
