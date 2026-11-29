# blade-graphics 本地补丁

上游版本：`blade-graphics 0.7.1`（crates.io）。

## 补丁 1：Vulkan 核心版本提升后的扩展判断

**问题**：`inspect_adapter` 只比对 `vkEnumerateDeviceExtensionProperties`
返回的扩展名。符合规范的 Vulkan 驱动在扩展被提升进核心后可以不枚举该名字：

| 扩展 | 提升版本 |
| --- | --- |
| `VK_KHR_descriptor_update_template` | 1.1 |
| `VK_KHR_timeline_semaphore` | 1.2 |
| `VK_EXT_inline_uniform_block` | 1.3 |
| `VK_KHR_dynamic_rendering` | 1.3 |

Android 模拟器（gfxstream + 宿主 GPU）报告 Vulkan 1.3，上述扩展名均不出现在
扩展列表里，但对应 feature 都是 TRUE。旧逻辑因此返回
`NoSupportedDeviceFound`，gpui 在 `BladeContext::new()` 直接 panic：
`failed to initialize Android Vulkan context: NoSupportedDeviceFound`。

**改动**（`src/vulkan/init.rs`）：

1. 新增 `promoted_device_extension_version` 与 `device_extension_available`：
   扩展被枚举 **或** 设备 API 版本 ≥ 提升版本即视为可用。
2. 适配器筛选改用 `device_extension_available`。
3. 创建设备时**只**把驱动真正枚举到的扩展写进 `enabled_extension_names`。
   注意“功能可用”不等于“扩展名可启用”：对已提升的扩展再启用会返回
   `VK_ERROR_EXTENSION_NOT_PRESENT`（第一版补丁在这里踩过一次）。
4. 创建设备前输出 `Enabling device extensions: [...]`，便于排查。

feature 结构体仍沿用 `VkPhysicalDeviceInlineUniformBlockFeaturesEXT` 等
KHR/EXT 形式；在核心版本满足时这些结构是核心结构的别名，可直接链入
`VkDeviceCreateInfo::pNext`（已用探针在模拟器上验证
`inline_uniform_block=1 / max_size=256`）。

补丁只放宽“能否用”，不改变渲染路径，桌面端行为不变。

## 补丁 2：Android 面格式回退

**问题**：`ColorSpace::Srgb` 固定选 `B8G8R8A8_UNORM`，Android 的 WSI
（模拟器 gfxstream / 多数手机）只提供 `R8G8B8A8_*`，于是
`vkCreateSwapchainKHR` 使用不支持的格式。

**改动**（`src/vulkan/surface.rs`）：BGRA 不在支持列表时按
`R8G8B8A8_UNORM` → `R8G8B8A8_SRGB` 回退（优先 `SRGB_NONLINEAR` 色彩空间），
并在 “Retaining current format” 分支补齐 RGBA8 的色彩空间映射。
桌面仍命中首选 BGRA，行为不变。

## 补丁 3：动态渲染改用核心入口

**问题**：`VK_KHR_dynamic_rendering` 提升到 Vulkan 1.3 后，驱动可能只导出核心名
`vkCmdBeginRendering` / `vkCmdEndRendering`，不导出 KHR 别名。ash 的
`khr::dynamic_rendering::Device` 在首次调用时会因函数指针为空而 panic
（`Unable to load cmd_begin_rendering_khr`）。

**改动**：
- `src/vulkan/mod.rs`：`Device.dynamic_rendering` 改为 `enum DynamicRendering
  { Core, Khr(..) }`；
- `src/vulkan/init.rs`：用 `vkGetDeviceProcAddr("vkCmdBeginRendering")` 探测，
  有核心入口就用 `Core`，否则回退 KHR 加载器；
- `src/vulkan/command.rs`：begin/end rendering 按枚举分派。

Vulkan 1.2 及更早的驱动仍走 KHR 路径，行为不变。

## 补丁 4：时间线信号量改用核心入口

**问题**：`VK_KHR_timeline_semaphore` 在 Vulkan 1.2 成为核心，驱动可能不导出
`vkWaitSemaphoresKHR`；`wait_for` 调用 KHR 加载器时 panic
（`Unable to load wait_semaphores_khr`）。

**改动**：`Device.timeline_semaphore` 改为 `enum TimelineSemaphore { Core, Khr }`；
`vkGetDeviceProcAddr("vkWaitSemaphores")` 可用时走核心入口，否则保持 KHR。

## 补丁 5：图形管线创建失败诊断

**问题**：`create_graphics_pipelines` 失败时只 `unwrap` `VkResult`，Android release
无法从 logcat 判断是哪条管线、哪个 shader entry point 或附件格式触发驱动错误。

**改动**（`src/vulkan/pipeline.rs`）：失败信息补充管线名、vertex/fragment
entry point、颜色/深度/模板格式与采样数，便于定位 Adreno 等驱动的 shader
链接兼容问题。成功路径行为不变。

## 补丁 6：Adreno inline uniform block 回退到 UBO

**问题**：Qualcomm/Adreno 驱动在 inline uniform block 与跨 stage varying
组合时会在 `vkCreateGraphicsPipelines` 阶段报 `Failed to link shaders`。
GPUI 第一条 `quads` 管线同时包含 16 字节 `globals`（IUB）和六组 varying，
在 Redmi Turbo 3 / Android 16 上必现，Rust 线程 panic 后 Android 进程仍存活，
画面保持全黑。对应上游修复：`kvark/blade@2c244c9`。

**改动**（参考上游并保留本仓库已提升扩展的判断逻辑）：

- `src/vulkan/init.rs`：IUB 扩展改为可选；Qualcomm vendor `0x5143` 的
  `max_inline_uniform_block_size` 固定为 0，扩展/feature 仅在实际使用时启用；
  记录 `minUniformBufferOffsetAlignment`。
- `src/vulkan/pipeline.rs`：`Plain` binding 在 IUB 不可用时选择普通
  `UNIFORM_BUFFER`，并在 descriptor layout 记录哪些 binding 仍使用 IUB。
- `src/vulkan/mod.rs` / `src/vulkan/command.rs`：每个 command buffer 分配
  1 MiB host-visible scratch arena；UBO 参数按设备对齐写入 arena，再写
  `DescriptorBufferInfo`。arena 每帧重置，command buffer 销毁时释放。
- `src/vulkan/descriptor.rs`：descriptor pool 始终包含 UBO，仅按需包含 IUB。
- `src/vulkan/resource.rs`：buffer usage 增加 `UNIFORM_BUFFER`。

其他 GPU 保持原 IUB 路径；SPIR-V 版本、shader entry point、混合/深度/采样
状态均不变。
