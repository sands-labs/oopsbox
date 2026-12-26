"""Build the unsigned OopsBox arm64-v8a APK on Windows (Python 3.12+).

Run after pnpm install --frozen-lockfile and rustup target add aarch64-linux-android.
The release keystore is deliberately not needed here.
"""

import hashlib
import json
import lzma
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "src-tauri"
ANDROID = RUST / "gen/android"
APP = ANDROID / "app"
WORK = Path(os.getenv("OOPSBOX_ANDROID_WORK_DIR", RUST / "target/android-build")).resolve()
SDK = Path(os.getenv("ANDROID_HOME", Path.home() / "AppData/Local/Android/Sdk"))
NDK = SDK / "ndk/28.2.13676358"
LLVM = NDK / "toolchains/llvm/prebuilt/windows-x86_64"
BIN = LLVM / "bin"
TARGET = "aarch64-linux-android"
API = 24


def run(*args, cwd=ROOT):
    print("+", *args, flush=True)
    subprocess.run(args, cwd=cwd, check=True)


def build_botan():
    # botan-sys's vendored build treats a Windows host as an MSVC target.
    # Cross-compile the same locked source using the Android NDK instead.
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET],
        cwd=RUST,
    ))
    packages = {p["name"]: p for p in metadata["packages"]}
    if packages["botan-sys"]["version"] != "1.20261104.0":
        sys.exit("Review the Botan FFI configuration for the new botan-sys version.")
    src = Path(packages["botan-src"]["manifest_path"]).parent
    release = tomllib.loads((src / "release.toml").read_text("utf-8"))
    if release["version"] != "3.14.1":
        sys.exit("Review the new Botan release before cross-compiling.")
    name = f"Botan-{release['version']}"
    source = WORK / name
    out = WORK / "arm64"
    out.mkdir(parents=True, exist_ok=True)
    archive = src / "vendor" / f"{name}.tar.xz"
    with lzma.open(archive) as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != release["vendored_tar_sha256"]:
        sys.exit("Vendored Botan source failed the SHA-256 check.")
    library = out / "libbotan-3.a"
    if not library.exists() or library.stat().st_mtime < max(
        archive.stat().st_mtime, (NDK / "source.properties").stat().st_mtime
    ):
        with tarfile.open(archive) as tar:
            tar.extractall(WORK, filter="data")
        run(
            sys.executable, "configure.py", f"--with-build-dir={out.as_posix()}",
            "--build-targets=static", "--without-documentation", "--no-install-python-module",
            "--amalgamation", "--os=android", "--cpu=arm64", "--cc=clang",
            f"--cc-bin={BIN.as_posix()}/clang++.exe", f"--ar-command={BIN.as_posix()}/llvm-ar.exe",
            f"--cc-abi-flags=--target={TARGET}{API} --sysroot={LLVM.as_posix()}/sysroot",
            "--extra-cxxflags=-fPIC", "--optimize-for-size",
            "--disable-modules=tls,pkcs11,sodium,filters", cwd=source,
        )
        run(NDK / "prebuilt/windows-x86_64/bin/make.exe", "-f", out / "Makefile", "libs", cwd=source)

    # Mirror botan-sys/build/main.rs KNOWN_FFI_VERSIONS for Botan 3.14.1.
    ffi = [
        20191214, 20210220, 20230403, 20230711, 20231009, 20240408,
        20250506, 20250829, 20260303, 20260506, 20260811, 20261104,
    ]
    search = [f"native={out.as_posix()}", f"native={LLVM.as_posix()}/sysroot/usr/lib/{TARGET}"]
    cfg = [f"botan_ffi_{version}" for version in ffi]
    config = WORK / "override.toml"
    config.write_text(
        f"[target.{TARGET}.botan]\n"
        f"rustc-link-search = {json.dumps(search)}\n"
        'rustc-link-lib = ["static=botan-3", "static=c++_static", "static=c++abi"]\n'
        f"rustc-cfg = {json.dumps(cfg)}\n"
        f'ffi_version = "{ffi[-1]}"\n'
        'vendored = "1"\n',
        encoding="utf-8",
    )
    return config


def main():
    if os.name != "nt" or sys.version_info < (3, 12):
        sys.exit("Use Windows with Python 3.12 or newer.")
    if " " in str(WORK) or " " in str(SDK):
        sys.exit("Use paths without spaces for ANDROID_HOME and OOPSBOX_ANDROID_WORK_DIR.")
    if not (BIN / "clang++.exe").exists():
        sys.exit(f"Install Android NDK 28.2.13676358 under {SDK}.")
    java = Path(os.environ["JAVA_HOME"])
    config = json.loads((RUST / "tauri.conf.json").read_text("utf-8"))
    package = config["identifier"]
    library = tomllib.loads((RUST / "Cargo.toml").read_text("utf-8"))["lib"]["name"]
    generated = APP / "src/main/java" / package.replace(".", "/") / "generated"
    generated.mkdir(parents=True, exist_ok=True)
    clang = BIN / f"{TARGET}{API}-clang.cmd"
    os.environ.update(
        ANDROID_HOME=str(SDK), ANDROID_SDK_ROOT=str(SDK), NDK_HOME=str(NDK),
        ANDROID_NDK_HOME=str(NDK), ANDROID_NDK_ROOT=str(NDK),
        CARGO_TARGET_DIR=str(WORK / "target-app"),
        CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=str(clang),
        CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384",
        CC_aarch64_linux_android=str(clang),
        CXX_aarch64_linux_android=str(BIN / f"{TARGET}{API}-clang++.cmd"),
        AR_aarch64_linux_android=str(BIN / "llvm-ar.exe"),
        CMAKE_GENERATOR="Ninja",
        CMAKE_TOOLCHAIN_FILE_aarch64_linux_android=str(NDK / "build/cmake/android.toolchain.cmake"),
        CMAKE_ANDROID_ARCH_ABI="arm64-v8a", ANDROID_ABI="arm64-v8a", ANDROID_PLATFORM=f"android-{API}",
        WRY_ANDROID_LIBRARY=library, WRY_ANDROID_PACKAGE=package,
        TAURI_ANDROID_PACKAGE_UNESCAPED=package, TAURI_ANDROID_PROJECT_PATH=str(ANDROID),
        WRY_ANDROID_KOTLIN_FILES_OUT_DIR=str(generated),
        PATH=os.pathsep.join(map(str, [SDK / "cmake/3.22.1/bin", BIN, SDK / "platform-tools",
                                      java / "bin", os.environ["PATH"]])),
    )
    run(shutil.which("pnpm.cmd") or "pnpm", "build")
    override = build_botan()
    # Find Android's API-level shared libc before the NDK static archives.
    run("cargo", "--config", override, "rustc", "--locked", "--target", TARGET,
        "--release", "--lib", "--features", "tauri/custom-protocol", "--",
        f"-Lnative={LLVM / 'sysroot/usr/lib' / TARGET / str(API)}", cwd=RUST)
    # Gradle normally invokes the Tauri CLI for this step. The library was
    # already built with our target-specific Cargo configuration above.
    jni = APP / "src/main/jniLibs/arm64-v8a"
    jni.mkdir(parents=True, exist_ok=True)
    lib = f"lib{library}.so"
    native = WORK / "target-app" / TARGET / "release" / lib
    needed = subprocess.check_output([BIN / "llvm-readelf.exe", "-d", native])
    if b"[libc.so]" not in needed or b"[libc++_shared.so]" in needed:
        sys.exit("Unexpected Android runtime linkage. Check the NDK and linker configuration.")
    (jni / lib).unlink(missing_ok=True)  # The CLI may previously have left a symlink.
    shutil.copy2(native, jni / lib)
    version = config["version"]
    major, minor, patch = map(int, version.split("."))
    code = major * 1_000_000 + minor * 1_000 + patch
    (APP / "tauri.properties").write_text(
        f"tauri.android.versionName={version}\ntauri.android.versionCode={code}\n",
        encoding="utf-8",
    )
    run(ANDROID / "gradlew.bat", "--no-configuration-cache", "--max-workers=2",
        ":app:assembleArm64Release", "-x", "rustBuildArm64Release", cwd=ANDROID)
    print(APP / "build/outputs/apk/arm64/release/app-arm64-release-unsigned.apk")


if __name__ == "__main__":
    main()
