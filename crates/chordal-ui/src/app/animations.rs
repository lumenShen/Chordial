//! `ChordialApp` 的 animations 行为。
//!
//! 从 app.rs 拆分而来；仅做代码搬移，行为不变。

use super::*;
use crate::motion::{CubicBezier, MotionTween, PROGRESS_TOL, scaled_duration};

fn should_finish_immersive_exit(
    dock_collapsing: bool,
    dock_done: bool,
    stage_request_pending: bool,
    stage_active: bool,
) -> bool {
    dock_collapsing && dock_done && !stage_request_pending && !stage_active
}

fn cover_scale_tween(from: f32, playing: bool, now: Instant, duration: f32) -> MotionTween {
    let (base, curve) = if playing {
        (
            Duration::from_millis(500),
            CubicBezier::new(0.3, 0.2, 0.2, 1.4),
        )
    } else {
        (
            Duration::from_millis(600),
            CubicBezier::new(0.4, 0.2, 0.1, 1.0),
        )
    };
    MotionTween::new(
        from,
        if playing { 1.0 } else { 0.75 },
        scaled_duration(base, duration),
        curve,
        now,
    )
}

impl ChordialApp {
    pub(super) fn anim_progress(start: Option<Instant>, duration_ms: f32) -> f32 {
        match start {
            Some(t) => (t.elapsed().as_secs_f32() * 1000.0 / duration_ms).clamp(0.0, 1.0),
            None => 1.0,
        }
    }

    pub(super) fn latest_anim(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
        match (a, b) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, None) => a,
            (None, b) => b,
        }
    }

    /// AMLL Cover：暂停时缩到 0.75，播放时回到 1。
    pub(super) fn cover_scale_target(&self) -> f32 {
        if self.player_status.state == PlayerState::Playing {
            1.0
        } else {
            0.75
        }
    }

    pub(super) fn cover_scale_now(&self, now: Instant) -> f32 {
        self.motion
            .cover
            .as_ref()
            .map(|tween| tween.value(now))
            .unwrap_or_else(|| self.cover_scale_target())
    }

    /// 播放状态变化时启动封面缩放；`from` 必须在写入新状态之前采样，
    /// 作为没有在途动画时的起点。已有在途动画时从当前可见值重新开始 CSS 补间。
    pub(super) fn start_cover_scale_anim(&mut self, from: f32, playing: bool, cx: &App) {
        let target = if playing { 1.0 } else { 0.75 };
        let now = Instant::now();
        if let Some(tween) = self.motion.cover.as_mut() {
            let (base, curve) = if playing {
                (
                    Duration::from_millis(500),
                    CubicBezier::new(0.3, 0.2, 0.2, 1.4),
                )
            } else {
                (
                    Duration::from_millis(600),
                    CubicBezier::new(0.4, 0.2, 0.1, 1.0),
                )
            };
            tween.retarget(
                target,
                scaled_duration(base, current_tuning(cx).duration),
                curve,
                now,
            );
            return;
        }
        if (from - target).abs() < 0.001 {
            self.motion.cover = None;
            return;
        }
        self.motion.cover = Some(cover_scale_tween(
            from,
            playing,
            now,
            current_tuning(cx).duration,
        ));
    }

    /// 沉浸页顶部把手的展开进度：`1` = 文案胶囊，`0` = 原本的 50×8 小白条。
    ///
    /// 进入沉浸页后展开成「拖动/ESC 退出」文案展示 5s，随后用 320ms
    /// 收回成原来的小白条。
    pub(super) fn immersive_hint_expand(&self, now: Instant) -> f32 {
        self.motion
            .hint
            .as_ref()
            .map(|spring| spring.value(now).clamp(0.0, 1.0))
            .unwrap_or(0.0)
    }

    /// 提示的 5s 静态展示期不请求动画帧，只有淡出阶段需要逐帧重绘。
    pub(super) fn immersive_hint_fading(&self, now: Instant) -> bool {
        self.motion.hint.is_some()
            && self.immersive_hint_at.is_some_and(|start| {
                now.saturating_duration_since(start).as_secs_f32() * 1000.0
                    >= Self::IMMERSIVE_HINT_HOLD_MS
            })
    }

    /// 闲置收起的显隐进度：`1` = 完整控件，`0` = 完全隐藏。
    /// 起点/终点之间的过渡交给弹簧，打断闲置判定时保留当前速度与位置。
    pub(super) fn stage_chrome_visibility(&self, now: Instant) -> f32 {
        self.motion
            .chrome
            .as_ref()
            .map(|spring| spring.value(now).clamp(0.0, 1.0))
            .unwrap_or(if self.stage_chrome_hidden { 0.0 } else { 1.0 })
    }

    /// 同一帧的顶部动作与底部控件必须共用这份视觉参数。
    pub(super) fn stage_chrome_visual(&self, now: Instant) -> StageChromeVisual {
        StageChromeVisual::from_progress(self.stage_chrome_visibility(now))
    }

    /// 闲置收起后的整体居中位移。
    ///
    /// `group_top` / `group_bottom` 是完整布局里保留下来的可见组（顶部把手
    /// 到进度条底边）。位移只做刚体平移，内部间距保持设计值；显隐弹簧
    /// 同时驱动滤镜与位移，展开/收起时位置与透明度连续。
    pub(super) fn stage_idle_shift(
        &self,
        now: Instant,
        height: f32,
        group_top: f32,
        group_bottom: f32,
    ) -> f32 {
        let idle = 1.0 - self.stage_chrome_visibility(now);
        crate::layout_morph::idle_chrome_shift(height, group_top, group_bottom) * idle
    }

    pub(super) fn stage_chrome_fading(&self, now: Instant) -> bool {
        self.motion.chrome.as_ref().is_some_and(|s| s.active(now))
    }

    /// 显隐弹簧：从当前值（或逻辑默认值）换向，速度连续。
    fn retarget_chrome(&mut self, hidden: bool, now: Instant, cx: &App) {
        let target = if hidden { 0.0 } else { 1.0 };
        if let Some(spring) = self.motion.chrome.as_mut() {
            spring.retarget_with(target, spring.sample(now).velocity, now);
            return;
        }
        let from = if hidden { 1.0 } else { 0.0 };
        self.motion.chrome = Some(current_tuning(cx).spring(
            Duration::from_secs_f32(Self::STAGE_CHROME_FADE_MS / 1000.0),
            from,
            target,
            0.0,
            now,
            PROGRESS_TOL.0,
            PROGRESS_TOL.1,
        ));
    }

    /// 只有歌词模式与「仅显示主内容」允许闲置隐藏；弹窗/抽屉/手势期间不隐藏。
    fn stage_chrome_idle_eligible(&self, cx: &App) -> bool {
        self.immersive
            && (self.stage_view == StageView::MainOnly || self.immersive_lyrics_visible(cx))
            && !self.drawer_open
            && !self.eq_open
            && !self.quality_dialog_open
            && !self.stage_view_menu_open
            && self.sheet_drag.is_none()
            && !self.immersive_expanding(Instant::now())
    }

    /// 指针/键盘交互后立刻恢复控件；闲置判定只依赖时间戳，由 200ms
    /// 播放状态轮询调用 `tick_stage_chrome` 触发，不另开定时循环。
    pub(super) fn note_stage_interaction(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.stage_last_input_at = now;
        if self.stage_chrome_hidden {
            self.stage_chrome_hidden = false;
            self.stage_chrome_at = now;
            self.retarget_chrome(false, now, cx);
            self.ensure_ui_anim_ticker(cx);
            cx.notify();
        }
    }

    /// 只有指针坐标真实变化才算交互；歌词滚动或 hover 子树变化可能产生
    /// 同坐标 mousemove，不能因此让闲置隐藏永远无法触发。
    pub(super) fn note_stage_pointer(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self
            .stage_last_pointer
            .is_some_and(|(last_x, last_y)| (last_x - x).abs() < 0.5 && (last_y - y).abs() < 0.5)
        {
            return;
        }
        self.stage_last_pointer = Some((x, y));
        self.note_stage_interaction(cx);
    }

    /// 复用播放状态轮询检查 5s 闲置；返回是否需要重绘。
    pub(super) fn tick_stage_chrome(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let idle_ms = now
            .saturating_duration_since(self.stage_last_input_at)
            .as_secs_f32()
            * 1000.0;
        let should_hide = self.stage_chrome_idle_eligible(cx) && idle_ms >= Self::STAGE_IDLE_MS;
        if should_hide == self.stage_chrome_hidden {
            return false;
        }
        self.stage_chrome_hidden = should_hide;
        self.stage_chrome_at = now;
        self.retarget_chrome(should_hide, now, cx);
        self.ensure_ui_anim_ticker(cx);
        true
    }

    pub(super) fn ui_anim_active(&self, now: Instant) -> bool {
        if self.bench_anim {
            return true;
        }
        let running = |start: Option<Instant>, ms: f32| {
            start.is_some_and(|t| now.saturating_duration_since(t).as_secs_f32() * 1000.0 < ms)
        };
        running(self.ui_anim_enter, Self::UI_ANIM_PRESS_MS)
            || running(self.ui_anim_play, Self::UI_ANIM_PRESS_MS)
            || running(self.ui_anim_shuffle, Self::UI_ANIM_PRESS_MS)
            || running(self.ui_anim_repeat, Self::UI_ANIM_PRESS_MS)
            || self.ui_anim_volume.is_some_and(|(t, _)| {
                now.saturating_duration_since(t).as_secs_f32() * 1000.0 < Self::UI_ANIM_SPEAKER_MS
            })
            || self.immersive_hint_fading(now)
            || self.stage_chrome_fading(now)
            || self.motion.any_active(now)
            || self.info_marquee.is_some_and(|marquee| marquee.active(now))
            || self.stage_transition.is_some()
            || self.stage_request.is_some()
            || self.stage_measurements.measuring()
            || self
                .sheet_drag
                .as_ref()
                .is_some_and(|drag| drag.animating(now))
            || self.phone_sheet_animating(now)
            || self
                .phone_edge_swipe
                .as_ref()
                .is_some_and(|swipe| swipe.animating(now))
    }

    /// 安排一次重绘。帧节奏由 `Render` 中的 `request_animation_frame` 驱动：
    /// 只要有动画未结束，就跟随显示器刷新率（300Hz 屏即 300fps），动画
    /// 结束后自动停止。这里不再维护固定 16ms 定时泵。
    pub(super) fn ensure_ui_anim_ticker(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// 在渲染开始前清理已结束的过渡状态，避免动画结束后仍请求下一帧。
    pub(super) fn cleanup_finished_animations(&mut self, now: Instant, cx: &mut Context<Self>) {
        if self
            .stage_transition
            .is_some_and(|transition| transition.done(now))
        {
            self.stage_transition = None;
        }
        if self
            .info_marquee
            .is_some_and(|marquee| !marquee.active(now))
        {
            self.info_marquee = None;
        }
        // 统一弹簧管线：一次性清理所有收敛通道，并把完成事件变成副作用。
        let events = self.motion.advance(now);
        let should_finish_exit = should_finish_immersive_exit(
            self.motion.dock_collapsing,
            self.motion
                .dock
                .as_ref()
                .is_none_or(|spring| spring.done(now)),
            self.stage_request.is_some(),
            self.motion
                .stage
                .as_ref()
                .is_some_and(|spring| spring.active(now)),
        );
        if should_finish_exit {
            // 收起弹簧与共享元素都落点后才真正卸载沉浸子树。退出条件必须
            // 由持久状态推导，不能依赖 advance() 的一次性完成事件。
            self.finish_immersive_exit(cx);
        }
        if let Some(target) = events.phone_sheet_target
            && target < 0.5
            && self.phone_page == PhonePage::Player
        {
            self.phone_page = PhonePage::Browse;
        }
        // 顶部把手提示展示完毕：清掉起点，回到静态小白条。
        if self.immersive_hint_at.is_some_and(|t| {
            now.saturating_duration_since(t).as_secs_f32() * 1000.0
                >= Self::IMMERSIVE_HINT_HOLD_MS + Self::IMMERSIVE_HINT_FADE_MS
        }) {
            self.immersive_hint_at = None;
        }
        // 下拉关闭：回弹结束直接收手；关闭动画结束才真正退出沉浸层。
        let drag_outcome = self.sheet_drag.as_ref().and_then(|drag| drag.settled(now));
        match drag_outcome {
            Some(SheetDragOutcome::Returned) => {
                self.sheet_drag = None;
                self.sheet_drag_source = SheetDragSource::Other;
                self.sheet_drag_woke_chrome = false;
            }
            Some(SheetDragOutcome::Dismissed) => {
                // 下拉手势已经把卡片带到 Dock 位置，无需再跑一遍收起弹簧。
                self.sheet_drag = None;
                self.sheet_drag_source = SheetDragSource::Other;
                self.sheet_drag_woke_chrome = false;
                self.finish_immersive_exit(cx);
            }
            None => {}
        }
        if self.source_stage_transition.is_some()
            && self.stage_request.is_none()
            && self
                .motion
                .dock
                .as_ref()
                .is_none_or(|spring| !spring.active(now))
        {
            self.source_stage_transition = None;
        }
        if !self.shared_stage_active(now)
            && self
                .motion
                .dock
                .as_ref()
                .is_none_or(|spring| !spring.active(now))
            && self.sheet_drag.is_none()
        {
            self.shared_stage_content = None;
        }
        // 手机壳 mini player ⇄ 播放页：手势结束后才切页，避免中途把
        // sheet 的 `lyric_view` 背景交还给曲库页；点击展开/收起交给 `motion.phone_sheet`。
        let sheet_outcome = self.phone_sheet.as_ref().and_then(|drag| drag.settled(now));
        match sheet_outcome {
            Some(SheetPage::Full) => {
                self.phone_sheet = None;
                self.phone_page = PhonePage::Player;
                self.motion.phone_sheet = None;
            }
            Some(SheetPage::Mini) => {
                self.phone_sheet = None;
                if self.phone_page == PhonePage::Player {
                    self.phone_page = PhonePage::Browse;
                }
            }
            None => {}
        }
        // 封面 ⇄ 歌词横滑：提交后在动画落点切换页面。
        let swipe_outcome = self
            .phone_edge_swipe
            .as_ref()
            .and_then(|swipe| swipe.settled(now));
        match swipe_outcome {
            Some(SwipeOutcome::Committed(crate::phone_gesture::SwipeDirection::Forward)) => {
                self.phone_edge_swipe = None;
                self.phone_swipe_suppress_click = Some(now);
                self.open_lyrics_immersive(cx);
            }
            Some(SwipeOutcome::Committed(crate::phone_gesture::SwipeDirection::Back)) => {
                self.phone_edge_swipe = None;
                self.phone_page = PhonePage::Player;
                self.motion.phone_sheet = Some(current_tuning(cx).spring(
                    Duration::from_millis(200),
                    0.0,
                    1.0,
                    0.0,
                    now,
                    PROGRESS_TOL.0,
                    PROGRESS_TOL.1,
                ));
                self.ensure_ui_anim_ticker(cx);
                self.phone_swipe_suppress_click = Some(now);
            }
            Some(SwipeOutcome::Returned) => self.phone_edge_swipe = None,
            None => {}
        }
    }

    /// 音量滑杆输入：跨越 0 / 1 边界时触发 AMLL 的喇叭弹跳。
    pub(super) fn note_volume_input(&mut self, value: f32, cx: &mut Context<Self>) {
        let value = value.clamp(0.0, 1.0);
        let prev = self.last_volume_input;
        self.last_volume_input = value;
        let side = if value <= 0.0001 && prev > 0.0001 {
            Some(false)
        } else if value >= 0.9999 && prev < 0.9999 {
            Some(true)
        } else {
            None
        };
        if let Some(high) = side {
            self.ui_anim_volume = Some((Instant::now(), high));
            self.ensure_ui_anim_ticker(cx);
            cx.notify();
        }
    }

    /// 视图选择器下拉菜单的显隐控制（160ms 临界阻尼弹簧，锚定按钮进出场）。
    pub(super) fn set_stage_view_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.stage_view_menu_open == open {
            return;
        }
        let now = Instant::now();
        self.stage_view_menu_open = open;
        let target = if open { 1.0 } else { 0.0 };
        if let Some(spring) = self.motion.view_menu.as_mut() {
            spring.retarget_with(target, spring.sample(now).velocity, now);
        } else {
            let from = 1.0 - target;
            self.motion.view_menu = Some(current_tuning(cx).spring_critically_damped(
                Duration::from_millis(160),
                from,
                target,
                0.0,
                now,
                PROGRESS_TOL.0,
                PROGRESS_TOL.1,
            ));
        }
        self.ensure_ui_anim_ticker(cx);
        cx.notify();
    }

    pub(super) fn stage_view_menu_visible(&self) -> bool {
        self.stage_view_menu_open || self.motion.view_menu.is_some()
    }

    pub(super) fn stage_view_menu_progress(&self, now: Instant) -> f32 {
        self.motion
            .view_menu
            .as_ref()
            .map(|spring| spring.value(now).clamp(0.0, 1.0))
            .unwrap_or(if self.stage_view_menu_open { 1.0 } else { 0.0 })
    }

    // ---------- 沉浸页下拉关闭 ----------
    //
    // 顶部拖拽条是统一的 sheet 把手：按下开始记手，向下拖动时整页跟手
    // 下移并露出主面板，松手后按位移/速度回弹或退出沉浸层（参考视频的
    // 播放页下拉关闭手感）。

    pub(super) fn begin_sheet_drag(
        &mut self,
        y: f32,
        source: SheetDragSource,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let woke = self.stage_chrome_hidden;
        self.note_stage_interaction(cx);
        if !self.immersive
            || self.eq_open
            || self.sheet_drag.is_some()
            || self.motion.dock_collapsing
            || self.immersive_expanding(now)
        {
            return;
        }
        self.sheet_drag_source = source;
        self.sheet_drag_woke_chrome = woke;
        self.sheet_drag = Some(SheetDrag::begin(y, now));
        cx.notify();
    }

    pub(super) fn update_sheet_drag(&mut self, y: f32, cx: &mut Context<Self>) {
        if let Some(drag) = &mut self.sheet_drag
            && drag.update(y, Instant::now())
        {
            cx.notify();
        }
    }

    /// 下拉关闭时的完整行程距离：手机播放页本身全屏（`dock_rect.y == 0`），
    /// 必须使用整窗高度作为分母，否则拖动 2px 进度就会直接跳到 1.0。
    pub(super) fn sheet_dismiss_distance(&self, height: f32) -> f32 {
        if self.source_stage_mode() == StageMode::PhonePlayer {
            height.max(1.0)
        } else {
            self.current_dock_rect().y.max(1.0)
        }
    }

    pub(super) fn release_sheet_drag(&mut self, y: f32, height: f32, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dismiss_distance = self.sheet_dismiss_distance(height);
        let source = self.sheet_drag_source;
        let woke_chrome = self.sheet_drag_woke_chrome;
        let mut clicked = false;
        if let Some(drag) = &mut self.sheet_drag {
            drag.release(y, height, dismiss_distance, now, current_tuning(cx));
            if !drag.engaged() {
                clicked = true;
                self.sheet_drag = None;
                self.sheet_drag_source = SheetDragSource::Other;
                self.sheet_drag_woke_chrome = false;
            } else if !drag.animating(now) && drag.settled(now).is_none() {
                self.sheet_drag = None;
                self.sheet_drag_source = SheetDragSource::Other;
                self.sheet_drag_woke_chrome = false;
            }
        }
        if clicked && !woke_chrome {
            match source {
                SheetDragSource::Pill => {
                    self.exit_immersive(cx);
                    return;
                }
                SheetDragSource::Cover => {
                    // 窄屏封面态轻点专辑封面直接切到歌词（有歌词时），
                    // 与手机播放器及主流音乐应用直觉一致。
                    if self.immersive_layout(cx) == immersive_layout::ImmersiveLayout::CompactArt {
                        if self.lyric_view.read(cx).has_lyrics() {
                            self.set_stage_view(StageView::Lyrics, cx);
                        } else {
                            self.show_portrait_toast("暂无歌词", cx);
                        }
                        return;
                    }
                }
                SheetDragSource::Other => {}
            }
        }
        self.ensure_ui_anim_ticker(cx);
        cx.notify();
    }

    pub(super) fn current_dock_rect(&self) -> StageRect {
        let mode = self.source_stage_mode();
        if mode == StageMode::PhonePlayer {
            return StageRect {
                x: 0.0,
                y: 0.0,
                w: self.viewport_width,
                h: self.viewport_height,
            };
        }
        let safe_area = crate::responsive::SafeArea::current();
        self.stage_measurements
            .cached_card_current(mode, self.viewport_width, self.viewport_height, safe_area)
            .unwrap_or_else(|| match mode {
                StageMode::MiniPlayer => crate::layout_morph::mini_player_rect_in(
                    self.viewport_width,
                    self.viewport_height,
                    safe_area,
                ),
                _ => dock_rect(self.viewport_width, self.viewport_height),
            })
    }

    /// Dock→全屏共享布局的当前进度：`1.0` = 页面仍完全贴在 Dock 上，
    /// `0.0` = 已铺满整个窗口。展开动画与下拉手势共用这一条通道。
    pub(super) fn immersive_dock_progress(&self, now: Instant, height: f32) -> f32 {
        // 实测等待期间冻结卡片与共享几何，目标就绪后再从同一速度续接。
        if let Some((progress, _)) = self
            .stage_request
            .as_ref()
            .filter(|request| request.from_mode.is_source() || request.to_mode.is_source())
            .and_then(|request| request.source_progress)
        {
            return progress.clamp(0.0, 1.0);
        }
        // 展开与收起共用同一条 dock 弹簧；源端共享几何也只读取这份进度。
        if let Some(spring) = self.motion.dock.as_ref() {
            return spring.value(now).clamp(0.0, 1.0);
        }
        if let Some(drag) = self.sheet_drag.as_ref()
            && (drag.engaged() || drag.animating(now))
        {
            let dismiss_distance = self.sheet_dismiss_distance(height);
            return (drag.offset(now) / dismiss_distance).clamp(0.0, 1.0);
        }
        if self.motion.dock_collapsing {
            return 1.0;
        }
        0.0
    }

    /// 读取当前在途 Dock 展开/收起通道的位置与速度（涵盖测量冻结态与运行态）。
    pub(super) fn current_dock_motion_state(&self, now: Instant) -> Option<(f32, f32)> {
        if let Some((progress, velocity)) = self
            .stage_request
            .as_ref()
            .and_then(|request| request.source_progress)
        {
            return Some((progress.clamp(0.0, 1.0), velocity));
        }
        self.motion.dock.as_ref().map(|spring| {
            let sample = spring.sample(now);
            (sample.value.clamp(0.0, 1.0), sample.velocity)
        })
    }

    pub(super) fn immersive_expanding(&self, now: Instant) -> bool {
        (!self.motion.dock_collapsing
            && self
                .stage_request
                .as_ref()
                .is_some_and(|request| request.source_progress.is_some()))
            || self.motion.dock.as_ref().is_some_and(|s| s.active(now))
    }

    pub(super) fn stage_measurement_mode(&self, cx: &App) -> StageMode {
        if self.is_phone() && (!self.immersive || self.motion.dock_collapsing) {
            self.source_stage_mode()
        } else {
            self.immersive_stage_mode(cx, self.viewport_width, self.viewport_height)
        }
    }

    /// 当前沉浸页的共享元素目标模态（与页面实际布局选择一致）。
    pub(super) fn immersive_stage_mode(&self, cx: &App, width: f32, height: f32) -> StageMode {
        if !self.immersive {
            return self.source_stage_mode();
        }
        let context = immersive_layout::LayoutContext {
            width,
            height,
            safe_area: crate::responsive::SafeArea::current(),
            force_portrait: self.force_portrait,
            has_lyrics: self.lyric_view.read(cx).has_lyrics(),
        };
        context.resolve(self.stage_view).stage_mode()
    }

    /// 请求退出沉浸层：先播完反向收起动画，落点与 Dock 重合后才真正卸载。
    ///
    /// 从当前 `p` 起弹簧而不是固定从 0 起：展开没结束就按 Esc、或连续切换时，
    /// 卡片不会先跳回满屏再收起。弹簧创建推迟到源端实测就绪，避免等待期间
    /// 在后台提前收敛导致退出动画丢失。
    pub(super) fn exit_immersive(&mut self, cx: &mut Context<Self>) {
        if !self.immersive || self.motion.dock_collapsing {
            return;
        }
        let now = Instant::now();
        // 采样当前位置与速度：覆盖运行态与测量冻结态，展开未开始或未结束就退出时
        // 都不会顿一下或先跳回满屏。
        let (p, velocity) = self
            .current_dock_motion_state(now)
            .unwrap_or_else(|| (self.immersive_dock_progress(now, self.viewport_height), 0.0));
        let p = p.clamp(0.0, 1.0);
        if (1.0 - p).abs() < 0.001 && velocity.abs() < 0.01 {
            // 仍在首帧测量冻结态（卡片还未离开 Dock）：直接结束退出，无需再跑收起。
            self.finish_immersive_exit(cx);
            cx.notify();
            return;
        }
        self.sheet_drag = None;
        self.motion.dock = None;
        self.motion.dock_collapsing = true;
        self.stage_transition = None;
        let mode = self.immersive_stage_mode(cx, self.viewport_width, self.viewport_height);
        self.request_stage_to_with_dock(
            self.source_stage_mode(),
            mode,
            Some((p, velocity)),
            now,
            cx,
        );
        // 收起期间不再展示顶部提示胶囊，让它随控件一起淡出。
        self.immersive_hint_at = None;
        self.ensure_ui_anim_ticker(cx);
        cx.notify();
    }

    /// 真正卸载沉浸子树并恢复主面板样式；只由收起动画结束或下拉关闭触发。
    pub(super) fn finish_immersive_exit(&mut self, cx: &mut Context<Self>) {
        if !self.immersive {
            return;
        }
        self.immersive = false;
        self.sheet_drag = None;
        self.sheet_drag_source = SheetDragSource::Other;
        self.sheet_drag_woke_chrome = false;
        self.motion.dock = None;
        self.motion.dock_collapsing = false;
        self.motion.hint = None;
        self.immersive_hint_at = None;
        self.force_portrait = false;
        self.stage_transition = None;
        self.stage_view_menu_open = false;
        self.motion.view_menu = None;
        self.queue_clear_confirm = false;
        self.stage_chrome_hidden = false;
        self.stage_chrome_at = Instant::now();
        self.motion.chrome = None;
        self.stage_last_input_at = Instant::now();
        self.stage_last_pointer = None;
        self.hide_drawer_now();
        self.motion.stage = None;
        self.stage_request = None;
        self.source_stage_transition = None;
        self.shared_stage_content = None;
        self.motion.portrait = None;
        self.motion.eq_enter = None;
        self.phone_backdrop = PhoneBackdrop::Off;
        self.apply_lyric_presentation(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_play_uses_amll_500ms_curve_and_overshoots() {
        let now = Instant::now();
        let tween = cover_scale_tween(0.75, true, now, 1.0);
        assert_eq!(tween.value(now), 0.75);
        let quarter = tween.value(now + Duration::from_millis(125));
        assert!(quarter > 0.75 && quarter < 1.0, "quarter={quarter}");
        let peak = (0..=500)
            .map(|ms| tween.value(now + Duration::from_millis(ms)))
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(peak > 1.0, "play curve should overshoot, got {peak}");
        assert!(!tween.done(now + Duration::from_millis(499)));
        assert_eq!(tween.value(now + Duration::from_millis(500)), 1.0);
        assert!(tween.done(now + Duration::from_millis(500)));
    }

    #[test]
    fn cover_pause_uses_amll_600ms_curve() {
        let now = Instant::now();
        let tween = cover_scale_tween(1.0, false, now, 1.0);
        let half = tween.value(now + Duration::from_millis(300));
        assert!(half > 0.75 && half < 1.0, "half={half}");
        assert!(!tween.done(now + Duration::from_millis(599)));
        assert_eq!(tween.value(now + Duration::from_millis(600)), 0.75);
    }

    #[test]
    fn immersive_exit_waits_for_pending_geometry_without_losing_completion() {
        assert!(!should_finish_immersive_exit(true, true, true, false));
        assert!(!should_finish_immersive_exit(true, true, false, true));
        assert!(should_finish_immersive_exit(true, true, false, false));
        assert!(!should_finish_immersive_exit(false, true, false, false));
    }

    #[test]
    fn interrupted_cover_tween_restarts_from_visible_value() {
        let now = Instant::now();
        let mut tween = cover_scale_tween(0.75, true, now, 1.0);
        let mid = now + Duration::from_millis(200);
        let visible = tween.value(mid);
        tween.retarget(
            0.75,
            Duration::from_millis(600),
            CubicBezier::new(0.4, 0.2, 0.1, 1.0),
            mid,
        );
        assert!((tween.value(mid) - visible).abs() < 1e-5);
        assert!(tween.active(mid));
    }
}
