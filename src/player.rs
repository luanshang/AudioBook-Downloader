use crate::worker::Platform;
use std::time::Duration;
use windows::{
    Foundation::{TimeSpan, Uri},
    Media::{
        Core::MediaSource,
        Playback::{MediaPlaybackState, MediaPlayer as Player},
    },
    core::HSTRING,
};

pub const SPEED_STEPS: [f32; 6] = [0.5, 1.0, 1.5, 2.0, 2.5, 3.0];

pub struct AudioPlayer {
    player: Option<Player>,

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
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self {
            player: None,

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
        let result = (|| -> windows::core::Result<Player> {
            let source = MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(&url))?)?;
            let p = Player::new()?;
            p.SetSource(&source)?;
            p.SetVolume(self.volume as f64)?;
            p.Play()?;
            Ok(p)
        })();
        let clip = match result {
            Ok(p) => p,
            Err(e) => {
                self.error_message = Some(e.to_string());
                return;
            }
        };
        if let Some(old) = self.player.take() {
            let _ = old.Close();
        }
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
        self.pending_seek = if resume_sec > 2.0 {
            Some(resume_sec)
        } else {
            None
        };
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
        if let Ok(url) = url::Url::from_file_path(&path) {
            self.play_url(
                platform,
                track_index,
                track_key,
                title,
                url.to_string(),
                1,
                resume_sec,
            )
        } else {
            self.error_message = Some("本地文件路径无效".into());
        }
    }
    pub fn toggle(&mut self) {
        if let Some(p) = &self.player {
            let r = if self.is_playing { p.Pause() } else { p.Play() };
            if r.is_ok() {
                self.is_playing = !self.is_playing
            }
        }
    }
    pub fn seek(&mut self, seconds: f64) {
        if let Some(session) = self.player.as_ref().and_then(|p| p.PlaybackSession().ok()) {
            let t = seconds.clamp(0., self.duration_sec);
            if session
                .SetPosition(TimeSpan {
                    Duration: (t * 1e7) as i64,
                })
                .is_ok()
            {
                self.position_sec = t;
            }
        }
    }
    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0., 1.);
        if let Some(p) = &self.player {
            let _ = p.SetVolume(self.volume as f64);
        }
    }
    pub fn set_rate(&mut self, r: f32) {
        self.rate = r.clamp(0.5, 3.);
        if let Some(p) = &self.player {
            let _ = p
                .PlaybackSession()
                .and_then(|s| s.SetPlaybackRate(self.rate as f64));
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

    pub fn poll(&mut self, ui: &mut cpui::Ui) -> bool {
        let Some(session) = self.player.as_ref().and_then(|p| p.PlaybackSession().ok()) else {
            return false;
        };
        if !self.is_playing {
            return false;
        }
        ui.request_repaint_after(Duration::from_millis(250));
        if let Ok(d) = session.NaturalDuration() {
            if self.duration_sec == 0. && d.Duration > 0 {
                self.duration_sec = d.Duration as f64 / 1e7;
                self.set_rate(self.rate);
                if let Some(pos) = self.pending_seek.take() {
                    self.seek(pos);
                }
            }
        }
        if let Ok(pos) = session.Position() {
            self.position_sec = pos.Duration as f64 / 1e7;
        }
        if session.PlaybackState() == Ok(MediaPlaybackState::Paused)
            && self.duration_sec > 0.
            && self.position_sec + 0.4 >= self.duration_sec
        {
            self.is_playing = false;
            self.ended_track_key = Some(self.track_key.clone())
        }
        true
    }
}
pub fn format_seconds(sec: f64) -> String {
    let total = sec.max(0.0) as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
