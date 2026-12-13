//! 基于 `rune::Player::audio` 的原生音频播放器封装（Windows Media Foundation + WASAPI）。

use crate::core::logger;
use crate::worker::Platform;
use rune::{MediaSource, Player, PlayerState, Tx, Waker};
use std::time::Duration;

pub const SPEED_STEPS: [f32; 6] = [0.5, 1.0, 1.5, 2.0, 2.5, 3.0];

pub struct AudioPlayer {
    player: Option<Player>,
    waker: Option<Waker>,
    pub platform: Option<Platform>,
    pub track_index: Option<usize>,
    pub track_key: String,
    pub title: String,
    pub quality: i32,
    pub volume: f32,
    pub rate: f32,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub is_playing: bool,
    pub error_message: Option<String>,
    pub ended_track_key: Option<String>,
    pending_seek: Option<f64>,
    last_state: Option<PlayerState>,
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self {
            player: None,
            waker: None,
            platform: None,
            track_index: None,
            track_key: String::new(),
            title: String::new(),
            quality: 1,
            volume: 1.0,
            rate: 1.0,
            position_sec: 0.0,
            duration_sec: 0.0,
            is_playing: false,
            error_message: None,
            ended_track_key: None,
            pending_seek: None,
            last_state: None,
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        if let Some(p) = &self.player {
            p.set_waker(waker);
        }
    }

    pub fn play_url(
        &mut self,
        platform: Platform,
        track_index: usize,
        track_key: String,
        title: String,
        url: String,
        quality: i32,
        resume_sec: f64,
    ) {
        logger::info(
            "player",
            &format!("开始播放 [{platform:?}] #{track_index} {title} (resume={resume_sec:.1}s, rate={:.1}x)", self.rate),
        );
        if let Some(old) = self.player.take() {
            old.pause();
        }
        let clip = Player::audio(MediaSource::Url(url));
        clip.set_volume(self.volume);
        clip.set_rate(self.rate);
        if let Some(w) = &self.waker {
            clip.set_waker(w.clone());
        }
        clip.play();
        self.player = Some(clip);
        self.platform = Some(platform);
        self.track_index = Some(track_index);
        self.track_key = track_key;
        self.title = title;
        self.quality = quality;
        self.position_sec = if resume_sec > 2.0 { resume_sec } else { 0.0 };
        self.duration_sec = 0.0;
        self.is_playing = true;
        self.error_message = None;
        self.ended_track_key = None;
        self.pending_seek = if resume_sec > 2.0 { Some(resume_sec) } else { None };
        self.last_state = Some(PlayerState::Loading);
    }

    pub fn play_file(
        &mut self,
        platform: Platform,
        track_index: usize,
        track_key: String,
        title: String,
        path: std::path::PathBuf,
        resume_sec: f64,
    ) {
        logger::info(
            "player",
            &format!(
                "开始播放本地文件 [{platform:?}] #{track_index} {title} (resume={resume_sec:.1}s, rate={:.1}x)",
                self.rate
            ),
        );
        if let Some(old) = self.player.take() {
            old.pause();
        }
        let clip = Player::audio(MediaSource::File(path));
        clip.set_volume(self.volume);
        clip.set_rate(self.rate);
        if let Some(w) = &self.waker {
            clip.set_waker(w.clone());
        }
        clip.play();
        self.player = Some(clip);
        self.platform = Some(platform);
        self.track_index = Some(track_index);
        self.track_key = track_key;
        self.title = title;
        self.quality = 1;
        self.position_sec = if resume_sec > 2.0 { resume_sec } else { 0.0 };
        self.duration_sec = 0.0;
        self.is_playing = true;
        self.error_message = None;
        self.ended_track_key = None;
        self.pending_seek = if resume_sec > 2.0 { Some(resume_sec) } else { None };
        self.last_state = Some(PlayerState::Loading);
    }

    pub fn toggle(&mut self) {
        if let Some(p) = &self.player {
            if p.is_playing() {
                p.pause();
                self.is_playing = false;
            } else {
                p.play();
                self.is_playing = true;
            }
        }
    }

    pub fn seek(&mut self, seconds: f64) {
        if let Some(p) = &self.player {
            let clamped = seconds.clamp(0.0, self.duration_sec.max(0.0));
            p.seek(clamped);
            self.position_sec = clamped;
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(p) = &self.player {
            p.set_volume(self.volume);
        }
    }

    pub fn set_rate(&mut self, rate: f32) {
        let clamped = rate.clamp(0.5, 3.0);
        self.rate = clamped;
        if let Some(p) = &self.player {
            p.set_rate(clamped);
        }
    }

    pub fn cycle_rate(&mut self) -> f32 {
        let cur_idx = SPEED_STEPS
            .iter()
            .position(|&s| (s - self.rate).abs() < 0.05)
            .unwrap_or(1);
        let next = SPEED_STEPS[(cur_idx + 1) % SPEED_STEPS.len()];
        self.set_rate(next);
        next
    }

    /// 在 Rune `poll` 中调用：仅在播放或加载时请求下次定时唤醒，空闲时零重绘。
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(p) = &self.player else {
            return false;
        };
        let state = p.state();
        let playing = p.is_playing();
        let time = p.time();
        let dur = p.duration().unwrap_or(0.0);

        if playing || matches!(state, PlayerState::Loading) {
            tx.wake_after(Duration::from_millis(120));
        }

        let mut changed = false;
        if dur > 0.0 {
            if let Some(target) = self.pending_seek.take() {
                if target < dur - 3.0 {
                    p.seek(target);
                    self.position_sec = target;
                    changed = true;
                }
            }
        }
        if self.pending_seek.is_none() && (time - self.position_sec).abs() > 0.15 {
            self.position_sec = time;
            changed = true;
        }
        if (dur - self.duration_sec).abs() > 0.15 {
            self.duration_sec = dur;
            changed = true;
        }
        if playing != self.is_playing {
            self.is_playing = playing;
            changed = true;
        }
        if self.last_state.as_ref() != Some(&state) {
            if let PlayerState::Failed(ref err) = state {
                let mut detail = if err.is_empty() {
                    "音频播放失败".to_string()
                } else {
                    err.clone()
                };
                if self.quality >= 2 {
                    detail.push_str(
                        "；当前为高清/极致音质，可能是 MGG 加密音频解密或播放器兼容失败，请刷新 App 认证或切换为标准音质。",
                    );
                }
                logger::error("player", &format!("音频播放失败：{detail}"));
                self.error_message = Some(detail);
                self.is_playing = false;
            } else if matches!(state, PlayerState::Ended) {
                self.is_playing = false;
                if !self.track_key.is_empty() {
                    self.ended_track_key = Some(self.track_key.clone());
                }
            }
            self.last_state = Some(state);
            changed = true;
        }
        changed
    }
}

pub fn format_seconds(sec: f64) -> String {
    let total = sec.max(0.0) as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
