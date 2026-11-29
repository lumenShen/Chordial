use std::sync::Arc;

use chordal_cache::PutOutcome;
use chordal_core::model::Track;

use super::*;
use crate::cached_music::CachedAudio;

impl ChordialApp {
    pub(super) fn cached_tracks(&self) -> Arc<Vec<Track>> {
        Arc::new(
            self.cached_music
                .iter()
                .map(|item| item.track.clone())
                .collect(),
        )
    }

    pub(super) fn refresh_cached_music(&mut self, cx: &mut Context<Self>) {
        let cache = self.cache.clone();
        cx.spawn(async move |weak, cx| {
            let items = ChordialApp::run_background(async move { CachedAudio::list(&cache) }).await;
            let _ = weak.update(cx, |app, cx| {
                if let Ok(items) = items {
                    app.cached_music = Arc::new(items);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn open_cached_music(&mut self, cx: &mut Context<Self>) {
        if !self.config.audio_cache_test_mode {
            return;
        }
        self.page = Some(MainPage::CachedMusic);
        self.selection = None;
        self.track_menu = None;
        self.dock_menu = None;
        self.refresh_cached_music(cx);
        cx.notify();
    }

    pub(super) fn open_cached_track(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(track) = self.cached_tracks().get(index).cloned() else {
            return;
        };
        self.page = Some(MainPage::CachedTrack(track.id));
        self.track_menu = None;
        cx.notify();
    }

    pub(super) fn play_cached_list(&mut self, cx: &mut Context<Self>) {
        let tracks = self.cached_tracks();
        if tracks.is_empty() {
            return;
        }
        self.set_queue(tracks, None);
        self.queue_pos = Some(0);
        self.resolve_and_play(cx);
        self.show_phone_player(cx);
        cx.notify();
    }

    pub(super) fn play_cached_track(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(track) = self.cached_tracks().get(index).cloned() else {
            return;
        };
        self.set_queue(Arc::new(vec![track]), None);
        self.queue_pos = Some(0);
        self.resolve_and_play(cx);
        self.show_phone_player(cx);
        cx.notify();
    }

    pub(super) fn cache_audio_for_track(
        &mut self,
        track: Track,
        url: String,
        format_hint: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if !self.config.audio_cache_test_mode
            || self.audio_cache_in_flight.contains(&track.id)
            || self
                .cache
                .meta(&crate::cached_music::audio_key(&track.id))
                .is_some()
        {
            return;
        }
        self.audio_cache_in_flight.insert(track.id.clone());
        let cache = self.cache.clone();
        let title = track.title.clone();
        cx.spawn(async move |weak, cx| {
            let track_id = track.id.clone();
            let result = ChordialApp::run_background(async move {
                CachedAudio::store(&cache, &track, &url, format_hint.as_deref())
            })
            .await;
            let _ = weak.update(cx, |app, cx| {
                app.audio_cache_in_flight.remove(&track_id);
                match result {
                    Ok(Ok(PutOutcome::Inserted | PutOutcome::Replaced)) => {
                        app.info_message = Some(format!("已缓存「{title}」"));
                        app.refresh_cached_music(cx);
                    }
                    Ok(Ok(_)) => app.refresh_cached_music(cx),
                    Ok(Err(error)) => {
                        tracing::warn!(track = %track_id, %error, "audio cache failed")
                    }
                    Err(_) => tracing::warn!(track = %track_id, "audio cache worker unavailable"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn save_cached_track_permanent(
        &mut self,
        id: &chordal_core::model::TrackId,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.cached_music.iter().find(|item| &item.track.id == id) else {
            return;
        };
        if self.permanent_save_in_flight.contains(id) {
            self.info_message = Some("这首正在存为永久，请稍候".into());
            cx.notify();
            return;
        }
        let track = item.track.clone();
        let format = item.format.clone();
        if self.downloads.path_for(id).is_some() {
            self.info_message = Some("这首已经存为永久了".into());
            cx.notify();
            return;
        }
        let cache = self.cache.clone();
        let downloads = self.downloads.clone();
        let id = id.clone();
        self.permanent_save_in_flight.insert(id.clone());
        let title = track.title.clone();
        self.info_message = Some(format!("正在将「{title}」存为永久…"));
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let id_for_task = id.clone();
            let result = ChordialApp::run_background(async move {
                let bytes = CachedAudio::bytes(&cache, &id_for_task)?;
                downloads.save_blocking(
                    &track,
                    &bytes,
                    Some(&format),
                    &crate::downloads::DownloadExtras::default(),
                )
            })
            .await;
            let _ = weak.update(cx, |app, cx| {
                app.permanent_save_in_flight.remove(&id);
                match result {
                    Ok(Ok(path)) => {
                        app.info_message = Some(format!("已存为永久：{}", path.display()));
                        app.status_message = None;
                        if let Some(local) = app.local_source.clone()
                            && local.roots().iter().any(|root| path.starts_with(root))
                        {
                            app.spawn_library_scan(local, cx);
                        }
                    }
                    Ok(Err(error)) => app.status_message = Some(format!("存为永久失败：{error}")),
                    Err(_) => app.status_message = Some("后台任务繁忙，请稍后重试".into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
