use core::f32::consts::{PI, TAU};
use thiserror::Error;

pub const MAX_PREVIEW_VOICES: usize = 32;

const MIN_BPM: f32 = 20.0;
const MAX_BPM: f32 = 320.0;
const DEFAULT_NOTE_GAIN: f32 = 0.4;
const DEFAULT_METRONOME_GAIN: f32 = 0.25;
const ATTACK_SECONDS: f32 = 0.004;
const RELEASE_SECONDS: f32 = 0.012;
const METRONOME_DOWNBEAT_HZ: f32 = 1200.0;
const METRONOME_UPBEAT_HZ: f32 = 880.0;
const METRONOME_CLICK_SECONDS: f32 = 0.025;
const METRONOME_DECAY_SECONDS: f32 = 0.006;
const METRONOME_DOWNBEAT_AMP: f32 = 0.9;
const METRONOME_UPBEAT_AMP: f32 = 0.55;
const FUNDAMENTAL_MIX: f32 = 0.78;
const SECOND_HARMONIC_MIX: f32 = 0.22;
const VOICE_HEADROOM_SCALE: f32 = 0.28;
const MIN_MIDI_PITCH: f32 = 0.0;
const MAX_MIDI_PITCH: f32 = 127.0;
const MAX_PAN_SPREAD: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreAuditionNote {
    pub start_sample: u64,
    pub duration_samples: u64,
    pub midi_pitch: u8,
    pub velocity: f32,
    pub measure_number: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePreviewCursor {
    pub sample_position: u64,
    pub current_measure: u32,
    pub beat_in_measure: u8,
    pub is_playing: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScorePreviewDspError {
    #[error("采样率必须大于零")]
    InvalidSampleRate,
    #[error("预览曲速必须位于 20 至 320 BPM 之间")]
    InvalidBpm,
    #[error("音频缓冲长度无效")]
    InvalidBufferSize,
}

#[derive(Debug, Clone, Copy)]
struct PreviewVoice {
    active: bool,
    note_start_sample: u64,
    note_end_sample: u64,
    midi_pitch: u8,
    velocity: f32,
    phase: f32,
    phase_inc: f32,
    pan_left: f32,
    pan_right: f32,
    age_order: u64,
}

impl PreviewVoice {
    const fn inactive() -> Self {
        Self {
            active: false,
            note_start_sample: 0,
            note_end_sample: 0,
            midi_pitch: 0,
            velocity: 0.0,
            phase: 0.0,
            phase_inc: 0.0,
            pan_left: 0.0,
            pan_right: 0.0,
            age_order: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct MetronomeState {
    active: bool,
    phase: f32,
    phase_inc: f32,
    env: f32,
    decay_per_sample: f32,
    samples_left: u32,
}

impl MetronomeState {
    const fn idle() -> Self {
        Self {
            active: false,
            phase: 0.0,
            phase_inc: 0.0,
            env: 0.0,
            decay_per_sample: 1.0,
            samples_left: 0,
        }
    }
}

pub struct ScorePlaybackPreviewEngine {
    sample_rate_hz: f32,
    bpm: f32,
    beats_per_measure: u8,
    metronome_gain: f32,
    note_gain: f32,
    sample_position: u64,
    playing: bool,
    next_voice_age: u64,
    voices: [PreviewVoice; MAX_PREVIEW_VOICES],
    metronome: MetronomeState,
}

impl ScorePlaybackPreviewEngine {
    pub fn new(
        sample_rate_hz: f32,
        bpm: f32,
        beats_per_measure: u8,
    ) -> Result<Self, ScorePreviewDspError> {
        if sample_rate_hz <= 0.0 || !sample_rate_hz.is_finite() {
            return Err(ScorePreviewDspError::InvalidSampleRate);
        }
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) || !bpm.is_finite() {
            return Err(ScorePreviewDspError::InvalidBpm);
        }
        Ok(Self {
            sample_rate_hz,
            bpm,
            beats_per_measure: beats_per_measure.max(1),
            metronome_gain: DEFAULT_METRONOME_GAIN,
            note_gain: DEFAULT_NOTE_GAIN,
            sample_position: 0,
            playing: false,
            next_voice_age: 0,
            voices: [PreviewVoice::inactive(); MAX_PREVIEW_VOICES],
            metronome: MetronomeState::idle(),
        })
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
        if !playing {
            self.clear_runtime_voices();
        }
    }

    pub fn seek_sample(&mut self, sample_position: u64) {
        self.sample_position = sample_position;
        self.clear_runtime_voices();
    }

    pub fn reset(&mut self) {
        self.sample_position = 0;
        self.playing = false;
        self.clear_runtime_voices();
    }

    pub fn set_gains(&mut self, note_gain: f32, metronome_gain: f32) {
        self.note_gain = sanitize_unit(note_gain);
        self.metronome_gain = sanitize_unit(metronome_gain);
    }

    pub fn set_bpm(&mut self, bpm: f32) -> Result<(), ScorePreviewDspError> {
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) || !bpm.is_finite() {
            return Err(ScorePreviewDspError::InvalidBpm);
        }
        self.bpm = bpm;
        Ok(())
    }

    pub fn set_beats_per_measure(&mut self, beats_per_measure: u8) {
        self.beats_per_measure = beats_per_measure.max(1);
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn bpm(&self) -> f32 {
        self.bpm
    }

    pub fn beats_per_measure(&self) -> u8 {
        self.beats_per_measure
    }

    pub fn samples_per_beat(&self) -> u64 {
        let raw = (60.0 / f64::from(self.bpm)) * f64::from(self.sample_rate_hz);
        if !raw.is_finite() || raw < 1.0 {
            return 1;
        }
        raw as u64
    }

    pub fn process_stereo_no_alloc(
        &mut self,
        notes: &[ScoreAuditionNote],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<ScorePreviewCursor, ScorePreviewDspError> {
        if out_left.len() != out_right.len() {
            return Err(ScorePreviewDspError::InvalidBufferSize);
        }
        if out_left.is_empty() {
            return Ok(self.cursor());
        }
        if !self.playing {
            out_left.fill(0.0);
            out_right.fill(0.0);
            return Ok(self.cursor());
        }

        let spb = self.samples_per_beat();
        let beats_per_bar = u64::from(self.beats_per_measure.max(1));
        let attack_samples = (self.sample_rate_hz * ATTACK_SECONDS).max(1.0);
        let release_samples = (self.sample_rate_hz * RELEASE_SECONDS).max(1.0);

        for idx in 0..out_left.len() {
            let pos = self.sample_position;
            if pos.is_multiple_of(spb) {
                let beat_index = pos / spb;
                let is_downbeat = beat_index.is_multiple_of(beats_per_bar);
                self.trigger_metronome(is_downbeat);
            }

            let allow_mid_note = idx == 0;
            self.trigger_due_notes(notes, pos, allow_mid_note);

            let (voice_l, voice_r) = self.render_voices(pos, attack_samples, release_samples);
            let click = self.render_metronome();

            let mixed_l = voice_l * self.note_gain + click * self.metronome_gain;
            let mixed_r = voice_r * self.note_gain + click * self.metronome_gain;

            out_left[idx] = soft_limit(mixed_l);
            out_right[idx] = soft_limit(mixed_r);
            self.sample_position = self.sample_position.saturating_add(1);
        }

        Ok(self.cursor())
    }

    pub fn cursor(&self) -> ScorePreviewCursor {
        let samples_per_beat = self.samples_per_beat();
        let total_beats = self.sample_position / samples_per_beat;
        let beats_per_bar = u64::from(self.beats_per_measure.max(1));
        let measure_zero_based = total_beats / beats_per_bar;
        let beat_zero_based = total_beats % beats_per_bar;
        let current_measure = match u32::try_from(measure_zero_based) {
            Ok(val) => val.saturating_add(1),
            Err(_) => u32::MAX,
        };
        let beat_in_measure = match u8::try_from(beat_zero_based) {
            Ok(val) => val.saturating_add(1),
            Err(_) => 1,
        };
        ScorePreviewCursor {
            sample_position: self.sample_position,
            current_measure,
            beat_in_measure,
            is_playing: self.playing,
        }
    }

    fn clear_runtime_voices(&mut self) {
        self.voices = [PreviewVoice::inactive(); MAX_PREVIEW_VOICES];
        self.metronome = MetronomeState::idle();
    }

    fn trigger_metronome(&mut self, is_downbeat: bool) {
        let freq = if is_downbeat {
            METRONOME_DOWNBEAT_HZ
        } else {
            METRONOME_UPBEAT_HZ
        };
        let amp = if is_downbeat {
            METRONOME_DOWNBEAT_AMP
        } else {
            METRONOME_UPBEAT_AMP
        };
        let click_samples = (self.sample_rate_hz * METRONOME_CLICK_SECONDS).max(1.0) as u32;
        let decay_samples = (self.sample_rate_hz * METRONOME_DECAY_SECONDS).max(1.0);
        self.metronome = MetronomeState {
            active: true,
            phase: 0.0,
            phase_inc: freq / self.sample_rate_hz,
            env: amp,
            decay_per_sample: (-1.0 / decay_samples).exp(),
            samples_left: click_samples,
        };
    }

    fn render_metronome(&mut self) -> f32 {
        if !self.metronome.active {
            return 0.0;
        }
        let sample = (self.metronome.phase * TAU).sin() * self.metronome.env;
        self.metronome.phase = (self.metronome.phase + self.metronome.phase_inc).fract();
        self.metronome.env *= self.metronome.decay_per_sample;
        if self.metronome.samples_left <= 1 {
            self.metronome.active = false;
            self.metronome.samples_left = 0;
        } else {
            self.metronome.samples_left -= 1;
        }
        sanitize_finite(sample)
    }

    fn trigger_due_notes(
        &mut self,
        notes: &[ScoreAuditionNote],
        pos: u64,
        allow_mid_note: bool,
    ) {
        for note in notes {
            if note.duration_samples == 0 {
                continue;
            }
            let end_sample = note.start_sample.saturating_add(note.duration_samples);
            let starts_now = note.start_sample == pos;
            let spans_entry = allow_mid_note && note.start_sample < pos && pos < end_sample;
            if !starts_now && !spans_entry {
                continue;
            }
            if self.is_note_active(note.start_sample, end_sample, note.midi_pitch) {
                continue;
            }
            self.allocate_voice(*note, end_sample);
        }
    }

    fn is_note_active(&self, start_sample: u64, end_sample: u64, midi_pitch: u8) -> bool {
        for voice in &self.voices {
            if voice.active
                && voice.note_start_sample == start_sample
                && voice.note_end_sample == end_sample
                && voice.midi_pitch == midi_pitch
            {
                return true;
            }
        }
        false
    }

    fn allocate_voice(&mut self, note: ScoreAuditionNote, end_sample: u64) {
        let mut target_idx = 0usize;
        let mut found_free = false;
        let mut oldest_age = u64::MAX;

        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                target_idx = idx;
                found_free = true;
                break;
            }
            if voice.age_order < oldest_age {
                oldest_age = voice.age_order;
                target_idx = idx;
            }
        }

        if !found_free && oldest_age == u64::MAX {
            target_idx = 0;
        }

        let freq = midi_pitch_to_hz(note.midi_pitch);
        let (pan_left, pan_right) = midi_pitch_pan(note.midi_pitch);
        self.next_voice_age = self.next_voice_age.saturating_add(1);

        self.voices[target_idx] = PreviewVoice {
            active: true,
            note_start_sample: note.start_sample,
            note_end_sample: end_sample,
            midi_pitch: note.midi_pitch,
            velocity: sanitize_unit(note.velocity),
            phase: 0.0,
            phase_inc: freq / self.sample_rate_hz,
            pan_left,
            pan_right,
            age_order: self.next_voice_age,
        };
    }

    fn render_voices(
        &mut self,
        pos: u64,
        attack_samples: f32,
        release_samples: f32,
    ) -> (f32, f32) {
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            if pos >= voice.note_end_sample {
                voice.active = false;
                continue;
            }
            let elapsed = pos.saturating_sub(voice.note_start_sample);
            let remaining = voice.note_end_sample.saturating_sub(pos);
            let env = note_envelope(elapsed, remaining, attack_samples, release_samples);
            let body = (voice.phase * TAU).sin() * FUNDAMENTAL_MIX
                + (voice.phase * 2.0 * TAU).sin() * SECOND_HARMONIC_MIX;
            let amp = body * env * voice.velocity * VOICE_HEADROOM_SCALE;

            sum_l += amp * voice.pan_left;
            sum_r += amp * voice.pan_right;

            voice.phase = (voice.phase + voice.phase_inc).fract();
            if pos.saturating_add(1) >= voice.note_end_sample {
                voice.active = false;
            }
        }

        (sanitize_finite(sum_l), sanitize_finite(sum_r))
    }
}

fn midi_pitch_to_hz(midi_pitch: u8) -> f32 {
    let clamped = f32::from(midi_pitch).clamp(MIN_MIDI_PITCH, MAX_MIDI_PITCH);
    440.0 * 2.0_f32.powf((clamped - 69.0) / 12.0)
}

fn midi_pitch_pan(midi_pitch: u8) -> (f32, f32) {
    let pan = ((f32::from(midi_pitch) - 60.0) / 48.0).clamp(-MAX_PAN_SPREAD, MAX_PAN_SPREAD);
    let angle = (pan + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}

fn note_envelope(elapsed: u64, remaining: u64, attack_samples: f32, release_samples: f32) -> f32 {
    let attack = (elapsed as f32 / attack_samples).clamp(0.0, 1.0);
    let release = (remaining as f32 / release_samples).clamp(0.0, 1.0);
    attack.min(release)
}

fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn soft_limit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.tanh().clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests;
