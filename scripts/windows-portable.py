"""Build the Windows x64 portable edition from an x64 Native Tools prompt."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
TAURI = ROOT / "src-tauri"
TARGET = TAURI / "target"
NAME = "OopsBox Portable"
RUNTIME = ("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")


def build(config):
    overlay = {
        "productName": NAME,
        "mainBinaryName": NAME,
        "identifier": config["identifier"] + ".portable",
        "app": {"appDirectoriesOverride": "./Data"},
        "bundle": {"active": False},
    }
    TARGET.mkdir(exist_ok=True)
    path = TARGET / "portable.conf.json"
    path.write_text(json.dumps(overlay, ensure_ascii=False, indent=2), encoding="utf-8")
    subprocess.run(
        [
            "pnpm.cmd", "exec", "tauri", "build", "--ci", "--no-bundle",
            "--config", str(path), "--", "--locked",
        ],
        cwd=ROOT,
        check=True,
        env={**os.environ, "CARGO_TARGET_DIR": str(TARGET)},
    )
    exe = TARGET / "release" / f"{NAME}.exe"
    with exe.open("rb") as binary:
        binary.seek(0x3C)
        binary.seek(int.from_bytes(binary.read(4), "little"))
        if binary.read(6) != b"PE\0\0\x64\x86":
            raise RuntimeError("Expected a Windows x64 executable")
    return exe


def write_zip(dest, exe, crt, version):
    # Never archive a directory. Running the app may have created private data.
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as archive:
        for file in [exe, ROOT / "LICENSE", *(crt / name for name in RUNTIME)]:
            archive.write(file, f"{NAME}/{file.name}")
        archive.write(ROOT / "docs/PORTABLE.txt", f"{NAME}/README.txt")
        notices = TARGET / "notices/THIRD-PARTY-NOTICES.zip"
        if not notices.exists():
            notices = ROOT / f"releases/v{version}/THIRD-PARTY-NOTICES.zip"
        if notices.exists():
            with zipfile.ZipFile(notices) as source:
                for filename in ("THIRD-PARTY-NOTICES.txt", "Rust-COPYRIGHT-library.html"):
                    archive.writestr(f"{NAME}/{filename}", source.read(filename))
        else:
            print("No third-party notices found. Generate them before distribution.")


def package(exe, crt, version):
    out = TARGET / "release/bundle/portable"
    out.mkdir(parents=True, exist_ok=True)
    dest = out / f"OopsBox-{version}-windows-x64-portable.zip"
    with tempfile.TemporaryDirectory(dir=out) as temp:
        archive = Path(temp) / dest.name
        write_zip(archive, exe, crt, version)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = archive.with_suffix(".zip.sha256")
        checksum.write_text(f"{digest}  {dest.name}\n", encoding="ascii", newline="\n")
        archive.replace(dest)
        checksum.replace(out / checksum.name)
    print(f"{dest}\nSHA-256  {digest}")


if __name__ == "__main__":
    if os.name != "nt" or not os.environ.get("VCToolsRedistDir"):
        raise SystemExit("Run pnpm portable from an x64 Native Tools Command Prompt.")
    redist = Path(os.environ["VCToolsRedistDir"]) / "x64"
    crt = next(redist.glob("Microsoft.VC*.CRT"), None)
    if crt is None or not all((crt / dll).is_file() for dll in RUNTIME):
        raise SystemExit(f"Missing Visual C++ x64 runtime files in {redist}")
    config = json.loads((TAURI / "tauri.conf.json").read_text(encoding="utf-8"))
    package(build(config), crt, config["version"])
