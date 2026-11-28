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
        !matches!(self, Self::CompactPanel)
    }

    pub fn is_compact(self) -> bool {
        !matches!(self, Self::WideSplit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ContentTransitionKind {
    Fade,
    Vertical,
}

impl ContentTransitionKind {
    fn between(from: ImmersiveLayout, to: ImmersiveLayout) -> Self {
        if matches!(
            (from, to),
            (ImmersiveLayout::CompactArt, ImmersiveLayout::CompactQueue)
                | (ImmersiveLayout::CompactQueue, ImmersiveLayout::CompactArt)
        ) {
            Self::Vertical
        } else {
            Self::Fade
        }
    }
}

/// 视图内容过渡。几何过渡由 `StageSpring` 或 Dock 进度负责，这里只驱动
/// 右侧内容/整页内容的淡入淡出与纵向换页，两者在同一测量就绪时刻开始。
#[derive(Debug, Clone, Copy)]
pub(super) struct StageViewTransition {
    pub from: StageView,
    pub to: StageView,
    pub kind: ContentTransitionKind,
    from_layout: ImmersiveLayout,
    to_layout: ImmersiveLayout,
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
            ContentTransitionKind::Fade => 160.0,
            ContentTransitionKind::Vertical => 320.0,
        };
        Self {
            from,
            to,
            kind,
            from_layout,
            to_layout,
            spring: tuning.spring(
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
        self.from = self.to;
        self.from_layout = self.to_layout;
        self.to = to;
        self.to_layout = to_layout;
        self.kind = ContentTransitionKind::between(self.from_layout, self.to_layout);
        self.target = if to == previous_from { 0.0 } else { 1.0 };
        if self.target == 0.0 {
            value = 1.0 - value;
            velocity = -velocity;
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
    pub fn frames(&self, now: Instant, _width: f32, height: f32) -> (f32, f32, f32, f32) {
        let t = self.progress(now);
        match self.kind {
            ContentTransitionKind::Fade => (0.0, 1.0 - t, 0.0, t),
            ContentTransitionKind::Vertical => {
                let (mut from_offset, mut to_offset) = (-height * t, height * (1.0 - t));
                if self.from == StageView::Queue {
                    from_offset = -from_offset;
                    to_offset = -to_offset;
                }
                (from_offset, 1.0, to_offset, 1.0)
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
    }
}
