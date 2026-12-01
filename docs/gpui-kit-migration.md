# gpui-kit 迁移状态

## 已完成（桌面）

- 引擎：`gpui` 依赖改为 `gpui-kit 0.11.0`（`package = "gpui-kit"`），由它提供
  `gpui-pre 0.3.14`、`gpui-base 0.11.0` 与 `gpui-component 0.11.0`。
- 本地补丁：`vendor/gpui-pre` 保留原 `vendor/gpui 0.2.2` 的视觉能力：
  - `RenderGlyphParams::blur_radius` / `subpixel_positioning` 与字形 alpha 模糊；
  - `Window::paint_glyph_with_blur` / `paint_glyph_scaled` /
    `paint_glyph_scaled_masked`；
  - `scene::SpriteMask` 与 `MonochromeSprite::mask`（AMLL 逐词扫光）；
  - `PaintFilter`、`Window::paint_with_filter` / `prepaint_with_filter`
    （舞台次要控件淡出/缩放/模糊）；
  - `paint_path_translated`、`batch_layer`、`RenderImage::into_frames`
    等应用侧兼容 API。
- 应用入口：`gpui::application().run` + `gpui::init(cx)`，并把
  Chordial 的明暗模式同步到 `gpui_component::Theme`。
- 组件替换：
  - `widgets::text_button*` 改为 `gpui::base::Button`，保留原 Studio Neutral
    外观，同时获得焦点、键盘激活与可访问性语义；
  - `widgets::icon_button*` 的触发层改为 `gpui::base::Button`，长按/悬停气泡
    仍由原 `bubble` 负责；
  - `widgets::switch` 改为 `gpui::component::switch::Switch`，保留强调色、
    `large` 尺寸与点击阻止冒泡，获得组件库的弹簧动画、焦点与键盘支持。
- 明确保留自研实现：AMLL 歌词渲染、EQ 图形/滑杆、手绘图标、气泡长按提示、
  自绘输入框、菜单/抽屉/沉浸式布局。这些组件承载 Chordial 专有交互或绘制，
  没有直接等价物。

## 验证

- `cargo check -p chordal-ui`：通过
- `cargo build -p chordal-ui`：通过
- `cargo test -p chordal-ui`：197 passed，0 failed
- `cargo test --workspace`：通过
- 手动启动 `target/debug/chordial.exe`：窗口正常创建，本地库/网易云源启动，
  首屏、搜索、列表、Dock 与开关正常显示。

## 未完成 / 已知限制

- **Android 目标尚未迁移**：上游 `gpui-kit`/`gpui-pre 0.3.14` 不含原
  `vendor/gpui` 的 Android 平台层（JNI bridge、Blade/Surface、IME、
  safe-area、atlas 复用）。`cargo check -p chordal-android
  --target aarch64-linux-android` 当前会因 `gpui::android` 与
  `gpui::application()` 在 Android 目标上不存在而失败。桌面构建不受影响。
- `gpui-pre` 没有原生 retained-subtree 与平滑滚动扩展；EQ 图/检视器/信号链
  改为常规渲染，`smooth_scroll` 配置保留但由 gpui-pre 原生滚动接管。
  这两项是性能/手感降级，不改变功能。
- `cargo test --workspace` 中 Android 专属路径未在 Windows 上运行。
