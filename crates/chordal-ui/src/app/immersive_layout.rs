//! 沉浸播放器的布局与视图路由派生。
//!
//! `StageView` 只表达用户意图；横竖屏、安全区、歌词可用性和是否强制竖屏
//! 统一在这里推导成实际布局。渲染、测量和动画不再各自维护一套布尔状态。

use std::time::{Duration, Instant};

use super::*;
use crate::layout_morph::StageMode;
use crate::motion::{MotionSpring, MotionTuning, PROGRESS_TOL};
use crate::responsive::{MIN_WIDE_SPLIT_W, SafeArea};

#[derive(Clone, Copy, Debug)]
pub(super) struct LayoutContext {
    pub width: f32,
    pub height: f32,
    pub safe_area: SafeArea,
    pub force_portrait: bool,
    pub has_lyrics: bool,
}

impl LayoutContext {
    pub fn resolve(self, view: StageView) -> ImmersiveLayout {
        let wide = !self.force_portrait
            && self.width >= self.height
            && self.width >= MIN_WIDE_SPLIT_W
            && view != StageView::MainOnly
            && (view != StageView::Lyrics || self.has_lyrics);
        if wide {
            return ImmersiveLayout::WideSplit;
        }
        match view {
            StageView::MainOnly => ImmersiveLayout::CompactArt,
            StageView::Lyrics if self.has_lyrics => ImmersiveLayout::CompactLyrics,
            StageView::Queue => ImmersiveLayout::CompactQueue,
            StageView::Audio => ImmersiveLayout::CompactPanel,
            StageView::Lyrics => ImmersiveLayout::CompactArt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImmersiveLayout {
    WideSplit,
    CompactArt,
    CompactLyrics,
    CompactQueue,
    CompactPanel,
}

impl ImmersiveLayout {
    pub fn stage_mode(self) -> StageMode {
        match self {
            Self::WideSplit => StageMode::WideSplit,
            Self::CompactArt => StageMode::CompactArt,
            Self::CompactLyrics => StageMode::CompactLyrics,
            Self::CompactQueue => StageMode::CompactQueue,
            Self::CompactPanel => StageMode::CompactPanel,
        }
    }

    pub fn lyrics_visible(self) -> bool {
        matches!(self, Self::WideSplit | Self::CompactLyrics)
    }

    pub fn shares_stage(self) -> bool {
        let _ = self;
        true
    }

    pub fn is_compact(self) -> bool {
        !matches!(self, Self::WideSplit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ContentTransitionKind {
    /// 同列内容交叉淡化（宽屏右侧切换歌词 / 队列 / 音频详情）。
    Fade,
    /// 紧凑封面态 ↔ 面板态（队列 / 音频详情）的纵向滑入滑出。
    Vertical,
    /// 跨布局形态变化（宽屏 ↔ 紧凑、封面 ↔ 竖屏歌词、窗口跨断点变形）。
    LayoutMorph,
}

impl ContentTransitionKind {
    pub(super) fn between(from: ImmersiveLayout, to: ImmersiveLayout) -> Self {
        if matches!(
            (from, to),
            (
                ImmersiveLayout::CompactArt,
                ImmersiveLayout::CompactQueue | ImmersiveLayout::CompactPanel
            ) | (
                ImmersiveLayout::CompactQueue | ImmersiveLayout::CompactPanel,
                ImmersiveLayout::CompactArt
            )
        ) {
            Self::Vertical
        } else if from != to {
            Self::LayoutMorph
        } else {
            Self::Fade
        }
    }
}

/// 视图内容过渡。几何过渡由 `StageSpring` 或 Dock 进度负责，这里驱动
/// 右侧内容/整页内容的淡入淡出、位移与纵向换页，两者在同一测量就绪时刻开始。
#[derive(Debug, Clone, Copy)]
pub(super) struct StageViewTransition {
    pub from: StageView,
    pub to: StageView,
    pub kind: ContentTransitionKind,
    pub from_layout: ImmersiveLayout,
    pub to_layout: ImmersiveLayout,
    spring: MotionSpring,
    held: Option<(f32, f32)>,
    target: f32,
}

impl StageViewTransition {
    pub fn new(
        from: StageView,
        to: StageView,
        from_layout: ImmersiveLayout,
        to_layout: ImmersiveLayout,
        tuning: MotionTuning,
        now: Instant,
    ) -> Self {
        let kind = ContentTransitionKind::between(from_layout, to_layout);
        let duration_ms = match kind {
            ContentTransitionKind::Fade => 180.0,
            ContentTransitionKind::Vertical => 300.0,
            ContentTransitionKind::LayoutMorph => 300.0,
        };
        // 布局变形与内容切换采用临界阻尼，避免大面积面板在终点回弹晃动。
        Self {
            from,
            to,
            kind,
            from_layout,
            to_layout,
            spring: tuning.spring_critically_damped(
                Duration::from_secs_f32(duration_ms / 1000.0),
                0.0,
                1.0,
                0.0,
                now,
                PROGRESS_TOL.0,
                PROGRESS_TOL.1,
            ),
            held: Some((0.0, 0.0)),
            target: 1.0,
        }
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn spec(&self) -> crate::motion::MotionSpec {
        self.spring.spec()
    }

    pub fn begin(&mut self, now: Instant) {
        if let Some((value, velocity)) = self.held.take() {
            self.spring
                .retarget_from_with(value, self.target, velocity, now);
        }
    }

    pub fn retarget(&mut self, to: StageView, to_layout: ImmersiveLayout, now: Instant) {
        let sample = self.spring.sample(now);
        let (mut value, mut velocity) = self.held.unwrap_or((sample.value, sample.velocity));
        let previous_from = self.from;
        let previous_from_layout = self.from_layout;
        self.from = self.to;
        self.from_layout = self.to_layout;
        self.to = to;
        self.to_layout = to_layout;
        self.kind = ContentTransitionKind::between(self.from_layout, self.to_layout);
        self.target = 1.0;
        if to == previous_from && to_layout == previous_from_layout {
            // 原路折返：`from`/`to` 对调后进度镜像到 `1 - value`，
            // 并继续向 `1.0`（新目标）收敛，速度和画面都连续。
            value = 1.0 - value;
            velocity = -velocity;
        } else {
            value = 0.0;
            velocity = 0.0;
        }
        self.held = Some((value, velocity));
    }

    pub fn progress(&self, now: Instant) -> f32 {
        self.held
            .map(|(value, _)| value)
            .unwrap_or_else(|| self.spring.value(now))
            .clamp(0.0, 1.0)
    }

    pub fn done(&self, now: Instant) -> bool {
        self.held.is_none() && self.spring.done(now)
    }

    /// 返回 `(from_offset, from_opacity, to_offset, to_opacity)`。
    ///
    /// 双向曲线严格镜像（`exit(1-t) == enter(t)`），打断折返时不会跳变：
    /// - `Fade`：先快退旧内容、再稳入新内容，减少两页重影；
    /// - `Vertical`：底部面板随手势语义上下进出；
    /// - `LayoutMorph`：微幅位移（18px）配合平滑交叉淡化，衬托共享封面的连续飞行。
    pub fn frames(&self, now: Instant, _width: f32, height: f32) -> (f32, f32, f32, f32) {
        let t = self.progress(now);
        match self.kind {
            ContentTransitionKind::Fade => {
                let from_opacity = crate::motion::ramp(t, 0.65, 0.0);
                let to_opacity = crate::motion::ramp(t, 0.35, 1.0);
                (0.0, from_opacity, 0.0, to_opacity)
            }
            ContentTransitionKind::Vertical => {
                let (mut from_offset, mut to_offset) = (-height * t, height * (1.0 - t));
                if matches!(
                    self.from_layout,
                    ImmersiveLayout::CompactQueue | ImmersiveLayout::CompactPanel
                ) {
                    from_offset = -from_offset;
                    to_offset = -to_offset;
                }
                let from_opacity = crate::motion::ramp(t, 0.9, 0.0);
                let to_opacity = crate::motion::ramp(t, 0.1, 1.0);
                (from_offset, from_opacity, to_offset, to_opacity)
            }
            ContentTransitionKind::LayoutMorph => {
                let drift = 18.0_f32;
                let (mut from_offset, mut to_offset) = (-drift * t, drift * (1.0 - t));
                if self.from_layout == ImmersiveLayout::CompactLyrics
                    && self.to_layout == ImmersiveLayout::CompactArt
                {
                    from_offset = -from_offset;
                    to_offset = -to_offset;
                }
                let from_opacity = crate::motion::ramp(t, 0.6, 0.0);
                let to_opacity = crate::motion::ramp(t, 0.4, 1.0);
                (from_offset, from_opacity, to_offset, to_opacity)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(width: f32, height: f32, force: bool, lyrics: bool) -> LayoutContext {
        LayoutContext {
            width,
            height,
            safe_area: SafeArea::default(),
            force_portrait: force,
            has_lyrics: lyrics,
        }
    }

    #[test]
    fn stage_view_and_viewport_derive_one_layout() {
        assert_eq!(
            context(1200.0, 800.0, false, true).resolve(StageView::Lyrics),
            ImmersiveLayout::WideSplit
        );
        assert_eq!(
            context(1200.0, 800.0, false, true).resolve(StageView::Queue),
            ImmersiveLayout::WideSplit
        );
        assert_eq!(
            context(1200.0, 800.0, false, true).resolve(StageView::MainOnly),
            ImmersiveLayout::CompactArt
        );
        assert_eq!(
            context(800.0, 1000.0, false, true).resolve(StageView::Lyrics),
            ImmersiveLayout::CompactLyrics
        );
        assert_eq!(
            context(800.0, 1000.0, false, true).resolve(StageView::Queue),
            ImmersiveLayout::CompactQueue
        );
        assert_eq!(
            context(800.0, 1000.0, false, true).resolve(StageView::Audio),
            ImmersiveLayout::CompactPanel
        );
        assert_eq!(
            context(1200.0, 800.0, true, true).resolve(StageView::Lyrics),
            ImmersiveLayout::CompactLyrics
        );
        assert_eq!(
            context(1200.0, 800.0, false, false).resolve(StageView::Lyrics),
            ImmersiveLayout::CompactArt
        );
    }

    #[test]
    fn split_threshold_is_inclusive() {
        assert_eq!(
            context(MIN_WIDE_SPLIT_W, 600.0, false, true).resolve(StageView::Lyrics),
            ImmersiveLayout::WideSplit
        );
        assert_eq!(
            context(MIN_WIDE_SPLIT_W - 0.1, 600.0, false, true).resolve(StageView::Lyrics),
            ImmersiveLayout::CompactLyrics
        );
    }

    #[test]
    fn wide_side_views_share_one_geometry_and_fade_content() {
        let context = context(1200.0, 800.0, false, true);
        for view in [StageView::Lyrics, StageView::Queue, StageView::Audio] {
            assert_eq!(context.resolve(view), ImmersiveLayout::WideSplit);
            assert_eq!(context.resolve(view).stage_mode(), StageMode::WideSplit);
        }
        let tuning = MotionTuning::default();
        let now = Instant::now();
        let mut transition = StageViewTransition::new(
            StageView::Lyrics,
            StageView::Queue,
            ImmersiveLayout::WideSplit,
            ImmersiveLayout::WideSplit,
            tuning,
            now,
        );
        transition.begin(now);
        assert_eq!(transition.kind, ContentTransitionKind::Fade);
        assert_eq!(transition.frames(now, 1200.0, 800.0), (0.0, 1.0, 0.0, 0.0));
    }

    #[test]
    fn interrupted_content_transition_preserves_visible_frames() {
        let tuning = MotionTuning::default();
        let now = Instant::now();
        let mut transition = StageViewTransition::new(
            StageView::MainOnly,
            StageView::Queue,
            ImmersiveLayout::CompactArt,
            ImmersiveLayout::CompactQueue,
            tuning,
            now,
        );
        transition.begin(now);
        let mid = now + Duration::from_millis(120);
        let visible = transition.progress(mid);
        let before = transition.frames(mid, 800.0, 1000.0);
        transition.retarget(StageView::MainOnly, ImmersiveLayout::CompactArt, mid);
        assert!(transition.held());
        let after = transition.frames(mid, 800.0, 1000.0);
        for (before, after) in [
            (before.0, after.2),
            (before.1, after.3),
            (before.2, after.0),
            (before.3, after.1),
        ] {
            assert!((before - after).abs() < 0.001, "{before} != {after}");
        }
        assert!((transition.progress(mid) - (1.0 - visible)).abs() < 0.001);
        // 折返开始后必须收敛到 1.0（新目标 CompactArt），而不是倒退回 0.0。
        transition.begin(mid);
        let settled = mid + Duration::from_secs(2);
        assert!(transition.done(settled));
        assert!((transition.progress(settled) - 1.0).abs() < 0.001);
    }

    #[test]
    fn cross_layout_transitions_use_layout_morph_and_mirror_opacities() {
        assert_eq!(
            ContentTransitionKind::between(
                ImmersiveLayout::WideSplit,
                ImmersiveLayout::CompactArt
            ),
            ContentTransitionKind::LayoutMorph
        );
        assert_eq!(
            ContentTransitionKind::between(
                ImmersiveLayout::WideSplit,
                ImmersiveLayout::CompactLyrics
            ),
            ContentTransitionKind::LayoutMorph
        );
        assert_eq!(
            ContentTransitionKind::between(
                ImmersiveLayout::CompactArt,
                ImmersiveLayout::CompactLyrics
            ),
            ContentTransitionKind::LayoutMorph
        );
        assert_eq!(
            ContentTransitionKind::between(
                ImmersiveLayout::CompactArt,
                ImmersiveLayout::CompactPanel
            ),
            ContentTransitionKind::Vertical
        );

        let tuning = MotionTuning::default();
        let now = Instant::now();
        let mut transition = StageViewTransition::new(
            StageView::MainOnly,
            StageView::Lyrics,
            ImmersiveLayout::CompactArt,
            ImmersiveLayout::CompactLyrics,
            tuning,
            now,
        );
        transition.begin(now);
        let mid = now + Duration::from_millis(120);
        let before = transition.frames(mid, 420.0, 800.0);
        transition.retarget(StageView::MainOnly, ImmersiveLayout::CompactArt, mid);
        let after = transition.frames(mid, 420.0, 800.0);
        assert!((before.1 - after.3).abs() < 0.001);
        assert!((before.3 - after.1).abs() < 0.001);
    }
}
