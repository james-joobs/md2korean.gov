"""Install the pinned rhwp release into the job's temporary directory."""

import hashlib
import os
import platform
import shutil
import tarfile
import urllib.request
import zipfile
from pathlib import Path

PIN = "v0.8.6"
RUNTIMES = {
    ("Windows", "AMD64"): (
        "windows-x86_64.zip",
        "867e0a84b778ebda92b88433ede301818eaea21e7d58eb77ff9a732f41d170d9",
    ),
    ("Darwin", "arm64"): (
        "macos-aarch64.tar.gz",
        "7d8928faeb03f00c35c8028f0b562f08f3da22bef86f750e0d7e0cd19344eaa3",
    ),
}


def main():
    suffix, expected = RUNTIMES[(platform.system(), platform.machine())]
    name = f"rhwp-{PIN}-{suffix}"
    folder = Path(os.environ["RUNNER_TEMP"]) / "rhwp-bin"
    folder.mkdir(exist_ok=True)
    archive = folder / name
    url = f"https://github.com/edwardkim/rhwp/releases/download/{PIN}/{name}"
    with urllib.request.urlopen(url, timeout=90) as src, archive.open("wb") as dst:
        shutil.copyfileobj(src, dst)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != expected:
        raise ValueError("rhwp checksum mismatch")
    if platform.system() == "Windows":
        with zipfile.ZipFile(archive) as z:
            for f in ("rhwp.exe", "LICENSE"):
                (folder / f).write_bytes(z.read("rhwp/" + f))
        sdk = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/bin"
        rc = max(sdk.glob("10.*/x64/rc.exe"))
        add_path(rc.parent)
    else:
        with tarfile.open(archive) as z:
            for f in ("rhwp", "LICENSE"):
                (folder / f).write_bytes(z.extractfile("rhwp/" + f).read())
        (folder / "rhwp").chmod(0o755)
    add_path(folder)
    with open(os.environ["GITHUB_ENV"], "a", encoding="utf8") as env:
        print(f"RHWP_LICENSE={folder / 'LICENSE'}", file=env)
        print(f"RHWP_BIN={folder}", file=env)


def add_path(folder):
    with open(os.environ["GITHUB_PATH"], "a", encoding="utf8") as path:
        print(folder, file=path)


if __name__ == "__main__":
    main()
