//! Android 入口与系统能力桥接。
//!
//! JNI 线程（Java 主线程）通过 [`push_music_root`] 把 SAF 选择结果送进
//! 一个 futures 通道，app 线程消费后更新本地源配置并重新扫描。

use std::sync::{Mutex, OnceLock};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

type RootsSender = Mutex<Option<UnboundedSender<String>>>;
type RootsReceiver = Mutex<Option<UnboundedReceiver<String>>>;

static ROOTS_TX: OnceLock<RootsSender> = OnceLock::new();
static ROOTS_RX: OnceLock<RootsReceiver> = OnceLock::new();

struct AndroidLogger;

static ANDROID_LOGGER: AndroidLogger = AndroidLogger;

impl log::Log for AndroidLogger {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Ok(message) = std::ffi::CString::new(record.args().to_string()) else {
            return;
        };
        let priority = match record.level() {
            log::Level::Error => 6,
            log::Level::Warn => 5,
            log::Level::Info => 4,
            log::Level::Debug => 3,
            log::Level::Trace => 2,
        };
        unsafe {
            __android_log_write(priority, b"chordial\0".as_ptr().cast(), message.as_ptr());
        }
    }

    fn flush(&self) {}
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(
        priority: std::ffi::c_int,
        tag: *const std::ffi::c_char,
        message: *const std::ffi::c_char,
    ) -> std::ffi::c_int;
}

fn init_android_logger() {
    if LOGGER_INIT.set(()).is_err() {
        return;
    }
    let _ = log::set_logger(&ANDROID_LOGGER);
    log::set_max_level(if cfg!(debug_assertions) {
        log::LevelFilter::Trace
    } else {
        log::LevelFilter::Info
    });
}

static LOGGER_INIT: OnceLock<()> = OnceLock::new();

fn tx_slot() -> &'static RootsSender {
    ROOTS_TX.get_or_init(|| Mutex::new(None))
}

fn rx_slot() -> &'static RootsReceiver {
    ROOTS_RX.get_or_init(|| Mutex::new(None))
}

/// 在 app 线程启动前安装通道（只保留一个接收端）。
fn install_music_root_channel() {
    let (tx, rx) = unbounded();
    *tx_slot().lock().expect("music root sender") = Some(tx);
    *rx_slot().lock().expect("music root receiver") = Some(rx);
}

/// app 启动时取走接收端，交给 `ChordialApp` 的监听任务。
pub(crate) fn take_music_root_receiver() -> Option<UnboundedReceiver<String>> {
    rx_slot().lock().expect("music root receiver").take()
}

/// JNI 线程调用：把用户选择的目录推给 app 线程。
pub fn push_music_root(path: String) {
    if let Some(tx) = tx_slot()
        .lock()
        .expect("music root sender")
        .as_ref()
        .cloned()
    {
        let _ = tx.unbounded_send(path);
    }
}

/// 打开系统目录选择器（SAF）。
pub(crate) fn pick_music_folder() {
    gpui::android::bridge::pick_music_folder();
}

/// 系统栏 / 刘海安全区（top, bottom, left, right），单位为逻辑像素。
pub(crate) fn safe_area() -> (f32, f32, f32, f32) {
    gpui::android::bridge::safe_area()
}

/// 切换状态栏 / 导航栏图标深浅（与主题同步）。
pub(crate) fn set_system_bars_dark(dark: bool) {
    gpui::android::bridge::set_system_bars_dark(dark);
}

/// Runs the shared Chordial application against the Android Surface.
pub fn run() {
    init_android_logger();
    install_music_root_channel();
    crate::desktop::run_app(true);
}
