use std::time::Duration;

use chordal_cache::{CacheTags, ObjectCache, PutOutcome, object_key};
use chordal_core::model::{SourceId, Track, TrackId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedAudioInfo {
    track: Track,
    format: String,
}

#[derive(Debug, Clone)]
pub(crate) struct CachedAudio {
    pub(crate) track: Track,
    pub(crate) format: String,
    pub(crate) size: u64,
}

impl CachedAudio {
    pub(crate) fn list(cache: &ObjectCache) -> Vec<Self> {
        let mut items = Vec::new();
        for meta in cache.entries() {
            let Some((source, id)) = parse_info_key(&meta.key) else {
                continue;
            };
            let audio_key = audio_key(&TrackId::new(SourceId::new(source), id));
            let Some(audio) = cache.meta(&audio_key) else {
                continue;
            };
            if !cache.stats().root.join(&audio.file).is_file() {
                continue;
            }
            let Some(info) = cache.get_json::<CachedAudioInfo>(&meta.key) else {
                continue;
            };
            items.push(Self {
                track: info.track,
                format: info.format,
                size: audio.size,
            });
        }
        items.sort_by(|a, b| a.track.title.cmp(&b.track.title));
        items
    }

    pub(crate) fn store(
        cache: &ObjectCache,
        track: &Track,
        url: &str,
        format_hint: Option<&str>,
    ) -> Result<PutOutcome, String> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err("不支持的缓存地址".into());
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(600))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("Chordial/2.0 (", env!("CARGO_PKG_VERSION"), ")"))
            .build()
            .map_err(|e| format!("创建缓存客户端失败：{e}"))?;
        let response = client
            .get(url)
            .send()
            .map_err(|e| format!("缓存请求失败：{e}"))?;
        if !response.status().is_success() {
            return Err(format!("缓存失败：HTTP {}", response.status()));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let format = crate::downloads::audio_extension(url, &content_type, format_hint);
        let bytes = response
            .bytes()
            .map_err(|e| format!("读取缓存音频失败：{e}"))?;
        if bytes.is_empty() {
            return Err("缓存音频为空".into());
        }
        let key = audio_key(&track.id);
        let outcome = cache.put(
            &key,
            &bytes,
            CacheTags {
                content_type: Some(content_type),
                ..Default::default()
            },
        );
        if outcome == PutOutcome::TooLarge {
            return Err("音频超过对象缓存上限，未写入".into());
        }
        if outcome == PutOutcome::Failed {
            return Err("写入音频缓存失败".into());
        }
        let info = CachedAudioInfo {
            track: track.clone(),
            format,
        };
        let info_key = info_key(&track.id);
        if cache.put_json(&info_key, &info, CacheTags::default()) == PutOutcome::Failed {
            cache.remove(&key);
            return Err("写入缓存索引失败".into());
        }
        Ok(outcome)
    }

    pub(crate) fn bytes(cache: &ObjectCache, id: &TrackId) -> Result<Vec<u8>, String> {
        cache
            .get(&audio_key(id))
            .map(|object| object.bytes)
            .ok_or_else(|| "缓存文件已不存在，请刷新列表".into())
    }
}

pub(crate) fn audio_key(id: &TrackId) -> String {
    object_key(id.source.as_str(), "audio", &id.id)
}

fn info_key(id: &TrackId) -> String {
    object_key(id.source.as_str(), "audio-info", &id.id)
}

fn parse_info_key(key: &str) -> Option<(&str, &str)> {
    let mut parts = key.split('/');
    let source = parts.next()?;
    if parts.next()? != "audio-info" {
        return None;
    }
    let id = parts.next()?;
    (parts.next().is_none() && !source.is_empty() && !id.is_empty()).then_some((source, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_info_keys_are_namespaced_by_source() {
        let id = TrackId::new(SourceId::new("netease"), "42");
        assert_eq!(parse_info_key(&info_key(&id)), Some(("netease", "42")));
        assert_eq!(parse_info_key(&audio_key(&id)), None);
        assert_eq!(parse_info_key("netease/audio-info"), None);
    }

    #[test]
    fn cache_info_json_deserializes_remote_track() {
        let info: CachedAudioInfo = serde_json::from_str(
            r#"{"track":{"id":{"source":"netease","id":"42"},"title":"海阔天空","artists":[{"id":null,"name":"Beyond"}],"album":null,"duration_ms":326000,"track_no":null,"year":null,"origin":{"Remote":{"source":"netease"}},"quality":null,"quality_info":null,"dedup_key":"","identity_key":""},"format":"mp3"}"#,
        )
        .unwrap();
        assert_eq!(info.track.id.source.as_str(), "netease");
        assert_eq!(info.track.title, "海阔天空");
    }

    #[test]
    fn lists_only_complete_audio_entries() {
        let root = std::env::temp_dir().join(format!("chordial-audio-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let cache = ObjectCache::open(chordal_cache::CacheConfig {
            root: root.clone(),
            limit_bytes: 1024,
        })
        .unwrap();
        let track = Track::new(
            TrackId::new(SourceId::new("netease"), "42"),
            "海阔天空",
            vec![chordal_core::model::ArtistRef {
                id: None,
                name: "Beyond".into(),
            }],
            None,
            Some(326_000),
            chordal_core::model::TrackOrigin::Remote {
                source: SourceId::new("netease"),
            },
        );
        cache.put(&audio_key(&track.id), b"audio", CacheTags::default());
        assert!(CachedAudio::list(&cache).is_empty());
        cache.put_json(
            &info_key(&track.id),
            &CachedAudioInfo {
                track: track.clone(),
                format: "mp3".into(),
            },
            CacheTags::default(),
        );
        let items = CachedAudio::list(&cache);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].track.title, "海阔天空");
        assert_eq!(items[0].size, 5);
        assert_eq!(CachedAudio::bytes(&cache, &track.id).unwrap(), b"audio");
        let _ = std::fs::remove_dir_all(&root);
    }
}
