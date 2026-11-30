//! `ChordialApp` 的 render_settings_login 行为。
//!
//! 从 app.rs 拆分而来；仅做代码搬移，行为不变。

use super::*;

impl ChordialApp {
    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let _ = cx;
        // 设置页是独立视图：未通知（无点击/输入/滚轮/内存采样刷新）时，
        // 复用上一帧的布局与绘制记录。否则即使主界面只是在跑动画，GPUI
        // 仍会每帧重排整棵设置静态树（300Hz 实测 prepaint ~1.6ms）。
        // 鼠标悬停/点击会通过 window.refresh 或实体 notify 自动绕过缓存。
        if std::env::var_os("CHORDIAL_NO_VIEW_CACHE").is_some() {
            return self.settings_view.clone().into_any_element();
        }
        let style = gpui::StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full();
        let view: gpui::AnyView = self.settings_view.clone().into();
        view.cached(style).into_any_element()
    }

    // ================= 登录面板 =================

    pub(super) fn render_login(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::get(cx).clone();
        let weak = cx.entity().downgrade();
        let tab = self.login_tab;
        let source_name = self
            .login_source_id()
            .and_then(|id| self.source_config_by_id(&id.0))
            .map(|source| source.name.clone())
            .unwrap_or_else(|| "音源".into());
        let phone = self.is_phone();
        let status = self.login_status.clone().unwrap_or_else(|| match tab {
            LoginTab::Qr => "等待扫码".into(),
            LoginTab::Phone => "输入手机号并获取验证码".into(),
        });
        let close_btn = {
            let weak = weak.clone();
            crate::widgets::icon_button(
                &theme,
                crate::icons::icon(crate::icons::Icon::Close, 12.0, theme.text_dim),
                if phone { 44.0 } else { 26.0 },
                "关闭登录",
                move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.close_login(cx));
                },
            )
        };
        let tab_btn = |target: LoginTab, label: &'static str| {
            let weak = weak.clone();
            let active = tab == target;
            div()
                .id(SharedString::from(format!("login-tab-{label}")))
                .h(px(if phone { 44.0 } else { 26.0 }))
                .px(px(10.0))
                .rounded(px(6.0))
                .bg(if active {
                    theme.active
                } else {
                    gpui::transparent_black()
                })
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(if active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if active { theme.text } else { theme.text_faint })
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover).text_color(theme.text))
                .child(label)
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |app, cx| app.switch_login_tab(target, cx));
                })
        };

        let body: AnyElement = match tab {
            LoginTab::Qr => {
                let placeholder = div()
                    .size_full()
                    .bg(theme.surface_alt)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::icons::icon(
                        crate::icons::Icon::Refresh,
                        28.0,
                        theme.text_faint,
                    ))
                    .into_any_element();
                let qr = crate::widgets::cover_thumb(
                    &theme,
                    self.login_qr.clone(),
                    if phone { 180.0 } else { 216.0 },
                    10.0,
                    placeholder,
                );
                let refresh_btn = {
                    let weak = weak.clone();
                    crate::widgets::text_button_with_height(
                        &theme,
                        "刷新二维码",
                        false,
                        if phone { 40.0 } else { 30.0 },
                        move |_, _, cx| {
                            let _ = weak.update(cx, |app, cx| app.refresh_login(cx));
                        },
                    )
                };
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(qr)
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(status)),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_faint)
                            .text_center()
                            .child("按音源提示完成扫码登录；登录状态只保存在本机"),
                    )
                    .child(refresh_btn)
                    .into_any_element()
            }
            LoginTab::Phone => {
                let cooldown = self
                    .captcha_cooldown_until
                    .is_some_and(|until| until > Instant::now());
                let send_btn = {
                    let weak = weak.clone();
                    let label = if cooldown {
                        "已发送"
                    } else {
                        "发送验证码"
                    };
                    crate::widgets::text_button_with_height(
                        &theme,
                        label,
                        false,
                        if phone { 40.0 } else { 30.0 },
                        move |_, _, cx| {
                            let _ = weak.update(cx, |app, cx| app.send_login_captcha(cx));
                        },
                    )
                };
                let login_btn = {
                    let weak = weak.clone();
                    crate::widgets::text_button_with_height(
                        &theme,
                        "登录",
                        true,
                        if phone { 40.0 } else { 30.0 },
                        move |_, _, cx| {
                            let _ = weak.update(cx, |app, cx| app.submit_phone_login(cx));
                        },
                    )
                };
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(self.login_phone_view.clone())
                    .child(self.login_captcha_view.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .child(send_btn)
                            .child(login_btn),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(status)),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_faint)
                            .child("验证码 5 分钟内有效；登录状态只保存在本机"),
                    )
                    .into_any_element()
            }
        };

        let card_w = (self.viewport_width - 24.0).clamp(300.0, 380.0);
        let card_pad = if self.viewport_width < 420.0 {
            16.0
        } else {
            20.0
        };
        let card = div()
            .id("login-card")
            .w(px(card_w))
            .rounded(px(14.0))
            .border_1()
            .border_color(theme.border_strong)
            .bg(theme.surface)
            .shadow(vec![BoxShadow {
                inset: false,
                color: theme.shadow_strong,
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(36.0),
                spread_radius: px(0.0),
            }])
            .p(px(card_pad))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(format!("登录{}", source_name)),
                    )
                    .child(close_btn),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(tab_btn(LoginTab::Qr, "扫码登录"))
                    .child(tab_btn(LoginTab::Phone, "手机号登录")),
            )
            .child(body);

        let weak_overlay = weak.clone();
        div()
            .id("login-overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x00000066))
            .on_click(move |_, _, cx| {
                let _ = weak_overlay.update(cx, |app, cx| app.close_login(cx));
            })
            .child(
                div()
                    .id("login-card-wrap")
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(card),
            )
            .into_any_element()
    }
}
