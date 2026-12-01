//! `ChordialApp` 的 render_stage 行为。
//!
//! 从 app.rs 拆分而来；仅做代码搬移，行为不变。

use super::*;
use crate::stage_chrome::{StageChromeAnchor, StageChromeGroup, StageChromeVisual};

fn wide_lyric_text_opacity(
    view: StageView,
    transition: Option<&immersive_layout::StageViewTransition>,
    from_opacity: f32,
    to_opacity: f32,
) -> f32 {
    if let Some(transition) = transition {
        let from_lyrics = match transition.from_layout {
            immersive_layout::ImmersiveLayout::CompactLyrics => true,
            immersive_layout::ImmersiveLayout::WideSplit => {
                matches!(transition.from, StageView::Lyrics | StageView::MainOnly)
            }
            _ => false,
        };
        let to_lyrics = transition.to_layout == immersive_layout::ImmersiveLayout::WideSplit
            && matches!(transition.to, StageView::Lyrics | StageView::MainOnly);
        match (from_lyrics, to_lyrics) {
            (true, false) => from_opacity,
            (false, true) => to_opacity,
            (true, true) => 1.0,
            (false, false) => 0.0,
        }
    } else if matches!(view, StageView::Lyrics | StageView::MainOnly) {
        1.0
    } else {
        0.0
    }
}

pub(super) fn compact_lyric_text_opacity(
    layout: immersive_layout::ImmersiveLayout,
    transition: Option<&immersive_layout::StageViewTransition>,
    from_opacity: f32,
    to_opacity: f32,
) -> f32 {
    if let Some(transition) = transition {
        let from_lyrics = transition.from_layout
            == immersive_layout::ImmersiveLayout::CompactLyrics
            || (transition.from_layout == immersive_layout::ImmersiveLayout::WideSplit
                && transition.from == StageView::Lyrics);
        let to_lyrics = transition.to_layout == immersive_layout::ImmersiveLayout::CompactLyrics;
        match (from_lyrics, to_lyrics) {
            (true, false) => from_opacity,
            (false, true) => to_opacity,
            (true, true) => 1.0,
            (false, false) => 0.0,
        }
    } else if layout == immersive_layout::ImmersiveLayout::CompactLyrics {
        1.0
    } else {
        0.0
    }
}

/// 静态控件几何：进度、传输、音量保持完整布局里的设计位置。
/// 闲置收起只改变显隐滤镜与整体平移，不重新分配行间距。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct StageControlsLayout {
    info_bottom: f32,
    progress: StageRect,
    transport: StageRect,
    volume: StageRect,
    bottom_row: StageRect,
    group: StageRect,
}

impl StageControlsLayout {
    #[cfg(test)]
    fn contains(&self, rect: StageRect) -> bool {
        let group = self.group;
        rect.x >= group.x
            && rect.y >= group.y
            && rect.x + rect.w <= group.x + group.w
            && rect.y + rect.h <= group.y + group.h
    }

    /// 闲置居中：整组只做垂直刚体平移，行与行之间的间距保持不变。
    fn translated_y(self, dy: f32) -> Self {
        Self {
            info_bottom: self.info_bottom + dy,
            progress: self.progress.translated(0.0, dy),
            transport: self.transport.translated(0.0, dy),
            volume: self.volume.translated(0.0, dy),
            bottom_row: self.bottom_row.translated(0.0, dy),
            group: self.group.translated(0.0, dy),
        }
    }
}

/// 由固定行高与剩余空间计算控件位置；滤镜与闲置居中只作用于渲染偏移。
///
/// `volume_h` 为 0 表示矮窗里音量行被收起：此时 `gap_count` 也少一道，
/// 空出的高度按剩余行重新均分，而不是在传输行下方留一条空洞。
#[allow(clippy::too_many_arguments)]
pub(super) fn stage_controls_layout(
    controls_top: f32,
    controls_h: f32,
    leading_h: f32,
    gap_count: u32,
    column_x: f32,
    column_w: f32,
    button: f32,
    volume_h: f32,
    bottom_rect: StageRect,
) -> StageControlsLayout {
    let gap = if gap_count == 0 {
        0.0
    } else {
        ((controls_h - leading_h - STAGE_PROGRESS_H - button - volume_h) / gap_count as f32)
            .max(0.0)
    };
    let progress = StageRect {
        x: column_x,
        y: controls_top + leading_h + gap,
        w: column_w,
        h: STAGE_PROGRESS_H,
    };
    let transport = StageRect {
        x: column_x,
        y: progress.y + progress.h + gap,
        w: column_w,
        h: button,
    };
    let volume = StageRect {
        x: column_x,
        y: transport.y + transport.h + gap,
        w: column_w,
        h: volume_h,
    };
    let group_x = column_x.min(bottom_rect.x);
    let group_right = (column_x + column_w).max(bottom_rect.x + bottom_rect.w);
    StageControlsLayout {
        info_bottom: controls_top + leading_h,
        progress,
        transport,
        volume,
        bottom_row: bottom_rect,
        group: StageRect {
            x: group_x,
            y: progress.y,
            w: group_right - group_x,
            h: bottom_rect.y + bottom_rect.h - progress.y,
        },
    }
}

/// 竖屏封面态（无歌词 / 无侧栏）的底部控件几何。
///
/// `render_compact_art` 据此绘制控件，`render_immersive_compact` 据此计算
/// 顶部把手与整组闲置居中的位移；两处必须共用同一份公式，否则把手会与
/// 进度条脱节。
fn compact_art_controls_layout_in(
    width: f32,
    height: f32,
    left: f32,
    cover: f32,
    safe: crate::responsive::SafeArea,
) -> StageControlsLayout {
    let content_w = (width - safe.left - safe.right).max(1.0);
    let content_h = (height - safe.top - safe.bottom).max(1.0);
    let bottom_rect = crate::layout_morph::stage_bottom_rect_in(width, height, false, 0.0, safe);
    // 极矮窄窗封面可能被压缩到 260px 以下；控件列保底 260px（不超过内容区）避免按钮与底栏挤成一团。
    let controls_w = cover.max(260.0_f32.min((content_w - 24.0).max(cover)));
    let controls_x = (left + (cover - controls_w) * 0.5).clamp(
        safe.left + 12.0,
        (width - safe.right - controls_w).max(safe.left),
    );
    let art_bottom = StageRect {
        x: controls_x,
        y: bottom_rect.y,
        w: controls_w,
        h: bottom_rect.h,
    };
    let controls_top = safe.top + COMPACT_TOP + cover + COMPACT_COVER_GAP;
    let controls_h = (art_bottom.y - controls_top).max(0.0);
    let volume_h = if stage_volume_visible(content_h) {
        STAGE_VOLUME_H
    } else {
        0.0
    };
    let gap_count = if volume_h > 0.0 { 4 } else { 3 };
    stage_controls_layout(
        controls_top,
        controls_h,
        amll_info_height(content_w, content_h),
        gap_count,
        controls_x,
        controls_w,
        stage_button_size(controls_w),
        volume_h,
        art_bottom,
    )
}

/// 竖屏顶部小白条收起态的顶边。闲置居中时把手与播放列一起下移。
const COMPACT_PILL_TOP: f32 = 20.0;

fn stage_chrome_bottom_group(
    rect: StageRect,
    visual: StageChromeVisual,
    child: AnyElement,
) -> AnyElement {
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.w))
        .h(px(rect.h))
        .child(
            StageChromeGroup::new(
                div().size_full().child(child),
                visual,
                StageChromeAnchor::BottomCenter,
            )
            .into_any_element(),
        )
        .into_any_element()
}

/// 竖屏「显示歌词」的 AMLL `VerticalLayout` 等价几何。
///
/// 顶栏、歌词正文与底部控件共用同一条内容列：歌词正文两侧各有 1em
/// padding（字号即 padding），顶栏与控件也按同一字号内缩，因此三者的
/// 左右边界严格重合，不会再出现「封面贴左、控件居中」的双对齐线。
/// 底部依次是信息、进度、传输、音量、底栏；四道间距均分剩余空间，
/// 并保留最小 lyric 带，不让控件贴成一团。所有尺寸只依赖窗口大小，
/// 闲置时传输/音量/底栏只走滤镜淡出；歌词带夹在顶栏与控件之间，
/// 不参与封面态的整组居中平移，避免顶栏压进歌词。
struct VerticalLyricsGeometry {
    content_w: f32,
    left: f32,
    cover_side: f32,
    header_left: f32,
    header_top: f32,
    header_w: f32,
    info_w: f32,
    info_font: f32,
    label_font: f32,
    btn: f32,
    volume_h: f32,
    gap_count: u32,
    controls_h: f32,
    controls_top: f32,
    lyric_top: f32,
    lyric_bottom: f32,
}

fn vertical_lyrics_geometry(width: f32, height: f32) -> VerticalLyricsGeometry {
    let em = 16.0_f32;
    let (left, header_top, content_w, cover_side, info_w) =
        crate::layout_morph::compact_lyrics_header_rect(width, height);
    let header_left = left;
    let header_w = content_w;
    let info_font = (height * 0.02).clamp(14.0, 20.0);
    let label_font = (height * 0.012).max(12.8);
    // 竖屏控件列在强制竖屏的横向窗口里可以很宽；传输键不必跟着整列
    // 放大到 88px，否则短窗里传输行会把歌词带和底栏间距一起吃掉。
    let btn = (content_w * 0.18).clamp(34.0, 64.0);
    let header_bottom = header_top + cover_side;
    let bottom_y =
        height - crate::layout_morph::COMPACT_BOTTOM - crate::layout_morph::COMPACT_DOCK_H;
    // 矮窗收起音量行，少一行 + 一道间距；剩余行之间仍等宽均分。
    let volume_h = if stage_volume_visible(height) {
        STAGE_VOLUME_H
    } else {
        0.0
    };
    let gap_count = if volume_h > 0.0 { 4 } else { 3 };
    let gaps = gap_count as f32;
    // 信息 / 进度 / 传输 / 音量 / 底栏之间等宽 gap。剩余空间按 30%
    // 分给间距、70% 留给歌词；同时给 lyric 带一个下限，短窗里 gap 会
    // 自动收缩，而不是把控件压到 0 间距。
    let rows = STAGE_PROGRESS_H + btn + volume_h;
    let free = (bottom_y - header_bottom - rows - em).max(0.0);
    let min_band = (height * 0.16).max(64.0);
    let max_gap = ((bottom_y - header_bottom - rows - em - min_band) / gaps).max(2.0);
    let gap = ((free * 0.30) / gaps)
        .clamp(6.0, 24.0)
        .min(max_gap)
        .min((free / gaps).max(2.0));
    let controls_top = (bottom_y - rows - gap * gaps).max(header_bottom + 8.0);
    let controls_h = (bottom_y - controls_top).max(0.0);
    let lyric_top = header_bottom + 8.0;
    let lyric_bottom = (controls_top - 8.0).max(lyric_top + 1.0);
    VerticalLyricsGeometry {
        content_w,
        left,
        cover_side,
        header_left,
        header_top,
        header_w,
        info_w,
        info_font,
        label_font,
        btn,
        volume_h,
        gap_count,
        controls_h,
        controls_top,
        lyric_top,
        lyric_bottom,
    }
}

fn vertical_lyrics_geometry_in(
    width: f32,
    height: f32,
    safe: crate::responsive::SafeArea,
) -> VerticalLyricsGeometry {
    let content_w = (width - safe.left - safe.right).max(1.0);
    let content_h = (height - safe.top - safe.bottom).max(1.0);
    let mut geometry = vertical_lyrics_geometry(content_w, content_h);
    geometry.left += safe.left;
    geometry.header_left += safe.left;
    geometry.header_top += safe.top;
    geometry.controls_top += safe.top;
    geometry.lyric_top += safe.top;
    geometry.lyric_bottom += safe.top;
    geometry
}

pub(super) fn compact_lyric_bottom_mask_in(
    width: f32,
    height: f32,
    safe: crate::responsive::SafeArea,
) -> f32 {
    let g = vertical_lyrics_geometry_in(width, height, safe);
    ((height - g.controls_top + 8.0) / height.max(1.0)).clamp(0.0, 1.0)
}

fn vertical_lyrics_controls_layout_in(
    width: f32,
    height: f32,
    viewport_width: f32,
    viewport_height: f32,
    safe: crate::responsive::SafeArea,
) -> (VerticalLyricsGeometry, StageControlsLayout) {
    let g = vertical_lyrics_geometry_in(width, height, safe);
    let base_bottom = crate::layout_morph::stage_bottom_rect_in(
        width,
        height,
        false,
        stable_lyric_pad(viewport_width, viewport_height),
        safe,
    );
    let bottom_rect = StageRect {
        x: g.left,
        y: base_bottom.y,
        w: g.content_w,
        h: base_bottom.h,
    };
    let layout = stage_controls_layout(
        g.controls_top,
        g.controls_h,
        0.0,
        g.gap_count,
        g.left,
        g.content_w,
        g.btn,
        g.volume_h,
        bottom_rect,
    );
    (g, layout)
}

impl ChordialApp {
    /// 沉浸层统一的曲名文案。共享元素与页面占位共用同一份文本，
    /// 保证补间结束交还静态布局时不会发生文字替换。
    pub(super) fn current_title_text(&self) -> String {
        self.current_track
            .as_ref()
            .map(|t| t.title.clone())
            .or_else(|| self.player_status.title.clone())
            .unwrap_or_else(|| "未在播放".into())
    }

    /// 沉浸层统一的艺人文案（AMLL 语义：`A, B & C`，无艺人时回退专辑）。
    pub(super) fn current_artist_text(&self) -> String {
        if matches!(self.player_status.state, PlayerState::Failed(_)) {
            return "播放失败 · 点击播放键重试".into();
        }
        if self.player_status.state == PlayerState::Loading {
            return "正在加载…".into();
        }
        match self.current_track.as_ref() {
            Some(track) => {
                let names: Vec<&str> = track
                    .artists
                    .iter()
                    .map(|a| a.name.as_str())
                    .filter(|n| !n.is_empty())
                    .collect();
                match names.len() {
                    0 => track
                        .album
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "未知艺人".into()),
                    1 => names[0].to_string(),
                    n => format!("{} & {}", names[..n - 1].join(", "), names[n - 1]),
                }
            }
            None => "选择一首歌开始".into(),
        }
    }

    /// 只有曲目信息与右侧圆钮（封面态放在大封面下方）。
    #[allow(clippy::too_many_arguments)] // 几何、交互开关与绘制上下文共同决定这一行。
    pub(super) fn amll_info_row(
        &self,
        width: f32,
        font: f32,
        height: f32,
        back: bool,
        interactive: bool,
        hide_text: bool,
        visual: StageChromeVisual,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let white = gpui::white();
        let weak = cx.entity().downgrade();
        let title = self.current_title_text();
        let artist = self.current_artist_text();
        let failed = matches!(self.player_status.state, PlayerState::Failed(_));
        // AMLL MenuButton：width 3.5vh；窄屏改用 max(2em, min(5vw, 4vh))。
        // 与共享舞台 info 宽度共用同一公式，交还静态布局那一帧不会跳字。
        let action_side = info_action_side(self.viewport_width, height);
        let action = {
            let trigger = div()
                .id("amll-info-action")
                .size(px(action_side))
                .rounded(px(action_side * 0.5))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(white.opacity(0.082))
                .child(crate::icons::icon(
                    if back {
                        crate::icons::Icon::ChevronLeft
                    } else {
                        crate::icons::Icon::MoreDot
                    },
                    action_side * 0.72,
                    white,
                ))
                .into_any_element();
            if interactive && !hide_text && !self.stage_chrome_hidden {
                let weak = weak.clone();
                crate::bubble::bubble_button(
                    crate::bubble::BubbleStyle::on_dark(Theme::get(cx).font_family.clone()),
                    "amll-info-action",
                    if back {
                        "返回播放页"
                    } else {
                        "更多播放选项"
                    },
                    trigger,
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            if back {
                                app.set_stage_view(StageView::MainOnly, cx);
                            } else {
                                app.open_drawer(cx);
                            }
                        });
                    },
                )
            } else {
                trigger
            }
        };
        // 动作按钮拥有固定槽位与固定间距；隐藏只过滤按钮本身，文案不重排。
        let action = div()
            .ml(px(INFO_ACTION_GAP))
            .w(px(action_side))
            .h(px(action_side))
            .flex_none()
            .child(StageChromeGroup::new(
                action,
                visual,
                StageChromeAnchor::TopRight,
            ));
        let available = info_text_width(width, self.viewport_width, height);
        let title_w = measure_text_width(
            window,
            &Theme::get(cx).font_family,
            &title,
            font,
            gpui::FontWeight::MEDIUM,
        );
        let artist_w = measure_text_width(
            window,
            &Theme::get(cx).font_family,
            &artist,
            font,
            gpui::FontWeight::NORMAL,
        );
        let now = Instant::now();
        let marquee = self.info_marquee;
        let make_line = |line: u8,
                         text: String,
                         measured: f32,
                         weight: gpui::FontWeight,
                         color: gpui::Hsla|
         -> AnyElement {
            // AMLL TextMarquee：只有当文字宽度超过容器 95% 时，悬停才滚动。
            let overflowing = measured > available * 0.95;
            let distance = (measured - available * 0.95).max(0.0);
            let duration_ms = (distance * 2.0 / 64.0 * 1000.0).max(1.0);
            let active = marquee.filter(|m| m.line == line);
            let animating = active.is_some_and(|m| m.active(now));
            let offset = active.map(|m| m.offset(now)).unwrap_or(0.0);
            let hover_weak = weak.clone();
            let mut outer = div()
                .id(if line == 0 {
                    "info-line-title"
                } else {
                    "info-line-artist"
                })
                .w_full()
                .overflow_hidden()
                .on_hover(move |hovered, _, cx| {
                    if !overflowing {
                        return;
                    }
                    let _ = hover_weak.update(cx, |app, cx| {
                        if *hovered {
                            app.info_marquee = Some(InfoMarquee {
                                line,
                                start: Instant::now(),
                                distance,
                                duration_ms,
                            });
                        } else if app.info_marquee.is_some_and(|m| m.line == line) {
                            app.info_marquee = None;
                        }
                        cx.notify();
                    });
                });
            if animating {
                outer = outer.child(
                    div()
                        .w(px(measured + 2.0))
                        .ml(px(-offset))
                        .text_size(px(font))
                        .line_height(px(font * INFO_LINE_RATIO))
                        .font_weight(weight)
                        .text_color(color)
                        .whitespace_nowrap()
                        .child(SharedString::from(text)),
                );
            } else {
                outer = outer.child(
                    div()
                        .w_full()
                        .text_size(px(font))
                        .line_height(px(font * INFO_LINE_RATIO))
                        .font_weight(weight)
                        .text_color(color)
                        .text_ellipsis()
                        .child(SharedString::from(text)),
                );
            }
            outer.into_any_element()
        };
        let mode = self.stage_measurement_mode(cx);
        self.stage_measurements
            .observe(
                mode,
                div()
                    .w(px(width))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .opacity(if hide_text { 0.0 } else { 1.0 })
                            .child(make_line(
                                0,
                                title,
                                title_w,
                                gpui::FontWeight::MEDIUM,
                                white.opacity(0.9),
                            ))
                            .child(make_line(
                                1,
                                artist,
                                artist_w,
                                gpui::FontWeight::NORMAL,
                                if failed {
                                    Theme::get(cx).danger
                                } else {
                                    white.opacity(0.45)
                                },
                            )),
                    )
                    .child(action),
                &[(0, MeasurePart::Info)],
            )
            .into_any_element()
    }

    /// 静态封面 / 信息列；进度、传输、音量与底栏由独立的底部滤镜组绘制。
    ///
    /// 封面、信息与顶部动作共用同一个列宽；歌词关闭/无歌词时由调用方
    /// 把这整列水平居中。控件本身不再随显隐改变高度或位置。
    ///
    /// `cover_drag` 为 true 时，整块封面和顶部小白条一样响应下拉关闭手势
    /// （手机壳播放页有自己的横滑/点击手势，传 false）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn amll_player_column(
        &self,
        now: Instant,
        column_w: f32,
        height: f32,
        menu_interactive: bool,
        visual: StageChromeVisual,
        shared_hidden: bool,
        cover_drag: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let white = gpui::white();
        let theme = Theme::dark();
        // 专辑封面统一 1px 圆角，保留 AMLL 的大投影与暂停缩放。
        let cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
        let cover_side = column_w * cover_scale;
        let cover_radius = 1.0;
        let mode = self.stage_measurement_mode(cx);
        let cover = self.stage_measurements.observe(
            mode,
            div()
                .w(px(column_w))
                .h(px(column_w))
                .flex()
                .items_center()
                .justify_center()
                .when(cover_drag, |cover| {
                    cover
                        .cursor(CursorStyle::PointingHand)
                        .occlude()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|app, event: &MouseDownEvent, _, cx| {
                                app.begin_sheet_drag(
                                    f32::from(event.position.y),
                                    SheetDragSource::Cover,
                                    cx,
                                );
                            }),
                        )
                })
                .child(
                    div()
                        .size(px(cover_side))
                        .rounded(px(cover_radius))
                        .shadow(vec![BoxShadow {
                            inset: false,
                            color: gpui::black().opacity(0.19),
                            offset: point(px(0.0), px(16.0 * cover_scale)),
                            blur_radius: px(19.2 * cover_scale),
                            spread_radius: px(0.0),
                        }])
                        .child(crate::widgets::cover_plain(
                            &theme,
                            self.cover_image.clone(),
                            cover_side,
                            cover_radius,
                            crate::icons::icon(
                                crate::icons::Icon::Note,
                                (cover_side * 0.1).clamp(28.0, 40.0),
                                white.opacity(0.4),
                            ),
                        )),
                ),
            &[(0, MeasurePart::Cover)],
        );
        let info_font = (height * 0.02).max(16.0);
        // 移动端曲名/艺人已经在播放页顶栏，封面上方不再重复一份，
        // 「更多」圆钮也移到顶栏右侧。
        let info = if crate::MOBILE_SHELL && !self.immersive {
            div().into_any_element()
        } else {
            div()
                .w(px(column_w))
                .child(self.amll_info_row(
                    column_w,
                    info_font,
                    height,
                    false,
                    menu_interactive,
                    shared_hidden,
                    visual,
                    window,
                    cx,
                ))
                .into_any_element()
        };
        div()
            .w(px(column_w))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .opacity(if shared_hidden { 0.0 } else { 1.0 })
                    .child(cover),
            )
            // AMLL：封面与 music-info 行之间是 8px grid gap，控件列再有
            // `margin-top: calc(-8px + 1.75em)`，合起来 28px（1em = 16px）。
            .child(div().h(px(28.0)))
            .child(info)
            .into_any_element()
    }

    /// 底部进度、传输、音量与底栏。
    ///
    /// 闲置收起时整块控件组一起淡出；进度条、时间与音质标签也进入显隐滤镜组。
    /// 整组仍由 `layout` 统一定位，闲置居中时一起平移，行间距保持设计值。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn stage_controls_group(
        &self,
        layout: StageControlsLayout,
        height: f32,
        label_font: f32,
        button: f32,
        visual: StageChromeVisual,
        bottom_row: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group = layout.group;
        let relative = |rect: StageRect| {
            (
                px(rect.x - group.x),
                px(rect.y - group.y),
                px(rect.w),
                px(rect.h),
            )
        };
        let (progress_x, progress_y, progress_w, progress_h) = relative(layout.progress);
        let (transport_x, transport_y, transport_w, transport_h) = relative(layout.transport);
        let (volume_x, volume_y, volume_w, volume_h) = relative(layout.volume);
        let (bottom_x, bottom_y, bottom_w, bottom_h) = relative(layout.bottom_row);
        let hideable = div()
            .size_full()
            .relative()
            .child(
                div()
                    .absolute()
                    .left(progress_x)
                    .top(progress_y)
                    .w(progress_w)
                    .h(progress_h)
                    .child(self.amll_progress_block(layout.progress.w, label_font, height, cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(transport_x)
                    .top(transport_y)
                    .w(transport_w)
                    .h(transport_h)
                    .child(self.amll_transport(layout.transport.w, button, height, cx)),
            )
            .when(layout.volume.h > 0.0, |content| {
                content.child(
                    div()
                        .absolute()
                        .left(volume_x)
                        .top(volume_y)
                        .w(volume_w)
                        .h(volume_h)
                        .child(self.amll_volume_row(layout.volume.w, cx)),
                )
            })
            .child(
                div()
                    .absolute()
                    .left(bottom_x)
                    .top(bottom_y)
                    .w(bottom_w)
                    .h(bottom_h)
                    .child(bottom_row),
            );
        div()
            .absolute()
            .left(px(group.x))
            .top(px(group.y))
            .w(px(group.w))
            .h(px(group.h))
            .child(
                StageChromeGroup::new(hideable, visual, StageChromeAnchor::BottomCenter)
                    .into_any_element(),
            )
            .into_any_element()
    }

    /// 共享元素舞台：一帧内只画一份封面 + 曲名/艺人，用插值几何定位。
    ///
    /// 调用方已在页面里把同名元素设为透明（保留占位），因此这里不做交叉
    /// 淡入——两端文案一致，字号、行高、位置连续变化即可。
    pub(super) fn render_shared_stage(&self, geometry: StageGeometry) -> AnyElement {
        let white = gpui::white();
        self.render_shared_stage_colored(geometry, white.opacity(0.9), white.opacity(0.45))
    }

    fn shared_content_snapshot(&self) -> Arc<SharedStageContent> {
        self.shared_stage_content
            .clone()
            .unwrap_or_else(|| self.capture_shared_stage_content())
    }

    fn shared_stage_cover(&self, geometry: StageGeometry) -> AnyElement {
        let white = gpui::white();
        let theme = Theme::dark();
        let content = self.shared_content_snapshot();
        let cover_size = geometry.cover.w.max(1.0);
        crate::widgets::cover_plain(
            &theme,
            content.cover.clone(),
            cover_size,
            geometry.cover_radius,
            crate::icons::icon(
                crate::icons::Icon::Note,
                (cover_size * 0.22).clamp(14.0, 40.0),
                white.opacity(0.35),
            ),
        )
    }

    /// 共享舞台的文案块：字号、行高、间距与字重都由插值几何决定。
    ///
    /// GPUI 的 `FontWeight` 内部就是 f32，可以直接连续插值。两端文案若是
    /// 两层交叉淡化，也必须使用同一个插值字重，否则会看到两种笔画粗细
    /// 叠在一起「抖动」，而不是一次平滑加粗。
    fn shared_stage_text(
        geometry: StageGeometry,
        title: SharedString,
        artist: SharedString,
        title_color: gpui::Hsla,
        artist_color: gpui::Hsla,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(geometry.line_gap))
            .child(
                div()
                    .max_w_full()
                    .text_size(px(geometry.title_size))
                    .line_height(px(geometry.title_size * INFO_LINE_RATIO))
                    .font_weight(gpui::FontWeight(geometry.title_weight))
                    .text_color(title_color)
                    .text_ellipsis()
                    .child(title),
            )
            .child(
                div()
                    .max_w_full()
                    .text_size(px(geometry.artist_size))
                    .line_height(px(geometry.artist_size * INFO_LINE_RATIO))
                    .font_weight(gpui::FontWeight(geometry.artist_weight))
                    .text_color(artist_color)
                    .text_ellipsis()
                    .child(artist),
            )
            .into_any_element()
    }

    /// 带文字的共享舞台；Dock 收尾时文字颜色会过渡回主面板主题色。
    pub(super) fn render_shared_stage_colored(
        &self,
        geometry: StageGeometry,
        title_color: gpui::Hsla,
        artist_color: gpui::Hsla,
    ) -> AnyElement {
        let cover = self.shared_stage_cover(geometry);
        let content = self.shared_content_snapshot();
        let text = Self::shared_stage_text(
            geometry,
            SharedString::from(content.title.clone()),
            SharedString::from(content.artist.clone()),
            title_color,
            artist_color,
        );
        div()
            .id("immersive-shared-stage")
            .absolute()
            .inset_0()
            .opacity(geometry.opacity)
            .child(
                div()
                    .absolute()
                    .left(px(geometry.cover.x))
                    .top(px(geometry.cover.y))
                    .child(cover),
            )
            .child(
                div()
                    .absolute()
                    .left(px(geometry.info.x))
                    .top(px(geometry.info.y))
                    .w(px(geometry.info.w.max(1.0)))
                    .child(text),
            )
            .into_any_element()
    }

    /// Dock↔全屏专用共享舞台：`p = 1` 时文案、字重与 Dock 完全一致，
    /// `p = 0` 时与静态沉浸页一致。
    ///
    /// 只有「文案内容」不同的两行（副标题多了 `· 来源`）才交叉淡化；
    /// 字重、字号、行高与颜色全部走插值后的同一份几何，避免出现两层
    /// 不同粗细的文字互相透出。
    pub(super) fn render_dock_shared_stage(
        &self,
        geometry: StageGeometry,
        title_color: gpui::Hsla,
        artist_color: gpui::Hsla,
        dock_p: f32,
    ) -> AnyElement {
        let cover = self.shared_stage_cover(geometry);
        let content = self.shared_content_snapshot();
        let page_text = Self::shared_stage_text(
            geometry,
            SharedString::from(content.title.clone()),
            SharedString::from(content.artist.clone()),
            title_color,
            artist_color,
        );
        let dock_text = Self::shared_stage_text(
            geometry,
            SharedString::from(content.title.clone()),
            SharedString::from(content.dock_artist.clone()),
            title_color,
            artist_color,
        );
        div()
            .id("immersive-shared-stage")
            .absolute()
            .inset_0()
            .opacity(geometry.opacity)
            .child(
                div()
                    .absolute()
                    .left(px(geometry.cover.x))
                    .top(px(geometry.cover.y))
                    .child(cover),
            )
            .child(
                div()
                    .absolute()
                    .left(px(geometry.info.x))
                    .top(px(geometry.info.y))
                    .w(px(geometry.info.w.max(1.0)))
                    .h(px(geometry.info.h.max(1.0)))
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .opacity(1.0 - dock_p)
                            .child(page_text),
                    )
                    .child(div().absolute().inset_0().opacity(dock_p).child(dock_text)),
            )
            .into_any_element()
    }

    /// AMLL 顶部拖拽 pill（50×8，白 17.6%）。
    ///
    /// 进入沉浸页后的前 5 秒，pill 会展开成一条提示文案（拖动/ESC 退出），
    /// 随后用 320ms 收回原来的小白条。按下命中区由外层 dismiss-handle
    /// 承担，拖动是「下拉关闭沉浸页」而不是移动窗口。
    ///
    /// `center` 是把手中心（相对页面），`max_text_w` 限定提示胶囊宽度，
    /// 窄窗里文案会省略而不是撑出封面。
    pub(super) fn amll_pill(
        &self,
        now: Instant,
        center: f32,
        top: f32,
        id: &'static str,
        max_text_w: f32,
    ) -> AnyElement {
        let white = gpui::white();
        let expand = self.immersive_hint_expand(now);
        let compact_hint = max_text_w < 270.0;
        let hint_text = if compact_hint {
            "下拉或按 Esc 退出"
        } else {
            "下拉 / 点击此处或按 Esc 退出沉浸模式"
        };
        let target_w: f32 = if compact_hint { 164.0 } else { 272.0 };
        let hint_w = target_w.min(max_text_w.max(120.0));
        // 高度 8→24、宽度 50→hint_w：展开时像「白条长成胶囊」，
        // 收回时再连续变回原来的小白条。
        let w = 50.0 + (hint_w - 50.0) * expand;
        let h = 8.0 + 16.0 * expand;
        // 胶囊还没长到能容纳文字时先不显示字，避免窄条里挤出残字。
        let text_alpha = ((expand - 0.15) / 0.85).clamp(0.0, 1.0);
        let mut pill = div()
            .id(id)
            .absolute()
            .left(px(center - w * 0.5))
            .top(px(top + 4.0 - h * 0.5))
            .w(px(w))
            .h(px(h))
            .rounded(px(h * 0.5))
            .bg(white.opacity(0.176))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();
        if expand > 0.02 {
            // 文字宽度固定为展开态宽度：收起过程中只被父级裁切，
            // 不会逐帧重新换行/测量。
            pill = pill.child(
                div()
                    .flex_none()
                    .w(px((hint_w - 18.0).max(1.0)))
                    .opacity(text_alpha)
                    .text_size(px(11.5))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(white.opacity(0.92))
                    .text_center()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(SharedString::from(hint_text)),
            );
        }
        pill.into_any_element()
    }

    /// 紧凑沉浸模式统一顶栏：桌面拖动区 + 左侧一键退出钮 + 中间下拉/轻点把手。
    ///
    /// 在封面、歌词、队列、音频详情四个窄屏视图中保持同一位置与同一语义，
    /// 解决此前仅封面态可见把手、其余窄屏视图找不到退出入口的问题。
    #[allow(clippy::too_many_arguments)]
    fn render_compact_top_bar(
        &self,
        now: Instant,
        width: f32,
        safe: crate::responsive::SafeArea,
        idle_shift: f32,
        visual: StageChromeVisual,
        can_hide_exit: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let white = gpui::white();
        let weak = cx.entity().downgrade();
        let available_w = (width - safe.left - safe.right).max(1.0);
        let top = safe.top + idle_shift;
        let bar_h = 52.0;
        let exit_side = 36.0;
        let exit_pad_x = 12.0;
        // 中间把手避让左侧退出钮，同时留出足够的拖拽与提示宽度。
        let pill_max_w = (available_w - (exit_pad_x + exit_side + 12.0) * 2.0).max(120.0);
        let handle_w = pill_max_w.min(280.0);
        let handle_left = safe.left + (available_w - handle_w) * 0.5;

        let exit_trigger = div()
            .id("immersive-compact-exit")
            .size(px(exit_side))
            .rounded(px(exit_side * 0.5))
            .bg(white.opacity(0.09))
            .border_1()
            .border_color(white.opacity(0.11))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(white.opacity(0.18)).border_color(white.opacity(0.22)))
            .active(|s| s.bg(white.opacity(0.26)))
            .child(crate::icons::icon(
                crate::icons::Icon::ChevronDown,
                16.0,
                white.opacity(0.92),
            ))
            .into_any_element();
        let exit_button = crate::bubble::bubble_button(
            crate::bubble::BubbleStyle::on_dark(Theme::get(cx).font_family.clone()),
            "immersive-compact-exit",
            "退出沉浸模式 (Esc)",
            exit_trigger,
            move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| {
                    if app.stage_chrome_hidden {
                        app.note_stage_interaction(cx);
                        return;
                    }
                    app.exit_immersive(cx);
                });
            },
        );
        let exit_visual = if can_hide_exit {
            visual
        } else {
            StageChromeVisual::from_progress(1.0)
        };
        let exit_slot = div()
            .absolute()
            .left(px(safe.left + exit_pad_x))
            .top(px((bar_h - exit_side) * 0.5))
            .size(px(exit_side))
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(StageChromeGroup::new(
                exit_button,
                exit_visual,
                StageChromeAnchor::TopRight,
            ));

        let drag_band = Self::window_drag_area(
            div()
                .id("immersive-drag-band-compact")
                .absolute()
                .inset_0()
                .cursor(CursorStyle::OpenHand),
        );

        let dismiss_handle = div()
            .id("immersive-dismiss-handle-compact")
            .absolute()
            .top_0()
            .left(px(handle_left))
            .w(px(handle_w))
            .h(px(bar_h))
            .cursor(CursorStyle::PointingHand)
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|app, event: &MouseDownEvent, _, cx| {
                    app.begin_sheet_drag(f32::from(event.position.y), SheetDragSource::Pill, cx);
                }),
            )
            .child(self.amll_pill(
                now,
                handle_w * 0.5,
                22.0,
                "immersive-pill-compact",
                pill_max_w,
            ));

        div()
            .id("immersive-compact-top-bar")
            .absolute()
            .top(px(top))
            .left_0()
            .w(px(width))
            .h(px(bar_h))
            .child(drag_band)
            .child(dismiss_handle)
            .child(exit_slot)
            .into_any_element()
    }

    /// 紧凑面板（音频详情等）顶部曲目栏：小封面 + 曲名/艺人 + 播放/暂停按钮。
    /// 点击封面/曲名一键返回封面主视图，同时参与 `StageMode::CompactPanel` 共享元素测量。
    fn render_compact_panel_header(
        &self,
        content_w: f32,
        mode: StageMode,
        shared_hidden: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let white = gpui::white();
        let weak = cx.entity().downgrade();
        let title = self.current_title_text();
        let artist = self.current_artist_text();
        let playing = self.player_status.state == PlayerState::Playing;
        let theme = Theme::dark();
        let cover = crate::widgets::cover_plain(
            &theme,
            self.cover_image.clone(),
            crate::layout_morph::QUEUE_COVER,
            crate::layout_morph::QUEUE_COVER_RADIUS,
            crate::icons::icon(crate::icons::Icon::Note, 20.0, white.opacity(0.35)),
        );
        let play_btn = {
            let weak = weak.clone();
            let trigger = div()
                .id("compact-panel-play")
                .size(px(36.0))
                .rounded(px(18.0))
                .bg(white.opacity(0.11))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(white.opacity(0.20)))
                .active(|s| s.bg(white.opacity(0.28)))
                .child(crate::icons::icon(
                    if playing {
                        crate::icons::Icon::Pause
                    } else {
                        crate::icons::Icon::Play
                    },
                    14.0,
                    white.opacity(0.92),
                ))
                .into_any_element();
            crate::bubble::bubble_button(
                crate::bubble::BubbleStyle::on_dark(Theme::get(cx).font_family.clone()),
                "compact-panel-play",
                self.playback_action_label(),
                trigger,
                move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = weak.update(cx, |app, cx| app.toggle_playback(cx));
                },
            )
        };
        let back_click = {
            let weak = weak.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |app, cx| {
                    app.set_stage_view(StageView::MainOnly, cx);
                });
            }
        };
        self.stage_measurements
            .observe(
                mode,
                div()
                    .w(px(content_w))
                    .pb(px(10.0))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(crate::layout_morph::QUEUE_COVER_GAP))
                    .cursor_pointer()
                    .hover(|s| s.bg(white.opacity(0.06)))
                    .child(
                        div()
                            .flex_none()
                            .opacity(if shared_hidden { 0.0 } else { 1.0 })
                            .child(cover),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .opacity(if shared_hidden { 0.0 } else { 1.0 })
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .line_height(px(16.0 * INFO_LINE_RATIO))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(white.opacity(0.9))
                                    .text_ellipsis()
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .line_height(px(11.0 * INFO_LINE_RATIO))
                                    .text_color(white.opacity(0.45))
                                    .text_ellipsis()
                                    .child(SharedString::from(artist)),
                            ),
                    )
                    .child(play_btn),
                &[(0, MeasurePart::Cover), (1, MeasurePart::Info)],
            )
            .id("compact-panel-track-header")
            .on_click(back_click)
            .into_any_element()
    }

    /// 竖屏播放页：AMLL 竖向布局 + Salt Player 的子页面/自动隐藏逻辑。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_immersive_compact(
        &mut self,
        now: Instant,
        width: f32,
        height: f32,
        dock_shared: bool,
        dock_opacity: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let white = gpui::white();
        let view = self.stage_view;
        let layout = self.immersive_layout(cx);
        let context = self.immersive_layout_context(cx);
        // 接受紧凑内切换与宽屏→紧凑的跨布局变形，不再把跨断点过渡静默丢弃。
        let transition = self
            .stage_transition
            .filter(|t| !t.done(now) && !t.held())
            .filter(|t| t.to_layout.is_compact());
        let preparing = self.stage_request.is_some()
            || self
                .stage_transition
                .as_ref()
                .is_some_and(|transition| transition.held());
        let stage = if let Some(request) = self.stage_request.as_ref() {
            (!request.from_mode.is_source() && !request.to_mode.is_source()).then_some(request.from)
        } else {
            self.motion
                .stage
                .as_ref()
                .filter(|motion| motion.active(now) && motion.touches_compact())
                .map(|motion| motion.sample(now))
                .or_else(|| {
                    transition.as_ref().and_then(|_| {
                        let mode = self.immersive_stage_mode(cx, width, height);
                        let cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
                        let idle_shift = 1.0 - self.stage_chrome_visibility(now);
                        // 不能用 `cached(mode)`：窗口缩放后它会返回旧尺寸的
                        // 几何，页头封面/标题会停在上一帧的位置。
                        self.stage_measurements.cached_current(
                            mode,
                            width,
                            height,
                            context.safe_area,
                            cover_scale,
                            idle_shift,
                        )
                    })
                })
        }
        .filter(|geometry| geometry.is_valid());
        let shared_hidden = stage.is_some() || dock_shared || preparing || transition.is_some();
        let transition_frames = transition.as_ref().map(|tr| tr.frames(now, width, height));
        let lyric_text_opacity = if self.eq_open {
            0.0
        } else {
            compact_lyric_text_opacity(
                layout,
                transition.as_ref(),
                transition_frames
                    .map(|(_, from_o, _, _)| from_o)
                    .unwrap_or(0.0),
                transition_frames.map(|(_, _, _, to_o)| to_o).unwrap_or(0.0),
            )
        };
        let lyrics_visible_now = lyric_text_opacity > 0.001;
        let lyrics_interactive = layout == immersive_layout::ImmersiveLayout::CompactLyrics
            && transition.is_none()
            && !self.eq_open;
        // 竖屏歌词把当前行放进小封面顶栏与底部控件之间，而不是整窗 42%。
        // 这个位置只由窗口尺寸决定；闲置只淡出底部控件组，不改容器/行高/
        // 字号，也不改这里的值，歌词不会因此重新整形或跳动。
        let target_align = if lyrics_visible_now {
            let g = vertical_lyrics_geometry_in(width, height, context.safe_area);
            ((g.lyric_top + (g.lyric_bottom - g.lyric_top) * 0.42) / height.max(1.0))
                .clamp(0.02, 0.98)
        } else {
            0.42
        };
        if (target_align - self.lyric_align).abs() > 0.0005 {
            self.lyric_align = target_align;
        }
        let lyric_align = self.lyric_align;
        self.lyric_view.update(cx, |view, _| {
            view.set_text_visible(lyrics_visible_now);
            view.set_click_seek_enabled(lyrics_interactive);
            view.set_colors(LyricRenderColors {
                text: gpui::white().opacity(lyric_text_opacity),
                translation: gpui::white().opacity(0.62 * lyric_text_opacity),
                overlay: gpui::Hsla {
                    a: 0.0,
                    ..gpui::black()
                },
                interlude_dot: gpui::white().opacity(lyric_text_opacity),
                fallback_background: gpui::black(),
                glow: gpui::white().opacity(lyric_text_opacity),
            });
            // 隐藏时仍保持测量：点开歌词直接复用当前行高与滚动位置。
            view.set_layout_when_hidden(true);
            view.set_player_config(LyricPlayerConfig {
                align_anchor: AlignAnchor::Center,
                align_position: lyric_align,
                enable_blur: !self.no_blur,
                ..LyricPlayerConfig::default()
            });
        });
        // 歌词容器固定为窗口尺寸（100vh / 100vw）：下拉收起时卡片变矮，
        // 歌词只被裁剪，不改变排版视口，因此不会逐帧重排/重绘。正文左右
        // 各有 1em padding，竖屏顶栏/控件按同一字号内缩，三者共用对齐线。
        let lyric_view_el = div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(self.viewport_width.max(1.0)))
            .h(px(self.viewport_height.max(1.0)))
            .child(self.lyric_view.clone());

        // Dock→全屏的位移由外层卡片承担，页面内部不再二次偏移。
        let sheet_offset = 0.0;
        let art_page = layout == immersive_layout::ImmersiveLayout::CompactArt
            && transition.is_none()
            && !preparing
            && !self.eq_open;
        let available_w = (width - context.safe_area.left - context.safe_area.right).max(1.0);
        // 竖屏封面态闲置后整组（把手 → 封面/信息）居中，顶栏跟播放列一起下移；
        // 竖屏歌词/队列/详情页不参与整体平移。
        let idle_shift = if art_page {
            let cover =
                crate::layout_morph::compact_cover_size_in(width, height, context.safe_area);
            let left = context.safe_area.left + ((available_w - cover) / 2.0).max(0.0);
            let layout =
                compact_art_controls_layout_in(width, height, left, cover, context.safe_area);
            self.stage_idle_shift(now, height, COMPACT_PILL_TOP, layout.info_bottom)
        } else {
            0.0
        };
        let visual = self.stage_chrome_visual(now);
        let can_hide_exit = matches!(
            layout,
            immersive_layout::ImmersiveLayout::CompactArt
                | immersive_layout::ImmersiveLayout::CompactLyrics
        );
        let top_bar = (!self.eq_open).then(|| {
            self.render_compact_top_bar(
                now,
                width,
                context.safe_area,
                idle_shift,
                visual,
                can_hide_exit,
                cx,
            )
        });

        // 页面本体：下拉时整块下移，露出背后的主面板。
        let mut sheet = div()
            .id("immersive-sheet-compact")
            .absolute()
            .left_0()
            .top(px(sheet_offset))
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .bg(gpui::black())
            .opacity(1.0)
            .child(lyric_view_el);

        let overlay = div()
            .id("immersive-compact-overlay")
            .key_context("ChordialImmersive")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|app, _: &ExitImmersive, window, cx| {
                app.handle_immersive_back(window, cx);
            }))
            .on_action(cx.listener(|app, _: &TogglePortrait, _, cx| {
                if app.motion.dock_collapsing {
                    app.enter_immersive(cx);
                } else {
                    app.exit_immersive(cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|app, _: &ToggleEqualizer, _, cx| {
                if app.eq_open {
                    app.close_eq(cx);
                } else {
                    app.open_eq(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &PlayPause, _, cx| app.toggle_playback(cx)))
            .on_action(cx.listener(|app, _: &NextTrack, _, cx| app.play_next(cx)))
            .on_action(cx.listener(|app, _: &PrevTrack, _, cx| app.play_prev(cx)))
            .on_action(cx.listener(|app, _: &PlayFirst, _, cx| app.play_first(cx)))
            .on_mouse_move(cx.listener(move |app, event: &MouseMoveEvent, _, cx| {
                let y = f32::from(event.position.y);
                match event.pressed_button {
                    Some(gpui::MouseButton::Left) => app.update_sheet_drag(y, cx),
                    None if app
                        .sheet_drag
                        .as_ref()
                        .is_some_and(|drag| !drag.animating(Instant::now())) =>
                    {
                        app.release_sheet_drag(y, height, cx);
                    }
                    _ => {}
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(move |app, event: &MouseUpEvent, _, cx| {
                    if app.sheet_drag.is_some() {
                        app.release_sheet_drag(f32::from(event.position.y), height, cx);
                    }
                }),
            )
            .size_full()
            .relative()
            .overflow_hidden();

        if let Some(tr) = transition {
            let (from_off, from_o, to_off, to_o) =
                transition_frames.unwrap_or_else(|| tr.frames(now, width, height));
            if tr.from_layout.is_compact() {
                // 紧凑视图之间切换：两端按各自真实的 ImmersiveLayout 渲染，
                // 彻底消除切换期间歌词栏退化成封面态的硬切。
                let (fx, fy) = match tr.kind {
                    immersive_layout::ContentTransitionKind::Vertical
                    | immersive_layout::ContentTransitionKind::LayoutMorph => (0.0, from_off),
                    immersive_layout::ContentTransitionKind::Fade => (0.0, 0.0),
                };
                let (tx, ty) = match tr.kind {
                    immersive_layout::ContentTransitionKind::Vertical
                    | immersive_layout::ContentTransitionKind::LayoutMorph => (0.0, to_off),
                    immersive_layout::ContentTransitionKind::Fade => (0.0, 0.0),
                };
                let from = gpui::batch_layer(self.render_compact_view(
                    now,
                    tr.from,
                    tr.from_layout,
                    height,
                    width,
                    dock_opacity,
                    shared_hidden,
                    window,
                    cx,
                ));
                let to = gpui::batch_layer(self.render_compact_view(
                    now,
                    tr.to,
                    tr.to_layout,
                    height,
                    width,
                    dock_opacity,
                    shared_hidden,
                    window,
                    cx,
                ));
                sheet = sheet
                    .child(
                        div()
                            .absolute()
                            .left(px(fx))
                            .top(px(fy))
                            .size_full()
                            .opacity(from_o)
                            .child(from),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(tx))
                            .top(px(ty))
                            .size_full()
                            .opacity(to_o)
                            .child(to),
                    );
            } else {
                // 宽屏 → 紧凑跨布局变形（如点「仅显示主内容」或拉窄窗口跨断点）：
                // 1. 若旧宽屏右侧是队列/音频详情，让它向右轻滑并淡出；
                //    若旧右侧是歌词，歌词文字已由 `compact_lyric_text_opacity` 平滑淡出。
                // 2. 新紧凑视图跟随 `StageSpring` 与平滑淡入落地，不再整页硬切。
                let t = tr.progress(now);
                if matches!(tr.from, StageView::Queue | StageView::Audio) && from_o > 0.001 {
                    let safe = context.safe_area;
                    let content_w = (width - safe.left - safe.right).max(1.0);
                    let content_h = (height - safe.top - safe.bottom).max(1.0);
                    let info_w = content_w * 0.45;
                    let gap = 8.0;
                    let right_w = (content_w - info_w - gap).max(1.0);
                    let lyric_pad = stable_lyric_pad(content_w, content_h);
                    let panel_w = (right_w - lyric_pad).max(1.0);
                    let exiting = self.render_wide_side_content(tr.from, panel_w, true, cx);
                    sheet = sheet.child(
                        div()
                            .absolute()
                            .left(px(safe.left + info_w + gap + 28.0 * t))
                            .top(px(safe.top))
                            .w(px(right_w))
                            .h(px(content_h))
                            .pr(px(lyric_pad))
                            .opacity(from_o)
                            .child(exiting),
                    );
                }
                let entering_opacity =
                    if tr.to_layout == immersive_layout::ImmersiveLayout::CompactArt {
                        // 封面主视图由 StageSpring 连续承接播放列位置，控件直接保持可见平滑滑入居中。
                        1.0
                    } else {
                        to_o
                    };
                let entering_y = if tr.to_layout == immersive_layout::ImmersiveLayout::CompactArt {
                    0.0
                } else {
                    to_off
                };
                let to = gpui::batch_layer(self.render_compact_view(
                    now,
                    tr.to,
                    tr.to_layout,
                    height,
                    width,
                    dock_opacity,
                    shared_hidden,
                    window,
                    cx,
                ));
                sheet = sheet.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(entering_y))
                        .size_full()
                        .opacity(entering_opacity)
                        .child(to),
                );
            }
            self.ensure_ui_anim_ticker(cx);
        } else {
            sheet = sheet.child(gpui::batch_layer(self.render_compact_view(
                now,
                view,
                layout,
                height,
                width,
                dock_opacity,
                shared_hidden,
                window,
                cx,
            )));
        }

        // 控件收起时歌词仍可点，第一次点击/触摸只唤出控件，不能顺手命中
        // 歌词行跳时间轴；挂在内容之后、顶栏之前，确保全屏轻点都能可靠唤醒。
        if lyrics_interactive && self.stage_chrome_hidden {
            sheet = sheet.child(
                div()
                    .id("lyrics-wake-capture")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|app, _, _, cx| {
                            app.note_stage_interaction(cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
                        app.note_stage_pointer(
                            f32::from(event.position.x),
                            f32::from(event.position.y),
                            cx,
                        );
                    })),
            );
        }

        // 统一紧凑顶栏始终置于最上层：保证退出钮、下拉把手与桌面拖动区在任何视图下都可命中。
        sheet = sheet.when_some(top_bar, |sheet, bar| sheet.child(bar));

        if let Some((text, started)) = self.portrait_toast.clone()
            && started.elapsed() < Duration::from_millis(1800)
        {
            sheet = sheet.child(
                div()
                    .absolute()
                    .bottom(px(118.0))
                    .left(px(((width - 300.0) / 2.0).max(12.0)))
                    .w(px(300.0_f32.min((width - 24.0).max(1.0))))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .rounded(px(16.0))
                            .bg(gpui::rgba(0x00000099))
                            .px(px(14.0))
                            .py(px(7.0))
                            .text_size(px(11.5))
                            .text_color(white.opacity(0.92))
                            .child(SharedString::from(text)),
                    ),
            );
        }
        overlay.child(sheet).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_compact_view(
        &self,
        now: Instant,
        view: StageView,
        view_layout: immersive_layout::ImmersiveLayout,
        height: f32,
        width: f32,
        dock_opacity: f32,
        shared_hidden: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_compact_art(
            now,
            width,
            height,
            view,
            view_layout,
            dock_opacity,
            shared_hidden,
            window,
            cx,
        )
    }

    /// 视图选择器下拉菜单的锚定矩形。
    ///
    /// 必须与实际底栏使用同一套几何：竖屏歌词态的底栏是 1em 内缩的
    /// 全宽列，不能沿用「居中播放列」的宽度，否则菜单会从按钮左侧弹出。
    pub(super) fn immersive_view_menu_rect(
        &self,
        width: f32,
        height: f32,
        split: bool,
        cx: &App,
    ) -> StageRect {
        let pad = stable_lyric_pad(self.viewport_width, self.viewport_height);
        let safe = crate::responsive::SafeArea::current();
        if split {
            return crate::layout_morph::stage_bottom_rect_in(width, height, true, pad, safe);
        }
        let transition_active = self
            .stage_transition
            .is_some_and(|transition| !transition.done(Instant::now()));
        let side_panel = matches!(self.stage_view, StageView::Queue | StageView::Audio);
        if !side_panel && !self.eq_open && !transition_active && self.compact_lyrics_visible(cx) {
            let g = vertical_lyrics_geometry_in(width, height, safe);
            return StageRect {
                x: g.left,
                y: height
                    - safe.bottom
                    - crate::layout_morph::COMPACT_BOTTOM
                    - crate::layout_morph::COMPACT_DOCK_H,
                w: g.content_w,
                h: crate::layout_morph::COMPACT_DOCK_H,
            };
        }
        if !side_panel {
            // 封面态底栏与播放列同宽（cover 可能小于 content_w）。
            let cover = crate::layout_morph::compact_cover_size_in(width, height, safe);
            let content_w = (width - safe.left - safe.right).max(1.0);
            return StageRect {
                x: safe.left + ((content_w - cover) * 0.5).max(0.0),
                y: height
                    - safe.bottom
                    - crate::layout_morph::COMPACT_BOTTOM
                    - crate::layout_morph::COMPACT_DOCK_H,
                w: cover,
                h: crate::layout_morph::COMPACT_DOCK_H,
            };
        }
        crate::layout_morph::stage_bottom_rect_in(width, height, false, pad, safe)
    }

    /// 竖屏「显示歌词」：小封面 + 标题/更多顶栏，歌词铺满中部，控件沉底。
    ///
    /// 顶栏、歌词与底部控件共用 `vertical_lyrics_geometry` 的内容列；
    /// 点击小封面可一键返回封面视图；滤镜组只改变透明度、模糊与缩放，
    /// 歌词视图仍是固定视口，淡出不改行高和字号。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn amll_vertical_lyrics_column(
        &self,
        now: Instant,
        width: f32,
        height: f32,
        visual: StageChromeVisual,
        shared_hidden: bool,
        dock_opacity: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let safe = crate::responsive::SafeArea::current();
        let (g, mut layout) = vertical_lyrics_controls_layout_in(
            width,
            height,
            self.viewport_width,
            self.viewport_height,
            safe,
        );
        let white = gpui::white();
        let theme = Theme::dark();
        let weak = cx.entity().downgrade();
        let cover_scale = self.cover_scale_now(now).clamp(0.5, 1.1);
        let cover_side = g.cover_side * cover_scale;
        // 底栏与顶栏/控件同列，使用紧凑分段切换栏，一键直达四个视图。
        let bottom_rect = layout.bottom_row;
        let bottom_row = div()
            .w(px(bottom_rect.w))
            .h(px(bottom_rect.h))
            .opacity(1.0 - dock_opacity)
            .child(self.immersive_compact_bottom_row(bottom_rect.w, cx))
            .into_any_element();
        // 传输图标组不跟着全宽列拉散：居中并限制在标准内容列宽度内，
        // 进度 / 音量 / 底栏仍然占满整列，左右对齐线不受影响。
        let transport_w = layout.transport.w.min(560.0);
        layout.transport.x += (layout.transport.w - transport_w) * 0.5;
        layout.transport.w = transport_w;
        let controls =
            self.stage_controls_group(layout, height, g.label_font, g.btn, visual, bottom_row, cx);
        let cover_box = self.stage_measurements.observe(
            StageMode::CompactLyrics,
            div()
                .size(px(g.cover_side))
                .flex_none()
                .rounded(px(4.0))
                .opacity(if shared_hidden { 0.0 } else { 1.0 })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(white.opacity(0.08)))
                .child(crate::widgets::cover_plain(
                    &theme,
                    self.cover_image.clone(),
                    cover_side,
                    1.0,
                    crate::icons::icon(
                        crate::icons::Icon::Note,
                        (cover_side * 0.1).clamp(28.0, 40.0),
                        white.opacity(0.4),
                    ),
                )),
            &[(0, MeasurePart::Cover)],
        );
        let cover_trigger = if !shared_hidden {
            crate::bubble::bubble_button(
                crate::bubble::BubbleStyle::on_dark(Theme::get(cx).font_family.clone()),
                "vertical-lyrics-cover",
                "返回封面视图",
                cover_box.into_any_element(),
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.set_stage_view(StageView::MainOnly, cx);
                    });
                },
            )
        } else {
            cover_box.into_any_element()
        };
        let header = Self::stage_row_interaction(
            div()
                .absolute()
                .left(px(g.header_left))
                .top(px(g.header_top))
                .w(px(g.header_w))
                .h(px(g.cover_side))
                .flex()
                .items_center()
                .occlude()
                .child(cover_trigger)
                .child(div().ml(px(16.0)).w(px(g.info_w)).child(self.amll_info_row(
                    g.info_w,
                    g.info_font,
                    height,
                    false,
                    true,
                    shared_hidden,
                    visual,
                    window,
                    cx,
                ))),
            cx,
        )
        .id("vertical-lyrics-header");
        div()
            .size_full()
            .relative()
            .child(header)
            .child(controls)
            .into_any_element()
    }

    /// 竖屏播放页：按当前子视图的真实 `ImmersiveLayout` 渲染封面 / 歌词 / 队列 / 音频详情。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_compact_art(
        &self,
        now: Instant,
        width: f32,
        height: f32,
        view: StageView,
        view_layout: immersive_layout::ImmersiveLayout,
        dock_opacity: f32,
        shared_hidden: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let context = self.immersive_layout_context(cx);
        let safe = context.safe_area;
        let available_w = (width - safe.left - safe.right).max(1.0);
        let cover = crate::layout_morph::compact_cover_size_in(width, height, safe);
        // 从布局 1 / 队列页切换过来时，播放列跟随共享封面的 x 一起滑动，
        // 而不是整列硬切到居中位置。
        let visual = self.stage_chrome_visual(now);
        let stage_sample = self
            .motion
            .stage
            .as_ref()
            .filter(|motion| motion.active(now) && motion.touches_compact())
            .map(|motion| motion.sample(now));
        let left = stage_sample
            .filter(|_| view_layout == immersive_layout::ImmersiveLayout::CompactArt)
            .map(|geometry| geometry.cover.x)
            .unwrap_or_else(|| safe.left + ((available_w - cover) / 2.0).max(0.0));
        // 底栏与内容列同宽，左右边界与主沉浸区对齐；紧凑态使用一键分段切换栏。
        let bottom_rect = crate::layout_morph::stage_bottom_rect_in(
            width,
            height,
            false,
            stable_lyric_pad(self.viewport_width, self.viewport_height),
            safe,
        );
        let label_font = (height * 0.012).max(12.8);
        let bottom_row = div()
            .w(px(bottom_rect.w))
            .h(px(bottom_rect.h))
            .opacity(1.0 - dock_opacity)
            .child(self.immersive_compact_bottom_row(bottom_rect.w, cx))
            .into_any_element();
        let mut root = div().size_full().relative();
        match view_layout {
            immersive_layout::ImmersiveLayout::CompactLyrics => {
                // 竖屏「显示歌词」：封面缩到顶栏左侧，标题/更多贴其右，
                // 中部整块留给歌词；传输/音量/底栏与进度区沉底并随闲置收起。
                root = root.child(self.amll_vertical_lyrics_column(
                    now,
                    width,
                    height,
                    visual,
                    shared_hidden,
                    dock_opacity,
                    window,
                    cx,
                ));
            }
            immersive_layout::ImmersiveLayout::CompactArt => {
                // 控件区一直延伸到固定底栏的顶边，剩余高度在 3/4 道间距
                // （矮窗收起音量行）之间均分，避免最短的窗口把最后一道压成 0。
                // 闲置收起时整组（把手 → 封面/信息）做刚体平移，内部间距保持
                // 完整布局的设计值，只把组中点对齐到窗口中心。
                let layout = compact_art_controls_layout_in(width, height, left, cover, safe);
                let idle_shift = self.stage_idle_shift(
                    now,
                    height,
                    safe.top + COMPACT_PILL_TOP,
                    layout.info_bottom,
                );
                let layout = layout.translated_y(idle_shift);
                let btn = stage_button_size(layout.transport.w);
                let art_bottom = layout.bottom_row;
                let art_bottom_row = div()
                    .w(px(art_bottom.w))
                    .h(px(art_bottom.h))
                    .opacity(1.0 - dock_opacity)
                    .child(self.immersive_compact_bottom_row(art_bottom.w, cx))
                    .into_any_element();
                root = root
                    .child(
                        div()
                            .absolute()
                            .left(px(left))
                            .top(px(safe.top + COMPACT_TOP + idle_shift))
                            .w(px(cover))
                            .child(self.amll_player_column(
                                now,
                                cover,
                                height,
                                true,
                                visual,
                                shared_hidden,
                                !shared_hidden,
                                window,
                                cx,
                            )),
                    )
                    .child(self.stage_controls_group(
                        layout,
                        height,
                        label_font,
                        btn,
                        visual,
                        art_bottom_row,
                        cx,
                    ));
            }
            immersive_layout::ImmersiveLayout::CompactQueue
            | immersive_layout::ImmersiveLayout::CompactPanel
            | immersive_layout::ImmersiveLayout::WideSplit => {
                // 窄窗没有宽屏右列：把队列 / 音频详情放到统一居中浮卡里，
                // 顶部保留曲目头与播放控制，底部常驻一键分段切换栏。
                let inner_w = (bottom_rect.w - 24.0).max(1.0);
                let panel_h = (bottom_rect.y - safe.top - COMPACT_TOP - 12.0).max(1.0);
                let content: AnyElement = match view {
                    StageView::Queue => {
                        self.render_portrait_queue(inner_w, shared_hidden, true, cx)
                    }
                    StageView::Audio => div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .pt(px(4.0))
                        .child(self.render_compact_panel_header(
                            inner_w,
                            StageMode::CompactPanel,
                            shared_hidden,
                            cx,
                        ))
                        .child(
                            div()
                                .w(px(inner_w))
                                .h(px(1.0))
                                .bg(gpui::white().opacity(0.10)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .overflow_hidden()
                                .child(self.render_audio_details_panel(inner_w, cx)),
                        )
                        .into_any_element(),
                    _ => div().into_any_element(),
                };
                let panel = div()
                    .absolute()
                    .left(px(bottom_rect.x))
                    .top(px(safe.top + COMPACT_TOP))
                    .w(px(bottom_rect.w))
                    .h(px(panel_h))
                    .p(px(12.0))
                    .rounded(px(14.0))
                    .bg(gpui::black().opacity(0.58))
                    .border_1()
                    .border_color(gpui::white().opacity(0.10))
                    .overflow_hidden()
                    .child(content);
                // 队列与音频详情页不参与闲置隐藏，底栏保持清晰可见。
                let panel_visual = StageChromeVisual::from_progress(1.0);
                root = root.child(panel).child(stage_chrome_bottom_group(
                    bottom_rect,
                    panel_visual,
                    bottom_row,
                ));
            }
        }
        root.into_any_element()
    }

    fn render_wide_side_content(
        &self,
        view: StageView,
        panel_w: f32,
        shared_hidden: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match view {
            StageView::Queue => self.render_portrait_queue(panel_w, shared_hidden, true, cx),
            StageView::Audio => self.render_audio_details_panel(panel_w, cx),
            StageView::Lyrics | StageView::MainOnly => div().into_any_element(),
        }
    }

    /// 宽屏沉浸：AMLL react-full `HorizontalLayout` 的等价几何。
    ///
    /// 1600×1000 实测：列 info 0.45W / player 0.55W（gap 8px）；行
    /// drag = 0.12fr / thumb 40 / cover / music-info = 0.8fr / buttom 40 / tail = 0.08fr，
    /// fr = H − 120 − cover；封面 = min(45vh, 38vw)（H ≤ 1000，否则 50vh）；
    /// 歌词列右 padding 8%（H > 1000 时 15%）；歌词对齐封面中心（AMLL 用
    /// ResizeObserver 计算 cover 中线占比后作为 `alignPosition`）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_immersive_wide(
        &mut self,
        now: Instant,
        width: f32,
        height: f32,
        dock_shared: bool,
        dock_opacity: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let visual = self.stage_chrome_visual(now);
        // 右侧内容列只在「显示歌词」时承载歌词文字；队列/音频详情模式下
        // 同一块区域改画对应内容，歌词退回纯背景。同时承接宽屏内切换与
        // 紧凑→宽屏跨布局变形的右侧入场动画，不再硬切。
        let context = self.immersive_layout_context(cx);
        let content_transition = self
            .stage_transition
            .filter(|transition| !transition.done(now) && !transition.held())
            .filter(|transition| {
                transition.to_layout == immersive_layout::ImmersiveLayout::WideSplit
            });
        let content_opacities = content_transition.as_ref().map(|transition| {
            let (_, from_opacity, _, to_opacity) = transition.frames(now, width, height);
            (from_opacity, to_opacity)
        });
        let lyric_text_opacity = wide_lyric_text_opacity(
            self.stage_view,
            content_transition.as_ref(),
            content_opacities.map(|(from, _)| from).unwrap_or(0.0),
            content_opacities.map(|(_, to)| to).unwrap_or(0.0),
        );
        let lyrics_in_view = lyric_text_opacity > 0.001;
        self.lyric_view.update(cx, |view, _| {
            view.set_text_visible(lyrics_in_view);
            view.set_click_seek_enabled(lyrics_in_view);
            view.set_colors(LyricRenderColors {
                text: gpui::white().opacity(lyric_text_opacity),
                translation: gpui::white().opacity(0.62 * lyric_text_opacity),
                overlay: gpui::Hsla {
                    a: 0.0,
                    ..gpui::black()
                },
                interlude_dot: gpui::white().opacity(lyric_text_opacity),
                fallback_background: gpui::black(),
                glow: gpui::white().opacity(lyric_text_opacity),
            });
        });

        // ---- AMLL horizontal 几何 ----
        let safe = context.safe_area;
        let content_w = (width - safe.left - safe.right).max(1.0);
        let content_h = (height - safe.top - safe.bottom).max(1.0);
        let cover = crate::layout_morph::wide_cover_size_in(width, height, safe);
        let gap = 8.0;
        // 剩余 fr 高度按 AMLL 的 6 行 grid 计算：thumb 2×2vh=36，
        // 5 道 8px gap。
        let fr = (content_h - cover - 76.0).max(0.0);
        let drag = fr * 0.12;
        let cover_top = crate::layout_morph::wide_cover_top_in(width, height, safe);
        // 歌词容器固定按窗口几何（100vh）计算，而不是随下拉手势收缩的
        // 卡片：卡片只负责裁剪，内容视口在拖动期间保持不变。
        let stable_w = content_w;
        let stable_h = content_h;
        let stable_info_w = stable_w * 0.45;
        let stable_lyric_col_w = (stable_w - stable_info_w - gap).max(1.0);
        let stable_lyric_pad = stable_lyric_pad(stable_w, stable_h);
        // 底栏左右边界与主沉浸区对齐；音量行停在控制行上方，
        // 信息区用剩余高度做 space-between。
        let bottom_rect =
            crate::layout_morph::stage_bottom_rect_in(width, height, true, stable_lyric_pad, safe);
        let bottom_row_top = bottom_rect.y;
        let controls_top = cover_top + cover + COMPACT_COVER_GAP;
        // 控件区包含到固定底栏顶边：4 道间距均分（信息→进度、进度→传输、
        // 传输→音量、音量→底栏），底栏不再只靠 8px 硬留白贴在窗口底部。
        let controls_h = (bottom_row_top - controls_top).max(0.0);
        let info_w = content_w * 0.45;
        let lyric_left = safe.left + info_w + gap;

        // 布局 1 固定为「左播放列 + 右歌词」；歌词开关切换时会立即落到
        // 布局 2，因此这里不再维护居中分支。
        let preparing = self.stage_request.is_some()
            || self
                .stage_transition
                .as_ref()
                .is_some_and(|transition| transition.held());
        let split_x = crate::layout_morph::wide_column_x_in(width, height, safe);
        let stage = if let Some(request) = self.stage_request.as_ref() {
            (!request.from_mode.is_source() && !request.to_mode.is_source()).then_some(request.from)
        } else {
            self.motion
                .stage
                .as_ref()
                .filter(|motion| motion.active(now) && motion.touches_wide())
                .map(|motion| motion.sample(now))
        }
        .filter(|geometry| geometry.is_valid());
        let mut column_x = split_x;
        if let Some(geometry) = stage {
            column_x = geometry.cover.x;
        }
        let shared_hidden = stage.is_some() || dock_shared || preparing;

        // 对齐位置同样按 100vh 的封面中线计算：下拉手势只改变卡片可见
        // 区域，不应每帧改写 alignPosition（那会触发整段歌词重新布局）。
        let stable_cover = crate::layout_morph::wide_cover_size_in(width, height, safe);
        let stable_cover_top = crate::layout_morph::wide_cover_top_in(width, height, safe);
        let align = ((stable_cover_top + stable_cover * 0.5) / stable_h).clamp(0.05, 0.95);
        if (self.lyric_align - align).abs() > 0.0005 {
            self.lyric_align = align;
            self.lyric_view.update(cx, |view, _| {
                view.set_player_config(LyricPlayerConfig {
                    align_anchor: AlignAnchor::Center,
                    align_position: align,
                    enable_blur: !self.no_blur,
                    ..LyricPlayerConfig::default()
                });
            });
        }
        // —— 底部控件的完整布局先算出来；闲置居中需要信息行底边。 ——
        let label_font = (height * 0.012).max(12.8);
        let btn = stage_button_size(cover);
        let volume_h = if stage_volume_visible(height) {
            STAGE_VOLUME_H
        } else {
            0.0
        };
        let gap_count = if volume_h > 0.0 { 4 } else { 3 };
        let controls_layout = stage_controls_layout(
            controls_top,
            controls_h,
            amll_info_height(self.viewport_width, height),
            gap_count,
            column_x,
            cover,
            btn,
            volume_h,
            bottom_rect,
        );
        // 闲置收起后保留可见组（顶部把手 → 封面/信息）整体居中：只做刚体
        // 平移，组内间距仍是完整布局的设计值。进度、传输、音量与底栏跟着
        // 同一下移量走，并由滤镜统一隐藏。
        let pill_top = safe.top + drag + gap + 16.0;
        let idle_shift = if self.shared_stage_active(now) {
            0.0
        } else {
            self.stage_idle_shift(now, height, pill_top, controls_layout.info_bottom)
        };
        let controls_layout = controls_layout.translated_y(idle_shift);

        // —— 顶部窗口拖动带：整条空白头部都可拖动窗口（AMLL drag-area）。
        //    中间与封面同宽的区域是下拉关闭把手，其余宽度用来移动窗口。
        // Dock→全屏的位移由外层卡片承担，页面内部不再二次偏移。
        let sheet_offset = 0.0;
        let drag_band = (!self.eq_open).then(|| {
            Self::window_drag_area(
                div()
                    .id("immersive-drag-band")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(pill_top + 8.0))
                    .cursor(CursorStyle::OpenHand),
            )
        });

        // 下拉关闭把手：与封面同宽的整块区域（含 pill 所在的顶部），
        // occlude 掉下层的窗口拖动带。封面区域不再只响应小白条，
        // 而是像拖动小白条一样整块下拉关闭。EQ 覆盖层打开时不启用，
        // 避免顶部的 EQ 控件被手势抢走。闲置居中时把手跟着 pill 下移。
        let handle_w = cover.max(120.0).min(width);
        let handle_top = (pill_top - 20.0).max(0.0) + idle_shift;
        let handle_left = (column_x + cover * 0.5 - handle_w / 2.0).max(0.0);
        let dismiss_handle = (!self.eq_open).then(|| {
            div()
                .id("immersive-dismiss-handle")
                .absolute()
                .top(px(handle_top))
                .left(px(handle_left))
                .w(px(handle_w))
                .h(px(56.0))
                .cursor(CursorStyle::PointingHand)
                .occlude()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|app, event: &MouseDownEvent, _, cx| {
                        app.begin_sheet_drag(
                            f32::from(event.position.y),
                            SheetDragSource::Pill,
                            cx,
                        );
                    }),
                )
                .child(self.amll_pill(now, handle_w / 2.0, 20.0, "immersive-pill", cover))
        });

        // —— 静态封面 / 信息列；底部控件单独成组 ——
        let info_column = div()
            .absolute()
            .left(px(column_x))
            .top(px(cover_top + idle_shift))
            .w(px(cover))
            .child(self.amll_player_column(
                now,
                cover,
                height,
                !dock_shared,
                visual,
                shared_hidden,
                !shared_hidden,
                window,
                cx,
            ));
        let bottom_row = div()
            .w(px(bottom_rect.w))
            .h(px(bottom_rect.h))
            .opacity(1.0 - dock_opacity)
            .child(self.immersive_bottom_row(bottom_rect.w, cx))
            .into_any_element();
        let controls_group = self.stage_controls_group(
            controls_layout,
            height,
            label_font,
            btn,
            visual,
            bottom_row,
            cx,
        );

        // —— 与宽屏「显示歌词」完全相同的右侧内容区：歌词 / 队列 /
        // 音频详情共用这一块矩形，只有「仅显示主内容」走紧凑布局收起它。
        // 左端跟随卡片移动，宽高固定为窗口几何，拖动时不重新排版内容。
        let panel_w = (stable_lyric_col_w - stable_lyric_pad).max(1.0);
        let side_content = if let Some(transition) = content_transition {
            let (from_opacity, to_opacity) = content_opacities.unwrap_or((1.0, 0.0));
            let t = transition.progress(now);
            let to = self.render_wide_side_content(transition.to, panel_w, shared_hidden, cx);
            if transition.from_layout == immersive_layout::ImmersiveLayout::WideSplit {
                let from =
                    self.render_wide_side_content(transition.from, panel_w, shared_hidden, cx);
                let drift = 10.0;
                div()
                    .size_full()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(-drift * t))
                            .size_full()
                            .opacity(from_opacity)
                            .child(from),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(drift * (1.0 - t)))
                            .size_full()
                            .opacity(to_opacity)
                            .child(to),
                    )
                    .into_any_element()
            } else {
                // 紧凑 → 宽屏分栏入场：右侧面板从右轻滑 28px 并淡入，与左列滑移同步。
                let enter_x = 28.0 * (1.0 - t);
                div()
                    .size_full()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left(px(enter_x))
                            .top_0()
                            .size_full()
                            .opacity(to_opacity)
                            .child(to),
                    )
                    .into_any_element()
            }
        } else {
            self.render_wide_side_content(self.stage_view, panel_w, shared_hidden, cx)
        };
        let lyric_enter_x = content_transition
            .filter(|transition| transition.from_layout.is_compact())
            .map(|transition| 24.0 * (1.0 - transition.progress(now)))
            .unwrap_or(0.0);
        let right_area = div()
            .absolute()
            .left(px(lyric_left))
            .top(px(safe.top))
            .w(px(stable_lyric_col_w))
            .h(px(stable_h))
            .pr(px(stable_lyric_pad))
            .child(
                div()
                    .absolute()
                    .left(px(lyric_enter_x))
                    .top_0()
                    .size_full()
                    .child(self.lyric_view.clone()),
            )
            .child(side_content);

        let sheet = div()
            .id("immersive-sheet")
            .absolute()
            .left_0()
            .top(px(sheet_offset))
            .w(px(width))
            .h(px(height))
            .opacity(1.0)
            .overflow_hidden()
            .bg(gpui::black())
            .child(right_area)
            .child(gpui::batch_layer(info_column))
            .child(gpui::batch_layer(controls_group))
            .when_some(drag_band, |sheet, band| sheet.child(band))
            .when_some(dismiss_handle, |sheet, handle| sheet.child(handle));

        let root = div()
            .key_context("ChordialImmersive")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|app, _: &ExitImmersive, window, cx| {
                app.handle_immersive_back(window, cx);
            }))
            .on_action(cx.listener(|app, _: &TogglePortrait, _, cx| {
                if app.motion.dock_collapsing {
                    app.enter_immersive(cx);
                } else {
                    app.exit_immersive(cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|app, _: &ToggleEqualizer, _, cx| {
                if app.eq_open {
                    app.close_eq(cx);
                } else {
                    app.open_eq(cx);
                }
            }))
            .on_action(cx.listener(|app, _: &PlayPause, _, cx| app.toggle_playback(cx)))
            .on_action(cx.listener(|app, _: &NextTrack, _, cx| app.play_next(cx)))
            .on_action(cx.listener(|app, _: &PrevTrack, _, cx| app.play_prev(cx)))
            .on_action(cx.listener(|app, _: &PlayFirst, _, cx| app.play_first(cx)))
            .on_mouse_move(cx.listener(move |app, event: &MouseMoveEvent, _, cx| {
                let y = f32::from(event.position.y);
                match event.pressed_button {
                    Some(gpui::MouseButton::Left) => app.update_sheet_drag(y, cx),
                    None if app
                        .sheet_drag
                        .as_ref()
                        .is_some_and(|drag| !drag.animating(Instant::now())) =>
                    {
                        app.release_sheet_drag(y, height, cx);
                    }
                    _ => {}
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(move |app, event: &MouseUpEvent, _, cx| {
                    if app.sheet_drag.is_some() {
                        app.release_sheet_drag(f32::from(event.position.y), height, cx);
                    }
                }),
            )
            .size_full()
            .relative()
            .overflow_hidden();
        root.child(sheet).into_any_element()
    }
}

#[cfg(test)]
mod stage_controls_tests {
    use super::*;
    use crate::layout_morph::immersive_lyric_padding;

    fn bottom_rect(x: f32, y: f32, w: f32) -> StageRect {
        StageRect { x, y, w, h: 40.0 }
    }

    #[test]
    fn wide_lyric_text_fades_without_fading_the_background() {
        assert_eq!(
            wide_lyric_text_opacity(StageView::Queue, None, 0.0, 0.0),
            0.0
        );
        assert_eq!(
            wide_lyric_text_opacity(StageView::Audio, None, 0.0, 0.0),
            0.0
        );
        assert_eq!(
            wide_lyric_text_opacity(StageView::Lyrics, None, 0.0, 0.0),
            1.0
        );

        let transition = immersive_layout::StageViewTransition::new(
            StageView::Lyrics,
            StageView::Queue,
            immersive_layout::ImmersiveLayout::WideSplit,
            immersive_layout::ImmersiveLayout::WideSplit,
            Default::default(),
            Instant::now(),
        );
        assert_eq!(
            wide_lyric_text_opacity(StageView::Queue, Some(&transition), 0.4, 0.6),
            0.4
        );
    }

    #[test]
    fn controls_keep_fixed_rows_and_one_shared_group() {
        let layout = stage_controls_layout(
            300.0,
            300.0,
            100.0,
            3,
            10.0,
            200.0,
            40.0,
            40.0,
            bottom_rect(0.0, 700.0, 300.0),
        );

        assert_eq!(layout.progress.y, 300.0 + 100.0 + (300.0 - 225.2) / 3.0);
        assert_eq!(layout.info_bottom, 400.0);
        assert_eq!(layout.progress.h, 45.2);
        assert_eq!(layout.transport.h, 40.0);
        assert_eq!(layout.volume.h, 40.0);
        assert_eq!(layout.group.y, layout.progress.y);
        assert_eq!(layout.group.y + layout.group.h, 740.0);
        assert!(layout.contains(layout.progress));
        assert!(layout.contains(layout.transport));
        assert!(layout.contains(layout.volume));
        assert!(layout.contains(layout.bottom_row));
    }

    #[test]
    fn group_expands_to_cover_a_wider_bottom_row() {
        let layout = stage_controls_layout(
            300.0,
            200.0,
            80.0,
            3,
            200.0,
            180.0,
            40.0,
            40.0,
            bottom_rect(20.0, 700.0, 500.0),
        );

        assert_eq!(layout.group.x, 20.0);
        assert_eq!(layout.group.w, 500.0);
    }

    #[test]
    fn idle_shift_is_rigid_and_centers_the_surviving_group() {
        // 截图尺寸 1586×1056：封面态闲置后，保留下来的「把手 → 信息」组
        // 中点落到窗口中心，且进度/传输/音量/底栏之间的设计间距不变。
        let (w, h) = (1586.0, 1056.0);
        let cover = crate::layout_morph::wide_cover_size(w, h);
        let cover_top = crate::layout_morph::wide_cover_top(w, h);
        let bottom = stage_bottom_rect(w, h, true, stable_lyric_pad(w, h));
        let controls_top = cover_top + cover + COMPACT_COVER_GAP;
        let controls_h = (bottom.y - controls_top).max(0.0);
        let volume_h = if stage_volume_visible(h) {
            STAGE_VOLUME_H
        } else {
            0.0
        };
        let gap_count = if volume_h > 0.0 { 4 } else { 3 };
        let layout = stage_controls_layout(
            controls_top,
            controls_h,
            amll_info_height(w, h),
            gap_count,
            crate::layout_morph::wide_column_x(w, h),
            cover,
            stage_button_size(cover),
            volume_h,
            bottom,
        );
        // 与 render_immersive_wide 的 pill_top 公式一致。
        let pill_top = (h - cover - 76.0).max(0.0) * 0.12 + 8.0 + 16.0;
        let shift = crate::layout_morph::idle_chrome_shift(h, pill_top, layout.info_bottom);
        assert!(shift > 0.0);
        let moved = layout.translated_y(shift);

        let old_gap = layout.transport.y - (layout.progress.y + layout.progress.h);
        let new_gap = moved.transport.y - (moved.progress.y + moved.progress.h);
        assert!((old_gap - new_gap).abs() < 1e-4);
        let old_row_gap = layout.transport.y - layout.progress.y;
        let new_row_gap = moved.transport.y - moved.progress.y;
        assert!((old_row_gap - new_row_gap).abs() < 1e-4);
        let center = ((pill_top + shift) + moved.info_bottom) * 0.5;
        assert!((center - h * 0.5).abs() < 1e-3);
    }

    #[test]
    fn vertical_lyrics_header_lyrics_and_controls_share_one_column() {
        // 强制竖屏的横向窗口是错位最明显的场景：顶栏曾贴窗口左缘
        // （1.75em），控件却是 0.55H 的居中列。三者必须共用同一条列。
        for (w, h) in [(400.0, 800.0), (809.0, 523.0), (1200.0, 800.0)] {
            let g = vertical_lyrics_geometry(w, h);
            let pad = immersive_lyric_padding(w, h);
            assert!((g.header_left - g.left).abs() < 0.01, "{w}x{h}");
            assert!((g.header_w - g.content_w).abs() < 0.01, "{w}x{h}");
            // 歌词正文左缘 = 视口左缘 + 1em padding；右缘同样减去 padding。
            assert!((g.left - pad).abs() < 0.01, "{w}x{h}");
            assert!((g.left + g.content_w - (w - pad)).abs() < 0.01, "{w}x{h}");
            assert!(g.info_w > 0.0);

            let bottom = StageRect {
                x: g.left,
                y: h - crate::layout_morph::COMPACT_BOTTOM - crate::layout_morph::COMPACT_DOCK_H,
                w: g.content_w,
                h: 40.0,
            };
            let layout = stage_controls_layout(
                g.controls_top,
                g.controls_h,
                0.0,
                g.gap_count,
                g.left,
                g.content_w,
                g.btn,
                g.volume_h,
                bottom,
            );
            let transport_end = layout.transport.y + layout.transport.h;
            let mut gaps = vec![
                layout.progress.y - g.controls_top,
                layout.transport.y - (layout.progress.y + layout.progress.h),
            ];
            if g.volume_h > 0.0 {
                gaps.push(layout.volume.y - transport_end);
                gaps.push(bottom.y - (layout.volume.y + layout.volume.h));
            } else {
                // 音量行高度为 0 时它正好落在底栏顶边，传输行到
                // 底栏之间只保留一道 gap。
                gaps.push(bottom.y - transport_end);
            }
            assert_eq!(gaps.len(), g.gap_count as usize, "{w}x{h}");
            for gap in &gaps {
                assert!(
                    (gap - gaps[0]).abs() < 0.01,
                    "{w}x{h}: gaps not even: {gaps:?}"
                );
                assert!(*gap >= 5.9, "{w}x{h}: cramped gap {gap}");
            }
            assert_eq!(
                g.volume_h > 0.0,
                h >= crate::layout_morph::STAGE_VOLUME_MIN_H
            );
            assert!(g.lyric_bottom > g.lyric_top);
            assert!((g.lyric_bottom - layout.progress.y).abs() > 0.0);
        }
    }

    #[test]
    fn compact_lyric_text_fades_across_compact_and_cross_layout_transitions() {
        let now = Instant::now();
        let enter_lyrics = immersive_layout::StageViewTransition::new(
            StageView::MainOnly,
            StageView::Lyrics,
            immersive_layout::ImmersiveLayout::CompactArt,
            immersive_layout::ImmersiveLayout::CompactLyrics,
            Default::default(),
            now,
        );
        assert_eq!(
            compact_lyric_text_opacity(
                immersive_layout::ImmersiveLayout::CompactLyrics,
                Some(&enter_lyrics),
                0.7,
                0.35,
            ),
            0.35
        );

        let leave_wide_lyrics = immersive_layout::StageViewTransition::new(
            StageView::Lyrics,
            StageView::MainOnly,
            immersive_layout::ImmersiveLayout::WideSplit,
            immersive_layout::ImmersiveLayout::CompactArt,
            Default::default(),
            now,
        );
        assert_eq!(
            compact_lyric_text_opacity(
                immersive_layout::ImmersiveLayout::CompactArt,
                Some(&leave_wide_lyrics),
                0.42,
                0.58,
            ),
            0.42
        );
    }

    #[test]
    fn short_narrow_compact_art_preserves_usable_control_width() {
        let (w, h) = (360.0, 520.0);
        let safe = crate::responsive::SafeArea::default();
        let cover = crate::layout_morph::compact_cover_size_in(w, h, safe);
        let left = (w - cover) * 0.5;
        let layout = compact_art_controls_layout_in(w, h, left, cover, safe);
        assert!(
            layout.bottom_row.w >= 260.0,
            "bottom_row.w={}",
            layout.bottom_row.w
        );
        assert!(layout.bottom_row.x >= 0.0);
        assert!(layout.bottom_row.x + layout.bottom_row.w <= w + 0.01);
    }
}
