# Android 构建与模拟器调试

Chordial 的 Android 形态是一个 **Kotlin 壳 + Rust cdylib**：

```
MainActivity (SurfaceView + Choreographer)
        │  JNI
        ▼
libchordial_android.so  (crates/chordal-android)
        │
        ▼
chordal-ui::run_android → gpui Android 平台层（Blade/Vulkan + ANativeWindow）
```

Kotlin 只负责窗口、Surface 生命周期、输入与帧节拍；UI、业务与音频解码全部
复用桌面端同一套 Rust 代码（`crates/chordal-ui`）。

## 1. 前置条件

| 组件 | 版本 / 说明 |
| --- | --- |
| Rust | 1.90+，并安装 android target |
| cargo-ndk | 4.x（`cargo install cargo-ndk`） |
| JDK | **17–21**（AGP 8.13 不支持 JDK 25；脚本会自动回退到 Android Studio JBR） |
| Android SDK | platform `android-36`（`compileSdk = 36`） |
| NDK | 任意已安装版本；Gradle 自动取 `$SDK/ndk/` 下最高版本，也可 `-Pchordial.ndkVersion=` 指定 |
| Gradle | 仓库自带 wrapper（8.14.3） |

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
sdkmanager "platforms;android-36" "ndk;29.0.13846066"
```

`android/local.properties` 写入 SDK 路径（不入库；Windows 上请用正斜杠，避免
Properties 把反斜杠当转义符）：

```properties
sdk.dir=C:/Users/you/AppData/Local/Android/Sdk
```

## 2. 构建

```bash
# 模拟器（默认 debug + x86_64）
./android/scripts/build.sh

# 真机 release（arm64）
./android/scripts/build.sh release arm64-v8a

# 多 ABI
./android/scripts/build.sh release arm64-v8a x86_64
```

直接调 Gradle 等价于：

```bash
./android/gradlew -p android :app:assembleDebug -Pchordial.abis=x86_64
```

产物：

- APK：`android/app/build/outputs/apk/<variant>/app-<variant>.apk`
- Rust 动态库：`android/app/build/rustJniLibs/<variant>/<abi>/libchordial_android.so`

debug 的 Rust `.so` 带完整 DWARF 时约 600 MB。Gradle 任务在 cargo 结束后
自动调用 NDK `llvm-strip --strip-debug`（保留符号表，panic 栈仍可解析函数名），
产物降到约 53 MB。需要行号时用 `target/<triple>/debug/libchordial_android.so`
（未裁剪的原始文件）做 `llvm-addr2line`。

### 构建管线

`android/app/build.gradle.kts` 里注册了两个 Exec 任务：

| Gradle 任务 | 行为 |
| --- | --- |
| `cargoBuildDebug` | `cargo ndk -t <abis> -o build/rustJniLibs/debug build -p chordal-android --lib` |
| `cargoBuildRelease` | 同上 + `--release` |

`preDebugBuild` / `preReleaseBuild`、`merge*JniLibFolders` 依赖对应任务，因此
`assemble*` 会先自动交叉编译。SDK/NDK 路径从 `local.properties` 或
`ANDROID_HOME` 解析后注入 `ANDROID_HOME` / `ANDROID_NDK_HOME`，不依赖开发者
shell 里已有的环境变量。

ABI 通过 `-Pchordial.abis=a,b` 控制，同时作用于 `abiFilters` 与 cargo 的
`-t` 参数，两边不会漂移。

## 3. 模拟器调试

### 创建 AVD

```bash
avdmanager create avd -n chordial_api35 \
  -k "system-images;android-35;google_apis;x86_64" -d pixel_7
```

gpui 走 **Vulkan**，所以 AVD 必须开 GPU：

```ini
# ~/.android/avd/chordial_api35.avd/config.ini
hw.gpu.enabled = yes
hw.gpu.mode = host
hw.ramSize = 4096
hw.keyboard = yes
```

> **必须用 `-gpu host`**。`swiftshader_indirect` 的 Vulkan 只暴露核心 1.2、
> 没有 dynamic rendering / descriptor indexing，Blade 无法初始化（会
> `NoSupportedDeviceFound`）。宿主 GPU 走 gfxstream，报告 Vulkan 1.3，
> 功能完整。
>
> 另外，Vulkan 1.3 会把 inline uniform block / dynamic rendering 等扩展
> 提升为核心，驱动可能不再枚举扩展名。仓库已 vendor `blade-graphics` 并放宽
> 该判断（见 `vendor/blade-graphics/PATCHES.md`），否则会误判为不支持。

### 一键运行

```bash
./android/scripts/run.sh              # 启动 AVD（如需）→ 构建 → 安装 → 启动 → logcat
./android/scripts/run.sh --no-follow  # 只安装启动
./android/scripts/log.sh --file       # 读应用私有目录里的 chordial.log
```

手动操作：

```bash
adb install -r -t android/app/build/outputs/apk/debug/app-debug.apk
adb shell am start -n com.chordial.app/.MainActivity
adb logcat -v time RustStdoutStderr:V AndroidRuntime:E '*:S'
adb exec-out screencap -p > shot.png
```

> gpui 渲染在一个 `SurfaceView` 里，`uiautomator dump` 拿不到控件树；
> 交互调试用截图 + `adb shell input tap/swipe`。

## 4. 手机 / 平板布局

移动端不复用桌面三栏，而是独立的**移动壳**（排布参考 Salt Player 12.6）：
宽度只决定「手机单列」还是「平板双栏」。

| 条件 | 排布 |
| --- | --- |
| 宽度 < 720dp | 手机单列：顶部 app bar（菜单 / 分区标题 / 搜索）+ 列表 + 贴底 mini player |
| 宽度 ≥ 720dp | 平板：左侧常驻浮卡抽屉 + 右侧内容区（标题 + 搜索） |
| 平板横屏的播放页 | 左右分栏：左列封面与控件，右列歌词 |

- **一级导航由抽屉承担**：所有音乐 / 搜索 / 正在播放 / 音源 / 我的歌单 /
  设置 / 均衡器 / 睡眠定时。手机不再有底部分页；平板上抽屉常驻，顶栏
  去掉汉堡按钮。
- **曲目行**：44dp 封面 + 标题 15px / 「艺术家 · 专辑」12px；移动端不画
  桌面表格头与时长列，队列保留序号拖拽把手。
- **播放页**：曲名/艺人在左上，`⋯` 在右上，大封面、细进度条、传输控件；
  桌面专有的「全屏」与「视图选择器」不渲染，音量滑条交给系统音量键，
  封面上方那份重复的曲名/艺人也不再显示。
- **抽屉**：左侧浮卡（12dp 边距、20dp 圆角、彩色图标底片），手机上滑入
  并带遮罩，平板上常驻无遮罩。
- **桌面装饰全部关闭**：红绿灯、窗口拖动热区、8 个 resize 手柄、表格头。

### 沉浸式与安全区

`MainActivity` 用 `WindowCompat.setDecorFitsSystemWindows(window, false)`，
状态栏/导航栏透明并关闭系统栏对比度强制，内容铺满整屏。安全区由 Kotlin
在 `WindowInsets` 变化时推给 Rust：

```text
WindowInsets ──► NativeBridge.setSafeArea(top, bottom, left, right)   // 单位 dp
             ──► gpui::android::bridge::safe_area()
             ──► chordal_ui::responsive::SafeArea
```

各层只给**内容**加内边距，底色继续铺到屏幕边缘：

| 位置 | 使用的安全区 |
| --- | --- |
| app bar / 抽屉 / 播放页标题 | `top`（状态栏 + 刘海） |
| mini player / 设置页 / 均衡器底部导航 | `bottom`（手势条） |
| 键盘弹出 | Kotlin 仍用根视图 bottom padding 挤压 Surface（gpui 按新高度重排）；此时 `bottom` 安全区归零，避免重复留白 |

主题切换时 `MainActivity.setSystemBarsDark` 同步状态栏/导航栏图标深浅，
深色主题配浅色图标。

触屏没有 hover：gpui 在 `ACTION_UP` 之后把指针移到窗口外，避免按钮
一直保持悬停底色。

## 5. 存储与路径

Android 没有 XDG 目录，`dirs` 会全部返回 `None`。`MainActivity` 在
`NativeBridge.start` 之前调用 `setStorageDirs(filesDir, cacheDir)`，Rust 侧写入
环境变量并建目录：

| 环境变量 | 实际路径 | 用途 |
| --- | --- | --- |
| `CHORDIAL_CONFIG_DIR` | `files/config.json` | 配置、登录 Cookie、播放偏好 |
| `CHORDIAL_LOG_DIR` | `files/logs/` | `chordial.log` + 崩溃报告 |
| `CHORDIAL_MUSIC_DIR` | `files/music/` | 本地音乐库默认根目录 |
| `CHORDIAL_DOWNLOAD_DIR` | `files/downloads/` | 下载落盘 |
| `CHORDIAL_CACHE_DIR` | `cache/chordial/objects/` | 封面/歌词/直链对象缓存 |

### 在线源（网易云）

Android 上没有 api-enhanced 的 Node 预编译包，**托管安装不可用**，只能连接
一台外部 api-enhanced：

- 模拟器：宿主机服务在 `http://10.0.2.2:3000`（`10.0.2.2` 是模拟器到宿主
  loopback 的别名）；
- 真机：填宿主机的局域网地址，例如 `http://192.168.1.10:3000`。

在「音源 → 网易云音乐 → 编辑」里修改服务地址即可。若地址不可达，启动预热
只写日志、不弹全局错误，也不会把源永久钉在失败态；服务恢复后下一次请求会
重新探测。

### 选择音乐目录

空库页的「选择音乐文件夹」在 Android 上打开系统 SAF 目录选择器；选中的
内部存储子目录（如 `Download/ChordialMusic`）会映射成文件系统路径、加入
本地源并立即重扫，同时写入 `config.json`。受 Android 隐私限制，`Download`
根目录、`Android/data` 等不能直接授权，请选择其下的子目录。

往模拟器里塞几首歌：

```bash
adb push song.flac /sdcard/Download/
adb shell run-as com.chordial.app mkdir -p files/music
adb shell run-as com.chordial.app cp /sdcard/Download/song.flac files/music/
```

`files/` 是应用私有目录，`run-as` 无需 root 即可读写与查看日志。

## 6. 排障

| 现象 | 原因 / 处理 |
| --- | --- |
| `Unsupported class file major version` | Gradle 跑在 JDK 25 上；脚本会自动选 JBR 21，手动跑 Gradle 时 `export JAVA_HOME=<Android Studio>/jbr` |
| `local.properties` 的 SDK 路径变成 `C:Users...` | Properties 转义；用正斜杠 `C:/...` |
| `Task with name 'preDebugBuild' not found` | AGP 惰性注册变体任务；用 `tasks.matching{...}.configureEach` 而不是 `tasks.named` |
| `cargo ndk panicked: unknown package` | `-p` 必须写 **包名** `chordal-android`，不是库名 `chordial_android` |
| `NoSupportedDeviceFound` | 设备是 Vulkan 1.3、扩展已提升为核心但未枚举；已由 `vendor/blade-graphics` 补丁处理。若仍失败，确认用的是 `-gpu host` |
| `Unable to load cmd_begin_rendering_khr` | Vulkan 1.3 只导出核心 `vkCmdBeginRendering`；已由 Blade 补丁分派核心入口 |
| `Unable to load wait_semaphores_khr` | 同上，`vkWaitSemaphores` 已提升为核心 1.2 |
| 字体解析 panic（`.SystemUIFont` / 显式桌面字体） | fontdb 不扫描 Android 系统字体；gpui 已加载 `/system/fonts` 并把 Roboto 放进回退栈 |
| 后台切回时 SIGABRT（atlas 越界 / RefCell 重借） | Surface 重建时 atlas 被一起销毁但文本缓存仍引用旧 tile；gpui 已改为窗口级复用 atlas |
| 软键盘不弹出 | gpui 用 `input_handler` 采样焦点；Kotlin 用 `WindowInsetsController.show(ime)`，两者都已接入 |
| 界面能显示但点击无反应 | 触摸坐标需扣除 SurfaceView 的窗口偏移并除以 density；见 `MainActivity.onTouchEvent` 与 gpui `on_touch` |
| 设置/音源目录重启后丢失 | `JsonWriter` 防抖超时分支漏了 flush（跨平台 bug）；已在 `storage.rs` 修复 |
| `Cannot find AVD system path` | AVD `config.ini` 的 `image.sysdir.1` 不要带 `Sdk\` 前缀；或显式设 `ANDROID_SDK_ROOT` |
| APK 体积异常（如 611 MB） | 上一次大 `.so` 留在增量 APK 里的稀疏空洞；删掉 `app-debug.apk` 重新打包 |
| 安装很慢 | debug `.so` 带完整调试符号；Gradle 任务会自动 `llvm-strip --strip-debug`（约 53 MB） |
| 顶栏被状态栏盖住 | `setSafeArea` 没收到 insets（监听器被覆盖）；`adb shell dumpsys window | grep -i inset` 对照。安全区为 0 时所有移动壳会贴边 |
| 状态栏图标看不清 | 主题切换后没有同步 `setSystemBarsDark`；深色主题必须用浅色图标 |
| 点过的按钮一直亮着 | 触屏 hover 残留；gpui 在 `ACTION_UP` 后把指针移出窗口（`clear_touch_hover`） |
| 平板横屏播放页没有歌词列 | 只有 `viewport_width > viewport_height * 1.05` 且正在播放页才启用分栏；竖屏/手机保持单列 |
| 每次启动都崩在 `ERROR_SURFACE_LOST_KHR`（`blade surface.rs` acquire_frame） | 反复 `wm size` / 旋转 / force-stop 后模拟器的 Vulkan WSI 会失效，属于模拟器 GPU 状态问题；`adb reboot` 后恢复。不是应用逻辑错误 |
| 点了按钮后一直有悬停底色 | 触屏没有 hover；gpui 在 `ACTION_UP` 后把指针移出窗口（`clear_touch_hover`） |

## 7. 已验证状态

在 `chordial_api35`（x86_64 / API 35 / `-gpu host`，宿主 `api-enhanced`）上验证：

- Rust 库加载、Vulkan 设备创建、Surface 交换链正常，横竖屏切换不崩；
- 首帧渲染出完整界面（移动壳 app bar、空库引导、管理音源页、均衡器页）；
- 手机单列与平板双栏（常驻抽屉 + 内容区）排布；平板横屏播放页左右分栏；
- 点击 / 抽屉导航 / 系统返回键 / 歌词沉浸层 / 播放页均生效；
- 沉浸式：状态栏与手势条区域铺满底色，顶栏/底栏按安全区内缩；
- 软键盘可弹出，`commitText` / 删除 / 回车（Submit）链路打通；
- 本地库扫描：应用私有目录 + 共享 `/storage/emulated/0/Music`；
- SAF 目录选择器：选中内部存储子目录后立即重扫，并持久化到 `config.json`；
- 在线源：搜索（100 条聚合）、封面、歌词、在线播放全部走通；
- AAudio 输出（API 26 低延迟共享流）；前台服务保活，HOME 后播放继续；
- 应用私有目录、日志与崩溃报告落盘正常；配置/歌单防抖写入已修复并验证。

模拟器需要带音频启动才能听到声音：不要加 `-no-audio`。

崩溃报告位置：`files/logs/crash-latest.log`（Rust panic）与
`fatal-*.log`（原生信号）。

## 8. 已知缺口

- **本地音乐库**：支持应用私有 `files/music`、共享 `Music` 目录与 SAF 选择的
  内部存储子目录；尚未接 MediaStore（其他 App 的媒体集合仍不可见）。
- **输入法**：软键盘提交/删除/回车已可用；拼音组词只显示在输入法候选栏，
  gpui 不显示 composing 预览（与游戏引擎的常见取舍一致）。
- **媒体通知**：前台服务通知常驻但没有播放/上一首/下一首控件与 MediaSession。
- **横屏沉浸层**：手机横屏（约 914×411 dp）下歌词沉浸层的封面/控件布局拥挤，
  属通用窄高比布局问题（桌面窗口缩到同尺寸同样存在）。
- **平板分栏歌词**：右侧歌词列已接 `lyric_view`，但本地测试音轨没有歌词，
  只验证了「暂无歌词」占位；滚动/点字跳转需要在有 LRC 的曲目上复验。
- **release 签名**：已支持稳定密钥签名。配置 `CHORDAL_KEYSTORE_PATH`、
  `CHORDAL_KEYSTORE_PASSWORD`、`CHORDAL_KEY_ALIAS`、`CHORDAL_KEY_PASSWORD`
  后 `assembleRelease` 会生成正式签名 APK；本地未配置时复用 debug 签名，
  仅用于安装测试，不可作为正式发布包。
