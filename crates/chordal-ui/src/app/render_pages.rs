//! 整页主内容：音源页 / 管理音源 / 二级编辑 / 本地与订阅歌单。
//!
//! 这些页面覆盖在“曲库三栏”之上，侧栏和 Dock 保持不变。页面只负责展示与
//! 发出动作；持久化、实例注册与歌单写入都在 `source_ops` / `playlist_ops`。

use super::*;
use chordal_core::playlist::{PlaylistKind, PlaylistMutation};

const PAGE_MAX_W: f32 = 1180.0;

fn page_scroll(
    theme: &Theme,
    content: AnyElement,
    max_w: f32,
    scroll: &gpui::ScrollHandle,
    compact: bool,
) -> AnyElement {
    div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .bg(theme.surface)
        .overflow_hidden()
        .child(
            div()
                .id("main-page-scroll")
                .size_full()
                .track_scroll(scroll)
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .max_w(px(max_w))
                        .mx_auto()
                        .px(px(if compact { 16.0 } else { 30.0 }))
                        .pt(px(if compact { 12.0 } else { 22.0 }))
                        .pb(px(if compact { 92.0 } else { 120.0 }))
                        .child(content),
                ),
        )
        .into_any_element()
}

fn back_row(
    theme: &Theme,
    label: &'static str,
    compact: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("page-back-{label}")))
        .h(px(if compact { 40.0 } else { 28.0 }))
        .px(px(if compact { 10.0 } else { 8.0 }))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .cursor_pointer()
        .text_size(px(10.5))
        .text_color(theme.text_dim)
        .hover(|s| s.bg(theme.hover).text_color(theme.text))
        .child(crate::icons::icon(
            crate::icons::Icon::ChevronLeft,
            11.0,
            theme.text_faint,
        ))
        .child(label)
        .on_click(on_click)
        .into_any_element()
}

fn page_header(
    theme: &Theme,
    eyebrow: String,
    title: String,
    subtitle: String,
    actions: AnyElement,
    compact: bool,
) -> AnyElement {
    div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(24.0))
        .when(compact, |d| d.flex_col().items_start().gap(px(12.0)))
        .child(
            div()
                .min_w(px(0.0))
                .when(compact, |d| d.w_full())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child(SharedString::from(eyebrow)),
                )
                .child(
                    div()
                        .text_size(px(26.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .text_ellipsis()
                        .child(SharedString::from(title)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_faint)
                        .text_ellipsis()
                        .child(SharedString::from(subtitle)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .when(compact, |d| d.w_full())
                .child(actions),
        )
        .into_any_element()
}

/// 带柔和色调的图标徽章：用于源 Hero、统计卡、状态卡。
fn icon_badge(theme: &Theme, icon: crate::icons::Icon, size: f32, tint: gpui::Hsla) -> AnyElement {
    let dark = theme.is_dark();
    div()
        .size(px(size))
        .flex_none()
        .rounded(px((size * 0.26).max(7.0)))
        .border_1()
        .border_color(tint.opacity(if dark { 0.26 } else { 0.16 }))
        .bg(tint.opacity(if dark { 0.20 } else { 0.10 }))
        .flex()
        .items_center()
        .justify_center()
        .child(crate::icons::icon(icon, size * 0.5, tint))
        .into_any_element()
}

/// 状态胶囊：小圆点 + 文案，颜色承担语义（绿=就绪 / 灰=关闭 / 蓝=等待）。
fn status_pill(theme: &Theme, text: impl Into<SharedString>, color: gpui::Hsla) -> AnyElement {
    let dark = theme.is_dark();
    div()
        .h(px(22.0))
        .px(px(9.0))
        .flex_none()
        .rounded(px(11.0))
        .border_1()
        .border_color(color.opacity(if dark { 0.34 } else { 0.22 }))
        .bg(color.opacity(if dark { 0.20 } else { 0.10 }))
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(div().size(px(5.0)).rounded(px(3.0)).bg(color))
        .child(
            div()
                .text_size(px(9.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(color)
                .child(text.into()),
        )
        .into_any_element()
}

/// 源页面顶部统一 Hero：图标徽章 + 标题 + 描述 + 状态 + 操作。
#[allow(clippy::too_many_arguments)] // 内容、状态与操作都是独立渲染片段。
fn source_hero(
    theme: &Theme,
    icon: crate::icons::Icon,
    eyebrow: &'static str,
    title: String,
    description: String,
    status: AnyElement,
    actions: AnyElement,
    compact: bool,
) -> AnyElement {
    div()
        .mt(px(12.0))
        .p(px(18.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface_alt)
        .flex()
        .items_center()
        .gap(px(14.0))
        .when(compact, |d| {
            d.flex_col().items_start().gap(px(12.0)).p(px(14.0))
        })
        .child(icon_badge(theme, icon, 48.0, theme.text))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .when(compact, |d| d.w_full())
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(9.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child(eyebrow),
                )
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .text_ellipsis()
                        .child(SharedString::from(title)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_dim)
                        .text_ellipsis()
                        .child(SharedString::from(description)),
                ),
        )
        .child(div().when(compact, |d| d.w_full()).child(status))
        .child(div().when(compact, |d| d.w_full()).child(actions))
        .into_any_element()
}

/// 推荐曲目/歌单的封面占位：按文本生成稳定的柔和色块 + 首字，
/// 不触发网络请求，也让列表有封面节奏。
fn cover_thumb(theme: &Theme, seed: &str, size: f32) -> AnyElement {
    let palette = [
        theme.playing,
        theme.ok,
        theme.warn,
        theme.accent,
        theme.text_dim,
    ];
    let hash: usize = seed
        .bytes()
        .enumerate()
        .map(|(index, byte)| byte as usize * (index + 1))
        .sum();
    let tint = palette[hash % palette.len()];
    let glyph = seed
        .chars()
        .next()
        .map(|char| char.to_string())
        .unwrap_or_else(|| "♪".into());
    let dark = theme.is_dark();
    div()
        .size(px(size))
        .flex_none()
        .rounded(px((size * 0.22).max(4.0)))
        .border_1()
        .border_color(tint.opacity(if dark { 0.28 } else { 0.18 }))
        .bg(tint.opacity(if dark { 0.22 } else { 0.12 }))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_size(px((size * 0.38).max(9.0)))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tint)
                .child(SharedString::from(glyph)),
        )
        .into_any_element()
}

/// 内容面板：推荐区块/目录列表的统一卡片容器。
fn content_panel(theme: &Theme, content: impl gpui::IntoElement) -> AnyElement {
    div()
        .mt(px(6.0))
        .p(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface_alt)
        .child(content)
        .into_any_element()
}

/// 带竖线标记的章节标题，比纯文字更适合面板化布局。
fn section_title_v2(theme: &Theme, title: &'static str, meta: Option<String>) -> AnyElement {
    div()
        .h(px(30.0))
        .mt(px(20.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(13.0))
                        .rounded(px(2.0))
                        .bg(theme.text_dim),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title),
                ),
        )
        .children(meta.map(|meta| {
            div()
                .text_size(px(9.5))
                .text_color(theme.text_faint)
                .child(SharedString::from(meta))
        }))
        .into_any_element()
}

/// 面板内部的紧凑标题（无外侧上边距）。
fn section_title_flat(theme: &Theme, title: &'static str, meta: Option<String>) -> AnyElement {
    div()
        .h(px(24.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(title),
        )
        .children(meta.map(|meta| {
            div()
                .text_size(px(9.5))
                .text_color(theme.text_faint)
                .child(SharedString::from(meta))
        }))
        .into_any_element()
}

/// 统计卡：图标 + 标签 + 大数值 + 说明 + 底部色条。
fn stat_tile(
    theme: &Theme,
    label: &'static str,
    value: String,
    hint: &'static str,
    icon: crate::icons::Icon,
    tint: gpui::Hsla,
) -> AnyElement {
    let dark = theme.is_dark();
    div()
        .flex_1()
        .min_w(px(120.0))
        .p(px(13.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface_alt)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .child(
                    div()
                        .size(px(22.0))
                        .rounded(px(6.0))
                        .bg(tint.opacity(if dark { 0.20 } else { 0.11 }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(crate::icons::icon(icon, 12.0, tint)),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child(label),
                ),
        )
        .child(
            div()
                .text_size(px(23.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(SharedString::from(value)),
        )
        .child(
            div()
                .text_size(px(9.0))
                .text_color(theme.text_faint)
                .child(hint),
        )
        .child(
            div()
                .mt(px(2.0))
                .h(px(2.0))
                .w(px(28.0))
                .rounded(px(1.0))
                .bg(tint.opacity(if dark { 0.55 } else { 0.40 })),
        )
        .into_any_element()
}

fn source_toggle(
    theme: &Theme,
    on: bool,
    id: SourceId,
    weak: gpui::WeakEntity<ChordialApp>,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("page-source-switch-{}", id.0)))
        .w(px(44.0))
        .h(px(44.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(
            div()
                .w(px(34.0))
                .h(px(19.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(if on {
                    theme.accent
                } else {
                    theme.border_strong
                })
                .bg(if on { theme.accent } else { theme.active })
                .relative()
                .child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(px(if on { 15.0 } else { 1.0 }))
                        .size(px(15.0))
                        .rounded(px(8.0))
                        .bg(if on { theme.on_accent } else { theme.surface }),
                ),
        )
        .on_click(move |_, _, cx| {
            let id = id.clone();
            let _ = weak.update(cx, |app, cx| {
                let enabled = app.source_is_enabled(&id);
                app.set_source_enabled(&id, !enabled, cx);
            });
        })
        .into_any_element()
}

fn status_line(
    self_: &ChordialApp,
    config: &SourceInstanceConfig,
    id: &SourceId,
    cx: &App,
) -> (String, gpui::Hsla) {
    let status = self_.source_status(id);
    if !config.enabled {
        return ("已关闭 · 保留设置".into(), self_.theme_faint(cx));
    }
    match status {
        SourceStatus::Loaded => {
            if config.is_local() {
                let tracks = cx
                    .global::<Globals>()
                    .local_sources
                    .get(id)
                    .map(|local| local.stats().tracks)
                    .unwrap_or(0);
                (format!("已就绪 · {tracks} 首"), self_.theme_ok(cx))
            } else {
                let account = self_
                    .registry
                    .get(id)
                    .and_then(|source| source.account().map(|account| account.account_state()));
                match account {
                    Some(AccountState::LoggedIn(profile)) => {
                        (format!("已连接 · {}", profile.nickname), self_.theme_ok(cx))
                    }
                    Some(AccountState::LoggedOut) => {
                        ("已连接 · 未登录".into(), self_.theme_warn(cx))
                    }
                    Some(AccountState::Unknown) => ("已连接 · 校验中".into(), self_.theme_warn(cx)),
                    _ => ("已连接".into(), self_.theme_ok(cx)),
                }
            }
        }
        SourceStatus::Failed(error) => (
            format!("加载失败 · {}", truncate(&error, 42)),
            self_.theme_danger(cx),
        ),
        SourceStatus::Registered => ("未加载 · 可到音源页启用".into(), self_.theme_faint(cx)),
    }
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit).collect();
    out.push('…');
    out
}

fn relative_time(ms: u64) -> String {
    if ms == 0 {
        return "尚未同步".into();
    }
    let now = crate::playlists::now_ms();
    let delta = now.saturating_sub(ms);
    if delta < 60_000 {
        "刚刚".into()
    } else if delta < 3_600_000 {
        format!("{} 分钟前", delta / 60_000)
    } else if delta < 86_400_000 {
        format!("{} 小时前", delta / 3_600_000)
    } else {
        format!("{} 天前", delta / 86_400_000)
    }
}

/// 推荐流区块的提示/空态行。
fn feed_note(theme: &Theme, text: impl Into<SharedString>, danger: bool) -> AnyElement {
    div()
        .py(px(10.0))
        .px(px(6.0))
        .text_size(px(10.5))
        .text_color(if danger {
            theme.danger
        } else {
            theme.text_faint
        })
        .child(text.into())
        .into_any_element()
}

/// 推荐曲目区块：最多展示 8 首，点击把整段推荐作为队列播放。
#[allow(clippy::too_many_arguments)] // 数据、加载态与点击上下文作为一组渲染参数。
fn feed_track_section(
    theme: &Theme,
    title: &'static str,
    hint: String,
    tracks: &[Track],
    queue: Arc<Vec<Track>>,
    error: Option<&SharedString>,
    loading: bool,
    empty_hint: &'static str,
    limit: usize,
    source: &SourceId,
    kind: SourceFeedKind,
    weak: &gpui::WeakEntity<ChordialApp>,
) -> AnyElement {
    let mut block = div().flex().flex_col();
    block = block.child(section_title_flat(theme, title, Some(hint)));
    if loading && tracks.is_empty() {
        return block
            .child(feed_note(theme, "正在加载…", false))
            .into_any_element();
    }
    if let Some(error) = error {
        return block
            .child(feed_note(theme, error.clone(), false))
            .into_any_element();
    }
    if tracks.is_empty() {
        return block
            .child(feed_note(theme, empty_hint, false))
            .into_any_element();
    }
    for (index, track) in tracks.iter().take(limit).enumerate() {
        let weak = weak.clone();
        let queue = queue.clone();
        let source = source.clone();
        let artist = track
            .artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let duration = track
            .duration_ms
            .map(fmt_ms)
            .unwrap_or_else(|| "--:--".into());
        let seed = if track.title.is_empty() {
            "♪"
        } else {
            track.title.as_str()
        };
        block = block.child(
            div()
                .id(SharedString::from(format!("feed-track-{title}-{index}")))
                .h(px(46.0))
                .px(px(6.0))
                .rounded(px(7.0))
                .flex()
                .items_center()
                .gap(px(11.0))
                .hover(|s| s.bg(theme.hover))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.play_feed_tracks(&source, kind, queue.clone(), index, cx);
                    });
                })
                .child(
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(format!("{:02}", index + 1))),
                )
                .child(cover_thumb(theme, seed, 32.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text)
                                .text_ellipsis()
                                .child(SharedString::from(track.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .text_ellipsis()
                                .child(SharedString::from(artist)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(duration)),
                ),
        );
    }
    block.into_any_element()
}

/// 推荐歌单区块：点击打开集合页，可在集合页内订阅到「我的歌单」。
#[allow(clippy::too_many_arguments)] // 数据、加载态与点击上下文作为一组渲染参数。
fn feed_collection_section(
    theme: &Theme,
    title: &'static str,
    hint: String,
    collections: &[CollectionSummary],
    error: Option<&SharedString>,
    loading: bool,
    empty_hint: &'static str,
    limit: usize,
    weak: &gpui::WeakEntity<ChordialApp>,
) -> AnyElement {
    let mut block = div().flex().flex_col();
    block = block.child(section_title_flat(theme, title, Some(hint)));
    if loading && collections.is_empty() {
        return block
            .child(feed_note(theme, "正在加载…", false))
            .into_any_element();
    }
    if let Some(error) = error {
        return block
            .child(feed_note(theme, error.clone(), false))
            .into_any_element();
    }
    if collections.is_empty() {
        return block
            .child(feed_note(theme, empty_hint, false))
            .into_any_element();
    }
    for (index, summary) in collections.iter().take(limit).enumerate() {
        let weak = weak.clone();
        let click_summary = summary.clone();
        let element_id = SharedString::from(format!("feed-collection-{title}-{}", summary.id.id));
        let title_text = SharedString::from(summary.title.clone());
        let creator_text = SharedString::from(
            summary
                .creator
                .clone()
                .filter(|creator| !creator.trim().is_empty())
                .unwrap_or_else(|| format!("#{}", index + 1)),
        );
        let count_text = SharedString::from(
            summary
                .track_count
                .map(|count| count.to_string())
                .unwrap_or_default(),
        );
        block = block.child(
            div()
                .id(element_id)
                .h(px(48.0))
                .px(px(6.0))
                .rounded(px(7.0))
                .flex()
                .items_center()
                .gap(px(11.0))
                .hover(|s| s.bg(theme.hover))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let summary = click_summary.clone();
                    let _ = weak.update(cx, |app, cx| {
                        app.page = None;
                        app.open_collection(summary.id.clone(), summary.title.clone(), cx);
                    });
                })
                .child(cover_thumb(theme, summary.title.as_str(), 36.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text)
                                .text_ellipsis()
                                .child(title_text),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .text_ellipsis()
                                .child(creator_text),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child(count_text),
                ),
        );
    }
    block.into_any_element()
}

/// 推荐入口卡片：专辑图 + 名称 + 描述 + 曲数，点开进入详情列表。
/// 4 个入口横向排列，避免把完整曲目直接铺在源页面里。
#[allow(clippy::too_many_arguments)] // 卡片内容、配色与点击上下文都是独立渲染参数。
fn feed_entry_card(
    theme: &Theme,
    cover_seed: &str,
    title: &'static str,
    desc: String,
    count: String,
    accent: gpui::Hsla,
    weak: &gpui::WeakEntity<ChordialApp>,
    source: SourceId,
    kind: SourceFeedKind,
    compact: bool,
) -> AnyElement {
    let weak_click = weak.clone();
    div()
        .id(SharedString::from(format!("feed-entry-{kind:?}")))
        .w_full()
        .when(!compact, |d| d.w(px(268.0)))
        .h(px(92.0))
        .flex_none()
        .p(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface_alt)
        .flex()
        .items_center()
        .gap(px(11.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover).border_color(theme.border_strong))
        .on_click(move |_, _, cx| {
            let _ = weak_click.update(cx, |app, cx| {
                app.open_feed_detail(source.clone(), kind, cx);
            });
        })
        .child(
            div()
                .relative()
                .child(cover_thumb(theme, cover_seed, 64.0))
                .child(
                    div()
                        .absolute()
                        .right(px(-3.0))
                        .bottom(px(-3.0))
                        .size(px(20.0))
                        .rounded(px(10.0))
                        .border_2()
                        .border_color(theme.surface_alt)
                        .bg(accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(crate::icons::icon(
                            crate::icons::Icon::ChevronRight,
                            10.0,
                            theme.on_accent,
                        )),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .text_ellipsis()
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(theme.text_faint)
                        .text_ellipsis()
                        .child(SharedString::from(desc)),
                )
                .child(div().mt(px(2.0)).child(status_pill(theme, count, accent))),
        )
        .into_any_element()
}

impl ChordialApp {
    fn theme_ok(&self, cx: &App) -> gpui::Hsla {
        Theme::get(cx).ok
    }
    fn theme_warn(&self, cx: &App) -> gpui::Hsla {
        Theme::get(cx).warn
    }
    fn theme_danger(&self, cx: &App) -> gpui::Hsla {
        Theme::get(cx).danger
    }
    fn theme_faint(&self, cx: &App) -> gpui::Hsla {
        Theme::get(cx).text_faint
    }

    pub(super) fn render_main_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx).clone();
        match self.page.clone() {
            Some(MainPage::Source(id)) => self.render_source_page(&id, &theme, cx),
            Some(MainPage::ManageSources) => self.render_source_manager(&theme, cx),
            Some(MainPage::NewSource) => self.render_new_source(&theme, cx),
            Some(MainPage::EditSource(id)) => self.render_source_edit(&id, &theme, cx),
            Some(MainPage::Playlist(id)) => self.render_playlist_page(&id, &theme, cx),
            Some(MainPage::CachedMusic) => self.render_cached_music_page(&theme, cx),
            Some(MainPage::CachedTrack(id)) => self.render_cached_track_page(&id, &theme, cx),
            None => div().into_any_element(),
        }
    }

    fn render_cached_music_page(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.is_phone();
        let tracks = self.cached_tracks();
        let weak = cx.entity().downgrade();
        let mut actions = div().flex().items_center().gap(px(6.0));
        let weak_refresh = weak.clone();
        actions = actions.child(crate::widgets::icon_button(
            theme,
            crate::icons::icon(crate::icons::Icon::Refresh, 13.0, theme.text_dim),
            if compact { 40.0 } else { 30.0 },
            "刷新缓存列表",
            move |_, _, cx| {
                let _ = weak_refresh.update(cx, |app, cx| app.refresh_cached_music(cx));
            },
        ));
        if !tracks.is_empty() {
            let weak_play = weak.clone();
            actions = actions.child(crate::widgets::text_button_with_height(
                theme,
                "播放全部",
                true,
                if compact { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak_play.update(cx, |app, cx| app.play_cached_list(cx));
                },
            ));
        }
        let back = {
            let weak = weak.clone();
            back_row(theme, "返回曲库", compact, move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_main_page(cx));
            })
        };
        let body = if tracks.is_empty() {
            div()
                .h(px(320.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(crate::icons::icon(
                    crate::icons::Icon::Drive,
                    26.0,
                    theme.text_faint,
                ))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child("还没有缓存的音乐"),
                )
                .child(
                    div()
                        .max_w(px(360.0))
                        .text_size(px(11.0))
                        .line_height(px(17.0))
                        .text_align(gpui::TextAlign::Center)
                        .text_color(theme.text_faint)
                        .child("保持缓存存储测试模式开启，播放在线曲目后会自动缓存；点击曲目可查看详情。"),
                )
                .into_any_element()
        } else {
            div()
                .h(px(if compact { 480.0 } else { 560.0 }))
                .child(self.render_track_table(theme, tracks, QueueList::Cached, cx))
                .into_any_element()
        };
        let content = div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(back)
            .child(page_header(
                theme,
                "存储 · 测试模式".into(),
                "已缓存的音乐".into(),
                format!(
                    "{} 首 · 缓存音频可在音源关闭时播放，存为永久不会重复下载",
                    self.cached_music.len()
                ),
                actions.into_any_element(),
                compact,
            ))
            .child(body);
        page_scroll(
            theme,
            content.into_any_element(),
            PAGE_MAX_W,
            &self.main_page_scroll,
            compact,
        )
    }

    fn render_cached_track_page(
        &self,
        id: &chordal_core::model::TrackId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = self.is_phone();
        let weak = cx.entity().downgrade();
        let Some((index, item)) = self
            .cached_music
            .iter()
            .enumerate()
            .find(|(_, item)| &item.track.id == id)
        else {
            return page_scroll(
                theme,
                div()
                    .child("缓存文件已不存在，请返回列表刷新。")
                    .into_any_element(),
                PAGE_MAX_W,
                &self.main_page_scroll,
                compact,
            );
        };
        let track = &item.track;
        let artists = track
            .artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let album = track
            .album
            .as_ref()
            .map(|album| album.name.as_str())
            .unwrap_or("未知专辑");
        let source = match &track.origin {
            TrackOrigin::Remote { source } => self
                .registry
                .snapshot()
                .into_iter()
                .find(|slot| &slot.info.id == source)
                .map(|slot| slot.info.display_name)
                .unwrap_or_else(|| source.0.clone()),
            TrackOrigin::Local { .. } => "本地".into(),
        };
        let permanent = self.downloads.path_for(&track.id).is_some();
        let id = track.id.clone();
        let mut actions = div().flex().flex_wrap().items_center().gap(px(6.0));
        let weak_play = weak.clone();
        actions = actions.child(crate::widgets::text_button_with_height(
            theme,
            "播放",
            true,
            if compact { 40.0 } else { 30.0 },
            move |_, _, cx| {
                let _ = weak_play.update(cx, |app, cx| app.play_cached_track(index, cx));
            },
        ));
        let weak_save = weak.clone();
        let save_id = id.clone();
        actions = actions.child(crate::widgets::text_button_with_height(
            theme,
            if permanent {
                "已存为永久"
            } else {
                "存为永久"
            },
            false,
            if compact { 40.0 } else { 30.0 },
            move |_, _, cx| {
                let _ = weak_save.update(cx, |app, cx| {
                    app.save_cached_track_permanent(&save_id, cx);
                });
            },
        ));
        let detail_row = |label: &'static str, value: String| {
            div()
                .w_full()
                .py(px(11.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_faint)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text)
                        .child(value),
                )
                .into_any_element()
        };
        let details = div()
            .w_full()
            .rounded(px(12.0))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface_alt)
            .px(px(16.0))
            .flex()
            .flex_col()
            .child(detail_row("标题", track.title.clone()))
            .child(detail_row("艺人", artists))
            .child(detail_row("专辑", album.into()))
            .child(detail_row("音源", source))
            .child(detail_row("时长", fmt_ms(track.duration_ms.unwrap_or(0))))
            .child(detail_row(
                "缓存文件",
                format!(
                    "{} · {}",
                    item.format.to_uppercase(),
                    chordal_core::mem::format_bytes(item.size)
                ),
            ))
            .child(detail_row("曲目 ID", track.id.id.clone()))
            .child(detail_row(
                "永久保存位置",
                self.downloads.root().display().to_string(),
            ));
        let back = {
            let weak = weak.clone();
            back_row(theme, "返回缓存列表", compact, move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_main_page(cx));
            })
        };
        let content = div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(back)
            .child(page_header(
                theme,
                "缓存详情".into(),
                track.title.clone(),
                "查看缓存文件信息，或直接从缓存存为永久".to_string(),
                actions.into_any_element(),
                compact,
            ))
            .child(details);
        page_scroll(
            theme,
            content.into_any_element(),
            PAGE_MAX_W,
            &self.main_page_scroll,
            compact,
        )
    }

    // ================= 音源页 =================

    fn render_source_page(
        &self,
        id: &SourceId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(config) = self.source_config_by_id(&id.0) else {
            return page_scroll(
                theme,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child("音源实例不存在")
                    .into_any_element(),
                PAGE_MAX_W,
                &self.main_page_scroll,
                self.is_phone(),
            );
        };
        let weak = cx.entity().downgrade();
        let (status_text, status_color) = status_line(self, config, id, cx);
        let enabled = config.enabled;
        let is_local = config.is_local();

        let back = {
            let weak = weak.clone();
            back_row(theme, "返回曲库", self.is_phone(), move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_main_page(cx));
            })
        };
        let actions = {
            let weak_edit = weak.clone();
            let id_edit = id.clone();
            let weak_toggle = weak.clone();
            let id_toggle = id.clone();
            let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
            row = row.child(crate::widgets::text_button_with_height(
                theme,
                if enabled {
                    "关闭音源"
                } else {
                    "启用音源"
                },
                enabled,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak_toggle.update(cx, |app, cx| {
                        app.set_source_enabled(&id_toggle, !enabled, cx);
                    });
                },
            ));
            row = row.child(crate::widgets::text_button_with_height(
                theme,
                "编辑配置",
                false,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak_edit.update(cx, |app, cx| {
                        app.open_source_edit(id_edit.clone(), cx);
                    });
                },
            ));
            if is_local {
                let weak = weak.clone();
                let id = id.clone();
                row = row.child(crate::widgets::icon_button(
                    theme,
                    crate::icons::icon(crate::icons::Icon::Refresh, 13.0, theme.text_dim),
                    30.0,
                    "重新扫描",
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            let local = cx.global::<Globals>().local_sources.get(&id).cloned();
                            if let Some(local) = local {
                                app.spawn_library_scan_source(local, cx);
                            }
                        });
                    },
                ));
            }
            row.into_any_element()
        };

        let hero = source_hero(
            theme,
            if is_local {
                crate::icons::Icon::Drive
            } else {
                crate::icons::Icon::Cloud
            },
            "音乐来源",
            config.name.clone(),
            config.summary(),
            status_pill(theme, status_text, status_color),
            actions,
            self.is_phone(),
        );

        let body: AnyElement = if is_local {
            self.render_local_source_body(config, id, theme, cx)
        } else {
            self.render_remote_source_body(config, id, theme, cx)
        };

        let content = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(back)
            .child(hero)
            .child(body)
            .into_any_element();
        page_scroll(
            theme,
            content,
            PAGE_MAX_W,
            &self.main_page_scroll,
            self.is_phone(),
        )
    }

    fn render_local_source_body(
        &self,
        config: &SourceInstanceConfig,
        id: &SourceId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let local = cx.global::<Globals>().local_sources.get(id).cloned();
        let stats = local
            .as_ref()
            .map(|local| local.stats())
            .unwrap_or_default();
        let roots = local
            .as_ref()
            .map(|local| local.roots())
            .unwrap_or_else(|| {
                config
                    .local
                    .as_ref()
                    .map(|local| local.roots.clone())
                    .unwrap_or_default()
            });
        let tracks = local
            .as_ref()
            .map(|local| local.all_tracks_arc())
            .unwrap_or_default();
        let weak = cx.entity().downgrade();

        let stats_row = div()
            .flex()
            .flex_wrap()
            .gap(px(9.0))
            .mt(px(18.0))
            .child(stat_tile(
                theme,
                "曲目",
                stats.tracks.to_string(),
                "已索引入库",
                crate::icons::Icon::Note,
                theme.playing,
            ))
            .child(stat_tile(
                theme,
                "音乐人",
                stats.artists.to_string(),
                "扫描期派生",
                crate::icons::Icon::Person,
                theme.text,
            ))
            .child(stat_tile(
                theme,
                "专辑",
                stats.albums.to_string(),
                "同目录 / 标签聚合",
                crate::icons::Icon::Layers,
                theme.warn,
            ))
            .child(stat_tile(
                theme,
                "目录",
                stats.roots.to_string(),
                "音乐根目录",
                crate::icons::Icon::Drive,
                theme.ok,
            ))
            .into_any_element();

        let add_root = {
            let weak = weak.clone();
            let id_add = id.clone();
            crate::widgets::text_button_with_height(
                theme,
                "管理目录",
                false,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.open_source_edit(id_add.clone(), cx);
                    });
                },
            )
        };

        let mut roots_rows = div().flex().flex_col().gap(px(2.0));
        if roots.is_empty() {
            roots_rows = roots_rows.child(
                div()
                    .py(px(16.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(crate::icons::icon(
                        crate::icons::Icon::Drive,
                        14.0,
                        theme.text_faint,
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("还没有音乐目录，添加后即可扫描"),
                    ),
            );
        }
        for (index, root) in roots.iter().enumerate() {
            roots_rows = roots_rows.child(
                div()
                    .id(SharedString::from(format!("source-root-{index}")))
                    .h(px(38.0))
                    .px(px(6.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .hover(|s| s.bg(theme.hover))
                    .child(icon_badge(
                        theme,
                        crate::icons::Icon::Drive,
                        26.0,
                        theme.text_dim,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text)
                                    .text_ellipsis()
                                    .child(SharedString::from(root.display().to_string())),
                            )
                            .child(
                                div()
                                    .text_size(px(9.0))
                                    .text_color(theme.text_faint)
                                    .child("递归扫描 · 自动读取标签与封面"),
                            ),
                    )
                    .child(status_pill(theme, "已纳入", theme.ok)),
            );
        }

        let mut tracks_rows = div().flex().flex_col().gap(px(1.0));
        if !config.enabled {
            tracks_rows = tracks_rows.child(
                div()
                    .py(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(crate::icons::icon(
                        crate::icons::Icon::Alert,
                        14.0,
                        theme.text_faint,
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("音源已关闭；启用后可查看曲库并播放。"),
                    ),
            );
        } else if tracks.is_empty() {
            tracks_rows = tracks_rows.child(
                div()
                    .py(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(crate::icons::icon(
                        crate::icons::Icon::Note,
                        14.0,
                        theme.text_faint,
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("还没有扫描到曲目，点右上角刷新重新扫描。"),
                    ),
            );
        } else {
            for (index, track) in tracks.iter().take(40).enumerate() {
                let weak = weak.clone();
                let snapshot = tracks.clone();
                let artist = track
                    .artists
                    .iter()
                    .map(|artist| artist.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                let album = track
                    .album
                    .as_ref()
                    .map(|album| album.name.as_str())
                    .unwrap_or("");
                let seed = if track.title.is_empty() {
                    "♪"
                } else {
                    track.title.as_str()
                };
                tracks_rows = tracks_rows.child(
                    div()
                        .id(gpui::ElementId::named_usize("source-track", index))
                        .h(px(50.0))
                        .rounded(px(7.0))
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(11.0))
                        .hover(|s| s.bg(theme.hover))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let tracks = snapshot.clone();
                            let _ = weak.update(cx, |app, cx| {
                                app.play_tracks(tracks, index, cx);
                            });
                        })
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .child(SharedString::from((index + 1).to_string())),
                        )
                        .child(cover_thumb(theme, seed, 34.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.text)
                                        .text_ellipsis()
                                        .child(SharedString::from(track.title.clone())),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(theme.text_faint)
                                        .text_ellipsis()
                                        .child(SharedString::from(format!(
                                            "{}{}",
                                            artist,
                                            if album.is_empty() {
                                                String::new()
                                            } else {
                                                format!(" · {album}")
                                            }
                                        ))),
                                ),
                        )
                        .child(
                            div()
                                .w(px(44.0))
                                .flex_none()
                                .text_right()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(
                                    track
                                        .duration_ms
                                        .map(fmt_ms)
                                        .unwrap_or_else(|| "--:--".into()),
                                )),
                        )
                        .child(crate::icons::icon(
                            crate::icons::Icon::Play,
                            11.0,
                            theme.text_faint,
                        )),
                );
            }
        }

        let play_all = {
            let weak = weak.clone();
            let snapshot = tracks.clone();
            crate::widgets::text_button_with_height(
                theme,
                "播放全部",
                true,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let tracks = snapshot.clone();
                    let _ = weak.update(cx, |app, cx| app.play_tracks(tracks, 0, cx));
                },
            )
        };

        div()
            .flex()
            .flex_col()
            .child(stats_row)
            .child(
                div()
                    .mt(px(22.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h(px(13.0))
                                    .rounded(px(2.0))
                                    .bg(theme.text_dim),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("音乐目录"),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.text_faint)
                                    .child(format!("{} 个", roots.len())),
                            ),
                    )
                    .child(add_root),
            )
            .child(content_panel(theme, roots_rows))
            .child(
                div()
                    .mt(px(22.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h(px(13.0))
                                    .rounded(px(2.0))
                                    .bg(theme.text_dim),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("曲库内容"),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.text_faint)
                                    .child(format!("共 {} 首 · 预览前 40 首", stats.tracks)),
                            ),
                    )
                    .child(play_all),
            )
            .child(content_panel(theme, tracks_rows))
            .into_any_element()
    }

    /// 推荐入口点开后的完整详情：展示该数据源的全部条目，而不是铺在源页面里。
    fn render_feed_detail(
        &self,
        detail: &SourceFeedDetail,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let weak = cx.entity().downgrade();
        let source = detail.source.clone();
        let kind = detail.kind;
        let back = {
            let weak = weak.clone();
            back_row(theme, "返回音源", self.is_phone(), move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_feed_detail(cx));
            })
        };
        let refresh = {
            let weak = weak.clone();
            let id_refresh = source.clone();
            crate::widgets::text_button_with_height(
                theme,
                "刷新",
                false,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.refresh_source_feeds(&id_refresh, cx);
                    });
                },
            )
        };

        let feeds = self.source_feeds.get(&source);
        let (title, desc, cover_seed): (&'static str, String, &'static str) = match kind {
            SourceFeedKind::Daily => ("今日推荐", "根据你的收听习惯每日生成".to_string(), "荐"),
            SourceFeedKind::Fm => ("私人 FM", "无限播放的个性化电台".to_string(), "FM"),
            SourceFeedKind::Recommended => (
                "每日推荐歌单",
                "打开歌单后可订阅到我的歌单".to_string(),
                "单",
            ),
            SourceFeedKind::Radar => ("私人雷达", "按账号每日生成的发现歌单".to_string(), "雷"),
        };

        let detail_hero = div()
            .mt(px(12.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface_alt)
            .flex()
            .items_center()
            .gap(px(14.0))
            .child(cover_thumb(theme, cover_seed, 52.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(desc)),
                    ),
            )
            .child(refresh);

        let list: AnyElement = match kind {
            SourceFeedKind::Daily | SourceFeedKind::Fm => {
                let (tracks, queue, error, loading) = match feeds {
                    Some(feed) => match kind {
                        SourceFeedKind::Daily => (
                            feed.daily.as_slice(),
                            feed.daily.clone(),
                            feed.daily_error.as_ref(),
                            feed.loading_daily,
                        ),
                        _ => (
                            feed.fm.as_slice(),
                            feed.fm.clone(),
                            feed.fm_error.as_ref(),
                            feed.loading_fm,
                        ),
                    },
                    None => (&[][..], Arc::new(Vec::new()), None, true),
                };
                let play_all = {
                    let weak = weak.clone();
                    let snapshot = queue.clone();
                    let source = source.clone();
                    crate::widgets::text_button_with_height(
                        theme,
                        "播放全部",
                        true,
                        if self.is_phone() { 40.0 } else { 30.0 },
                        move |_, _, cx| {
                            let tracks = snapshot.clone();
                            let _ = weak.update(cx, |app, cx| {
                                app.play_feed_tracks(&source, kind, tracks, 0, cx)
                            });
                        },
                    )
                };
                div()
                    .flex()
                    .flex_col()
                    .child(div().mt(px(10.0)).flex().justify_end().child(play_all))
                    .child(feed_track_section(
                        theme,
                        title,
                        format!("{} 首", tracks.len()),
                        tracks,
                        queue,
                        error,
                        loading,
                        "暂无内容",
                        usize::MAX,
                        &source,
                        kind,
                        &weak,
                    ))
                    .into_any_element()
            }
            SourceFeedKind::Recommended | SourceFeedKind::Radar => {
                let (collections, error, loading) = match feeds {
                    Some(feed) => match kind {
                        SourceFeedKind::Recommended => (
                            feed.recommended.as_slice(),
                            feed.recommended_error.as_ref(),
                            feed.loading_recommended,
                        ),
                        _ => (
                            feed.radar.as_slice(),
                            feed.radar_error.as_ref(),
                            feed.loading_radar,
                        ),
                    },
                    None => (&[][..], None, true),
                };
                content_panel(
                    theme,
                    feed_collection_section(
                        theme,
                        title,
                        format!("{} 个", collections.len()),
                        collections,
                        error,
                        loading,
                        "暂无内容",
                        usize::MAX,
                        &weak,
                    ),
                )
            }
        };

        page_scroll(
            theme,
            div()
                .flex()
                .flex_col()
                .child(back)
                .child(detail_hero)
                .child(list)
                .into_any_element(),
            PAGE_MAX_W,
            &self.main_page_scroll,
            self.is_phone(),
        )
    }

    fn render_remote_source_body(
        &self,
        config: &SourceInstanceConfig,
        id: &SourceId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // 推荐入口详情：点开后在主内容区展示完整列表。
        if let Some(detail) = self.source_feed_detail.as_ref()
            && &detail.source == id
        {
            return self.render_feed_detail(detail, theme, cx);
        }
        let weak = cx.entity().downgrade();
        let source = self.registry.get(id);
        let account = source
            .as_ref()
            .and_then(|source| source.account().map(|account| account.account_state()))
            .unwrap_or(AccountState::Unsupported);
        let has_account = !matches!(account, AccountState::Unsupported);
        let enabled = config.enabled;

        let account_card: AnyElement = if !enabled {
            div()
                .mt(px(16.0))
                .p(px(14.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.border)
                .bg(theme.surface_alt)
                .flex()
                .when(self.is_phone(), |d| d.flex_col().items_start())
                .items_center()
                .gap(px(14.0))
                .child(icon_badge(
                    theme,
                    crate::icons::Icon::Cloud,
                    38.0,
                    theme.text_faint,
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child("音源已关闭"),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_faint)
                                .child("启用后可继续使用账号、歌单与推荐"),
                        ),
                )
                .into_any_element()
        } else {
            match account {
                AccountState::LoggedIn(profile) => {
                    let weak_logout = weak.clone();
                    let id_logout = id.clone();
                    let avatar = if profile.source == *id {
                        self.account_avatar.clone()
                    } else {
                        None
                    };
                    let playlist_count = self
                        .source_user_playlists
                        .get(id)
                        .map(|list| list.len())
                        .unwrap_or(0);
                    div()
                        .mt(px(18.0))
                        .p(px(16.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface_alt)
                        .flex()
                        .when(self.is_phone(), |d| d.flex_col().items_start())
                        .items_center()
                        .gap(px(14.0))
                        .child(crate::widgets::cover_plain(
                            theme,
                            avatar,
                            46.0,
                            12.0,
                            icon_badge(theme, crate::icons::Icon::Person, 46.0, theme.text_dim),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .when(self.is_phone(), |d| d.w_full())
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .text_ellipsis()
                                                .child(SharedString::from(
                                                    profile.nickname.clone(),
                                                )),
                                        )
                                        .when(profile.vip, |row| {
                                            row.child(status_pill(theme, "VIP", theme.warn))
                                        }),
                                )
                                .child(
                                    div().text_size(px(9.5)).text_color(theme.text_faint).child(
                                        SharedString::from(format!(
                                            "账号 {} · 已连接",
                                            profile.uid
                                        )),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(playlist_count.to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(theme.text_faint)
                                        .child("账号歌单"),
                                ),
                        )
                        .child(crate::widgets::text_button_with_height(
                            theme,
                            "退出登录",
                            false,
                            if self.is_phone() { 40.0 } else { 30.0 },
                            move |_, _, cx| {
                                let _ = weak_logout.update(cx, |app, cx| {
                                    app.logout_source(&id_logout, cx);
                                });
                            },
                        ))
                        .into_any_element()
                }
                AccountState::LoggedOut => {
                    let weak_login = weak.clone();
                    let id_login = id.clone();
                    div()
                        .mt(px(16.0))
                        .p(px(14.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface_alt)
                        .flex()
                        .when(self.is_phone(), |d| d.flex_col().items_start())
                        .items_center()
                        .gap(px(14.0))
                        .child(icon_badge(
                            theme,
                            crate::icons::Icon::Cloud,
                            38.0,
                            theme.text_dim,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child(format!("未登录{}", config.name)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.text_faint)
                                        .child(
                                            "登录后可加载账号歌单、每日推荐、私人 FM 与私人雷达",
                                        ),
                                ),
                        )
                        .child(crate::widgets::text_button_with_height(
                            theme,
                            format!("登录{}", config.name),
                            true,
                            if self.is_phone() { 40.0 } else { 30.0 },
                            move |_, _, cx| {
                                let _ = weak_login.update(cx, |app, cx| {
                                    app.open_login_for(id_login.clone(), cx);
                                });
                            },
                        ))
                        .into_any_element()
                }
                AccountState::Unsupported => div()
                    .mt(px(16.0))
                    .p(px(14.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.surface_alt)
                    .flex()
                    .when(self.is_phone(), |d| d.flex_col().items_start())
                    .items_center()
                    .gap(px(14.0))
                    .child(icon_badge(theme, crate::icons::Icon::Check, 38.0, theme.ok))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child("此音源无需登录"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.text_faint)
                                    .child("可直接搜索并播放；可用内容由音源能力决定"),
                            ),
                    )
                    .into_any_element(),
                _ => {
                    let weak_refresh = weak.clone();
                    let id_refresh = id.clone();
                    div()
                        .mt(px(16.0))
                        .p(px(14.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface_alt)
                        .flex()
                        .when(self.is_phone(), |d| d.flex_col().items_start())
                        .items_center()
                        .gap(px(14.0))
                        .child(icon_badge(
                            theme,
                            crate::icons::Icon::Refresh,
                            38.0,
                            theme.text_dim,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(11.0))
                                .text_color(theme.text_dim)
                                .child("正在校验账号状态"),
                        )
                        .child(crate::widgets::text_button_with_height(
                            theme,
                            "重新校验",
                            false,
                            if self.is_phone() { 40.0 } else { 30.0 },
                            move |_, _, cx| {
                                let _ = weak_refresh.update(cx, |app, cx| {
                                    app.refresh_source_account(&id_refresh, cx);
                                });
                            },
                        ))
                        .into_any_element()
                }
            }
        };

        let playlists: AnyElement = {
            let cached = self.source_user_playlists.get(id).cloned();
            let loading = self.source_user_playlists_loading.contains(id);
            let mut block = div().flex().flex_col();
            if loading && cached.is_none() {
                block = block.child(
                    div()
                        .py(px(10.0))
                        .text_size(px(10.5))
                        .text_color(theme.text_faint)
                        .child("正在加载账号歌单…"),
                );
            } else if let Some(list) = cached {
                if list.is_empty() {
                    block = block.child(
                        div()
                            .py(px(10.0))
                            .text_size(px(10.5))
                            .text_color(theme.text_faint)
                            .child("账号还没有歌单"),
                    );
                }
                for playlist in list.iter().take(30) {
                    let weak = weak.clone();
                    let summary = playlist.clone();
                    block = block.child(
                        div()
                            .id(SharedString::from(format!(
                                "source-user-playlist-{}",
                                summary.id.id
                            )))
                            .h(px(if self.is_phone() { 52.0 } else { 48.0 }))
                            .px(px(6.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .gap(px(11.0))
                            .hover(|s| s.bg(theme.hover))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                let summary = summary.clone();
                                let _ = weak.update(cx, |app, cx| {
                                    app.page = None;
                                    app.open_collection(
                                        summary.id.clone(),
                                        summary.title.clone(),
                                        cx,
                                    );
                                });
                            })
                            .child(cover_thumb(theme, playlist.title.as_str(), 34.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(theme.text)
                                            .text_ellipsis()
                                            .child(SharedString::from(playlist.title.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.0))
                                            .text_color(theme.text_faint)
                                            .text_ellipsis()
                                            .child(SharedString::from(
                                                playlist
                                                    .creator
                                                    .clone()
                                                    .filter(|creator| !creator.trim().is_empty())
                                                    .unwrap_or_else(|| "我的歌单".into()),
                                            )),
                                    ),
                            )
                            .child(
                                div().text_size(px(9.5)).text_color(theme.text_faint).child(
                                    SharedString::from(
                                        playlist
                                            .track_count
                                            .map(|count| count.to_string())
                                            .unwrap_or_default(),
                                    ),
                                ),
                            )
                            .when(playlist.subscribed, |row| {
                                row.child(status_pill(theme, "已订阅", theme.text_dim))
                            }),
                    );
                }
            } else {
                let weak = weak.clone();
                let id_load = id.clone();
                block = block.child(
                    div()
                        .py(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(10.5))
                                .text_color(theme.text_faint)
                                .child(if enabled {
                                    "未加载账号歌单"
                                } else {
                                    "音源已关闭；启用后可加载账号歌单"
                                }),
                        )
                        .child(crate::widgets::text_button_with_height(
                            theme,
                            "加载",
                            false,
                            if self.is_phone() { 40.0 } else { 30.0 },
                            move |_, _, cx| {
                                let _ = weak.update(cx, |app, cx| {
                                    app.load_source_user_playlists(&id_load, cx);
                                });
                            },
                        )),
                );
            }
            block.into_any_element()
        };

        let feeds = self.source_feeds.get(id);
        let mut content = div().flex().flex_col().child(account_card);
        if enabled && has_account {
            let loading = feeds.is_some_and(SourceFeedState::loading);
            let refresh = {
                let weak = weak.clone();
                let id_refresh = id.clone();
                crate::widgets::text_button_with_height(
                    theme,
                    if loading {
                        "刷新中…"
                    } else {
                        "刷新推荐"
                    },
                    false,
                    if self.is_phone() { 40.0 } else { 30.0 },
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            app.refresh_source_feeds(&id_refresh, cx);
                        });
                    },
                )
            };
            content = content.child(
                div()
                    .h(px(30.0))
                    .mt(px(22.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(3.0))
                                    .h(px(13.0))
                                    .rounded(px(2.0))
                                    .bg(theme.text_dim),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("为你推荐"),
                            ),
                    )
                    .child(refresh),
            );
            // 横向排列的推荐入口；完整列表只在点开卡片后的详情页显示。
            let (daily_count, fm_count, recommended_count, radar_count) = match feeds {
                Some(feed) => (
                    feed.daily.len(),
                    feed.fm.len(),
                    feed.recommended.len(),
                    feed.radar.len(),
                ),
                None => (0, 0, 0, 0),
            };
            let count_or_loading = |count: usize| {
                if feeds.is_none() && loading {
                    "加载中…".to_string()
                } else {
                    format!("{count} 首 · 查看详情")
                }
            };
            let collection_count = |count: usize| {
                if feeds.is_none() && loading {
                    "加载中…".to_string()
                } else {
                    format!("{count} 个 · 查看详情")
                }
            };
            let entries = div()
                .mt(px(10.0))
                .flex()
                .flex_wrap()
                .when(self.is_phone(), |d| d.flex_col())
                .gap(px(10.0))
                .child(feed_entry_card(
                    theme,
                    "荐",
                    "今日推荐",
                    "每日专属曲目 · 点击查看完整列表".to_string(),
                    count_or_loading(daily_count),
                    theme.playing,
                    &weak,
                    id.clone(),
                    SourceFeedKind::Daily,
                    self.is_phone(),
                ))
                .child(feed_entry_card(
                    theme,
                    "FM",
                    "私人 FM",
                    "无限播放的个性化电台".to_string(),
                    count_or_loading(fm_count),
                    theme.ok,
                    &weak,
                    id.clone(),
                    SourceFeedKind::Fm,
                    self.is_phone(),
                ))
                .child(feed_entry_card(
                    theme,
                    "单",
                    "每日推荐歌单",
                    "按口味推荐 · 可订阅到我的歌单".to_string(),
                    collection_count(recommended_count),
                    theme.warn,
                    &weak,
                    id.clone(),
                    SourceFeedKind::Recommended,
                    self.is_phone(),
                ))
                .child(feed_entry_card(
                    theme,
                    "雷",
                    "私人雷达",
                    "按账号每日生成的发现歌单".to_string(),
                    collection_count(radar_count),
                    theme.text,
                    &weak,
                    id.clone(),
                    SourceFeedKind::Radar,
                    self.is_phone(),
                ));
            content = content.child(entries);
        }
        if enabled && has_account {
            content = content
                .child(section_title_v2(
                    theme,
                    "账号歌单",
                    Some("打开后可订阅到我的歌单".into()),
                ))
                .child(content_panel(theme, playlists));
        }
        content.into_any_element()
    }

    // ================= 管理音源 =================

    fn render_source_manager(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let weak = cx.entity().downgrade();
        let back = {
            let weak = weak.clone();
            back_row(theme, "返回曲库", self.is_phone(), move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_main_page(cx));
            })
        };
        let add = {
            let weak = weak.clone();
            crate::widgets::text_button_with_height(
                theme,
                "添加音源",
                true,
                if self.is_phone() { 40.0 } else { 30.0 },
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.open_new_source(cx));
                },
            )
        };
        let header = page_header(
            theme,
            "音源".into(),
            "管理音源".into(),
            format!(
                "添加、启用或编辑音源 · 共 {} 个实例 / {} 个开启",
                self.source_configs.len(),
                self.source_configs.iter().filter(|s| s.enabled).count()
            ),
            add,
            self.is_phone(),
        );

        let mut rows = div().flex().flex_col();
        for config in &self.source_configs {
            let id = SourceId::new(config.id.clone());
            let (status_text, status_color) = status_line(self, config, &id, cx);
            let weak_edit = weak.clone();
            let weak_switch = weak.clone();
            let id_edit = id.clone();
            let id_switch = id.clone();
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("manage-source-{}", config.id)))
                    .h(px(64.0))
                    .px(px(10.0))
                    .border_b_1()
                    .border_color(theme.border)
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .hover(|s| s.bg(theme.hover))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let _ = weak_edit.update(cx, |app, cx| {
                            app.open_source_edit(id_edit.clone(), cx);
                        });
                    })
                    .child(
                        div()
                            .size(px(32.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.surface_alt)
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(if config.enabled { 1.0 } else { 0.55 })
                            .child(crate::icons::icon(
                                if config.is_local() {
                                    crate::icons::Icon::Drive
                                } else {
                                    crate::icons::Icon::Cloud
                                },
                                15.0,
                                theme.text_dim,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(if config.enabled {
                                                theme.text
                                            } else {
                                                theme.text_faint
                                            })
                                            .child(SharedString::from(config.name.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.0))
                                            .px(px(4.0))
                                            .rounded(px(3.0))
                                            .bg(theme.surface_alt)
                                            .text_color(theme.text_faint)
                                            .child(config.category_label()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().size(px(5.0)).rounded(px(3.0)).bg(status_color))
                                    .child(
                                        div()
                                            .text_size(px(9.5))
                                            .text_color(theme.text_faint)
                                            .text_ellipsis()
                                            .child(SharedString::from(status_text)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.5))
                                            .text_color(theme.text_faint)
                                            .text_ellipsis()
                                            .child(SharedString::from(config.summary())),
                                    ),
                            ),
                    )
                    .child(source_toggle(theme, config.enabled, id_switch, weak_switch))
                    .child(crate::icons::icon(
                        crate::icons::Icon::ChevronRight,
                        12.0,
                        theme.text_faint,
                    )),
            );
        }

        let content = div()
            .flex()
            .flex_col()
            .child(back)
            .child(div().h(px(6.0)))
            .child(header)
            .child(div().mt(px(14.0)).child(rows))
            .child(
                div()
                    .mt(px(12.0))
                    .text_size(px(10.0))
                    .line_height(px(16.0))
                    .text_color(theme.text_faint)
                    .child("关闭音源不会删除歌单或已下载内容；再次启用即可恢复。"),
            )
            .into_any_element();
        page_scroll(
            theme,
            content,
            PAGE_MAX_W,
            &self.main_page_scroll,
            self.is_phone(),
        )
    }

    // ================= 新增音源 =================

    fn render_new_source(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let weak = cx.entity().downgrade();
        let back = {
            let weak = weak.clone();
            back_row(
                theme,
                "返回音源管理",
                self.is_phone(),
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.open_source_manager(cx));
                },
            )
        };
        let header = page_header(
            theme,
            "音源".into(),
            "添加音源".into(),
            "选择要添加的音乐来源；每个实例独立管理".into(),
            div().into_any_element(),
            self.is_phone(),
        );
        let option = |descriptor: &'static crate::sources::SourceTypeDescriptor,
                      weak: gpui::WeakEntity<ChordialApp>| {
            let source_type = descriptor.source_type;
            div()
                .id(SharedString::from(format!("add-source-{source_type}")))
                .flex_1()
                .min_w(px(0.0))
                .p(px(18.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(theme.border)
                .bg(theme.surface_alt)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover).border_color(theme.border_strong))
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.create_source_of_type(source_type, cx);
                    });
                })
                .child(crate::icons::icon(
                    match descriptor.kind {
                        chordal_core::model::SourceKind::LocalLibrary => crate::icons::Icon::Drive,
                        chordal_core::model::SourceKind::HttpApi => crate::icons::Icon::Cloud,
                    },
                    22.0,
                    theme.text_dim,
                ))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(descriptor.display_name),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .line_height(px(16.0))
                        .text_color(theme.text_faint)
                        .child(descriptor.description),
                )
                .child(
                    div()
                        .mt(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(10.0))
                        .text_color(theme.text_dim)
                        .child("添加")
                        .child(crate::icons::icon(
                            crate::icons::Icon::ChevronRight,
                            10.0,
                            theme.text_faint,
                        )),
                )
                .into_any_element()
        };

        let mut options = div()
            .mt(px(14.0))
            .flex()
            .when(self.is_phone(), |d| d.flex_col())
            .gap(px(12.0));
        for descriptor in crate::sources::SOURCE_TYPE_DESCRIPTORS {
            options = options.child(option(descriptor, weak.clone()));
        }

        let content = div()
            .flex()
            .flex_col()
            .child(back)
            .child(div().h(px(6.0)))
            .child(header)
            .child(options)
            .child(
                div()
                    .mt(px(14.0))
                    .text_size(px(10.0))
                    .line_height(px(16.0))
                    .text_color(theme.text_faint)
                    .child("同一类型可以添加多个实例，例如两个不同目录的本地音乐库。"),
            )
            .into_any_element();
        page_scroll(
            theme,
            content,
            PAGE_MAX_W,
            &self.main_page_scroll,
            self.is_phone(),
        )
    }

    // ================= 二级编辑 =================

    fn render_source_edit(
        &self,
        id: &SourceId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(config) = self.source_config_by_id(&id.0) else {
            return div().into_any_element();
        };
        let weak = cx.entity().downgrade();
        let back = {
            let weak = weak.clone();
            back_row(
                theme,
                "返回音源管理",
                self.is_phone(),
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.open_source_manager(cx));
                },
            )
        };
        let enabled = config.enabled;
        let editor = crate::sources::source_type_descriptor(&config.source_type)
            .map(|descriptor| descriptor.editor)
            .unwrap_or(crate::sources::SourceConfigEditor::Unsupported);
        let edit_description = match editor {
            crate::sources::SourceConfigEditor::LocalRoots => {
                "修改名称与音乐目录；已有歌单引用保持不变"
            }
            crate::sources::SourceConfigEditor::HttpEndpoint => {
                "修改名称与服务地址；已有歌单引用保持不变"
            }
            crate::sources::SourceConfigEditor::Unsupported => {
                "修改名称或启用状态；已有歌单引用保持不变"
            }
        };
        let header = page_header(
            theme,
            format!("{} · 编辑", config.type_label()),
            config.name.clone(),
            edit_description.into(),
            div().into_any_element(),
            self.is_phone(),
        );
        let enabled_row = {
            let weak = weak.clone();
            let id = id.clone();
            div()
                .h(px(48.0))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.text)
                                .child("启用该音源"),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .child("关闭后保留配置与本地缓存，不停止已下载内容"),
                        ),
                )
                .child(source_toggle(theme, enabled, id, weak))
                .into_any_element()
        };
        let name_section = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_faint)
                    .child("名称"),
            )
            .child(self.source_edit_name_view.clone())
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(theme.text_faint)
                    .child("回车保存名称；已有歌单与播放记录不受影响"),
            )
            .into_any_element();

        let type_section: AnyElement = match editor {
            crate::sources::SourceConfigEditor::LocalRoots => {
                let roots = config
                    .local
                    .as_ref()
                    .map(|local| local.roots.clone())
                    .unwrap_or_default();
                let mut root_rows = div().flex().flex_col();
                for (index, root) in roots.iter().enumerate() {
                    let weak = weak.clone();
                    let id = id.clone();
                    let can_remove = roots.len() > 1;
                    root_rows = root_rows.child(
                        div()
                            .h(px(if self.is_phone() { 44.0 } else { 36.0 }))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .border_b_1()
                            .border_color(theme.border)
                            .child(crate::icons::icon(
                                crate::icons::Icon::Drive,
                                13.0,
                                theme.text_faint,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(10.5))
                                    .text_color(theme.text_dim)
                                    .text_ellipsis()
                                    .child(SharedString::from(root.display().to_string())),
                            )
                            .when(can_remove, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "source-root-remove-{index}"
                                        )))
                                        .h(px(if self.is_phone() { 44.0 } else { 22.0 }))
                                        .px(px(7.0))
                                        .rounded(px(5.0))
                                        .flex()
                                        .items_center()
                                        .text_size(px(9.5))
                                        .text_color(theme.text_faint)
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.hover).text_color(theme.danger))
                                        .child("移除")
                                        .on_click(move |_, _, cx| {
                                            let _ = weak.update(cx, |app, cx| {
                                                app.remove_source_root(&id, index, cx);
                                            });
                                        }),
                                )
                            }),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text_faint)
                            .child("音乐目录"),
                    )
                    .child(root_rows)
                    .child(self.source_edit_root_view.clone())
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.text_faint)
                            .child("回车添加目录；保存后自动重新扫描"),
                    )
                    .into_any_element()
            }
            crate::sources::SourceConfigEditor::HttpEndpoint => div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child("服务地址"),
                )
                .child(self.source_edit_url_view.clone())
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child("回车保存并重新连接；登录状态由音源维护"),
                )
                .into_any_element(),
            crate::sources::SourceConfigEditor::Unsupported => div()
                .p(px(14.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(theme.border)
                .bg(theme.surface_alt)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text)
                        .child("此音源暂无可编辑配置"),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.text_faint)
                        .child("仍可修改名称、启用或删除实例"),
                )
                .into_any_element(),
        };

        let delete = {
            let weak = weak.clone();
            let id = id.clone();
            let confirming = self.source_delete_confirm.as_ref() == Some(&id);
            div()
                .mt(px(22.0))
                .pt(px(14.0))
                .border_t_1()
                .border_color(theme.border)
                .flex()
                .when(self.is_phone(), |d| d.flex_col().items_start())
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.danger)
                                .child("删除音源实例"),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.text_faint)
                                .child("歌单里的引用会保留并灰显；本地缓存不会被删除"),
                        ),
                )
                .child(
                    div()
                        .id("source-delete")
                        .h(px(if self.is_phone() { 40.0 } else { 28.0 }))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if confirming {
                            theme.danger
                        } else {
                            theme.border
                        })
                        .flex()
                        .items_center()
                        .text_size(px(10.0))
                        .text_color(if confirming {
                            theme.danger
                        } else {
                            theme.text_dim
                        })
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover))
                        .child(if confirming {
                            "再次点击确认删除"
                        } else {
                            "删除音源"
                        })
                        .on_click(move |_, _, cx| {
                            let _ = weak.update(cx, |app, cx| {
                                if app.source_delete_confirm.as_ref() == Some(&id) {
                                    app.source_delete_confirm = None;
                                    app.delete_source_instance(&id, cx);
                                } else {
                                    app.source_delete_confirm = Some(id.clone());
                                    cx.notify();
                                }
                            });
                        }),
                )
                .into_any_element()
        };

        let content = div()
            .flex()
            .flex_col()
            .child(back)
            .child(div().h(px(6.0)))
            .child(header)
            .child(div().mt(px(10.0)).child(enabled_row))
            .child(
                div()
                    .mt(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(name_section)
                    .child(type_section),
            )
            .child(delete)
            .into_any_element();
        page_scroll(
            theme,
            content,
            PAGE_MAX_W,
            &self.main_page_scroll,
            self.is_phone(),
        )
    }

    // ================= 添加到歌单浮层 =================

    pub(super) fn render_playlist_picker(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(picker) = self.playlist_picker.as_ref() else {
            return div().into_any_element();
        };
        let theme = Theme::get(cx).clone();
        let weak = cx.entity().downgrade();
        let width = self.viewport_width;
        let height = self.viewport_height;
        let local: Vec<_> = self
            .playlists
            .summaries()
            .into_iter()
            .filter(|summary| !summary.is_subscribed())
            .collect();
        let panel_w = 248.0;
        let rows_h = (local.len().min(8) as f32) * 32.0;
        let panel_h = (74.0 + rows_h + 68.0).min(380.0);
        let x = picker.x.min((width - panel_w - 8.0).max(8.0)).max(8.0);
        let y = picker.y.min((height - panel_h - 12.0).max(44.0)).max(44.0);

        let item_label =
            |icon: crate::icons::Icon,
             label: SharedString,
             meta: String,
             on_click: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>| {
                div()
                    .id(SharedString::from(format!("picker-{label}")))
                    .h(px(32.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.hover))
                    .child(crate::icons::icon(icon, 13.0, theme.text_faint))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.5))
                            .text_color(theme.text)
                            .text_ellipsis()
                            .child(label),
                    )
                    .children((!meta.is_empty()).then(|| {
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(meta))
                    }))
                    .on_click(on_click)
                    .into_any_element()
            };

        let mut rows: Vec<AnyElement> = Vec::new();
        {
            let weak = weak.clone();
            rows.push(item_label(
                crate::icons::Icon::Plus,
                "新建歌单并添加".into(),
                String::new(),
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.create_playlist_from_picker(cx));
                }),
            ));
        }
        for summary in &local {
            let weak = weak.clone();
            let id = summary.id.clone();
            rows.push(item_label(
                crate::icons::Icon::Layers,
                summary.title.clone().into(),
                summary.count.to_string(),
                Box::new(move |_, _, cx| {
                    let id = id.clone();
                    let _ = weak.update(cx, |app, cx| {
                        app.add_picker_track_to_playlist(&id, cx);
                    });
                }),
            ));
        }

        div()
            .id("playlist-picker-layer")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|app, _, _, cx| app.close_playlist_picker(cx)),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|app, _, _, cx| app.close_playlist_picker(cx)),
            )
            .child(
                div()
                    .id("playlist-picker-panel")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(panel_w))
                    .rounded(px(12.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(theme.border)
                    .shadow(vec![BoxShadow {
                        inset: false,
                        color: gpui::black().opacity(0.42),
                        blur_radius: px(28.0),
                        spread_radius: px(0.0),
                        offset: point(px(0.0), px(10.0)),
                    }])
                    .p(px(6.0))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child("添加到歌单"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.text_faint)
                                    .text_ellipsis()
                                    .child(SharedString::from(picker.track.title.clone())),
                            ),
                    )
                    .child(div().h(px(1.0)).mx(px(4.0)).my(px(4.0)).bg(theme.border))
                    .child(
                        div()
                            .id("playlist-picker-rows")
                            .max_h(px(rows_h.max(64.0)))
                            .overflow_y_scroll()
                            .children(rows),
                    )
                    .child(
                        div()
                            .id("picker-cancel")
                            .h(px(30.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.hover))
                            .child(crate::icons::icon(
                                crate::icons::Icon::Close,
                                12.0,
                                theme.text_faint,
                            ))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_faint)
                                    .child("取消"),
                            )
                            .on_click({
                                let weak = weak.clone();
                                move |_, _, cx| {
                                    let _ =
                                        weak.update(cx, |app, cx| app.close_playlist_picker(cx));
                                }
                            }),
                    ),
            )
            .into_any_element()
    }

    // ================= 歌单页 =================

    fn render_playlist_page(
        &self,
        id: &chordal_core::playlist::PlaylistId,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(playlist) = self.playlists.get(id) else {
            return page_scroll(
                theme,
                div().child("歌单不存在").into_any_element(),
                PAGE_MAX_W,
                &self.main_page_scroll,
                self.is_phone(),
            );
        };
        let weak = cx.entity().downgrade();
        let editable = matches!(playlist.kind, PlaylistKind::Local);
        let subscribed = playlist.kind.is_subscribed();
        let kind_label = if subscribed {
            "订阅歌单"
        } else {
            "本地歌单"
        };
        let rows = self.playlist_rows(playlist, cx);
        let count = playlist.entries.len();
        let source_label = playlist
            .kind
            .subscribed_collection()
            .and_then(|collection| self.source_config_by_id(&collection.source.0))
            .map(|source| source.name.clone())
            .unwrap_or_else(|| "本地".into());
        let subtitle = if subscribed {
            format!(
                "{count} 首 · 来自 {source_label} · {}",
                relative_time(match &playlist.kind {
                    PlaylistKind::Subscribed { last_synced_ms, .. } => *last_synced_ms,
                    PlaylistKind::Local => 0,
                })
            )
        } else {
            format!("{count} 首 · 保存在本地")
        };

        let back = {
            let weak = weak.clone();
            back_row(theme, "返回曲库", self.is_phone(), move |_, _, cx| {
                let _ = weak.update(cx, |app, cx| app.close_main_page(cx));
            })
        };
        let actions = {
            let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
            {
                let weak = weak.clone();
                let id = id.clone();
                row = row.child(crate::widgets::text_button_with_height(
                    theme,
                    "播放全部",
                    true,
                    if self.is_phone() { 40.0 } else { 30.0 },
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| app.play_playlist(&id, cx));
                    },
                ));
            }
            if editable {
                let weak = weak.clone();
                let id = id.clone();
                row = row.child(crate::widgets::text_button_with_height(
                    theme,
                    "从当前队列添加",
                    false,
                    if self.is_phone() { 40.0 } else { 30.0 },
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            app.add_queue_to_playlist(&id, cx);
                        });
                    },
                ));
            }
            {
                let weak = weak.clone();
                let id = id.clone();
                let confirming = self.playlist_delete_confirm.as_ref() == Some(&id);
                row = row.child(
                    div()
                        .id("playlist-delete")
                        .h(px(if self.is_phone() { 40.0 } else { 29.0 }))
                        .px(px(9.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .text_size(px(10.5))
                        .text_color(if confirming {
                            theme.danger
                        } else {
                            theme.text_faint
                        })
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.hover).text_color(theme.danger))
                        .child(if confirming {
                            "再次点击删除"
                        } else {
                            "删除歌单"
                        })
                        .on_click(move |_, _, cx| {
                            let _ = weak.update(cx, |app, cx| {
                                if app.playlist_delete_confirm.as_ref() == Some(&id) {
                                    app.playlist_delete_confirm = None;
                                    app.delete_playlist(&id, cx);
                                } else {
                                    app.playlist_delete_confirm = Some(id.clone());
                                    cx.notify();
                                }
                            });
                        }),
                );
            }
            row.into_any_element()
        };

        let header = page_header(
            theme,
            kind_label.into(),
            playlist.title.clone(),
            subtitle,
            actions,
            self.is_phone(),
        );

        let rename_row = div()
            .w(px(360.0))
            .max_w_full()
            .child(self.source_playlist_rename_view.clone())
            .into_any_element();

        let subscription_notice: AnyElement = if subscribed {
            let weak = weak.clone();
            let id = id.clone();
            div()
                .mt(px(10.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .p(px(10.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(theme.border)
                .bg(theme.surface_alt)
                .child(
                    div()
                        .text_size(px(10.0))
                        .line_height(px(15.0))
                        .text_color(theme.text_faint)
                        .child(
                            "打开时先显示本地缓存，并在后台向来源校验更新；来源关闭时只读本地。",
                        ),
                )
                .child(crate::widgets::text_button(
                    theme,
                    "立即同步",
                    false,
                    move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            app.refresh_playlist_subscription(&id, cx);
                            app.info_message = Some("正在后台同步订阅歌单…".into());
                        });
                    },
                ))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let list_theme = theme.clone();
        let list_weak = weak.clone();
        let list_rows = rows.clone();
        let playlist_id = id.clone();
        let mut list = uniform_list("playlist-tracks", count, move |range, _window, _cx| {
            range
                .filter_map(|index| {
                    let row = list_rows.get(index)?;
                    let weak = list_weak.clone();
                    let playlist_id = playlist_id.clone();
                    let row_theme = list_theme.clone();
                    let unavailable = row.unavailable;
                    let track = row.track.clone();
                    let source_label = row.source_label.clone();
                    let duration = row.duration.clone();
                    let title = row.title.clone();
                    let artist = row.artist.clone();
                    let local_substitute = row.local_substitute;
                    Some(
                        div()
                            .w_full()
                            .px(px(30.0))
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(PAGE_MAX_W))
                                    .mx_auto()
                                    .h(px(54.0))
                                    .rounded(px(7.0))
                                    .px(px(10.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .opacity(if unavailable { 0.48 } else { 1.0 })
                                    .id(gpui::ElementId::named_usize("playlist-track", index))
                                    .hover(|s| s.bg(row_theme.hover))
                                    .cursor_pointer()
                                    .on_click({
                                        let weak = weak.clone();
                                        let playlist_id = playlist_id.clone();
                                        move |_, _, cx| {
                                            let _ = weak.update(cx, |app, cx| {
                                                if unavailable {
                                                    app.info_message = Some(
                                                        "音源已关闭，且本地没有同身份副本".into(),
                                                    );
                                                } else {
                                                    app.play_playlist_at(&playlist_id, index, cx);
                                                }
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child(
                                        div()
                                            .w(px(24.0))
                                            .text_size(px(9.5))
                                            .text_color(row_theme.text_faint)
                                            .child(SharedString::from((index + 1).to_string())),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(if unavailable {
                                                        row_theme.disabled_fg
                                                    } else {
                                                        row_theme.text
                                                    })
                                                    .text_ellipsis()
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(10.0))
                                                            .text_color(row_theme.text_faint)
                                                            .text_ellipsis()
                                                            .child(artist),
                                                    )
                                                    .when(unavailable, |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(9.0))
                                                                .text_color(row_theme.danger)
                                                                .child("无法拉取"),
                                                        )
                                                    })
                                                    .when(local_substitute, |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(9.0))
                                                                .text_color(row_theme.ok)
                                                                .child("本地替代"),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(124.0))
                                            .text_size(px(9.5))
                                            .text_color(row_theme.text_faint)
                                            .text_ellipsis()
                                            .child(source_label),
                                    )
                                    .child(
                                        div()
                                            .w(px(44.0))
                                            .text_size(px(9.5))
                                            .text_color(row_theme.text_faint)
                                            .child(duration),
                                    )
                                    .when(editable, |d| {
                                        let weak_remove = weak.clone();
                                        let weak_up = weak.clone();
                                        let weak_down = weak.clone();
                                        let playlist_id_remove = playlist_id.clone();
                                        let playlist_id_up = playlist_id.clone();
                                        let playlist_id_down = playlist_id.clone();
                                        let track_remove = track.clone();
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .id(gpui::ElementId::named_usize(
                                                            "playlist-up",
                                                            index,
                                                        ))
                                                        .size(px(22.0))
                                                        .rounded(px(5.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .opacity(0.55)
                                                        .hover(|s| {
                                                            s.bg(row_theme.surface_alt)
                                                                .opacity(1.0)
                                                        })
                                                        .child(crate::icons::icon(
                                                            crate::icons::Icon::ChevronUp,
                                                            12.0,
                                                            row_theme.text_faint,
                                                        ))
                                                        .on_click(move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            if index == 0 {
                                                                return;
                                                            }
                                                            let _ = weak_up.update(cx, |app, cx| {
                                                                let ordered = app
                                                                    .playlists
                                                                    .get(&playlist_id_up)
                                                                    .map(|playlist| {
                                                                        playlist
                                                                            .entries
                                                                            .iter()
                                                                            .map(|entry| entry.track.clone())
                                                                            .collect()
                                                                    })
                                                                    .unwrap_or_default();
                                                                app.apply_playlist_mutation(
                                                                    &playlist_id_up,
                                                                    PlaylistMutation::Reorder {
                                                                        from: index,
                                                                        to: index - 1,
                                                                        ordered,
                                                                    },
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .id(gpui::ElementId::named_usize(
                                                            "playlist-down",
                                                            index,
                                                        ))
                                                        .size(px(22.0))
                                                        .rounded(px(5.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .opacity(0.55)
                                                        .hover(|s| {
                                                            s.bg(row_theme.surface_alt)
                                                                .opacity(1.0)
                                                        })
                                                        .child(crate::icons::icon(
                                                            crate::icons::Icon::ChevronDown,
                                                            12.0,
                                                            row_theme.text_faint,
                                                        ))
                                                        .on_click(move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            let _ = weak_down.update(cx, |app, cx| {
                                                                let ordered = app
                                                                    .playlists
                                                                    .get(&playlist_id_down)
                                                                    .map(|playlist| {
                                                                        playlist
                                                                            .entries
                                                                            .iter()
                                                                            .map(|entry| entry.track.clone())
                                                                            .collect()
                                                                    })
                                                                    .unwrap_or_default();
                                                                app.apply_playlist_mutation(
                                                                    &playlist_id_down,
                                                                    PlaylistMutation::Reorder {
                                                                        from: index,
                                                                        to: index + 1,
                                                                        ordered,
                                                                    },
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .id(gpui::ElementId::named_usize(
                                                            "playlist-remove",
                                                            index,
                                                        ))
                                                        .size(px(22.0))
                                                        .rounded(px(5.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .opacity(0.55)
                                                        .hover(|s| {
                                                            s.bg(row_theme.surface_alt)
                                                                .opacity(1.0)
                                                        })
                                                        .child(crate::icons::icon(
                                                            crate::icons::Icon::Close,
                                                            11.0,
                                                            row_theme.text_faint,
                                                        ))
                                                        .on_click(move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            let _ = weak_remove.update(cx, |app, cx| {
                                                                app.apply_playlist_mutation(
                                                                    &playlist_id_remove,
                                                                    PlaylistMutation::RemoveTracks {
                                                                        tracks: vec![track_remove.clone()],
                                                                    },
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .into_any_element(),
                            )
                            .into_any_element(),
                    )
                })
                .collect::<Vec<_>>()
        });
        // 滚动偏移存在 App 句柄里：沉浸层卸载歌单页后，回来仍停在原位置。
        list = list.track_scroll(&self.playlist_scroll);
        if self.smooth_scroll {
            list = list.smooth_scroll();
        }

        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .bg(theme.surface)
            .flex()
            .flex_col()
            .child(
                div().flex_none().child(
                    div()
                        .w_full()
                        .max_w(px(PAGE_MAX_W))
                        .mx_auto()
                        .px(px(30.0))
                        .pt(px(22.0))
                        .pb(px(10.0))
                        .child(back)
                        .child(div().h(px(6.0)))
                        .child(header)
                        .child(div().mt(px(10.0)).child(rename_row))
                        .child(subscription_notice),
                ),
            )
            .child(list.flex_1().min_h_0())
            .child(div().h(px(92.0)).flex_none())
            .into_any_element()
    }
}
