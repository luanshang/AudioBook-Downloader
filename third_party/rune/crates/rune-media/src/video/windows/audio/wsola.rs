//! Pitch-preserving time-stretcher using Waveform Similarity Overlap-Add (WSOLA).
//!
//! Keeps speech/audiobook pitch unchanged across `0.5x ~ 3.0x` playback rates by
//! overlapping 50%-spaced Hann-windowed segments aligned via normalized cross-correlation.

use super::Chunk;
use std::collections::VecDeque;
use std::f32::consts::PI;

/// Synthesis hop duration (20 ms; full overlap window is 2 * hop = 40 ms).
const HOP_SECS: f64 = 0.020;
/// Search radius around nominal analysis position (+/- 12 ms, covers pitch down to ~83 Hz).
const SEARCH_SECS: f64 = 0.012;

pub(super) struct WsolaStretcher {
    channels: usize,
    sample_rate: f64,
    hop: usize,
    search: usize,
    fade_in: Vec<f32>,
    in_buf: Vec<f32>,
    in_head_pts: f64,
    in_tail_pts: f64,
    next_input_pos: f64,
    prev_tail: Vec<f32>,
    primed: bool,
    out_buf: VecDeque<f32>,
    ref_mono: Vec<f32>,
    cand_mono: Vec<f32>,
}

impl WsolaStretcher {
    pub(super) fn new(channels: usize, sample_rate: f64, start_pts: f64) -> Self {
        let hop = ((sample_rate * HOP_SECS).round() as usize).max(16);
        let search = ((sample_rate * SEARCH_SECS).round() as usize).max(8);
        let fade_in = (0..hop)
            .map(|i| 0.5 * (1.0 - (PI * i as f32 / hop as f32).cos()))
            .collect();
        Self {
            channels,
            sample_rate,
            hop,
            search,
            fade_in,
            in_buf: Vec::with_capacity((hop * 4 + search * 2) * channels),
            in_head_pts: start_pts,
            in_tail_pts: start_pts,
            next_input_pos: 0.0,
            prev_tail: vec![0.0; hop * channels],
            primed: false,
            out_buf: VecDeque::with_capacity(hop * 2 * channels),
            ref_mono: vec![0.0; hop],
            cand_mono: Vec::with_capacity(hop + search * 2 + 1),
        }
    }

    pub(super) fn matches_format(&self, channels: usize, sample_rate: f64) -> bool {
        self.channels == channels && (self.sample_rate - sample_rate).abs() < 1e-6
    }

    /// Earliest media timestamp still referenced by the stretcher; chunks ending before this
    /// can be discarded from the shared queue.
    pub(super) fn keep_from_pts(&self) -> f64 {
        (self.in_head_pts - 0.05).max(0.0)
    }

    /// Fills `out` with `out.len() / channels` pitch-preserved frames at `playback_rate`.
    pub(super) fn render(&mut self, chunks: &VecDeque<Chunk>, out: &mut [f32], gain: f32, playback_rate: f64) {
        let frames = out.len() / self.channels;
        let needed_samples = frames * self.channels;
        while self.out_buf.len() < needed_samples {
            if !self.produce_hop(chunks, playback_rate) {
                break;
            }
        }
        let mut i = 0;
        while i < needed_samples {
            if let Some(s) = self.out_buf.pop_front() {
                out[i] = s * gain;
            } else {
                out[i] = 0.0;
            }
            i += 1;
        }
    }

    fn pull_input(&mut self, chunks: &VecDeque<Chunk>, min_frames: usize) {
        let mut in_frames = self.in_buf.len() / self.channels;
        while in_frames < min_frames {
            let Some(chunk) = chunks.iter().find(|c| {
                let end = c.pts + (c.samples.len() / self.channels) as f64 / self.sample_rate;
                end > self.in_tail_pts + 0.5 / self.sample_rate
            }) else {
                break;
            };
            let need = min_frames - in_frames;
            let start = ((self.in_tail_pts - chunk.pts) * self.sample_rate).round() as i64;
            if start < 0 {
                let n = ((-start) as usize).min(need);
                self.in_buf.resize(self.in_buf.len() + n * self.channels, 0.0);
                self.in_tail_pts += n as f64 / self.sample_rate;
                in_frames += n;
            } else {
                let start = start as usize;
                let chunk_frames = chunk.samples.len() / self.channels;
                let avail = chunk_frames.saturating_sub(start);
                if avail == 0 {
                    // Guard against rounding edge at exact chunk boundary.
                    self.in_tail_pts = chunk.pts + chunk_frames as f64 / self.sample_rate + 1.0 / self.sample_rate;
                    continue;
                }
                let n = avail.min(need);
                let s0 = start * self.channels;
                let s1 = (start + n) * self.channels;
                self.in_buf.extend_from_slice(&chunk.samples[s0..s1]);
                self.in_tail_pts += n as f64 / self.sample_rate;
                in_frames += n;
            }
        }
    }

    fn produce_hop(&mut self, chunks: &VecDeque<Chunk>, playback_rate: f64) -> bool {
        if !self.primed {
            let need = 2 * self.hop;
            self.pull_input(chunks, need);
            if self.in_buf.len() / self.channels < need {
                return false;
            }
            let hop_samples = self.hop * self.channels;
            self.out_buf.extend(self.in_buf[..hop_samples].iter().copied());
            self.prev_tail.copy_from_slice(&self.in_buf[hop_samples..2 * hop_samples]);
            self.primed = true;
            self.next_input_pos = self.hop as f64 * playback_rate;
            return true;
        }

        let target = self.next_input_pos.round().max(0.0) as usize;
        let lo = target.saturating_sub(self.search);
        let ideal_hi = target + self.search;
        let ideal_need = ideal_hi + 2 * self.hop;
        self.pull_input(chunks, ideal_need);

        let in_frames = self.in_buf.len() / self.channels;
        if in_frames < target + 2 * self.hop {
            // Not enough decoded audio yet (buffer underrun or end of stream).
            return false;
        }
        let hi = ideal_hi.min(in_frames - 2 * self.hop);
        let best = self.find_best_offset(lo, hi, target);

        let chs = self.channels;
        for i in 0..self.hop {
            let w_in = self.fade_in[i];
            let w_out = 1.0 - w_in;
            let base_in = (best + i) * chs;
            let base_prev = i * chs;
            for ch in 0..chs {
                let sample = self.prev_tail[base_prev + ch] * w_out + self.in_buf[base_in + ch] * w_in;
                self.out_buf.push_back(sample);
            }
        }

        let tail_start = (best + self.hop) * chs;
        let tail_end = (best + 2 * self.hop) * chs;
        self.prev_tail.copy_from_slice(&self.in_buf[tail_start..tail_end]);

        self.next_input_pos += self.hop as f64 * playback_rate;

        let safe_drop = (self.next_input_pos.floor() as usize)
            .saturating_sub(self.search)
            .min(self.in_buf.len() / chs);
        if safe_drop >= self.hop {
            self.in_buf.drain(..safe_drop * chs);
            self.next_input_pos -= safe_drop as f64;
            self.in_head_pts += safe_drop as f64 / self.sample_rate;
        }
        true
    }

    fn find_best_offset(&mut self, lo: usize, hi: usize, target: usize) -> usize {
        if lo >= hi {
            return target.clamp(lo, hi);
        }
        let chs = self.channels;
        let inv_ch = 1.0 / chs as f32;

        let mut ref_energy = 0.0f32;
        for i in 0..self.hop {
            let mut sum = 0.0f32;
            let base = i * chs;
            for ch in 0..chs {
                sum += self.prev_tail[base + ch];
            }
            let v = sum * inv_ch;
            self.ref_mono[i] = v;
            ref_energy += v * v;
        }
        if ref_energy < 1e-8 {
            return target.clamp(lo, hi);
        }

        let span = hi - lo;
        let cand_len = span + self.hop;
        self.cand_mono.clear();
        self.cand_mono.reserve(cand_len);
        for i in 0..cand_len {
            let mut sum = 0.0f32;
            let base = (lo + i) * chs;
            for ch in 0..chs {
                sum += self.in_buf[base + ch];
            }
            self.cand_mono.push(sum * inv_ch);
        }

        let step = if self.hop >= 64 { 4 } else { 1 };
        let mut best_d = target.saturating_sub(lo).min(span);
        let mut best_score = f32::NEG_INFINITY;

        let mut d = 0;
        while d <= span {
            let mut dot = 0.0f32;
            let mut energy = 0.0f32;
            let mut k = 0;
            while k < self.hop {
                let r = self.ref_mono[k];
                let c = self.cand_mono[d + k];
                dot += r * c;
                energy += c * c;
                k += step;
            }
            if energy > 1e-10 {
                let score = dot / energy.sqrt();
                if score > best_score {
                    best_score = score;
                    best_d = d;
                }
            }
            d += step;
        }

        if step > 1 {
            let fine_lo = best_d.saturating_sub(step);
            let fine_hi = (best_d + step).min(span);
            let mut fine_best = best_d;
            let mut fine_score = f32::NEG_INFINITY;
            for fd in fine_lo..=fine_hi {
                let mut dot = 0.0f32;
                let mut energy = 0.0f32;
                for k in 0..self.hop {
                    let r = self.ref_mono[k];
                    let c = self.cand_mono[fd + k];
                    dot += r * c;
                    energy += c * c;
                }
                if energy > 1e-10 {
                    let score = dot / energy.sqrt();
                    if score > fine_score {
                        fine_score = score;
                        fine_best = fd;
                    }
                }
            }
            best_d = fine_best;
        }

        lo + best_d
    }
}
