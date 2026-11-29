#![allow(clippy::type_complexity)]

//! Chordial 2.0 shared application library.

mod actions;
mod app;
mod autoeq;
mod bubble;
mod cached_music;
mod config;
mod crash_log;
mod downloads;
mod eq;
mod eq_page;
mod frame_trace;
mod icons;
mod input;
mod layout_morph;
mod lyrics;
mod main_state;
mod motion;
mod perf_overlay;
mod phone_gesture;
mod playlists;
mod responsive;
mod settings;
mod sheet_drag;
mod sources;
mod stage_chrome;
mod storage;
mod theme;
mod widgets;

pub mod desktop;

#[cfg(target_os = "android")]
mod android;

#[cfg(target_os = "android")]
pub use android::run as run_android;

/// JNI 线程回传 SAF 目录选择结果（桌面端为 no-op）。
#[cfg(target_os = "android")]
pub fn push_music_root(path: String) {
    android::push_music_root(path);
}

/// 打开系统目录选择器（桌面端为 no-op，走原有原生对话框）。
pub(crate) fn pick_music_folder() {
    #[cfg(target_os = "android")]
    android::pick_music_folder();
}

/// 是否运行在移动端壳（Android）。移动端没有窗口装饰，布局按
/// 手机 / 平板两档走独立壳子。
pub const MOBILE_SHELL: bool = cfg!(target_os = "android");

/// 同步状态栏 / 导航栏图标深浅（桌面端为 no-op）。
pub(crate) fn set_system_bars_dark(dark: bool) {
    #[cfg(target_os = "android")]
    android::set_system_bars_dark(dark);
    #[cfg(not(target_os = "android"))]
    let _ = dark;
}

/// Tracks live and peak heap usage for the in-app memory diagnostics.
#[global_allocator]
static GLOBAL_ALLOCATOR: chordal_core::mem::TrackingAllocator =
    chordal_core::mem::TrackingAllocator;
