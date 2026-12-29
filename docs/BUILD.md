# 소스에서 빌드하기

Git 태그와 같은 버전의 [릴리스](https://github.com/sands-labs/oopsbox/releases)에서 전체 앱 소스와 의존성 고지를 받을 수 있습니다. 빌드는 패키지를 내려받기 위해 네트워크가 필요합니다. 사용 중에는 앱 서버가 필요하지 않습니다.

## Windows x64

Windows용 MSVC Rust 도구 모음, Visual Studio C++ 빌드 도구와 Windows SDK, WebView2, Git, Node.js 22, pnpm 10.32.1, CMake와 Python 3.12를 준비합니다. 빌드에 사용한 Rust는 1.94입니다. **x64 Native Tools Command Prompt**에서 `cl`, `nmake`, `python3`, `cmake`가 실행되어야 합니다. Botan을 소스에서 컴파일하기 때문에 최초 빌드는 시간이 걸립니다.

아래 명령으로 Windows v0.2.0 설치 파일과 포터블 ZIP을 함께 빌드합니다. 배포용 ZIP을 만들 때는 빌드 전에 [릴리스의 타사 고지](https://github.com/sands-labs/oopsbox/releases/download/v0.2.0/THIRD-PARTY-NOTICES.zip)를 `src-tauri/target/notices/THIRD-PARTY-NOTICES.zip`에 두거나 아래의 고지 생성 절차를 따르세요.

```cmd
git clone https://github.com/sands-labs/oopsbox.git
cd oopsbox
git checkout v0.2.0
pnpm install --frozen-lockfile
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml --release --lib --locked
pnpm build:windows
```

설치 파일은 `src-tauri/target/release/bundle/nsis/`, 포터블 ZIP은 `src-tauri/target/release/bundle/portable/`에 생성됩니다. 설치형만 빌드하려면 `pnpm exec tauri build --bundles nsis --ci -- --locked`를 실행하세요. 개발 화면은 `pnpm tauri dev`로 실행할 수 있습니다. 개발 중에는 테스트용 깜빡함만 사용하세요.

### 포터블 ZIP

위와 같이 도구와 의존성을 준비한 뒤 포터블 ZIP만 만들려면 다음 명령을 사용합니다.

```cmd
pnpm portable
```

`src-tauri/target/release/bundle/portable/`에 `OopsBox-<버전>-windows-x64-portable.zip`과 `.zip.sha256`이 생깁니다. ZIP 안에는 실행 파일, Visual C++ x64 런타임 DLL, [사용 안내](PORTABLE.txt)와 라이선스가 들어갑니다. 배포할 때는 아래 지침으로 생성한 `src-tauri/target/notices/THIRD-PARTY-NOTICES.zip` 또는 의존성이 동일한 `releases/v<버전>/THIRD-PARTY-NOTICES.zip`을 미리 준비하세요. 스크립트가 이 중 Windows 관련 고지를 포함합니다.

`scripts/windows-portable.py`는 포터블 빌드에만 Tauri의 `appDirectoriesOverride`를 `./Data`로 적용합니다. 현재 작업 폴더와 무관하게 실행 파일 옆 `Data`에 WebView2 프로필과 앱 설정을 저장하며, 기본 저장 위치는 `Data\vaults`입니다. 설치형과 Android에는 이 설정을 적용하지 않습니다. ZIP은 지정한 배포 파일만 담으므로 기존 `Data` 폴더를 포함하거나 덮어쓰지 않습니다.

저장 위치를 검증할 때는 테스트용 깜빡함을 만들고 **저장 위치 이전**을 선택하세요. 새 폴더에 같은 이름의 `.kdbx` 사본이 생기고, 이후 편집 내용은 사본에만 반영되는지 확인하세요. 앱을 재시작하면 마지막 폴더가 열려야 합니다. 포터블판은 같은 드라이브의 폴더를 실행 파일 기준 상대 경로로, 다른 드라이브의 폴더를 절대 경로로 기억합니다.

## Android ARM64

Windows와 Android v0.2.0은 같은 `v0.2.0` 태그를 사용합니다. Android 앱의 패키지 이름은 `io.sandslabs.oopsbox`, 버전 코드는 `2000`입니다.

같은 Windows 개발 환경에서 JDK 21의 `JAVA_HOME`과 Android SDK의 `ANDROID_HOME`을 설정합니다. Android SDK Platform 37, Build Tools 37.0.0 및 36.0.0, NDK 28.2.13676358과 SDK CMake 3.22.1을 설치합니다. SDK와 작업 폴더 경로에는 공백을 피하세요. 필요한 경우 환경 변수 `OOPSBOX_ANDROID_WORK_DIR`로 별도 빌드 폴더를 지정합니다.

```cmd
rustup target add aarch64-linux-android
python scripts/android-build.py
```

스크립트는 Cargo가 고정한 Botan 원본의 체크섬을 확인하고 NDK로 컴파일합니다. 이어서 Tauri의 로컬 콘텐츠가 포함된 Rust 라이브러리와 Gradle 앱을 빌드합니다. 결과는 `src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release-unsigned.apk`입니다.

직접 배포한다면 Android SDK Build Tools의 `zipalign`과 `apksigner`를 사용하고 본인의 키를 저장소 밖에 보관하세요. 같은 패키지를 업데이트하려면 최초 설치 시의 서명 키가 필요합니다.

```cmd
zipalign -P 16 4 app-arm64-release-unsigned.apk aligned.apk
apksigner sign --ks path-to-your-keystore.p12 --out OopsBox.apk aligned.apk
apksigner verify --verbose --print-certs OopsBox.apk
zipalign -c -P 16 4 OopsBox.apk
```

## 구조와 다른 플랫폼

- `src/`의 React 화면은 창 너비에 맞춰 3열 또는 목록·상세 화면으로 전환됩니다. `src/api.ts`는 Tauri 명령으로 깜빡함을 열고 항목을 읽거나 저장합니다.
- `src-tauri/src/vault/`와 `vault.rs`는 OneKeePass의 메모리 API를 사용합니다. 세션 키를 관리하고 항목을 표준 필드와 태그로 변환합니다. 기존 파일의 변경을 확인하고 암호화한 임시 파일을 교체합니다.
- `commands.rs`가 세션, 자동 잠금, 복사와 명령을 담당합니다. `folders.rs`는 기본 폴더와 사용자가 선택한 경로를 관리하고, `storage.rs`는 파일 목록과 가져오기·내보내기를 처리합니다. UI에는 범용 파일 시스템 권한을 주지 않습니다.
- iOS용으로는 공통 Rust 엔진과 React 화면을 재사용하도록 분리했습니다. macOS에서 Xcode 프로젝트 생성, iOS용 암호화 라이브러리 링크, 파일 선택·내보내기, 앱 전환 시 잠금과 미리보기 보호, 서명 및 실기기 검증이 남아 있습니다.

## 소스와 고지

`src-tauri/Cargo.lock`이 OneKeePass Core의 Git 커밋과 각 Rust 패키지를 고정합니다. 릴리스의 `OopsBox-0.2.0-rust-dependencies.zip`에는 해당 두 대상에 사용한 원본 .crate 파일(tar.gz)과 OneKeePass Core의 소스가 있습니다. 웹 패키지와 체크섬은 `pnpm-lock.yaml`, Android 의존성은 `src-tauri/gen/android/`의 Gradle 설정에서 확인할 수 있습니다.

두 플랫폼 빌드 뒤 다음 명령으로 고지를 모을 수 있습니다.

```cmd
src-tauri\gen\android\gradlew.bat -p src-tauri\gen\android :app:dependencies --configuration arm64ReleaseRuntimeClasspath > android-deps.log
python scripts/notices.py src-tauri/target/notices android-deps.log
```
