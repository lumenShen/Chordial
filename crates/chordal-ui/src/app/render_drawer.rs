//! `ChordialApp` 的 render_drawer 行为。
//!
//! 从 app.rs 拆分而来；仅做代码搬移，行为不变。

use super::*;

#[allow(clippy::too_many_arguments)] // 抽屉行的内容、状态与点击回调是一次性渲染参数。
fn drawer_row(
    theme: &Theme,
    phone_main: bool,
    icon: crate::icons::Icon,
    id: SharedString,
    title: SharedString,
    detail: String,
    active: bool,
    on_click: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>,
) -> AnyElement {
    let mut labels = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(
            div()
                .max_w_full()
                .text_size(px(14.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text)
                .text_ellipsis()
                .child(title),
        );
    if !detail.is_empty() {
        labels = labels.child(
            div()
                .max_w_full()
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .text_ellipsis()
                .child(SharedString::from(detail)),
        );
    }
    div()
        .id(id)
        .h(px(if phone_main { 54.0 } else { 46.0 }))
        .w_full()
        .flex_none()
        .rounded(px(12.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme.hover))
        // 彩色图标底片是 Salt Player 抽屉最直观的特征。
        .child(
            div()
                .size(px(30.0))
                .flex_none()
                .rounded(px(10.0))
                .bg(if active {
                    theme.accent.opacity(0.22)
                } else {
                    theme.active
                })
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::icon(
                    icon,
                    17.0,
                    if active { theme.accent } else { theme.text_dim },
                )),
        )
        .child(labels)
        .when(active, |d| {
            d.child(crate::icons::icon(
                crate::icons::Icon::Check,
                14.0,
                theme.text,
            ))
        })
        .on_click(on_click)
        .into_any_element()
}

impl ChordialApp {
    /// 底部「更多」抽屉：布局 1 / 布局 2 共用。
    ///
    /// 一级页收纳定时、均衡器、歌词开关、队列、音频信息与艺术家；
    /// 定时选项是抽屉内的二级页，不再从 Dock 弹浮层。
    pub(super) fn render_drawer(
        &self,
        width: f32,
        height: f32,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_drawer_impl(width, height, now, false, cx)
    }

    /// 平板常驻抽屉：没有遮罩与滑入动画，直接占满自己的列。
    pub(super) fn render_drawer_side(
        &self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_drawer_impl(width, height, Instant::now(), true, cx)
    }

    fn render_drawer_phone_navigation(
        &self,
        theme: &Theme,
        phone_main: bool,
        weak: &gpui::WeakEntity<ChordialApp>,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let section = div()
            .px(px(10.0))
            .pt(px(4.0))
            .pb(px(2.0))
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.text_faint)
            .child("导航");
        let current = self
            .current_track
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "未在播放".into());
        let player = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Play,
                "drawer-phone-player".into(),
                "正在播放".into(),
                current,
                self.phone_page == PhonePage::Player,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.close_drawer(cx);
                        app.open_phone_sheet(cx);
                        cx.notify();
                    });
                }),
            )
        };
        let lyrics = self.current_track.is_some().then(|| {
            let weak = weak.clone();
            let has_lyrics = self.lyric_view.read(cx).has_lyrics();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Lyrics,
                "drawer-phone-lyrics".into(),
                "歌词".into(),
                if has_lyrics {
                    "全屏滚动歌词".into()
                } else {
                    "暂无歌词".into()
                },
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.close_drawer(cx);
                        app.open_lyrics_immersive(cx);
                    });
                }),
            )
        });
        let download = self.current_track.is_some().then(|| {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Download,
                "drawer-phone-download".into(),
                "下载当前曲目".into(),
                "保存到下载目录".into(),
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.close_drawer(cx);
                        app.download_current(cx);
                    });
                }),
            )
        });
        let library = {
            let weak = weak.clone();
            let active = self.phone_page == PhonePage::Browse
                && self.view_tab == ViewTab::Library
                && self.library_filter == LibraryFilter::All;
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Note,
                "drawer-phone-library".into(),
                "所有音乐".into(),
                format!("{} 首", self.library.len()),
                active,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.page = None;
                        app.view_tab = ViewTab::Library;
                        app.library_filter = LibraryFilter::All;
                        app.source_route = None;
                        app.close_drawer(cx);
                        cx.notify();
                    });
                }),
            )
        };
        let cached_music = self.config.audio_cache_test_mode.then(|| {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Drive,
                "drawer-phone-cached-music".into(),
                "已缓存的音乐".into(),
                format!("{} 首", self.cached_music.len()),
                matches!(
                    self.page,
                    Some(MainPage::CachedMusic) | Some(MainPage::CachedTrack(_))
                ),
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.close_drawer(cx);
                        app.open_cached_music(cx);
                    });
                }),
            )
        });
        let search = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Search,
                "drawer-phone-search".into(),
                "搜索".into(),
                "歌曲 / 专辑 / 歌手 / 歌单".into(),
                self.phone_page == PhonePage::Browse && self.view_tab == ViewTab::Search,
                Box::new(move |_, window, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.page = None;
                        app.view_tab = ViewTab::Search;
                        app.close_drawer(cx);
                        focus_input(&app.search_input, window, cx);
                        cx.notify();
                    });
                }),
            )
        };
        let settings = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Settings,
                "drawer-phone-settings".into(),
                "设置".into(),
                "外观、播放、音源与存储".into(),
                self.settings_open,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.hide_drawer_now();
                        app.open_settings(cx);
                    });
                }),
            )
        };
        let theme_row = {
            let weak = weak.clone();
            let dark = Theme::get(cx).is_dark();
            drawer_row(
                theme,
                phone_main,
                if dark {
                    crate::icons::Icon::Sun
                } else {
                    crate::icons::Icon::Moon
                },
                "drawer-phone-theme".into(),
                if dark {
                    "切换到浅色".into()
                } else {
                    "切换到深色".into()
                },
                String::new(),
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.toggle_appearance(cx);
                        cx.notify();
                    });
                }),
            )
        };
        // 一级导航（曲库 / 搜索）排在最前，播放相关操作其次；
        // 均衡器只保留末尾通用分组里的那一条，避免重复。
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(section)
            .child(library)
            .child(search)
            .child(player);
        if let Some(cached_music) = cached_music {
            body = body.child(cached_music);
        }
        if let Some(lyrics) = lyrics {
            body = body.child(lyrics);
        }
        if let Some(download) = download {
            body = body.child(download);
        }
        let source_section = div()
            .px(px(10.0))
            .pt(px(8.0))
            .pb(px(2.0))
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.text_faint)
            .child("音源");
        let manage_sources = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Sliders,
                "drawer-manage-sources".into(),
                "管理音源".into(),
                format!("{} 个实例", self.source_configs.len()),
                matches!(self.page, Some(MainPage::ManageSources)),
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.close_drawer(cx);
                        app.open_source_manager(cx);
                    });
                }),
            )
        };
        body = body.child(source_section).child(manage_sources);
        for config in &self.source_configs {
            let id = SourceId::new(config.id.clone());
            let detail = if !config.enabled {
                "已关闭".to_string()
            } else if self.registry.get(&id).is_some() {
                if config.is_local() {
                    format!(
                        "本地库 · {} 个目录",
                        config
                            .local
                            .as_ref()
                            .map(|local| local.roots.len())
                            .unwrap_or(0)
                    )
                } else {
                    "已启用".to_string()
                }
            } else {
                "未加载".to_string()
            };
            let weak_source = weak.clone();
            let source_id = id.clone();
            body = body.child(drawer_row(
                theme,
                phone_main,
                if config.is_local() {
                    crate::icons::Icon::Drive
                } else {
                    crate::icons::Icon::Cloud
                },
                SharedString::from(format!("drawer-source-{}", config.id)),
                config.name.clone().into(),
                detail,
                matches!(self.page, Some(MainPage::Source(ref active)) if active == &id),
                Box::new(move |_, _, cx| {
                    let _ = weak_source.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.close_drawer(cx);
                        app.open_source_page(source_id.clone(), cx);
                    });
                }),
            ));
        }
        let playlist_section = div()
            .px(px(10.0))
            .pt(px(8.0))
            .pb(px(2.0))
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.text_faint)
            .child("我的歌单");
        body = body.child(playlist_section);
        for summary in self.playlists.summaries() {
            let weak_playlist = weak.clone();
            let playlist_id = summary.id.clone();
            body = body.child(drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Layers,
                SharedString::from(format!("drawer-playlist-{}", summary.id.0)),
                summary.title.clone().into(),
                format!("{} 首", summary.count),
                matches!(self.page, Some(MainPage::Playlist(ref active)) if active == &summary.id),
                Box::new(move |_, _, cx| {
                    let _ = weak_playlist.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.page = Some(MainPage::Playlist(playlist_id.clone()));
                        app.close_drawer(cx);
                        cx.notify();
                    });
                }),
            ));
        }
        let create_playlist = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Plus,
                "drawer-create-playlist".into(),
                "新建歌单".into(),
                "创建本地歌单".into(),
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.phone_page = PhonePage::Browse;
                        app.close_drawer(cx);
                        app.create_local_playlist(cx);
                    });
                }),
            )
        };
        body.child(create_playlist)
            .child(settings)
            .child(theme_row)
            .child(div().h(px(1.0)).my(px(4.0)).bg(theme.border))
    }

    fn render_drawer_common_actions(
        &self,
        theme: &Theme,
        phone_main: bool,
        weak: &gpui::WeakEntity<ChordialApp>,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let sleep_detail = self
            .sleep_minutes
            .map(|m| format!("{m} 分钟后暂停"))
            .unwrap_or_else(|| "未设置".into());
        let sleep = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Clock,
                "drawer-sleep".into(),
                "睡眠定时".into(),
                sleep_detail,
                self.sleep_minutes.is_some(),
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.drawer_page = DrawerPage::Sleep;
                        cx.notify();
                    });
                }),
            )
        };
        let eq_detail = format!(
            "{} · {}",
            self.eq.preset_name,
            if self.eq.settings.enabled {
                "已开启"
            } else {
                "已关闭"
            }
        );
        let eq = {
            let weak = weak.clone();
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Equalizer,
                "drawer-eq".into(),
                "均衡器".into(),
                eq_detail,
                self.eq.settings.enabled,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.hide_drawer_now();
                        app.open_eq(cx);
                    });
                }),
            )
        };
        let queue = {
            let weak = weak.clone();
            let active = phone_main
                && self.phone_page == PhonePage::Browse
                && self.view_tab == ViewTab::Library
                && self.library_filter == LibraryFilter::Queue;
            drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Queue,
                "drawer-queue".into(),
                "播放队列".into(),
                format!("{} 首", self.queue.len()),
                active,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.hide_drawer_now();
                        if app.phone_shell_active() {
                            app.phone_page = PhonePage::Browse;
                            app.view_tab = ViewTab::Library;
                            app.library_filter = LibraryFilter::Queue;
                        } else if app.immersive {
                            // 队列与歌词共用右侧内容区，不再整页替换播放页。
                            app.set_stage_view(StageView::Queue, cx);
                        } else {
                            app.page = None;
                            app.view_tab = ViewTab::Library;
                            app.library_filter = LibraryFilter::Queue;
                            app.source_route = None;
                        }
                        cx.notify();
                    });
                }),
            )
        };
        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(sleep)
            .child(eq);
        // 歌词入口与右下角按钮同源：只在沉浸层出现，窄窗/强制竖屏
        // 也显示，确保抽屉不是「收起歌词后唯一的恢复入口」失效。
        if self.immersive && self.lyric_view.read(cx).has_lyrics() {
            let weak = weak.clone();
            let visible = self.immersive_lyrics_visible(cx);
            body = body.child(drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Lyrics,
                "drawer-lyrics".into(),
                "歌词".into(),
                if visible {
                    "显示中 · 点击收起".into()
                } else {
                    "已收起 · 点击显示".into()
                },
                visible,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.close_drawer(cx);
                        app.toggle_immersive_lyrics(cx);
                    });
                }),
            ));
        }
        body.child(queue)
    }

    fn render_drawer_audio_info(&self, theme: &Theme) -> gpui::Div {
        let quality = self
            .current_track
            .as_ref()
            .and_then(|t| t.quality.clone())
            .unwrap_or_default();
        let source = self
            .current_track
            .as_ref()
            .map(|t| match &t.origin {
                TrackOrigin::Local { .. } => "本地音乐".to_string(),
                TrackOrigin::Remote { source } => self
                    .source_config_by_id(&source.0)
                    .map(|config| config.name.clone())
                    .unwrap_or_else(|| source.0.clone()),
            })
            .unwrap_or_else(|| "—".into());
        div()
            .w_full()
            .flex_none()
            .rounded(px(10.0))
            .bg(theme.surface_alt)
            .border_1()
            .border_color(theme.border)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child("音频信息"),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(if quality.is_empty() {
                        "音质信息未知".to_string()
                    } else {
                        quality
                    })),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(format!("音源：{source}"))),
            )
    }

    fn render_drawer_album_and_artists(
        &self,
        theme: &Theme,
        phone_main: bool,
        weak: &gpui::WeakEntity<ChordialApp>,
    ) -> Option<gpui::Div> {
        let mut body = div().w_full().flex().flex_col().gap(px(2.0));
        let mut has_content = false;
        // 出自专辑 / 沉浸播放页：与参考视频「…」面板里的信息卡
        // 对齐，让曲目信息也能直接跳转。
        if let Some(album) = self
            .current_track
            .as_ref()
            .and_then(|t| t.album.as_ref())
            .filter(|a| a.id.is_some())
        {
            let weak = weak.clone();
            let name = album.name.clone();
            has_content = true;
            body = body.child(drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Layers,
                "drawer-album".into(),
                "出自专辑".into(),
                name,
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.hide_drawer_now();
                        app.open_album_for_current(cx);
                    });
                }),
            ));
        }
        if self.phone_shell_active() {
            let weak = weak.clone();
            has_content = true;
            body = body.child(drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Expand,
                "drawer-immersive".into(),
                "沉浸播放页".into(),
                "全屏歌词与播放队列".into(),
                false,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.hide_drawer_now();
                        app.open_portrait(cx);
                    });
                }),
            ));
        }

        let artists = self
            .current_track
            .as_ref()
            .map(|t| t.artists.clone())
            .unwrap_or_default();
        if !artists.is_empty() {
            let mut card = div()
                .w_full()
                .flex_none()
                .rounded(px(10.0))
                .bg(theme.surface_alt)
                .border_1()
                .border_color(theme.border)
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .px(px(2.0))
                        .pb(px(2.0))
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child("参与创作的艺术家"),
                );
            for artist in artists {
                let weak_artist = weak.clone();
                let linked = artist.id.is_some();
                card = card.child(
                    div()
                        .id(SharedString::from(format!("drawer-artist-{}", artist.name)))
                        .h(px(if phone_main { 44.0 } else { 34.0 }))
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .px(px(2.0))
                        .rounded(px(7.0))
                        .when(linked, |d| {
                            d.cursor_pointer().hover(|s| s.bg(theme.surface_alt))
                        })
                        .child(
                            div()
                                .size(px(24.0))
                                .rounded(px(12.0))
                                .bg(theme.active)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::icon(
                                    crate::icons::Icon::Person,
                                    12.0,
                                    theme.text_faint,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.0))
                                .text_color(theme.text)
                                .text_ellipsis()
                                .child(SharedString::from(artist.name.clone())),
                        )
                        .when(linked, |d| {
                            d.on_click(move |_, window, cx| {
                                let _ = weak_artist.update(cx, |app, cx| {
                                    app.hide_drawer_now();
                                    app.exit_immersive(cx);
                                    app.open_artist_for_current(cx);
                                    window.focus(&app.focus_handle, cx);
                                    cx.notify();
                                });
                            })
                        }),
                );
            }
            body = body.child(card);
            has_content = true;
        }
        has_content.then_some(body)
    }

    fn render_drawer_exit(
        &self,
        theme: &Theme,
        phone_main: bool,
        weak: &gpui::WeakEntity<ChordialApp>,
    ) -> Option<AnyElement> {
        // 「退出播放页」只属于沉浸模态；手机壳的曲库页由返回键
        // 和底部曲库按钮处理，不能再出现一个名字不符的入口。
        if !self.immersive {
            return None;
        }
        let weak = weak.clone();
        Some(drawer_row(
            theme,
            phone_main,
            crate::icons::Icon::Close,
            "drawer-exit".into(),
            "退出播放页".into(),
            "Esc".into(),
            false,
            Box::new(move |_, window, cx| {
                let _ = weak.update(cx, |app, cx| {
                    app.hide_drawer_now();
                    app.exit_immersive(cx);
                    window.focus(&app.focus_handle, cx);
                    cx.notify();
                });
            }),
        ))
    }

    fn render_drawer_sleep_page(
        &self,
        theme: &Theme,
        phone_main: bool,
        weak: &gpui::WeakEntity<ChordialApp>,
    ) -> gpui::Div {
        let mut body = div().w_full().flex().flex_col().gap(px(2.0));
        for (label, minutes) in [
            ("15 分钟", Some(15u32)),
            ("30 分钟", Some(30u32)),
            ("60 分钟", Some(60u32)),
            ("关闭定时", None),
        ] {
            let weak = weak.clone();
            let active = self.sleep_minutes == minutes;
            body = body.child(drawer_row(
                theme,
                phone_main,
                crate::icons::Icon::Clock,
                match minutes {
                    Some(15) => SharedString::from("drawer-sleep-15"),
                    Some(30) => SharedString::from("drawer-sleep-30"),
                    Some(60) => SharedString::from("drawer-sleep-60"),
                    _ => SharedString::from("drawer-sleep-off"),
                },
                SharedString::from(label),
                if active {
                    "当前已启用".into()
                } else {
                    String::new()
                },
                active,
                Box::new(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| {
                        app.set_sleep_minutes(minutes, cx);
                        app.close_drawer(cx);
                    });
                }),
            ));
        }
        body
    }

    fn render_drawer_impl(
        &self,
        width: f32,
        height: f32,
        now: Instant,
        permanent: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx).clone();
        let weak = cx.entity().downgrade();
        let phone_main = self.phone_shell_active();
        let progress = if permanent {
            1.0
        } else {
            self.drawer_progress(now)
        };
        let safe = crate::responsive::SafeArea::current();
        // Salt Player 式左侧浮卡抽屉：从左边滑入，上下留出安全区与圆角，
        // 不再是从底部升起的半屏面板。平板下作为常驻卡片，四周留边距。
        let panel_w = if permanent {
            (width - 16.0).max(1.0)
        } else {
            (width * 0.72)
                .clamp(252.0, 312.0)
                .min((width - 24.0).max(1.0))
        };
        let margin = 12.0;
        let panel_h = (height - safe.top - safe.bottom - margin * 2.0).max(220.0);
        let (left, top) = if permanent {
            (8.0, safe.top + 8.0)
        } else {
            (-panel_w + (panel_w + margin) * progress, safe.top + margin)
        };

        let (panel_title, back_row) = match self.drawer_page {
            DrawerPage::Root => (if phone_main { "菜单" } else { "更多" }, None),
            DrawerPage::Sleep => {
                let weak = weak.clone();
                let back = drawer_row(
                    &theme,
                    phone_main,
                    crate::icons::Icon::ChevronLeft,
                    "drawer-back".into(),
                    "返回".into(),
                    String::new(),
                    false,
                    Box::new(move |_, _, cx| {
                        let _ = weak.update(cx, |app, cx| {
                            app.drawer_page = DrawerPage::Root;
                            cx.notify();
                        });
                    }),
                );
                ("睡眠定时", Some(back))
            }
        };

        let mut body = div().w_full().flex().flex_col().gap(px(2.0));
        // 分段容器继承正文的 flex 列与 2px 间距，避免提取后改变行距。
        if let Some(back) = back_row {
            body = body.child(back);
        }
        match self.drawer_page {
            DrawerPage::Root => {
                // 一级导航在曲库页底部常驻；抽屉负责播放页/歌词页上的
                // 跳转，以及主题等次级入口。
                if phone_main {
                    body = body
                        .child(self.render_drawer_phone_navigation(&theme, phone_main, &weak, cx));
                }
                body = body.child(self.render_drawer_common_actions(&theme, phone_main, &weak, cx));
                body = body.child(self.render_drawer_audio_info(&theme));
                if let Some(info) = self.render_drawer_album_and_artists(&theme, phone_main, &weak)
                {
                    body = body.child(info);
                }
                if let Some(exit) = self.render_drawer_exit(&theme, phone_main, &weak) {
                    body = body.child(exit);
                }
            }
            DrawerPage::Sleep => {
                body = body.child(self.render_drawer_sleep_page(&theme, phone_main, &weak));
            }
        }

        let header_close = (!permanent).then(|| {
            let weak = weak.clone();
            div()
                .id("drawer-close")
                .size(px(if phone_main { 40.0 } else { 28.0 }))
                .rounded(px(if phone_main { 20.0 } else { 14.0 }))
                .flex()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(theme.hover))
                .child(crate::icons::icon(
                    crate::icons::Icon::Close,
                    14.0,
                    theme.text_dim,
                ))
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.close_drawer(cx));
                })
        });

        let panel = div()
            .id("immersive-drawer-panel")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(panel_w))
            .h(px(panel_h))
            .rounded(px(20.0))
            .bg(theme.surface)
            .shadow(vec![BoxShadow {
                inset: false,
                color: gpui::black().opacity(0.45),
                offset: point(px(10.0), px(0.0)),
                blur_radius: px(34.0),
                spread_radius: px(0.0),
            }])
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w_full()
                    .px(px(16.0))
                    .pt(px(14.0))
                    .pb(px(8.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(panel_title),
                    )
                    .child(
                        header_close
                            .map(|close| close.into_any_element())
                            .unwrap_or_else(|| div().into_any_element()),
                    ),
            )
            .child(
                div()
                    .id("drawer-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(self.smooth_scroll, |d| d.smooth_scroll())
                    .px(px(10.0))
                    .pb(px(12.0))
                    .child(body),
            );

        if permanent {
            return panel.into_any_element();
        }

        let scrim = {
            let weak = weak.clone();
            div()
                .id("immersive-drawer-scrim")
                .absolute()
                .inset_0()
                .bg(gpui::black().opacity(0.22 * progress))
                .occlude()
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.close_drawer(cx));
                })
        };

        scrim.child(panel).into_any_element()
    }
}
