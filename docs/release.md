# 发布

`.github/workflows/release.yml` 在推送 `v*` 标签时并行构建 Android ARM64、
Windows x64 和 Linux x86_64。三个平台全部成功后，自动创建 GitHub Release，
上传安装包与 `SHA256SUMS`。也可以在 Actions 页面手动运行 Workflow，并填写
一个已经存在的标签。

## 版本要求

标签格式为 `vX.Y.Z`（预发布使用 `vX.Y.Z-prerelease`），并且必须与
`Cargo.toml` 的 `workspace.package.version` 完全一致。修改版本时先更新
`Cargo.toml`，再运行 `cargo update -w` 并提交，最后创建同版本标签。

Android 的 `versionName` 和 `versionCode` 由 Workflow 从标签注入，不需要
另外修改 `android/app/build.gradle.kts`。

## Android 签名

正式发布使用固定密钥，避免每次构建都更换签名导致无法覆盖安装。在仓库
Settings → Secrets and variables → Actions 中添加四个 Secret：

- `ANDROID_KEYSTORE_BASE64`：JKS/keystore 文件的 Base64 内容
- `ANDROID_KEYSTORE_PASSWORD`：keystore 密码
- `ANDROID_KEY_ALIAS`：密钥别名
- `ANDROID_KEY_PASSWORD`：密钥密码

Linux/macOS 可用以下命令生成 Base64（不要提交 keystore 文件）：

```bash
base64 -w 0 /path/to/chordial-release.jks
```

PowerShell：

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\to\chordial-release.jks"))
```

缺少任一 Secret 时 Android 发布任务会直接失败，不会上传临时 debug 签名包。
本地未配置签名环境变量时，Release 构建复用 debug 签名，仅供安装测试。

## 本机构建

Android ARM64：

```bash
./android/scripts/build.sh release arm64-v8a
```

需要 JDK 17–21、Android SDK 36、NDK `29.0.13846066`、Rust
`aarch64-linux-android` target 和 `cargo-ndk`。脚本会优先使用兼容的
`JAVA_HOME`，否则尝试 Android Studio 自带 JBR。

Windows x64（PowerShell）：

```powershell
$env:CARGO_PROFILE_RELEASE_DEBUG = "0"
$env:CARGO_PROFILE_RELEASE_STRIP = "symbols"
$fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" |
  Sort-Object FullName -Descending | Select-Object -First 1
$env:GPUI_FXC_PATH = $fxc.FullName
cargo build --locked --release -p chordal-ui
```

Windows Release 需要 Windows SDK 的 `fxc.exe` 编译 HLSL。产物为
`target/release/chordial.exe`；不要默认上传同目录下的大型 PDB。

Linux x86_64 在 Workflow 中使用 Ubuntu 22.04，发布产物为 portable
`.tar.gz`，运行需要 X11/Wayland、Vulkan 驱动以及 README 中列出的系统库。

## 发布产物

- `Chordial-<version>-android-arm64-v8a.apk`
- `Chordial-<version>-windows-x64.zip`
- `Chordial-<version>-linux-x86_64.tar.gz`
- `SHA256SUMS`

Windows 和 Linux 当前提供 portable 包，不是 MSI/EXE 安装器或 `.deb`。
