"""Run after pnpm install and Windows/Android builds. Python 3.10+ and curl required.

python scripts/notices.py OUTPUT_DIRECTORY [GRADLE_DEPENDENCIES_REPORT]
Use :app:dependencies --configuration arm64ReleaseRuntimeClasspath for the report.
"""
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import zipfile
from collections import defaultdict

ROOT = Path(__file__).resolve().parent.parent
OUT = Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
texts = defaultdict(set)
inventory = set()


def run(*command):
    return subprocess.check_output(command, cwd=ROOT, encoding="utf-8")


def add(label, body):
    text = body.replace("\r\n", "\n").strip()
    if text:
        texts[text].add(label)


def packaged(label, directory):
    for file in sorted(directory.iterdir()):
        if file.is_file() and re.match(r"^(unlicense|licen[cs]e|copying|notice|copyright)\b|^license_", file.name, re.I):
            add(label, file.read_text(encoding="utf-8-sig"))


def web_packages(deps):
    for name, p in deps.items():
        path = Path(p["path"])
        pkg = json.loads((path / "package.json").read_text(encoding="utf-8"))
        label = f"{name} {p['version']}"
        inventory.add(f"{label} | {pkg['license']} | https://www.npmjs.com/package/{name}/v/{p['version']}")
        packaged(label, path)
        web_packages(p.get("dependencies", {}))


web_packages(json.loads(run("pnpm.cmd" if os.name == "nt" else "pnpm", "list", "--json",
                           "--prod", "--depth", "Infinity"))[0]["dependencies"])

crates = {}
for target in ("x86_64-pc-windows-msvc", "aarch64-linux-android"):
    metadata = json.loads(run("cargo", "metadata", "--frozen", "--manifest-path",
                              "src-tauri/Cargo.toml", "--format-version", "1", "--filter-platform", target))
    crates.update({p["id"]: p for p in metadata["packages"] if p["source"]})

by_name = {p["name"]: Path(p["manifest_path"]).parent for p in crates.values()}
upstream_licenses = {}
for p in crates.values():
    name, version = p["name"], p["version"]
    path = Path(p["manifest_path"]).parent
    label = f"{name} {version}"
    if p["source"].startswith("registry+"):
        url = f"https://crates.io/crates/{name}/{version}"
    else:
        repo, revision = p["source"].removeprefix("git+").split("#")
        url = repo.split("?")[0].removesuffix(".git") + "/tree/" + revision
    inventory.add(f"{label} | {p['license'] or 'see included license'} | {url}")
    packaged(label, path)
    if p["license_file"]:
        add(label, Path(p["license_file"]).read_text(encoding="utf-8"))
    if any(label in labels for labels in texts.values()):
        continue
    # Some Rust workspaces ship the root license only in the source repository.
    if "Apache-2.0" in p["license"]:
        fallback = ROOT / "node_modules/@tauri-apps/api/LICENSE-APACHE-2.0"
    elif p["license"] == "MPL-2.0":
        fallback = by_name["cssparser"] / "LICENSE"
    elif p["license"] == "BSL-1.0":
        fallback = by_name["error-code"] / "LICENSE"
    else:
        if not p["repository"].startswith("https://github.com/"):
            raise ValueError(f"Check upstream license for {label}")
        repo = p["repository"].removeprefix("https://github.com/")
        rev = json.loads((path / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        source = f"https://raw.githubusercontent.com/{repo}/{rev}/LICENSE"
        if source not in upstream_licenses:
            upstream_licenses[source] = run("curl", "-fsSL", "--retry", "3", source)
        add(label, upstream_licenses[source])
        continue
    add(label, fallback.read_text(encoding="utf-8"))

for crate, vendor in [("libz-sys", "src/zlib"), ("aws-lc-sys", "aws-lc"),
                      ("aws-lc-sys", "aws-lc/third_party/fiat")]:
    packaged(f"{vendor} (bundled in {crate})", by_name[crate] / vendor)
with tarfile.open(next((by_name["botan-src"] / "vendor").glob("Botan-*.tar.xz"))) as tar:
    lic = next(m for m in tar if m.name.endswith("/license.txt"))
    add(lic.name.split("/")[0], tar.extractfile(lic).read().decode())

# The static WebView loader ships separately from its Rust bindings.
loader = "1.0.3800.47"
url = f"https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/{loader}/microsoft.web.webview2.{loader}.nupkg"
with zipfile.ZipFile(io.BytesIO(subprocess.check_output(["curl", "-fsSL", "--retry", "3", url]))) as sdk:
    library = by_name["webview2-com-sys"] / "x64/WebView2LoaderStatic.lib"
    if sdk.read("build/native/x64/WebView2LoaderStatic.lib") != library.read_bytes():
        raise ValueError("Update WebView2 loader version")
    for filename in ("LICENSE.txt", "NOTICE.txt"):
        add(f"Microsoft.Web.WebView2 {loader}", sdk.read(filename).decode("utf-8-sig"))

if "LOCALAPPDATA" in os.environ:
    nsis = Path(os.environ["LOCALAPPDATA"]) / "tauri/NSIS/COPYING"
    if nsis.exists():
        add("NSIS installer", nsis.read_text(encoding="utf-8"))

android_license = (ROOT / "node_modules/@tauri-apps/api/LICENSE-APACHE-2.0").read_text()
add("AndroidX, Material Components for Android, Kotlin, KotlinX, JSpecify, Jackson, "
    "Error Prone, JetBrains annotations and Guava", android_license)
if len(sys.argv) > 2:
    report = Path(sys.argv[2]).read_text(encoding="utf-8", errors="replace")
    artifacts = re.findall(r"---\s+([\w.-]+):([\w.-]+):([\w.+-]+)(?: -> ([\w.+-]+))?", report)
    if not artifacts:
        raise ValueError("Missing Gradle runtime dependency graph")
    gradle = Path(os.getenv("GRADLE_USER_HOME", Path.home() / ".gradle"))
    cache = gradle / "caches/modules-2/files-2.1"
    for group, name, version, selected in artifacts:
        coordinate = f"{group}:{name}:{selected or version}"
        if f"{coordinate} | Android runtime" in inventory:
            continue
        inventory.add(f"{coordinate} | Android runtime")
        for archive in (cache / group / name / (selected or version)).glob("*/*"):
            if archive.suffix not in {".aar", ".jar"}:
                continue
            with zipfile.ZipFile(archive) as jar:
                for file in jar.namelist():
                    if re.fullmatch(r"META-INF/.*(?:LICENSE|NOTICE|COPYRIGHT)(?:\.txt)?", file, re.I):
                        add(coordinate, jar.read(file).decode("utf-8-sig"))

header = """OopsBox — third-party software notices
Windows and Android

Source and build files: https://github.com/sands-labs/oopsbox
The release tag identifies the exact source revision. See Cargo.lock and
pnpm-lock.yaml for dependency checksums. Unmodified crate sources, including
MPL-2.0 components, can be obtained from the versioned links below.
The inventory includes build dependencies and platform-specific packages.
License expressions reflect upstream options. Identical texts are grouped.
"""
lines = [header, *sorted(inventory)]
for body, names in sorted(texts.items(), key=lambda pair: sorted(pair[1])):
    lines.extend(["", "=" * 76, *sorted(names), "", body])

target = OUT / "THIRD-PARTY-NOTICES.txt"
target.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
rust_docs = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"
sdk = Path(os.getenv("ANDROID_HOME", Path.home() / "AppData/Local/Android/Sdk"))
ndk = sdk / "ndk/28.2.13676358"
with zipfile.ZipFile(target.with_suffix(".zip"), "w", zipfile.ZIP_DEFLATED) as archive:
    for source, name in [
        (target, target.name),
        (rust_docs / "COPYRIGHT-library.html", "Rust-COPYRIGHT-library.html"),
        (ndk / "NOTICE", "Android-NDK-NOTICE.txt"),
        (ndk / "NOTICE.toolchain", "Android-NDK-toolchain-NOTICE.txt"),
    ]:
        archive.writestr(zipfile.ZipInfo(name), source.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
print(f"{target}: {len(inventory)} packages, {len(texts)} notice texts")
