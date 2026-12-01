//! 设置中心：render_general_playback（由 settings.rs 拆分，行为不变）。

use super::*;

impl SettingsView {
    pub(super) fn render_general(
        &self,
        theme: &Theme,
        weak: &gpui::WeakEntity<Self>,
    ) -> AnyElement {
        let theme_choice = {
            let mut items: Vec<(
                &'static str,
                bool,
                Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
            )> = Vec::new();
            for (mode, label) in [(Appearance::Light, "浅色"), (Appearance::Dark, "深色")] {
                let weak = weak.clone();
                let active = self.appearance == mode;
                items.push((
                    label,
                    active,
                    Box::new(move |_, window, cx| {
                        let _ = weak.update(cx, |view, cx| {
                            view.appearance = mode;
                            view.emit(SettingsAction::SetAppearance(mode), window, cx);
                            cx.notify();
                        });
                    }),
                ));
            }
            segmented(theme, "settings-theme", items)
        };
        let preference = {
            let mut items: Vec<(
                &'static str,
                bool,
                Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
            )> = Vec::new();
            for (pref, label) in [
                (SourcePreference::Auto, "音质优先"),
                (SourcePreference::PreferLocal, "本地优先"),
                (SourcePreference::PreferOnline, "在线优先"),
            ] {
                let weak = weak.clone();
                let active = self.source_preference == pref;
                items.push((
                    label,
                    active,
                    Box::new(move |_, window, cx| {
                        let _ = weak.update(cx, |view, cx| {
                            view.source_preference = pref;
                            view.emit(SettingsAction::SetSourcePreference(pref), window, cx);
                            cx.notify();
                        });
                    }),
                ));
            }
            segmented(theme, "settings-source-pref", items)
        };

        let smooth_scroll = {
            let weak = weak.clone();
            toggle(
                theme,
                self.smooth_scroll,
                "settings-smooth-scroll",
                gpui::rgb(0x3B82F6).into(),
                move |on, window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        view.smooth_scroll = on;
                        view.emit(SettingsAction::SetSmoothScroll(on), window, cx);
                        cx.notify();
                    });
                },
            )
        };

        let motion_preset = {
            let mut items: Vec<(
                &'static str,
                bool,
                Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
            )> = Vec::new();
            for preset in [
                MotionPreset::Compact,
                MotionPreset::Balanced,
                MotionPreset::Soft,
                MotionPreset::Bouncy,
            ] {
                let weak = weak.clone();
                let active = self.motion_preset == preset;
                items.push((
                    preset.label(),
                    active,
                    Box::new(move |_, window, cx| {
                        let _ = weak.update(cx, |view, cx| {
                            view.apply_motion_preset(preset, window, cx);
                        });
                    }),
                ));
            }
            segmented(theme, "settings-motion-preset", items)
        };

        let duration_preset = |label: &'static str, value: f32| {
            let weak = weak.clone();
            let active = (self.animation_duration_multiplier - value).abs() < 0.001;
            chip(theme, label, active, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.set_motion_duration_preset(value, window, cx);
                });
            })
        };
        let duration_controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(56.0))
                    .child(self.motion_duration_field.view.clone()),
            )
            .child(hint(theme, "×"))
            .child(div().w(px(8.0)))
            .child(duration_preset("时长 0.5", 0.5))
            .child(duration_preset("时长 1.0", 1.0))
            .child(duration_preset("时长 1.5", 1.5))
            .child(duration_preset("时长 2.0", 2.0))
            .into_any_element();

        let overshoot_preset = |label: &'static str, value: f32| {
            let weak = weak.clone();
            let active = (self.animation_overshoot_multiplier - value).abs() < 0.001;
            chip(theme, label, active, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.set_motion_overshoot_preset(value, window, cx);
                });
            })
        };
        let overshoot_controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(56.0))
                    .child(self.motion_overshoot_field.view.clone()),
            )
            .child(hint(theme, "×"))
            .child(div().w(px(8.0)))
            .child(overshoot_preset("回弹 0.5", 0.5))
            .child(overshoot_preset("回弹 1.0", 1.0))
            .child(overshoot_preset("回弹 1.5", 1.5))
            .child(overshoot_preset("回弹 2.0", 2.0))
            .into_any_element();

        let perf_overlay = {
            let weak = weak.clone();
            toggle(
                theme,
                self.perf_overlay,
                "settings-perf-overlay",
                gpui::rgb(0x3FB950).into(),
                move |on, window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        view.perf_overlay = on;
                        view.emit(SettingsAction::SetPerfOverlay(on), window, cx);
                        cx.notify();
                    });
                },
            )
        };

        section(
            theme,
            "外观",
            Some("主题即刻切换；两套配色共用同一套布局与字号。"),
            vec![group(
                theme,
                vec![
                    setting_row(
                        theme,
                        "主题",
                        Some("浅色纸面 / 深色炭黑".into()),
                        theme_choice,
                    ),
                    self.font_setting(theme, weak, FontRole::Ui),
                    self.font_setting(theme, weak, FontRole::Mono),
                ],
            )],
        )
        .child(section(
            theme,
            "播放来源",
            Some("本地与在线存在同曲时如何取舍。"),
            vec![group(
                theme,
                vec![setting_row(
                    theme,
                    "同曲优先",
                    Some("音质优先：本地规格更高才播本地；在线优先：除已下载外始终在线".into()),
                    preference,
                )],
            )],
        ))
        .child(section(
            theme,
            "滚动",
            Some("平滑滚动对滚轮/触控板生效；关闭时保留系统原生手感。"),
            vec![group(
                theme,
                vec![setting_row(
                    theme,
                    "平滑滚动",
                    Some("时间基缓动（45ms），默认关闭以避免与触控板惯性叠加".into()),
                    smooth_scroll,
                )],
            )],
        ))
        .child(section(
            theme,
            "动画",
            Some("弹簧手感即刻生效；已开始的动画保持创建时的参数，改动只影响新动画。"),
            vec![group(
                theme,
                vec![
                    setting_row(
                        theme,
                        "手感预设",
                        Some("紧凑起步快、几乎不过冲；柔和临界阻尼不过冲；弹性有克制的回弹".into()),
                        motion_preset,
                    ),
                    setting_row(
                        theme,
                        "时长倍率",
                        Some("大于 1 慢放、小于 1 加速；范围 0.25–3.0，回车应用".into()),
                        duration_controls,
                    ),
                    setting_row(
                        theme,
                        "回弹倍率",
                        Some("大于 1 回弹更明显、小于 1 更稳；范围 0.25–2.0，回车应用".into()),
                        overshoot_controls,
                    ),
                ],
            )],
        ))
        .child(section(
            theme,
            "诊断",
            Some("浮窗置顶悬浮于桌面，实时显示帧率、帧耗时与进程占用。"),
            vec![group(
                theme,
                vec![setting_row(
                    theme,
                    "画面性能浮窗",
                    Some(
                        "显示 FPS、1% Low、P50/P99 帧耗时、CPU 与内存；\
                         CPU 以单核满载为 100%，浮窗可拖动、右上角关闭"
                            .into(),
                    ),
                    perf_overlay,
                )],
            )],
        ))
        .into_any_element()
    }

    /// 字体设置行：显示当前选择，展开后列出系统已安装字体。
    ///
    /// 解析优先级由宿主与 GPUI 共同保证：用户选择 → 程序默认 → 系统 UI
    /// 字体；选择器里只负责把用户的显式选择写回配置。
    fn font_setting(
        &self,
        theme: &Theme,
        weak: &gpui::WeakEntity<Self>,
        role: FontRole,
    ) -> AnyElement {
        let (title, hint_text) = match role {
            FontRole::Ui => (
                "界面字体",
                "界面所有文字（含歌词、输入框）。用户选择优先；未安装时回退到程序默认字体，再回退到系统 UI 字体。",
            ),
            FontRole::Mono => (
                "等宽字体",
                "均衡器与数值排版使用。用户选择优先；未安装时回退到程序默认等宽字体，再回退到系统 UI 字体。",
            ),
        };
        let current = match role {
            FontRole::Ui => self.ui_font.as_deref(),
            FontRole::Mono => self.mono_font.as_deref(),
        };
        let label = match current {
            Some(name) => SharedString::from(name.to_string()),
            None => SharedString::from(auto_font_label(role, &self.installed_fonts)),
        };
        let open = self.font_picker == Some(role);
        let weak_trigger = weak.clone();
        let trigger = div()
            .id(SharedString::from(format!(
                "settings-font-trigger-{}",
                role.id()
            )))
            .h(px(30.0))
            .px(px(10.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(if open { theme.border_strong } else { theme.border })
            .bg(theme.elevated)
            .flex()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .hover(|d| d.bg(theme.hover))
            .child(
                div()
                    .max_w(px(210.0))
                    .overflow_hidden()
                    .text_size(px(12.0))
                    .text_color(theme.text)
                    .child(label),
            )
            .child(icons::icon(Icon::ChevronDown, 11.0, theme.text_dim))
            .on_click(move |_, _, cx| {
                let _ = weak_trigger.update(cx, |view, cx| {
                    view.font_picker = if view.font_picker == Some(role) {
                        None
                    } else {
                        view.font_scroll = gpui::ScrollHandle::new();
                        Some(role)
                    };
                    cx.notify();
                });
            });

        let mut column = div().w_full().flex().flex_col();
        column = column.child(setting_row(
            theme,
            title,
            Some(hint_text.into()),
            trigger.into_any_element(),
        ));
        if open {
            column = column.child(self.font_picker_list(theme, weak, role));
        }
        column.into_any_element()
    }

    fn font_picker_list(
        &self,
        theme: &Theme,
        weak: &gpui::WeakEntity<Self>,
        role: FontRole,
    ) -> AnyElement {
        let needle = self.font_filter.trim().to_lowercase();
        let matches: Vec<&String> = self
            .installed_fonts
            .iter()
            .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle))
            .collect();
        let filtered_empty = !needle.is_empty() && matches.is_empty();

        let mut list = div()
            .id(SharedString::from(format!(
                "settings-font-list-{}",
                role.id()
            )))
            .w_full()
            // 固定高度才能形成滚动视口；同时用 track_scroll 把滚动状态
            // 绑定到设置页，滚轮/滚动条才能作用于这个内嵌列表。
            .h(px(220.0))
            .overflow_y_scroll()
            .track_scroll(&self.font_scroll)
            .px(px(2.0))
            .flex()
            .flex_col()
            .gap(px(1.0));
        list = list.child(self.font_item(theme, weak, role, None, "自动", true));
        for name in matches {
            list = list.child(self.font_item(
                theme,
                weak,
                role,
                Some(name.clone()),
                name.as_str(),
                false,
            ));
        }
        if filtered_empty {
            list = list.child(
                div()
                    .px(px(10.0))
                    .py(px(14.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child("没有匹配的字体"),
            );
        }

        div()
            .w_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(theme.border)
            .bg(theme.elevated)
            .p(px(5.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .px(px(1.0))
                    .child(self.font_filter_view.clone()),
            )
            .child(list)
            .into_any_element()
    }

    fn font_item(
        &self,
        theme: &Theme,
        weak: &gpui::WeakEntity<Self>,
        role: FontRole,
        value: Option<String>,
        label: &str,
        auto: bool,
    ) -> AnyElement {
        let current = match role {
            FontRole::Ui => self.ui_font.as_deref(),
            FontRole::Mono => self.mono_font.as_deref(),
        };
        let active = if auto {
            current.is_none()
        } else {
            current.is_some_and(|name| name == label)
        };
        let weak = weak.clone();
        let value_for_click = value.clone();
        let mut item = div()
            .id(SharedString::from(format!(
                "settings-font-{}-{label}",
                role.id()
            )))
            .h(px(30.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .hover(|d| d.bg(theme.hover))
            .when(active, |d| d.bg(theme.hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(12.0))
                    .text_color(if active { theme.text } else { theme.text_dim })
                    .child(SharedString::from(label.to_string())),
            );
        if !auto {
            // 用该字体本身渲染一小段示例，方便直观比较。
            item = item.child(
                div()
                    .flex_none()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .font_family(SharedString::from(label.to_string()))
                    .child("永 Aa 123"),
            );
        }
        if active {
            item = item.child(icons::icon(Icon::Check, 12.0, theme.accent));
        }
        item.on_click(move |_, window, cx| {
            let action = match role {
                FontRole::Ui => SettingsAction::SetUiFont(value_for_click.clone()),
                FontRole::Mono => SettingsAction::SetMonoFont(value_for_click.clone()),
            };
            let _ = weak.update(cx, |view, cx| {
                match role {
                    FontRole::Ui => view.ui_font = value_for_click.clone(),
                    FontRole::Mono => view.mono_font = value_for_click.clone(),
                }
                view.font_picker = None;
                view.font_filter.clear();
                view.font_filter_state
                    .update(cx, |state, cx| state.set_content("", cx));
                view.emit(action, window, cx);
                cx.notify();
            });
        })
        .into_any_element()
    }

    pub(super) fn render_playback(
        &self,
        theme: &Theme,
        weak: &gpui::WeakEntity<Self>,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut band_rows: Vec<AnyElement> = AudioBandKind::ALL
            .into_iter()
            .enumerate()
            .map(|(index, kind)| {
                let controls = div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w(px(78.0))
                            .child(self.audio_band_low_fields[index].view.clone()),
                    )
                    .child(hint(theme, "Hz"))
                    .child(
                        div()
                            .w(px(78.0))
                            .child(self.audio_band_high_fields[index].view.clone()),
                    )
                    .child(hint(theme, "Hz"))
                    .child(div().w(px(8.0)))
                    .child(hint(theme, "点"))
                    .child(
                        div()
                            .w(px(176.0))
                            .child(self.audio_band_control_fields[index].view.clone()),
                    )
                    .into_any_element();
                setting_row(
                    theme,
                    kind.label(),
                    Some("监听范围 / 控制点编号，回车应用".into()),
                    controls,
                )
            })
            .collect();

        let strength_preset = |label: &'static str, value: f32| {
            let weak = weak.clone();
            let active = (self.beat_strength - value).abs() < 0.001;
            chip(theme, label, active, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.set_beat_strength_preset(value, window, cx);
                });
            })
        };

        let strength_controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(56.0))
                    .child(self.beat_strength_field.view.clone()),
            )
            .child(hint(theme, "%"))
            .child(div().w(px(8.0)))
            .child(strength_preset("轻柔 25%", 0.25))
            .child(strength_preset("标准 50%", 0.5))
            .child(strength_preset("明显 75%", 0.75))
            .child(strength_preset("强烈 100%", 1.0))
            .into_any_element();

        let divisor_preset = |label: &'static str, value: u32| {
            let weak = weak.clone();
            let active = self.background_render_divisor == value;
            chip(theme, label, active, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.set_background_divisor_preset(value, window, cx);
                });
            })
        };

        let divisor_controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(52.0))
                    .child(self.background_divisor_field.view.clone()),
            )
            .child(hint(theme, "N"))
            .child(div().w(px(8.0)))
            .child(divisor_preset("÷1", 1))
            .child(divisor_preset("÷2", 2))
            .child(divisor_preset("÷4", 4))
            .child(divisor_preset("÷8", 8))
            .child(divisor_preset("÷12", 12))
            .into_any_element();

        let sweep_preset = |label: &'static str, value: f32| {
            let weak = weak.clone();
            let active = (self.lyric_sweep_fade_em - value).abs() < 0.001;
            chip(theme, label, active, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.set_lyric_sweep_preset(value, window, cx);
                });
            })
        };

        let sweep_controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(div().w(px(64.0)).child(self.lyric_sweep_field.view.clone()))
            .child(hint(theme, "em"))
            .child(div().w(px(8.0)))
            .child(sweep_preset("0.6", 0.6))
            .child(sweep_preset("1.0", 1.0))
            .child(sweep_preset("1.5", 1.5))
            .child(sweep_preset("2.0", 2.0))
            .into_any_element();

        let eq_switch = {
            let weak = weak.clone();
            toggle(
                theme,
                self.eq_enabled,
                "settings-eq-enabled",
                gpui::rgb(0x3B82F6).into(),
                move |on, window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        view.eq_enabled = on;
                        view.emit(SettingsAction::SetEqEnabled(on), window, cx);
                    });
                },
            )
        };
        let eq_open = {
            let weak = weak.clone();
            small_button(theme, "打开均衡器", true, move |_, window, cx| {
                let _ = weak.update(cx, |view, cx| {
                    view.emit(SettingsAction::OpenEqualizer, window, cx);
                });
            })
        };
        let eq_summary = if self.eq_bands == 0 {
            "尚未配置频段".to_string()
        } else {
            format!(
                "{} · {} 个频段 · {}",
                self.eq_name,
                self.eq_bands,
                if self.eq_enabled {
                    "已开启"
                } else {
                    "已关闭"
                }
            )
        };

        band_rows.push(setting_row(
            theme,
            "效果强度",
            Some("0–150%：五路频段控制的呼吸/旋转/缩放/提亮总倍率，回车应用".into()),
            strength_controls,
        ));
        band_rows.push(setting_row(
            theme,
            "渲染分辨率除数",
            Some(
                "光栅分辨率 = 背景区域设备像素 ÷ N；N 越大越省性能、越模糊，默认 2。÷1 按背景区域原始分辨率渲染，回车应用"
                    .into(),
            ),
            divisor_controls,
        ));

        section(
            theme,
            "背景律动",
            Some("编号每行 5 个：1–5 / 6–10 / 11–15 / 16–20 / 21–25；仅 7,8,9,12,13,14,17,18,19 内部点可分配。"),
            vec![group(theme, band_rows)],
        )
        .child(section(
            theme,
            "歌词",
            Some("动态歌词的整行扫光是一条共享的渐变 mask 前沿；软边越宽，越容易跨过相邻的字/词。"),
            vec![group(
                theme,
                vec![setting_row(
                    theme,
                    "扫光渐变宽度",
                    Some("单位 em（相对主字号），默认 0.6，范围 0.1–4.0，回车应用".into()),
                    sweep_controls,
                )],
            )],
        ))
        .child(section(
            theme,
            "均衡器",
            Some("参数均衡器的开关与详细调节在独立页面完成。"),
            vec![group(
                theme,
                vec![setting_row(
                    theme,
                    "参数均衡器",
                    Some(eq_summary),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(eq_switch)
                        .child(eq_open)
                        .into_any_element(),
                )],
            )],
        ))
        .child(section(
            theme,
            "音频输出",
            Some("设备名取决于平台：Windows 为 WASAPI 端点 ID，Linux 为 ALSA 设备名。"),
            vec![group(
                theme,
                vec![setting_block(
                    theme,
                    "输出设备",
                    Some("留空使用系统默认设备；修改在下次启动时重建音频后端。".to_string()),
                    badge(theme, "重启生效"),
                    div()
                        .w_full()
                        .child(self.device_field.view.clone())
                        .into_any_element(),
                )],
            )],
        ))
        .into_any_element()
    }
}

/// “自动”选项的显示文案：程序默认字体已安装时直接展示，否则提示将回退
/// 到平台系统 UI 字体（渲染层由 GPUI 的字体回退栈完成）。
fn auto_font_label(role: FontRole, installed: &[String]) -> String {
    let default = match role {
        FontRole::Ui => crate::theme::DEFAULT_UI_FONT,
        FontRole::Mono => crate::theme::DEFAULT_MONO_FONT,
    };
    if crate::theme::font_installed(installed, default) {
        format!("自动 · {default}")
    } else {
        "自动 · 系统 UI 字体".to_string()
    }
}
