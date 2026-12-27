"""Test a downloaded ZIP outside the checkout with Korean and spaced paths."""

import json
import os
import plistlib
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

windows = sys.platform == "win32"
archive = Path(sys.argv[1]).resolve()
source = Path("examples/본문추천-원고.md").resolve()
with tempfile.TemporaryDirectory(prefix="문서로 테스트 ") as tmp:
    root = Path(tmp)
    if windows:
        with zipfile.ZipFile(archive) as z:
            z.extractall(root)
        (exe,) = root.glob("*/md2gov.exe")
        engine = exe.with_name("rhwp.exe")
    else:
        subprocess.run(["ditto", "-x", "-k", archive, root], check=True)
        (app,) = root.glob("*.app")
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
        if version := os.environ.get("MD2GOV_VERSION"):
            info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
            assert (
                info["CFBundleShortVersionString"] == info["CFBundleVersion"] == version
            )
        exe = app / "Contents/MacOS/md2gov"
        engine = exe.with_name("rhwp")
    assert engine.is_file()

    def run(*cmd):
        p = subprocess.run(cmd, check=False, cwd=root, capture_output=True, timeout=90)
        if p.returncode:
            raise RuntimeError(
                f"{cmd[0].name} {cmd[1]} failed: {p.returncode:#x} {p.stderr.decode('utf8', 'replace')[-1500:]}"
            )
        return p.stdout

    print(run(engine, "--version").decode().strip(), flush=True)
    for rule in ["form-6c1eff438243562f", "report"]:
        hwpx = root / f"한글 결과 {rule}.hwpx"
        md = hwpx.with_suffix(".md")
        run(exe, "convert", rule, source, hwpx)
        pages = json.loads(run(engine, "export-text", hwpx, "--json"))["pages"]
        assert "예시문화재단" in "".join(p["text"] for p in pages)
        run(exe, "extract", hwpx, md)
        assert "예시문화재단" in md.read_text(encoding="utf8")
        print(rule, "MD -> HWPX -> MD passed", flush=True)
    if windows:
        subprocess.run(
            [
                "pwsh",
                "-NoProfile",
                "-STA",
                "-File",
                Path(__file__).with_name("windows-ui.ps1").resolve(),
                exe,
                source,
                Path("windows-preview.png").resolve(),
            ],
            cwd=root,
            check=True,
            timeout=180,
        )
