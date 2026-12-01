//! `ChordialApp` 的 navigation 行为。
//!
//! 从 app.rs 拆分而来；仅做代码搬移，行为不变。

use super::*;
use crate::motion::PROGRESS_TOL;

/// `1` 是 Dock，`0` 是全屏。首次进入必须从 Dock 端开始；只有打断中的
/// 动画才继承当前采样，避免创建 `0 -> 0` 的静态弹簧。
fn dock_enter_start(current: Option<(f32, f32)>, source_progress: f32) -> (f32, f32) {
    current.unwrap_or((source_progress, 0.0))
}

fn source_mode_for_phone(is_phone: bool, page: PhonePage, has_track: bool) -> StageMode {
    if !is_phone {
        StageMode::Dock
    } else if page == PhonePage::Player && has_track {
        StageMode::PhonePlayer
    } else {
        StageMode::MiniPlayer
    }
}

impl ChordialApp {
    pub(super) fn enter_immersive(&mut self, cx: &mut Context<Self>) {
        // 已稳定在沉浸层（非收起态）时不重复进入；收起中途允许打断并从当前
        // 进度与速度无缝折返展开，避免卡片先弹回满屏或跳回 Dock 再重播。
        if self.immersive && !self.motion.dock_collapsing {
            return;
        }
        let now = Instant::now();
        let source_mode = self.source_stage_mode();
        let (p, velocity) = dock_enter_start(
            self.current_dock_motion_state(now),
            if source_mode == StageMode::PhonePlayer {
                0.0
            } else {
                1.0
            },
        );
        let p = p.clamp(0.0, 1.0);
        self.motion.dock_collapsing = false;
        self.immersive = true;
        self.sheet_drag = None;
        // 顶部把手先展开成「拖动/ESC 退出」文案，5s 后回收成小白条。
        // 展示期本身是静态画面，不逐帧重绘；只定时唤醒一次接上淡出动画。
        let hint_started = now;
        self.immersive_hint_at = Some(hint_started);
        // 5s 静态保持期由上面的定时唤醒负责；弹簧起点放在保持期结束之后，
        // 因此保持期既不采样弹簧也不请求动画帧。
        self.motion.hint = Some(
            current_tuning(cx)
                .spring(
                    Duration::from_secs_f32(Self::IMMERSIVE_HINT_FADE_MS / 1000.0),
                    1.0,
                    0.0,
                    0.0,
                    hint_started,
                    PROGRESS_TOL.0,
                    PROGRESS_TOL.1,
                )
                .delayed(Self::IMMERSIVE_HINT_HOLD_MS / 1000.0),
        );
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(
                    Self::IMMERSIVE_HINT_HOLD_MS as u64 + 8,
                ))
                .await;
            let _ = weak.update(cx, |app, cx| {
                if app.immersive_hint_at == Some(hint_started) {
                    cx.notify();
                }
            });
        })
        .detach();
        // 展开弹簧推迟到目标布局实测就绪后再创建，避免测量冻结期间在后台
        // 走表提前收敛导致整段展开动画丢失。
        self.motion.dock = None;
        self.stage_transition = None;
        // 紧凑布局的显隐统一由外层卡片 `content_opacity` 驱动，不再叠加第二套
        // `portrait_enter` 透明度弹簧。
        self.motion.portrait_enter = None;
        self.portrait_toast = None;
        self.hide_drawer_now();
        self.stage_view = StageView::Lyrics;
        self.stage_view_menu_open = false;
        self.motion.view_menu = None;
        self.queue_clear_confirm = false;
        self.stage_chrome_hidden = false;
        self.stage_chrome_at = now;
        self.stage_last_input_at = now;
        self.stage_last_pointer = None;
        self.motion.chrome = None;
        // 必须在采样 `request.cover_scale` 之前清空旧封面缩放补间，否则测量键
        // 会记录旧缩放值而实际渲染按稳态缩放绘制，造成缓存键错配。
        self.motion.cover = None;
        let target = self.immersive_stage_mode(cx, self.viewport_width, self.viewport_height);
        let dock_state = (p > 0.001 || velocity.abs() > 0.01).then_some((p, velocity));
        self.request_stage_to_with_dock(target, source_mode, dock_state, now, cx);
        // AMLL：页面打开时所有 MediaButton 的 SVG 内容重新挂载 → pressed 回弹；
        // 上一首/下一首的双箭头同时播放一次合并入场动画。
        self.ui_anim_enter = Some(now);
        self.ui_anim_play = None;
        self.ui_anim_shuffle = None;
        self.ui_anim_repeat = None;
        self.ui_anim_volume = None;
        self.last_volume_input = self.player_status.volume;
        self.quality_dialog_open = false;
        self.ensure_ui_anim_ticker(cx);
        // 沉浸层会接管 `lyric_view` 的样式与背景；先撤销手机壳的 Mesh
        // 背景标记，退出沉浸后下一帧才能重新套用手机播放页样式。
        self.phone_backdrop = PhoneBackdrop::Off;
        self.apply_lyric_presentation(cx);
    }

    // ---------- 播放页（AMLL 沉浸层 + 竖屏子页面） ----------

    /// 兼容旧入口：统一进入 AMLL 沉浸层；竖向窗口使用竖屏布局。
    pub(super) fn open_portrait(&mut self, cx: &mut Context<Self>) {
        if self.immersive && !self.motion.dock_collapsing {
            return;
        }
        self.settings_open = false;
        self.login_open = false;
        self.eq_open = false;
        self.dock_menu = None;
        self.track_menu = None;
        self.force_portrait = true;
        self.enter_immersive(cx);
        cx.notify();
    }

    /// 主面板的歌词入口：宽屏沉浸层直接展示右侧歌词（关闭状态会被重置）；
    /// 竖屏窗口打开同一套播放页的全屏歌词，而不是停在看不到歌词的封面页。
    pub(super) fn open_lyrics_immersive(&mut self, cx: &mut Context<Self>) {
        if self.immersive && !self.motion.dock_collapsing {
            return;
        }
        self.settings_open = false;
        self.login_open = false;
        self.eq_open = false;
        self.dock_menu = None;
        self.track_menu = None;
        self.force_portrait = false;
        self.enter_immersive(cx);
        cx.notify();
    }

    pub(super) fn close_portrait(&mut self, cx: &mut Context<Self>) {
        self.exit_immersive(cx);
        cx.notify();
    }

    /// Esc / Android Back 在沉浸层内共用同一套呈现栈优先级。
    pub(super) fn handle_immersive_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quality_dialog_open {
            self.quality_dialog_open = false;
        } else if self.stage_view_menu_open {
            self.set_stage_view_menu_open(false, cx);
        } else if self.drawer_open {
            self.close_drawer(cx);
        } else if self.eq_open {
            self.close_eq(cx);
        } else {
            self.exit_immersive(cx);
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub(super) fn source_stage_mode(&self) -> StageMode {
        source_mode_for_phone(
            self.is_phone(),
            self.phone_page,
            self.current_track.is_some(),
        )
    }

    pub(super) fn capture_shared_stage_content(&self) -> Arc<SharedStageContent> {
        let (_, dock_artist) = self.dock_track_text();
        Arc::new(SharedStageContent {
            track_id: self.current_track.as_ref().map(|track| track.id.clone()),
            cover: self.cover_image.clone(),
            title: self.current_title_text(),
            artist: self.current_artist_text(),
            dock_artist: dock_artist.to_string(),
        })
    }

    /// 切歌或异步封面落地时只替换共享内容，几何路线继续按原时间轴走。
    pub(super) fn refresh_shared_stage_content(&mut self, now: Instant) {
        let source_active = self
            .motion
            .dock
            .as_ref()
            .is_some_and(|spring| spring.active(now))
            || self.sheet_drag.is_some();
        if !self.shared_stage_active(now) && !source_active {
            return;
        }
        let track_id = self.current_track.as_ref().map(|track| track.id.clone());
        let changed = self.shared_stage_content.as_ref().is_none_or(|content| {
            content.track_id != track_id
                || match (&content.cover, &self.cover_image) {
                    (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
                    (None, None) => false,
                    _ => true,
                }
        });
        if !changed {
            return;
        }
        let content = self.capture_shared_stage_content();
        self.shared_stage_content = Some(content.clone());
        if let Some(request) = self.stage_request.as_mut() {
            request.content = content;
        }
    }

    /// 冻结当前可见几何并请求目标布局测量；公式只在首次测量前作为兜底。
    pub(super) fn request_stage_to(
        &mut self,
        to_mode: StageMode,
        fallback: StageMode,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        self.request_stage_to_with_dock(to_mode, fallback, None, now, cx);
    }

    pub(super) fn request_stage_to_with_dock(
        &mut self,
        to_mode: StageMode,
        fallback: StageMode,
        dock_state: Option<(f32, f32)>,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        let cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
        let safe_area = crate::responsive::SafeArea::current();
        let (mut from_mode, from, velocity, cover_scale, created_at) =
            if let Some(request) = self.stage_request.as_ref() {
                (
                    request.from_mode,
                    request.from,
                    request.velocity,
                    request.cover_scale,
                    request.created_at,
                )
            } else if let Some(transition) = self.source_stage_transition {
                let p = self.immersive_dock_progress(now, self.viewport_height);
                (
                    transition.from_mode,
                    transition.geometry(p),
                    StageGeometry::default(),
                    cover_scale,
                    now,
                )
            } else if let Some(spring) = self.motion.stage.as_ref() {
                (
                    spring.to_mode(),
                    spring.sample(now),
                    spring.velocity(now),
                    cover_scale,
                    now,
                )
            } else {
                let mode = if self.immersive {
                    fallback
                } else {
                    self.source_stage_mode()
                };
                let geometry = self
                    .stage_measurements
                    .cached_current(
                        mode,
                        self.viewport_width,
                        self.viewport_height,
                        safe_area,
                        cover_scale,
                        1.0 - self.stage_chrome_visibility(now),
                    )
                    .unwrap_or_else(|| {
                        crate::layout_morph::immersive_geometry_in(
                            mode,
                            self.viewport_width,
                            self.viewport_height,
                            safe_area,
                        )
                    });
                (mode, geometry, StageGeometry::default(), cover_scale, now)
            };
        // 收起中途被打断重新展开时，旧 `source_stage_transition.from_mode` 是沉浸态；
        // 新路线挂在 Dock 展开通道上，起点模态需标回源端，确保 `dock_stage_active`
        // 与共享文案过渡一致。
        if dock_state.is_some() && !to_mode.is_source() {
            from_mode = fallback;
        }
        let content = self.capture_shared_stage_content();
        self.shared_stage_content = Some(content.clone());
        let source_progress = dock_state.or_else(|| {
            (from_mode.is_source() || to_mode.is_source()).then(|| {
                self.current_dock_motion_state(now).unwrap_or_else(|| {
                    (self.immersive_dock_progress(now, self.viewport_height), 0.0)
                })
            })
        });
        if source_progress.is_some() {
            // 测量期间挂起 dock 弹簧，待目标实测就绪后再以 `source_progress` 起跑。
            self.motion.dock = None;
        }
        self.motion.stage = None;
        self.source_stage_transition = None;
        self.stage_request = Some(StageRequest {
            from_mode,
            from,
            velocity,
            to_mode,
            cover_scale,
            safe_area,
            created_at,
            content,
            source_progress,
        });
        self.ensure_ui_anim_ticker(cx);
    }

    /// 视口变化时保留当前可见几何，并把在途过渡重新瞄向新布局；
    /// 即使处于静止态，只要跨过 `WideSplit ↔ Compact*` 断点，也主动起一条
    /// FLIP 变形 + 内容过渡，避免窗口缩放时发生硬切。
    pub(super) fn retarget_stage_for_viewport(
        &mut self,
        prev_width: f32,
        prev_height: f32,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        let active = self.stage_request.is_some()
            || self.source_stage_transition.is_some()
            || self
                .motion
                .stage
                .as_ref()
                .is_some_and(|spring| spring.active(now))
            || self
                .motion
                .dock
                .as_ref()
                .is_some_and(|spring| spring.active(now));
        let safe_area = crate::responsive::SafeArea::current();
        let has_lyrics = self.lyric_view.read(cx).has_lyrics();
        let old_layout = immersive_layout::LayoutContext {
            width: prev_width.max(1.0),
            height: prev_height.max(1.0),
            safe_area,
            force_portrait: self.force_portrait,
            has_lyrics,
        }
        .resolve(self.stage_view);
        let new_layout = immersive_layout::LayoutContext {
            width: self.viewport_width.max(1.0),
            height: self.viewport_height.max(1.0),
            safe_area,
            force_portrait: self.force_portrait,
            has_lyrics,
        }
        .resolve(self.stage_view);
        let layout_crossed = self.immersive
            && !self.motion.dock_collapsing
            && self.sheet_drag.is_none()
            && !self.eq_open
            && prev_width > 1.0
            && prev_height > 1.0
            && old_layout != new_layout;

        if !active && !layout_crossed {
            return;
        }

        let to_mode = if self.immersive && !self.motion.dock_collapsing {
            new_layout.stage_mode()
        } else {
            self.source_stage_mode()
        };
        let cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
        let idle_shift = 1.0 - self.stage_chrome_visibility(now);
        let (from_mode, from, velocity) = if let Some(request) = self.stage_request.as_ref() {
            (request.from_mode, request.from, request.velocity)
        } else if let Some(transition) = self.source_stage_transition {
            let progress = self.immersive_dock_progress(now, self.viewport_height);
            (
                transition.from_mode,
                transition.geometry(progress),
                StageGeometry::default(),
            )
        } else if let Some(spring) = self.motion.stage.as_ref() {
            (spring.to_mode(), spring.sample(now), spring.velocity(now))
        } else if layout_crossed {
            let old_mode = old_layout.stage_mode();
            let geometry = self
                .stage_measurements
                .cached_current(
                    old_mode,
                    prev_width,
                    prev_height,
                    safe_area,
                    cover_scale,
                    idle_shift,
                )
                .unwrap_or_else(|| {
                    crate::layout_morph::immersive_geometry_in(
                        old_mode,
                        prev_width,
                        prev_height,
                        safe_area,
                    )
                });
            (old_mode, geometry, StageGeometry::default())
        } else {
            let mode = self.source_stage_mode();
            let geometry = self
                .stage_measurements
                .cached_current(
                    mode,
                    self.viewport_width,
                    self.viewport_height,
                    safe_area,
                    cover_scale,
                    idle_shift,
                )
                .unwrap_or_else(|| {
                    crate::layout_morph::immersive_geometry_in(
                        mode,
                        self.viewport_width,
                        self.viewport_height,
                        safe_area,
                    )
                });
            (mode, geometry, StageGeometry::default())
        };
        let source_progress = (from_mode.is_source() || to_mode.is_source()).then(|| {
            self.current_dock_motion_state(now)
                .unwrap_or_else(|| (self.immersive_dock_progress(now, self.viewport_height), 0.0))
        });
        if source_progress.is_some() {
            self.motion.dock = None;
        }
        if layout_crossed && source_progress.is_none() {
            // 跨断点变形时关闭旧选择器弹窗，避免菜单飘在错误锚点上。
            self.set_stage_view_menu_open(false, cx);
            if let Some(transition) = self.stage_transition.as_mut() {
                transition.retarget(self.stage_view, new_layout, now);
            } else {
                self.stage_transition = Some(immersive_layout::StageViewTransition::new(
                    self.stage_view,
                    self.stage_view,
                    old_layout,
                    new_layout,
                    current_tuning(cx),
                    now,
                ));
            }
        }
        let content = self.capture_shared_stage_content();
        self.shared_stage_content = Some(content.clone());
        self.motion.stage = None;
        self.source_stage_transition = None;
        self.stage_request = Some(StageRequest {
            from_mode,
            from,
            velocity,
            to_mode,
            cover_scale,
            safe_area,
            created_at: now,
            content,
            source_progress,
        });
        self.ensure_ui_anim_ticker(cx);
    }

    pub(super) fn shared_stage_active(&self, now: Instant) -> bool {
        self.stage_request.is_some()
            || self.source_stage_transition.is_some()
            || self
                .motion
                .stage
                .as_ref()
                .is_some_and(|spring| spring.active(now))
    }

    pub(super) fn prepare_stage_transition(&mut self, now: Instant, cx: &mut Context<Self>) {
        let measured = self.stage_measurements.finish_frame();
        let mode = if self.immersive {
            self.immersive_stage_mode(cx, self.viewport_width, self.viewport_height)
        } else {
            self.source_stage_mode()
        };
        let measure_mode = if self.motion.dock_collapsing {
            self.source_stage_mode()
        } else {
            self.stage_request
                .as_ref()
                .map(|request| request.to_mode)
                .unwrap_or(mode)
        };
        let live_cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
        let safe_area = crate::responsive::SafeArea::current();
        let requested_cover_scale = self
            .stage_request
            .as_ref()
            .map(|request| request.cover_scale)
            .unwrap_or(live_cover_scale);
        let cover_scale = requested_cover_scale;
        let idle_shift = if self.shared_stage_active(now) {
            0.0
        } else {
            1.0 - self.stage_chrome_visibility(now)
        };

        if let Some(request) = self.stage_request.take() {
            let source_progress = request.source_progress;
            let target = self
                .stage_measurements
                .cached_current(
                    request.to_mode,
                    self.viewport_width,
                    self.viewport_height,
                    safe_area,
                    cover_scale,
                    idle_shift,
                )
                .filter(|geometry| geometry.is_valid())
                .or_else(|| {
                    (now.saturating_duration_since(request.created_at)
                        >= Duration::from_millis(120))
                    .then(|| {
                        crate::layout_morph::immersive_geometry_in(
                            request.to_mode,
                            self.viewport_width,
                            self.viewport_height,
                            request.safe_area,
                        )
                    })
                });
            if let Some(target) = target {
                if let Some((p, velocity)) = source_progress {
                    let end_p = if self.motion.dock_collapsing {
                        1.0
                    } else {
                        0.0
                    };
                    let duration_ms = if self.motion.dock_collapsing {
                        Self::COLLAPSE_MS
                    } else {
                        Self::DOCK_EXPAND_MS
                    };
                    self.motion.dock = Some(current_tuning(cx).spring_critically_damped(
                        Duration::from_secs_f32(duration_ms / 1000.0),
                        p,
                        end_p,
                        velocity,
                        now,
                        PROGRESS_TOL.0,
                        PROGRESS_TOL.1,
                    ));
                    self.source_stage_transition = Some(SourceStageTransition::new(
                        request.from_mode,
                        request.from,
                        target,
                        p,
                        end_p,
                    ));
                } else {
                    let mut spec = self
                        .stage_transition
                        .as_ref()
                        .map(|transition| transition.spec())
                        .unwrap_or_else(|| current_tuning(cx).spec(Duration::from_millis(280)));
                    // 大幅布局位移采用临界阻尼，避免封面跨屏飞入时来回过冲晃眼。
                    spec.zeta = spec.zeta.max(1.0);
                    self.motion.stage = Some(crate::motion::StageSpring::new_with_velocity(
                        request.from,
                        request.velocity,
                        target,
                        request.from_mode,
                        request.to_mode,
                        now,
                        spec,
                    ));
                }
                if let Some(transition) = self.stage_transition.as_mut() {
                    transition.begin(now);
                }
            } else {
                self.stage_request = Some(request);
            }
        } else if measured
            && let Some(spring) = self.motion.stage.as_mut()
            && spring.to_mode() == mode
            // 只接受当前视口/封面缩放/闲置位移下测得的几何。`cached(mode)`
            // 会返回该模态任意一次旧测量；窗口刚被拖动缩小时，它会把舞台
            // 收口到旧窗口的坐标，封面/曲名就会飞到屏幕外或压在别的控件上。
            && let Some(target) = self.stage_measurements.cached_current(
                mode,
                self.viewport_width,
                self.viewport_height,
                safe_area,
                live_cover_scale,
                idle_shift,
            )
        {
            spring.retarget(target, mode, now);
        }

        let dock_transition = self
            .motion
            .dock
            .as_ref()
            .is_some_and(|spring| spring.active(now));
        if !dock_transition
            && !self.motion.dock_collapsing
            && self.stage_request.is_none()
            && self
                .motion
                .stage
                .as_ref()
                .is_some_and(|spring| spring.to_mode() != mode)
        {
            self.request_stage_to(mode, mode, now, cx);
        }

        let origin = if self.immersive && !measure_mode.is_source() {
            let p = self.immersive_dock_progress(now, self.viewport_height);
            let full = StageRect {
                x: 0.0,
                y: 0.0,
                w: self.viewport_width,
                h: self.viewport_height,
            };
            let card = full.lerp(self.current_dock_rect(), p);
            (card.x, card.y)
        } else {
            (0.0, 0.0)
        };
        let force = self.stage_request.is_some();
        let measurement_scale = if force {
            requested_cover_scale
        } else {
            live_cover_scale
        };
        self.stage_measurements.begin(
            measure_mode,
            self.viewport_width,
            self.viewport_height,
            safe_area,
            measurement_scale,
            idle_shift,
            origin,
            force,
        );
        if self.stage_request.is_none()
            && let Some(transition) = self.stage_transition.as_mut()
        {
            transition.begin(now);
        }
    }

    pub(super) fn immersive_layout_context(&self, cx: &App) -> immersive_layout::LayoutContext {
        immersive_layout::LayoutContext {
            width: self.viewport_width,
            height: self.viewport_height,
            safe_area: crate::responsive::SafeArea::current(),
            force_portrait: self.force_portrait,
            has_lyrics: self.lyric_view.read(cx).has_lyrics(),
        }
    }

    pub(super) fn immersive_layout(&self, cx: &App) -> immersive_layout::ImmersiveLayout {
        self.immersive_layout_context(cx).resolve(self.stage_view)
    }

    /// 当前是否使用左播放列 + 右内容列的宽屏布局。
    pub(super) fn layout_one_active(&self, cx: &App, width: f32, height: f32) -> bool {
        let context = immersive_layout::LayoutContext {
            width,
            height,
            safe_area: crate::responsive::SafeArea::current(),
            force_portrait: self.force_portrait,
            has_lyrics: self.lyric_view.read(cx).has_lyrics(),
        };
        context.resolve(self.stage_view) == immersive_layout::ImmersiveLayout::WideSplit
    }

    /// 右侧内容区是否以分栏形式存在。
    pub(super) fn stage_split_active(&self, cx: &App, width: f32, height: f32) -> bool {
        self.layout_one_active(cx, width, height)
    }

    /// 当前界面实际展示的视图。手机壳播放页只有主播放列，歌词/队列/音频
    /// 详情由同一个选择器跳转到对应页面。
    pub(super) fn visible_stage_view(&self) -> StageView {
        if self.phone_shell_active() {
            StageView::MainOnly
        } else {
            self.stage_view
        }
    }

    /// 右下角选择器的唯一入口。视图意图与布局派生只有这一条写入路径。
    pub(super) fn set_stage_view(&mut self, view: StageView, cx: &mut Context<Self>) {
        if view == StageView::Lyrics && !self.lyric_view.read(cx).has_lyrics() {
            self.show_portrait_toast("暂无歌词", cx);
            return;
        }
        if self.phone_shell_active() {
            self.stage_view_menu_open = false;
            match view {
                StageView::MainOnly => {
                    self.phone_page = PhonePage::Player;
                    self.open_phone_sheet(cx);
                }
                StageView::Lyrics => self.open_lyrics_immersive(cx),
                StageView::Queue => {
                    self.phone_page = PhonePage::Browse;
                    self.page = None;
                    self.view_tab = ViewTab::Library;
                    self.library_filter = LibraryFilter::Queue;
                    self.source_route = None;
                    self.phone_sheet = None;
                    self.motion.phone_sheet = None;
                    self.phone_sheet_anchor = None;
                    self.selection = None;
                }
                StageView::Audio => {
                    self.open_portrait(cx);
                    self.set_stage_view(StageView::Audio, cx);
                }
            }
            self.note_stage_interaction(cx);
            cx.notify();
            return;
        }

        let now = Instant::now();
        let old_view = self.stage_view;
        self.set_stage_view_menu_open(false, cx);
        self.queue_clear_confirm = false;
        if old_view == view {
            self.note_stage_interaction(cx);
            cx.notify();
            return;
        }
        let context = self.immersive_layout_context(cx);
        let old_layout = context.resolve(old_view);
        let old_mode = old_layout.stage_mode();
        self.stage_view = view;
        let new_layout = context.resolve(view);
        let new_mode = new_layout.stage_mode();
        let geometry_changes = old_mode != new_mode
            || old_layout.shares_stage() != new_layout.shares_stage()
            || self.stage_request.is_some();
        if geometry_changes {
            self.request_stage_to(new_mode, old_mode, now, cx);
        }
        if let Some(transition) = self.stage_transition.as_mut() {
            transition.retarget(view, new_layout, now);
        } else {
            self.stage_transition = Some(immersive_layout::StageViewTransition::new(
                old_view,
                view,
                old_layout,
                new_layout,
                current_tuning(cx),
                now,
            ));
        }
        if !geometry_changes && let Some(transition) = self.stage_transition.as_mut() {
            transition.begin(now);
        }
        if view == StageView::Queue
            && let Some(position) = self.queue_pos
        {
            self.queue_scroll
                .scroll_to_item(position, gpui::ScrollStrategy::Center);
        }
        self.ensure_ui_anim_ticker(cx);
        self.note_stage_interaction(cx);
        cx.notify();
    }

    /// 紧凑布局是否应显示全屏歌词。
    pub(super) fn compact_lyrics_visible(&self, cx: &App) -> bool {
        self.immersive
            && self.immersive_layout(cx) == immersive_layout::ImmersiveLayout::CompactLyrics
    }

    /// 沉浸页当前是否在显示歌词文字（宽屏右列或紧凑全屏歌词）。
    pub(super) fn immersive_lyrics_visible(&self, cx: &App) -> bool {
        self.immersive && self.immersive_layout(cx).lyrics_visible()
    }

    /// 右下角常驻歌词按钮的唯一入口：宽屏在布局 1/2 间切换，
    /// 竖屏/窄窗/强制竖屏切换布局 2 的全屏歌词；无歌词时给出提示。
    pub(super) fn toggle_immersive_lyrics(&mut self, cx: &mut Context<Self>) {
        if !self.lyric_view.read(cx).has_lyrics() {
            self.show_portrait_toast("暂无歌词", cx);
            return;
        }
        let view = if self.stage_view == StageView::Lyrics {
            StageView::MainOnly
        } else {
            StageView::Lyrics
        };
        self.set_stage_view(view, cx);
    }

    // ---------- 断点与手机壳状态 ----------

    pub(super) fn is_phone(&self) -> bool {
        // Android 没有桌面窗口：不论屏幕多宽都走移动壳，宽度只决定
        // 「手机单列」还是「平板常驻抽屉」两种排布。
        crate::MOBILE_SHELL || self.viewport_class.is_phone()
    }

    /// 平板壳：移动端且宽度达到平板断点（常驻左侧抽屉 + 内容区）。
    pub(super) fn is_tablet_shell(&self) -> bool {
        crate::MOBILE_SHELL && self.viewport_width >= crate::responsive::TABLET_MIN_W
    }

    /// 平板横屏的分栏播放页：左边封面 + 控件，右边歌词。
    pub(super) fn tablet_split_player(&self) -> bool {
        self.is_tablet_shell()
            && !self.immersive
            && self.page.is_none()
            && self.phone_page == PhonePage::Player
            && self.viewport_width > self.viewport_height * 1.05
    }

    /// 手机壳（非沉浸层）才有「播放页 / 曲库页」的切换。
    pub(super) fn phone_shell_active(&self) -> bool {
        self.is_phone() && !self.immersive
    }

    pub(super) fn show_phone_browse(&mut self) {
        if self.is_phone() {
            self.phone_page = PhonePage::Browse;
            self.phone_sheet = None;
            self.motion.phone_sheet = None;
            self.phone_sheet_anchor = None;
            self.phone_edge_swipe = None;
            self.selection = None;
            self.track_menu = None;
            self.stage_view_menu_open = false;
        }
    }

    /// 从手机曲库选中曲目后回到播放页；播放解析是异步的，不能等
    /// `current_track` 落定才切页，否则首次播放会停在曲库页。
    pub(super) fn show_phone_player(&mut self, cx: &mut Context<Self>) {
        if self.is_phone() {
            self.open_phone_sheet(cx);
        }
    }

    // ---- 手机壳 mini player ⇄ 播放页 ----

    /// 播放页 sheet 当前展开比例：0 = mini player，1 = 全屏播放页。
    pub(super) fn phone_sheet_progress(&self, now: Instant) -> f32 {
        if let Some(drag) = self.phone_sheet.as_ref() {
            return drag.progress(now);
        }
        if let Some(spring) = self.motion.phone_sheet.as_ref() {
            return spring.value(now).clamp(0.0, 1.0);
        }
        if self.phone_page == PhonePage::Player {
            1.0
        } else {
            0.0
        }
    }

    pub(super) fn phone_sheet_animating(&self, now: Instant) -> bool {
        self.phone_sheet
            .as_ref()
            .is_some_and(|drag| drag.animating(now))
            || self
                .motion
                .phone_sheet
                .as_ref()
                .is_some_and(|spring| spring.active(now))
    }

    /// 点击 mini player / 从曲库选歌：从当前位置弹性展开播放页。
    pub(super) fn open_phone_sheet(&mut self, cx: &mut Context<Self>) {
        if !self.is_phone() {
            return;
        }
        let now = Instant::now();
        let from = self.phone_sheet_progress(now);
        self.phone_page = PhonePage::Player;
        self.phone_sheet = None;
        self.phone_sheet_anchor = None;
        self.track_menu = None;
        self.selection = None;
        if from < 0.999 {
            self.motion.phone_sheet = Some(current_tuning(cx).spring(
                Duration::from_millis(200),
                from,
                1.0,
                0.0,
                now,
                PROGRESS_TOL.0,
                PROGRESS_TOL.1,
            ));
            self.ensure_ui_anim_ticker(cx);
        }
        cx.notify();
    }

    /// 播放页下拉 / 返回：收起成 mini player。
    pub(super) fn close_phone_sheet(&mut self, cx: &mut Context<Self>) {
        if !self.is_phone() || self.phone_page != PhonePage::Player {
            return;
        }
        let now = Instant::now();
        let from = self.phone_sheet_progress(now);
        self.phone_sheet = None;
        self.motion.phone_sheet = Some(current_tuning(cx).spring(
            Duration::from_millis(200),
            from,
            0.0,
            0.0,
            now,
            PROGRESS_TOL.0,
            PROGRESS_TOL.1,
        ));
        self.ensure_ui_anim_ticker(cx);
        cx.notify();
    }

    pub(super) fn begin_phone_sheet_drag(&mut self, y: f32, cx: &mut Context<Self>) {
        if !self.is_phone() || self.phone_page != PhonePage::Player {
            return;
        }
        let now = Instant::now();
        let start = self.phone_sheet_progress(now);
        self.motion.phone_sheet = None;
        self.phone_sheet = Some(SheetSwipe::begin(start, y, now));
        // 从 mini player 起手先把播放页挂出来，让第一帧就跟手；收起时
        // 页面会停在 Player，等 spring/手势落点决定是否回 Browse。
        if start < 0.5 {
            self.phone_page = PhonePage::Player;
        }
        cx.notify();
    }

    pub(super) fn update_phone_sheet_drag(&mut self, y: f32, cx: &mut Context<Self>) {
        let height = self.viewport_height.max(1.0);
        let now = Instant::now();
        if let Some(drag) = &mut self.phone_sheet
            && drag.update(y, height, now)
        {
            self.ensure_ui_anim_ticker(cx);
            cx.notify();
        }
    }

    pub(super) fn release_phone_sheet_drag(&mut self, cx: &mut Context<Self>) {
        let height = self.viewport_height.max(1.0);
        let now = Instant::now();
        if let Some(drag) = &mut self.phone_sheet {
            if drag.release(height, now, current_tuning(cx)) {
                self.ensure_ui_anim_ticker(cx);
            } else if !drag.engaged() {
                // 只是按住/轻点：按当前进度落在最近的一端，不留下一个
                // 永远停在 Tracking 的手势。
                let progress = drag.progress(now);
                self.phone_sheet = None;
                self.phone_page = if progress >= 0.5 {
                    PhonePage::Player
                } else {
                    PhonePage::Browse
                };
            }
            cx.notify();
        }
    }

    /// mini player 上按住：先记起点，等指针真正上移再接管，避免点击
    /// 展开与拖拽展开互相打架。
    pub(super) fn press_phone_mini_player(&mut self, y: f32, cx: &mut Context<Self>) {
        if self.phone_page == PhonePage::Browse {
            self.phone_sheet_anchor = Some(y);
            cx.notify();
        }
    }

    pub(super) fn drag_phone_mini_player(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some(start) = self.phone_sheet_anchor else {
            return;
        };
        if start - y <= 4.0 {
            return;
        }
        self.phone_sheet_anchor = None;
        let now = Instant::now();
        self.motion.phone_sheet = None;
        self.phone_page = PhonePage::Player;
        self.phone_sheet = Some(SheetSwipe::begin(0.0, start, now));
        self.update_phone_sheet_drag(y, cx);
    }

    pub(super) fn release_phone_mini_player(&mut self, cx: &mut Context<Self>) {
        let had_anchor = self.phone_sheet_anchor.take().is_some();
        if self.phone_sheet.is_some() {
            self.release_phone_sheet_drag(cx);
        } else if had_anchor {
            // 没越过死区：等价于点击 mini player。
            self.open_phone_sheet(cx);
        }
        cx.notify();
    }

    // ---- 长按多选 ----

    pub(super) fn start_long_press(
        &mut self,
        list: QueueList,
        index: usize,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        if !self.is_phone() || self.selection.is_some() {
            return;
        }
        let now = Instant::now();
        self.long_press = Some((list, index, now));
        self.long_press_pos = Some((x, y));
        self.long_press_gen = self.long_press_gen.wrapping_add(1);
        let generation = self.long_press_gen;
        let weak = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(480))
                .await;
            let _ = weak.update(cx, |app, cx| {
                if app.long_press_gen != generation {
                    return;
                }
                if let Some((list, index, _)) = app.long_press.take() {
                    app.long_press_pos = None;
                    app.enter_selection(list, index, cx);
                    app.row_click_suppress_until =
                        Some(Instant::now() + Duration::from_millis(450));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// 按住后移动超过 6px 视为滚动，不再触发长按多选。
    pub(super) fn cancel_long_press_on_move(&mut self, x: f32, y: f32) {
        if let Some((sx, sy)) = self.long_press_pos
            && ((x - sx).abs() > 6.0 || (y - sy).abs() > 6.0)
        {
            self.cancel_long_press();
        }
    }

    pub(super) fn cancel_long_press(&mut self) {
        self.long_press = None;
        self.long_press_pos = None;
        self.long_press_gen = self.long_press_gen.wrapping_add(1);
    }

    pub(super) fn row_click_suppressed(&self) -> bool {
        self.row_click_suppress_until
            .is_some_and(|until| Instant::now() < until)
    }

    // ---- 队列拖动排序 ----

    pub(super) fn begin_queue_drag(&mut self, from: usize, y: f32, cx: &mut Context<Self>) {
        if from >= self.queue.len() {
            return;
        }
        self.queue_drag = Some(QueueDragState {
            from,
            to: from,
            start_y: y,
            engaged: false,
        });
        self.cancel_long_press();
        cx.notify();
    }

    pub(super) fn update_queue_drag(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.queue_drag else {
            return;
        };
        if (y - drag.start_y).abs() > 4.0 {
            drag.engaged = true;
        }
        if drag.engaged {
            let delta = ((y - drag.start_y) / crate::theme::size::ROW).round() as i32;
            let to = (drag.from as i32 + delta).clamp(0, self.queue.len().saturating_sub(1) as i32)
                as usize;
            if to != drag.to {
                drag.to = to;
                cx.notify();
            }
        }
    }

    pub(super) fn release_queue_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.queue_drag.take() else {
            return;
        };
        if !drag.engaged || drag.from == drag.to {
            cx.notify();
            return;
        }
        self.row_click_suppress_until = Some(Instant::now() + Duration::from_millis(300));
        let mut queue = self.queue.as_ref().clone();
        if drag.from < queue.len() {
            let track = queue.remove(drag.from);
            let to = drag.to.min(queue.len());
            queue.insert(to, track);
            self.queue = Arc::new(queue);
            self.shuffle_plan = None;
            self.queue_pos = self.queue_pos.map(|pos| {
                if pos == drag.from {
                    to
                } else if drag.from < pos && to >= pos {
                    pos - 1
                } else if drag.from > pos && to <= pos {
                    pos + 1
                } else {
                    pos
                }
            });
            self.show_portrait_toast("已调整播放顺序", cx);
        }
        cx.notify();
    }

    // ---- 封面 ⇄ 歌词 ----

    pub(super) fn begin_phone_edge_swipe(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let (forward, back) = match self.phone_page {
            PhonePage::Player => (true, false),
            PhonePage::Browse => return,
        };
        self.phone_edge_swipe = Some(EdgeSwipe::begin(x, y, Instant::now(), forward, back));
        cx.notify();
    }

    pub(super) fn update_phone_edge_swipe(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let now = Instant::now();
        if let Some(swipe) = &mut self.phone_edge_swipe
            && swipe.update(x, y, now)
        {
            self.ensure_ui_anim_ticker(cx);
            cx.notify();
        }
    }

    pub(super) fn release_phone_edge_swipe(&mut self, cx: &mut Context<Self>) {
        let width = self.viewport_width.max(1.0);
        let now = Instant::now();
        if let Some(swipe) = &mut self.phone_edge_swipe {
            if swipe.engaged() {
                self.phone_swipe_suppress_click = Some(now);
            }
            if swipe.release(width, now, current_tuning(cx)) {
                self.ensure_ui_anim_ticker(cx);
                cx.notify();
            } else if !swipe.engaged() {
                self.phone_edge_swipe = None;
            }
        }
    }

    pub(super) fn phone_swipe_click_suppressed(&self) -> bool {
        self.phone_swipe_suppress_click
            .is_some_and(|at| at.elapsed() < Duration::from_millis(260))
    }

    // ---- 曲目菜单 / 多选 ----

    /// 当前可见列表的快照（与 `play_from_list` 同源）。
    pub(super) fn snapshot_list(&self, list: QueueList) -> Arc<Vec<Track>> {
        match list {
            QueueList::Search => match &self.source_route {
                Some(route) => Arc::new(
                    self.search_tracks
                        .iter()
                        .filter(|t| &t.id.source == route)
                        .cloned()
                        .collect(),
                ),
                None => self.search_tracks.clone(),
            },
            QueueList::Library => self.library.clone(),
            QueueList::Queue => self.queue.clone(),
            QueueList::Collection => self
                .collection
                .as_ref()
                .map(|c| c.tracks.clone())
                .unwrap_or_else(|| Arc::new(Vec::new())),
            QueueList::Cached => self.cached_tracks(),
        }
    }

    pub(super) fn open_track_menu(
        &mut self,
        list: QueueList,
        index: usize,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        let tracks = self.snapshot_list(list);
        let Some(track) = tracks.get(index).cloned() else {
            return;
        };
        let is_current = self
            .queue_pos
            .and_then(|pos| self.queue.get(pos))
            .is_some_and(|current| current.id == track.id);
        let in_queue = self.queue.iter().any(|item| item.id == track.id);
        // 「⋮」是在 mouse-down 上打开的，随后的 mouse-up 可能被行当成
        // click；短暂吞掉，避免打开菜单的同时把歌切了。
        self.row_click_suppress_until = Some(Instant::now() + Duration::from_millis(260));
        self.dock_menu = None;
        self.track_menu = Some(TrackMenuState {
            list,
            index,
            has_album: track.album.as_ref().and_then(|a| a.id.as_ref()).is_some(),
            has_artist: track.artists.iter().any(|a| a.id.is_some()),
            is_current,
            in_queue,
            track,
            x,
            y,
        });
        cx.notify();
    }

    pub(super) fn close_track_menu(&mut self, cx: &mut Context<Self>) {
        if self.track_menu.take().is_some() {
            cx.notify();
        }
    }

    fn prefetch_dock_queue_covers(&mut self, cx: &mut Context<Self>) {
        let indices = self.upcoming_queue_indices(3);
        if indices.is_empty() {
            return;
        }
        let tracks = self.queue.clone();
        self.request_track_covers(&indices, tracks.as_slice(), cx);
    }

    pub(super) fn toggle_dock_menu(&mut self, menu: DockMenu, cx: &mut Context<Self>) {
        if self.dock_menu == Some(menu) {
            self.dock_menu = None;
            cx.notify();
            return;
        }
        self.track_menu = None;
        self.dock_menu = Some(menu);
        if menu == DockMenu::Queue {
            self.sync_shuffle_plan();
            self.prefetch_dock_queue_covers(cx);
        }
        cx.notify();
    }

    pub(super) fn close_dock_menu(&mut self, cx: &mut Context<Self>) {
        if self.dock_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn open_queue_list(&mut self, cx: &mut Context<Self>) {
        self.dock_menu = None;
        self.track_menu = None;
        self.source_route = None;
        self.view_tab = ViewTab::Library;
        self.library_filter = LibraryFilter::Queue;
        cx.notify();
    }

    /// 下一首播放：插在当前曲目之后（没有当前曲目则排到队首）。
    pub(super) fn queue_play_next(&mut self, track: Track, cx: &mut Context<Self>) {
        let mut queue = self.queue.as_ref().clone();
        let insert_at = self
            .queue_pos
            .map(|pos| (pos + 1).min(queue.len()))
            .unwrap_or(0);
        queue.insert(insert_at, track);
        if self.queue_pos.is_none() {
            // 未在播放时仅入队，不抢占播放。
            self.queue_pos = None;
        }
        self.queue = Arc::new(queue);
        self.shuffle_plan = None;
        self.show_portrait_toast("已设为下一首播放", cx);
        cx.notify();
    }

    /// 追加到播放队列末尾。
    pub(super) fn queue_append(&mut self, track: Track, cx: &mut Context<Self>) {
        let mut queue = self.queue.as_ref().clone();
        queue.push(track);
        self.queue = Arc::new(queue);
        self.shuffle_plan = None;
        self.show_portrait_toast("已添加到播放队列", cx);
        cx.notify();
    }

    /// 按曲目 id 从队列移除（同曲重复只移除一项）。
    pub(super) fn remove_track_from_queue(
        &mut self,
        id: &chordal_core::model::TrackId,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.queue.iter().position(|t| &t.id == id) else {
            return;
        };
        self.remove_queue_at(index, cx);
    }

    pub(super) fn enter_selection(
        &mut self,
        list: QueueList,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let tracks = self.snapshot_list(list);
        if index >= tracks.len() {
            return;
        }
        let mut selected = vec![false; tracks.len()];
        selected[index] = true;
        self.selection = Some(SelectionState {
            list,
            tracks,
            selected,
        });
        self.track_menu = None;
        cx.notify();
    }

    pub(super) fn exit_selection(&mut self, cx: &mut Context<Self>) {
        if self.selection.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn toggle_selection(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(selection) = &mut self.selection {
            selection.toggle(index);
            cx.notify();
        }
    }

    pub(super) fn select_all_visible(&mut self, cx: &mut Context<Self>) {
        if let Some(selection) = &mut self.selection {
            selection.select_all();
            cx.notify();
        }
    }

    /// 多选批量动作。`action` 决定把选中项播放 / 下一首 / 入队 / 移除。
    pub(super) fn apply_selection(&mut self, action: SelectionAction, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.take() else {
            return;
        };
        let tracks = selection.selected_tracks();
        if tracks.is_empty() {
            cx.notify();
            return;
        }
        match action {
            SelectionAction::Play => {
                self.set_queue(Arc::new(tracks), None);
                self.queue_pos = Some(0);
                self.status_message = None;
                self.resolve_and_play(cx);
                self.open_phone_sheet(cx);
            }
            SelectionAction::PlayNext => {
                let mut queue = self.queue.as_ref().clone();
                let at = self
                    .queue_pos
                    .map(|pos| (pos + 1).min(queue.len()))
                    .unwrap_or(0);
                for (offset, track) in tracks.into_iter().enumerate() {
                    queue.insert(at + offset, track);
                }
                self.queue = Arc::new(queue);
                self.shuffle_plan = None;
                self.show_portrait_toast("已设为下一首播放", cx);
            }
            SelectionAction::Append => {
                let mut queue = self.queue.as_ref().clone();
                queue.extend(tracks);
                self.queue = Arc::new(queue);
                self.shuffle_plan = None;
                self.show_portrait_toast("已添加到播放队列", cx);
            }
            SelectionAction::Remove => {
                let ids = tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
                let mut queue = self.queue.as_ref().clone();
                let current_id = self
                    .queue_pos
                    .and_then(|pos| queue.get(pos))
                    .map(|t| t.id.clone());
                queue.retain(|t| !ids.contains(&t.id));
                self.queue = Arc::new(queue);
                self.shuffle_plan = None;
                self.queue_pos =
                    current_id.and_then(|id| self.queue.iter().position(|t| t.id == id));
                self.show_portrait_toast("已从队列移除", cx);
            }
        }
        cx.notify();
    }

    pub(super) fn open_album_for_track(&mut self, track: &Track, cx: &mut Context<Self>) {
        let Some(album) = track.album.clone() else {
            return;
        };
        let Some(id) = album.id else {
            return;
        };
        self.open_collection(
            CollectionId::new(track.id.source.clone(), CollectionKind::Album, id),
            album.name,
            cx,
        );
    }

    pub(super) fn open_artist_for_track(&mut self, track: &Track, cx: &mut Context<Self>) {
        let Some(artist) = track.artists.iter().find(|a| a.id.is_some()).cloned() else {
            return;
        };
        let Some(id) = artist.id else {
            return;
        };
        self.open_collection(
            CollectionId::new(track.id.source.clone(), CollectionKind::Artist, id),
            artist.name,
            cx,
        );
    }

    /// 跨断点时收敛一次跨模块状态。
    ///
    /// 需要处理的只有「哪些视图属于当前布局」：手机壳没有 Dock/侧栏，
    /// 离开手机壳时抽屉与手机背景必须交还给桌面/沉浸层，否则会留下
    /// 一个无入口可关的浮层或一块黑色 Mesh 背景。
    pub(super) fn handle_viewport_class_change(
        &mut self,
        next: ViewportClass,
        cx: &mut Context<Self>,
    ) {
        let previous = self.viewport_class;
        if previous == next {
            return;
        }
        self.viewport_class = next;
        match (previous, next) {
            (_, ViewportClass::Phone) => {
                self.hide_drawer_now();
                self.dock_menu = None;
                self.track_menu = None;
                // 首次收窄：保留搜索/集合/队列的浏览上下文；普通曲库
                // 且有曲目时直接落在播放页（参考手机播放器）。
                self.phone_page = phone_default_page(
                    self.view_tab,
                    self.library_filter,
                    self.current_track.is_some(),
                );
                // 不重置 `force_portrait`：它是用户主动进入竖屏播放页的
                // 选择，跨断点后仍应保留，交给沉浸层自己判断布局。
            }
            (ViewportClass::Phone, _) => {
                self.hide_drawer_now();
                // 移动端变宽只是换成平板排布，不强制跳到播放页。
                if !crate::MOBILE_SHELL {
                    self.phone_page = PhonePage::Player;
                }
            }
            _ => {}
        }
        if !self.immersive {
            self.sync_phone_backdrop(cx);
        }
        cx.notify();
    }

    /// 歌词呈现的唯一入口：沉浸、手机播放页和主面板各自使用一套样式。
    /// 主题切换、尺寸变化、进入/退出沉浸都只调用这里，避免样式所有权漂移。
    pub(super) fn apply_lyric_presentation(&mut self, cx: &mut Context<Self>) {
        if self.immersive {
            let white = gpui::white();
            let style = immersive_lyric_style(
                Theme::get(cx),
                self.viewport_width,
                self.viewport_height,
                self.lyric_sweep_fade_em,
            );
            self.lyric_view.update(cx, |view, _| {
                view.set_background_kind(BackgroundRendererKind::MeshGradient);
                view.set_background_visible(!self.no_bg);
                view.set_background_color(gpui::rgb(0x111111).into());
                view.set_background_fps(30);
                view.set_background_flow_speed(2.0);
                view.set_colors(LyricRenderColors {
                    text: white,
                    translation: white,
                    overlay: gpui::Hsla {
                        h: 0.0,
                        s: 0.0,
                        l: 0.0,
                        a: 0.0,
                    },
                    interlude_dot: white,
                    fallback_background: gpui::black(),
                    glow: white,
                });
                view.set_text_style(style);
            });
            return;
        }

        if self.phone_backdrop != PhoneBackdrop::Off
            || (self.phone_shell_active() && self.current_track.is_some())
        {
            self.phone_backdrop = PhoneBackdrop::Off;
            self.sync_phone_backdrop(cx);
            return;
        }

        let theme = Theme::get(cx).clone();
        self.lyric_view.update(cx, |view, _| {
            view.set_text_visible(true);
            view.set_click_seek_enabled(true);
            view.set_layout_when_hidden(false);
            view.set_background_visible(true);
            view.set_background_bounds(None);
            view.set_background_kind(if theme.is_dark() {
                BackgroundRendererKind::MeshGradient
            } else {
                BackgroundRendererKind::Css
            });
            view.set_background_color(theme.bg);
            view.set_colors(LyricRenderColors {
                text: theme.text,
                translation: theme.text_dim,
                overlay: theme.overlay,
                interlude_dot: theme.text,
                fallback_background: theme.bg,
                glow: theme.playing,
            });
            view.set_text_style(compact_lyric_style(&theme, self.lyric_sweep_fade_em));
            view.set_bottom_mask(-1.0);
        });
    }

    /// 手机壳与沉浸层共用 `lyric_view`。这里把「播放页背景 / 不占用」
    /// 收敛成一次显式迁移，避免每帧重置或两个页面同时渲染。
    pub(super) fn sync_phone_backdrop(&mut self, cx: &mut Context<Self>) {
        let mode = if self.phone_shell_active() && self.current_track.is_some() {
            match self.phone_page {
                PhonePage::Player if self.tablet_split_player() => PhoneBackdrop::Split,
                PhonePage::Player => PhoneBackdrop::Player,
                PhonePage::Browse => PhoneBackdrop::Off,
            }
        } else {
            PhoneBackdrop::Off
        };
        if mode == self.phone_backdrop {
            return;
        }
        self.phone_backdrop = mode;
        if mode == PhoneBackdrop::Split {
            // 分栏：歌词文字显示在右侧面板，背景由页面渐变承担，
            // 避免左右两半的底色不一致。
            let (width, height) = (self.viewport_width, self.viewport_height);
            let sweep = self.lyric_sweep_fade_em;
            let no_blur = self.no_blur;
            let style = immersive_lyric_style(Theme::get(cx), width, height, sweep);
            let white = gpui::white();
            self.lyric_view.update(cx, |view, _| {
                view.set_text_visible(true);
                view.set_click_seek_enabled(true);
                view.set_player_config(LyricPlayerConfig {
                    align_anchor: AlignAnchor::Center,
                    align_position: 0.5,
                    enable_blur: !no_blur,
                    ..LyricPlayerConfig::default()
                });
                view.set_background_visible(false);
                view.set_background_bounds(None);
                view.set_background_color(gpui::rgb(0x14141B).into());
                view.set_colors(LyricRenderColors {
                    text: white,
                    translation: white.opacity(0.62),
                    overlay: gpui::Hsla {
                        h: 0.0,
                        s: 0.0,
                        l: 0.0,
                        a: 0.0,
                    },
                    interlude_dot: white,
                    fallback_background: gpui::rgb(0x14141B).into(),
                    glow: white,
                });
                view.set_text_style(style);
            });
            return;
        }
        if mode != PhoneBackdrop::Off {
            let (width, height) = (self.viewport_width, self.viewport_height);
            let scale = self.background_render_scale();
            let no_bg = self.no_bg;
            let no_blur = self.no_blur;
            let sweep = self.lyric_sweep_fade_em;
            let style = immersive_lyric_style(Theme::get(cx), width, height, sweep);
            let white = gpui::white();
            self.lyric_view.update(cx, |view, _| {
                view.set_text_visible(false);
                view.set_click_seek_enabled(false);
                view.set_player_config(LyricPlayerConfig {
                    align_anchor: AlignAnchor::Top,
                    align_position: 0.1,
                    enable_blur: !no_blur,
                    ..LyricPlayerConfig::default()
                });
                view.set_background_kind(BackgroundRendererKind::MeshGradient);
                view.set_background_visible(!no_bg);
                view.set_background_bounds(None);
                view.set_background_render_scale(scale);
                view.set_background_color(gpui::rgb(0x111111).into());
                view.set_background_fps(30);
                view.set_background_flow_speed(2.0);
                view.set_colors(LyricRenderColors {
                    text: white,
                    translation: white,
                    overlay: gpui::Hsla {
                        h: 0.0,
                        s: 0.0,
                        l: 0.0,
                        a: 0.0,
                    },
                    interlude_dot: white,
                    // 没有封面时 Mesh 会退化成纯黑；给手机壳一个
                    // 偏蓝的近黑底，至少和参考图的“暗色玻璃”一致。
                    fallback_background: gpui::rgb(0x171820).into(),
                    glow: white,
                });
                view.set_text_style(style);
            });
        } else if !self.immersive {
            let theme = Theme::get(cx).clone();
            self.lyric_view.update(cx, |view, _| {
                view.set_text_visible(true);
                view.set_click_seek_enabled(true);
                view.set_background_visible(true);
                view.set_background_bounds(None);
                view.set_background_kind(if theme.is_dark() {
                    BackgroundRendererKind::MeshGradient
                } else {
                    BackgroundRendererKind::Css
                });
                view.set_colors(LyricRenderColors {
                    text: theme.text,
                    translation: theme.text_dim,
                    overlay: theme.overlay,
                    interlude_dot: theme.text,
                    fallback_background: theme.bg,
                    glow: theme.playing,
                });
                view.set_text_style(compact_lyric_style(&theme, self.lyric_sweep_fade_em));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_source_mode_matches_the_visible_shell() {
        assert_eq!(
            source_mode_for_phone(false, PhonePage::Browse, true),
            StageMode::Dock
        );
        assert_eq!(
            source_mode_for_phone(true, PhonePage::Player, true),
            StageMode::PhonePlayer
        );
        assert_eq!(
            source_mode_for_phone(true, PhonePage::Browse, true),
            StageMode::MiniPlayer
        );
    }

    #[test]
    fn first_immersive_enter_starts_at_dock_not_fullscreen() {
        let now = Instant::now();
        let (from, velocity) = dock_enter_start(None, 1.0);
        assert_eq!(from, 1.0);
        assert_eq!(velocity, 0.0);
        let spring = MotionTuning::default().spring(
            Duration::from_millis(320),
            from,
            0.0,
            velocity,
            now,
            PROGRESS_TOL.0,
            PROGRESS_TOL.1,
        );
        assert_eq!(spring.value(now), 1.0);
        assert!(spring.active(now));
        let mid = spring.value(now + Duration::from_millis(120));
        assert!(mid > 0.0 && mid < 1.0, "mid={mid}");
        assert_eq!(spring.value(now + Duration::from_secs(2)), 0.0);
    }

    #[test]
    fn interrupted_enter_inherits_current_position_and_velocity() {
        assert_eq!(dock_enter_start(Some((0.37, -420.0)), 1.0), (0.37, -420.0));
    }
}
