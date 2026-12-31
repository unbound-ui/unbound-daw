use core::f64::consts::PI;
use core::f64::consts::TAU;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 300.0;
pub const MIN_BEATS_PER_BAR: u8 = 1;
pub const MAX_BEATS_PER_BAR: u8 = 32;
pub const MIN_SUBDIVISIONS_PER_BEAT: u8 = 1;
pub const MAX_SUBDIVISIONS_PER_BEAT: u8 = 16;
pub const MAX_COUNT_IN_BARS: u8 = 8;

pub const MIN_GAIN: f32 = 0.0;
pub const MAX_GAIN: f32 = 2.0;
pub const DENORMAL_THRESHOLD: f32 = 1e-30;
pub const MAX_VOICES: usize = 4;

const ANTI_POP_FADE_MS: f64 = 0.6;
const STOP_FADE_MS: f64 = 1.5;
const TAIL_FADE_MS: f64 = 2.0;
const MIN_VOICE_DURATION_MS: u32 = 5;
const MAX_VOICE_DURATION_MS: u32 = 250;
const MIN_VOICE_FREQ_HZ: u32 = 100;
const MAX_VOICE_FREQ_HZ: u32 = 8_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickGuideError {
    InvalidSampleRate { value: u32 },
    InvalidBpm { bits: u64 },
    InvalidBeatsPerBar { value: u8 },
    InvalidSubdivisions { value: u8 },
    InvalidCountInBars { value: u8 },
    InvalidGain { channel: &'static str },
    InvalidVoiceDurationMs { ms: u32 },
    InvalidVoiceFrequencyHz { hz: u32 },
    MismatchedStereoBuffer { left_len: usize, right_len: usize },
}

impl fmt::Display for ClickGuideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率 {value} Hz 超出支持范围（{MIN_SAMPLE_RATE_HZ}～{MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBpm { bits } => {
                let bpm = f64::from_bits(bits);
                write!(
                    f,
                    "节拍速度 {bpm:.2} BPM 非法或超出支持范围（{MIN_BPM:.1}～{MAX_BPM:.1} BPM）"
                )
            }
            Self::InvalidBeatsPerBar { value } => {
                write!(
                    f,
                    "每小节拍数 {value} 超出支持范围（{MIN_BEATS_PER_BAR}～{MAX_BEATS_PER_BAR}）"
                )
            }
            Self::InvalidSubdivisions { value } => {
                write!(
                    f,
                    "每拍细分数 {value} 超出支持范围（{MIN_SUBDIVISIONS_PER_BEAT}～{MAX_SUBDIVISIONS_PER_BEAT}）"
                )
            }
            Self::InvalidCountInBars { value } => {
                write!(
                    f,
                    "倒拍小节数 {value} 超出支持范围（0～{MAX_COUNT_IN_BARS}）"
                )
            }
            Self::InvalidGain { channel } => {
                write!(
                    f,
                    "增益参数「{channel}」非有限值或超出范围（{MIN_GAIN:.1}～{MAX_GAIN:.1}）"
                )
            }
            Self::InvalidVoiceDurationMs { ms } => {
                write!(
                    f,
                    "提示音时长 {ms} ms 超出支持范围（{MIN_VOICE_DURATION_MS}～{MAX_VOICE_DURATION_MS} ms）"
                )
            }
            Self::InvalidVoiceFrequencyHz { hz } => {
                write!(
                    f,
                    "提示音基频 {hz} Hz 超出有效声学范围（{MIN_VOICE_FREQ_HZ}～{MAX_VOICE_FREQ_HZ} Hz）"
                )
            }
            Self::MismatchedStereoBuffer {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声输出缓冲长度不一致（左声道 {left_len}，右声道 {right_len}）"
                )
            }
        }
    }
}

impl std::error::Error for ClickGuideError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickBeatKind {
    Downbeat,
    Upbeat,
    Subdivision,
    CountInDownbeat,
    CountInUpbeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickTimbrePreset {
    Woodblock,
    CrispBeep,
    RimStick,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickVoiceProfile {
    pub frequency_hz: f64,
    pub harmonic_ratio: f64,
    pub harmonic_mix: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub gain: f32,
    pub pan: f32,
    pub pitch_drop_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickGuideConfig {
    pub sample_rate_hz: u32,
    pub bpm: f64,
    pub beats_per_bar: u8,
    pub subdivisions_per_beat: u8,
    pub count_in_bars: u8,
    pub master_gain: f32,
    pub downbeat_gain: f32,
    pub upbeat_gain: f32,
    pub subdivision_gain: f32,
    pub count_in_gain: f32,
    pub timbre: ClickTimbrePreset,
    pub click_enabled: bool,
    pub accent_first_beat: bool,
    pub subdivision_enabled: bool,
}

impl ClickGuideConfig {
    #[must_use]
    pub const fn new(sample_rate_hz: u32, bpm: f64) -> Self {
        Self {
            sample_rate_hz,
            bpm,
            beats_per_bar: 4,
            subdivisions_per_beat: 2,
            count_in_bars: 1,
            master_gain: 0.85,
            downbeat_gain: 1.0,
            upbeat_gain: 0.72,
            subdivision_gain: 0.36,
            count_in_gain: 0.92,
            timbre: ClickTimbrePreset::Woodblock,
            click_enabled: true,
            accent_first_beat: true,
            subdivision_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ClickGuideError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ClickGuideError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(ClickGuideError::InvalidBpm {
                bits: self.bpm.to_bits(),
            });
        }
        if self.beats_per_bar < MIN_BEATS_PER_BAR || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(ClickGuideError::InvalidBeatsPerBar {
                value: self.beats_per_bar,
            });
        }
        if self.subdivisions_per_beat < MIN_SUBDIVISIONS_PER_BEAT
            || self.subdivisions_per_beat > MAX_SUBDIVISIONS_PER_BEAT
        {
            return Err(ClickGuideError::InvalidSubdivisions {
                value: self.subdivisions_per_beat,
            });
        }
        if self.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(ClickGuideError::InvalidCountInBars {
                value: self.count_in_bars,
            });
        }
        validate_gain(self.master_gain, "主输出")?;
        validate_gain(self.downbeat_gain, "强拍")?;
        validate_gain(self.upbeat_gain, "弱拍")?;
        validate_gain(self.subdivision_gain, "细分拍")?;
        validate_gain(self.count_in_gain, "倒拍")?;
        Ok(())
    }
}

fn validate_gain(value: f32, channel: &'static str) -> Result<(), ClickGuideError> {
    if !value.is_finite() || value < MIN_GAIN || value > MAX_GAIN {
        return Err(ClickGuideError::InvalidGain { channel });
    }
    Ok(())
}

pub fn validate_voice_profile(profile: &ClickVoiceProfile) -> Result<(), ClickGuideError> {
    if !profile.frequency_hz.is_finite()
        || profile.frequency_hz < f64::from(MIN_VOICE_FREQ_HZ)
        || profile.frequency_hz > f64::from(MAX_VOICE_FREQ_HZ)
    {
        let hz = if profile.frequency_hz.is_finite() && profile.frequency_hz >= 0.0 {
            profile.frequency_hz.round() as u32
        } else {
            0
        };
        return Err(ClickGuideError::InvalidVoiceFrequencyHz { hz });
    }
    let total_ms = profile.attack_ms + profile.decay_ms;
    if !total_ms.is_finite()
        || total_ms < f64::from(MIN_VOICE_DURATION_MS)
        || total_ms > f64::from(MAX_VOICE_DURATION_MS)
    {
        let ms = if total_ms.is_finite() && total_ms >= 0.0 {
            total_ms.round() as u32
        } else {
            0
        };
        return Err(ClickGuideError::InvalidVoiceDurationMs { ms });
    }
    validate_gain(profile.gain, "声部")?;
    Ok(())
}

#[must_use]
pub const fn profile_for_kind(timbre: ClickTimbrePreset, kind: ClickBeatKind) -> ClickVoiceProfile {
    match (timbre, kind) {
        (ClickTimbrePreset::Woodblock, ClickBeatKind::Downbeat) => ClickVoiceProfile {
            frequency_hz: 1_560.0,
            harmonic_ratio: 2.38,
            harmonic_mix: 0.28,
            attack_ms: 0.8,
            decay_ms: 38.0,
            gain: 0.95,
            pan: 0.0,
            pitch_drop_ratio: 1.08,
        },
        (ClickTimbrePreset::Woodblock, ClickBeatKind::Upbeat) => ClickVoiceProfile {
            frequency_hz: 1_040.0,
            harmonic_ratio: 2.24,
            harmonic_mix: 0.22,
            attack_ms: 0.9,
            decay_ms: 32.0,
            gain: 0.72,
            pan: 0.0,
            pitch_drop_ratio: 1.05,
        },
        (ClickTimbrePreset::Woodblock, ClickBeatKind::Subdivision) => ClickVoiceProfile {
            frequency_hz: 780.0,
            harmonic_ratio: 2.12,
            harmonic_mix: 0.14,
            attack_ms: 1.0,
            decay_ms: 20.0,
            gain: 0.42,
            pan: 0.08,
            pitch_drop_ratio: 1.02,
        },
        (ClickTimbrePreset::Woodblock, ClickBeatKind::CountInDownbeat) => ClickVoiceProfile {
            frequency_hz: 1_760.0,
            harmonic_ratio: 2.45,
            harmonic_mix: 0.30,
            attack_ms: 0.7,
            decay_ms: 42.0,
            gain: 0.98,
            pan: 0.0,
            pitch_drop_ratio: 1.10,
        },
        (ClickTimbrePreset::Woodblock, ClickBeatKind::CountInUpbeat) => ClickVoiceProfile {
            frequency_hz: 1_320.0,
            harmonic_ratio: 2.30,
            harmonic_mix: 0.24,
            attack_ms: 0.8,
            decay_ms: 34.0,
            gain: 0.80,
            pan: 0.0,
            pitch_drop_ratio: 1.06,
        },
        (ClickTimbrePreset::CrispBeep, ClickBeatKind::Downbeat) => ClickVoiceProfile {
            frequency_hz: 1_600.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.18,
            attack_ms: 1.2,
            decay_ms: 44.0,
            gain: 0.90,
            pan: 0.0,
            pitch_drop_ratio: 1.0,
        },
        (ClickTimbrePreset::CrispBeep, ClickBeatKind::Upbeat) => ClickVoiceProfile {
            frequency_hz: 1_000.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.12,
            attack_ms: 1.2,
            decay_ms: 36.0,
            gain: 0.68,
            pan: 0.0,
            pitch_drop_ratio: 1.0,
        },
        (ClickTimbrePreset::CrispBeep, ClickBeatKind::Subdivision) => ClickVoiceProfile {
            frequency_hz: 680.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.08,
            attack_ms: 1.5,
            decay_ms: 22.0,
            gain: 0.38,
            pan: -0.08,
            pitch_drop_ratio: 1.0,
        },
        (ClickTimbrePreset::CrispBeep, ClickBeatKind::CountInDownbeat) => ClickVoiceProfile {
            frequency_hz: 1_840.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.20,
            attack_ms: 1.0,
            decay_ms: 48.0,
            gain: 0.94,
            pan: 0.0,
            pitch_drop_ratio: 1.0,
        },
        (ClickTimbrePreset::CrispBeep, ClickBeatKind::CountInUpbeat) => ClickVoiceProfile {
            frequency_hz: 1_280.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.14,
            attack_ms: 1.2,
            decay_ms: 38.0,
            gain: 0.76,
            pan: 0.0,
            pitch_drop_ratio: 1.0,
        },
        (ClickTimbrePreset::RimStick, ClickBeatKind::Downbeat) => ClickVoiceProfile {
            frequency_hz: 1_920.0,
            harmonic_ratio: 2.71,
            harmonic_mix: 0.34,
            attack_ms: 0.6,
            decay_ms: 30.0,
            gain: 0.92,
            pan: 0.0,
            pitch_drop_ratio: 1.18,
        },
        (ClickTimbrePreset::RimStick, ClickBeatKind::Upbeat) => ClickVoiceProfile {
            frequency_hz: 1_420.0,
            harmonic_ratio: 2.61,
            harmonic_mix: 0.28,
            attack_ms: 0.7,
            decay_ms: 26.0,
            gain: 0.70,
            pan: 0.0,
            pitch_drop_ratio: 1.14,
        },
        (ClickTimbrePreset::RimStick, ClickBeatKind::Subdivision) => ClickVoiceProfile {
            frequency_hz: 960.0,
            harmonic_ratio: 2.49,
            harmonic_mix: 0.18,
            attack_ms: 0.8,
            decay_ms: 16.0,
            gain: 0.40,
            pan: 0.12,
            pitch_drop_ratio: 1.08,
        },
        (ClickTimbrePreset::RimStick, ClickBeatKind::CountInDownbeat) => ClickVoiceProfile {
            frequency_hz: 2_120.0,
            harmonic_ratio: 2.76,
            harmonic_mix: 0.36,
            attack_ms: 0.5,
            decay_ms: 34.0,
            gain: 0.96,
            pan: 0.0,
            pitch_drop_ratio: 1.22,
        },
        (ClickTimbrePreset::RimStick, ClickBeatKind::CountInUpbeat) => ClickVoiceProfile {
            frequency_hz: 1_640.0,
            harmonic_ratio: 2.64,
            harmonic_mix: 0.30,
            attack_ms: 0.6,
            decay_ms: 28.0,
            gain: 0.78,
            pan: 0.0,
            pitch_drop_ratio: 1.16,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickEvent {
    pub sample_offset: u64,
    pub kind: ClickBeatKind,
    pub bar_index: u64,
    pub beat_index: u8,
    pub subdivision_index: u8,
    pub is_count_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClickGuideTelemetry {
    pub processed_frames: u64,
    pub triggered_downbeats: u64,
    pub triggered_upbeats: u64,
    pub triggered_subdivisions: u64,
    pub triggered_count_in_beats: u64,
    pub active_voice_count: u8,
    pub last_sample_delta: f32,
    pub max_sample_delta: f32,
    pub peak_abs: f32,
    pub sanitized_non_finite_count: u64,
    pub is_counting_in: bool,
    pub current_bar: u64,
    pub current_beat: u8,
    pub current_subdivision: u8,
}

#[derive(Debug, Clone, Copy)]
struct ClickVoice {
    active: bool,
    stopping: bool,
    elapsed_samples: u64,
    attack_samples: u64,
    total_samples: u64,
    tail_samples: u64,
    stop_elapsed_samples: u64,
    stop_total_samples: u64,
    phase_primary: f64,
    phase_harmonic: f64,
    base_freq_hz: f64,
    harmonic_ratio: f64,
    harmonic_mix: f64,
    pitch_drop_ratio: f64,
    level: f32,
    gain_left: f32,
    gain_right: f32,
    last_raw: f32,
    anti_pop_offset_l: f32,
    anti_pop_offset_r: f32,
    anti_pop_remaining: u64,
    anti_pop_total: u64,
}

impl ClickVoice {
    const fn inactive() -> Self {
        Self {
            active: false,
            stopping: false,
            elapsed_samples: 0,
            attack_samples: 1,
            total_samples: 1,
            tail_samples: 1,
            stop_elapsed_samples: 0,
            stop_total_samples: 1,
            phase_primary: 0.0,
            phase_harmonic: 0.0,
            base_freq_hz: 1_000.0,
            harmonic_ratio: 2.0,
            harmonic_mix: 0.0,
            pitch_drop_ratio: 1.0,
            level: 0.0,
            gain_left: 0.707_106_77,
            gain_right: 0.707_106_77,
            last_raw: 0.0,
            anti_pop_offset_l: 0.0,
            anti_pop_offset_r: 0.0,
            anti_pop_remaining: 0,
            anti_pop_total: 1,
        }
    }

    fn trigger(
        &mut self,
        sample_rate_hz: u32,
        profile: ClickVoiceProfile,
        gain_scale: f32,
        prev_out_l: f32,
        prev_out_r: f32,
    ) {
        let sr = f64::from(sample_rate_hz);
        let attack_samples = ((profile.attack_ms * 0.001) * sr).round().max(1.0) as u64;
        let decay_samples = ((profile.decay_ms * 0.001) * sr).round().max(1.0) as u64;
        let total_samples = attack_samples.saturating_add(decay_samples);
        let tail_samples =
            (((TAIL_FADE_MS * 0.001) * sr).round().max(1.0) as u64).min(decay_samples);
        let anti_pop_total = ((ANTI_POP_FADE_MS * 0.001) * sr).round().max(1.0) as u64;

        let pan = profile.pan.clamp(-1.0, 1.0);
        let pan_angle = (f64::from(pan) + 1.0) * 0.25 * PI;
        let gain_left = pan_angle.cos() as f32;
        let gain_right = pan_angle.sin() as f32;

        self.active = true;
        self.stopping = false;
        self.elapsed_samples = 0;
        self.attack_samples = attack_samples;
        self.total_samples = total_samples;
        self.tail_samples = tail_samples;
        self.stop_elapsed_samples = 0;
        self.stop_total_samples = ((STOP_FADE_MS * 0.001) * sr).round().max(1.0) as u64;
        self.phase_primary = 0.0;
        self.phase_harmonic = 0.0;
        self.base_freq_hz = profile.frequency_hz;
        self.harmonic_ratio = profile.harmonic_ratio;
        self.harmonic_mix = profile.harmonic_mix;
        self.pitch_drop_ratio = profile.pitch_drop_ratio;
        self.level = (profile.gain * gain_scale).clamp(0.0, MAX_GAIN);
        self.gain_left = gain_left;
        self.gain_right = gain_right;
        self.last_raw = 0.0;

        if prev_out_l.abs() > DENORMAL_THRESHOLD || prev_out_r.abs() > DENORMAL_THRESHOLD {
            self.anti_pop_offset_l = prev_out_l;
            self.anti_pop_offset_r = prev_out_r;
            self.anti_pop_remaining = anti_pop_total;
            self.anti_pop_total = anti_pop_total;
        } else {
            self.anti_pop_offset_l = 0.0;
            self.anti_pop_offset_r = 0.0;
            self.anti_pop_remaining = 0;
            self.anti_pop_total = anti_pop_total;
        }
    }

    fn begin_stop(&mut self, sample_rate_hz: u32) {
        if self.active && !self.stopping {
            self.stopping = true;
            self.stop_elapsed_samples = 0;
            self.stop_total_samples = ((STOP_FADE_MS * 0.001) * f64::from(sample_rate_hz))
                .round()
                .max(1.0) as u64;
        }
    }

    fn next_sample(&mut self, sample_rate_hz: u32) -> (f32, f32) {
        if !self.active {
            return (0.0, 0.0);
        }

        let sr = f64::from(sample_rate_hz);
        let t_norm = (self.elapsed_samples as f64) / (self.total_samples.max(1) as f64);

        let pitch_env = 1.0 + (self.pitch_drop_ratio - 1.0) * (-t_norm * 14.0).exp();
        let inst_freq = (self.base_freq_hz * pitch_env).min(sr * 0.45);
        let harm_freq = (inst_freq * self.harmonic_ratio).min(sr * 0.45);

        let inc_primary = TAU * inst_freq / sr;
        let inc_harmonic = TAU * harm_freq / sr;

        let osc_primary = self.phase_primary.sin();
        let osc_harmonic = self.phase_harmonic.sin();

        self.phase_primary += inc_primary;
        if self.phase_primary >= TAU {
            self.phase_primary -= TAU;
        }
        self.phase_harmonic += inc_harmonic;
        if self.phase_harmonic >= TAU {
            self.phase_harmonic -= TAU;
        }

        let raw_wave = osc_primary * (1.0 - self.harmonic_mix) + osc_harmonic * self.harmonic_mix;

        let env = if self.elapsed_samples < self.attack_samples {
            let a = (self.elapsed_samples as f64) / (self.attack_samples.max(1) as f64);
            0.5 * (1.0 - (PI * a).cos())
        } else {
            let decay_pos = self.elapsed_samples - self.attack_samples;
            let decay_len = self
                .total_samples
                .saturating_sub(self.attack_samples)
                .max(1);
            let d = (decay_pos as f64) / (decay_len as f64);
            let exp_decay = (-d * 5.2).exp();
            let remaining = self.total_samples.saturating_sub(self.elapsed_samples);
            let tail = if remaining < self.tail_samples {
                let u = (remaining as f64) / (self.tail_samples.max(1) as f64);
                0.5 * (1.0 - (PI * u).cos())
            } else {
                1.0
            };
            exp_decay * tail
        };

        let stop_gain = if self.stopping {
            let u = (self.stop_elapsed_samples as f64) / (self.stop_total_samples.max(1) as f64);
            if u >= 1.0 {
                0.0
            } else {
                0.5 * (1.0 + (PI * u).cos())
            }
        } else {
            1.0
        };

        let mono = (raw_wave * env * stop_gain) as f32 * self.level;
        self.last_raw = mono;

        let mut out_l = mono * self.gain_left;
        let mut out_r = mono * self.gain_right;

        if self.anti_pop_remaining > 0 {
            let frac = (self.anti_pop_remaining as f64) / (self.anti_pop_total.max(1) as f64);
            let ramp = (0.5 * (1.0 - (PI * frac).cos())) as f32;
            out_l += self.anti_pop_offset_l * ramp;
            out_r += self.anti_pop_offset_r * ramp;
            self.anti_pop_remaining -= 1;
        }

        self.elapsed_samples += 1;
        if self.stopping {
            self.stop_elapsed_samples += 1;
        }
        if (self.elapsed_samples >= self.total_samples
            || (self.stopping && self.stop_elapsed_samples >= self.stop_total_samples))
            && self.anti_pop_remaining == 0
        {
            self.active = false;
            self.stopping = false;
            self.last_raw = 0.0;
        }

        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LiveClickGuideSynth {
    config: ClickGuideConfig,
    voices: [ClickVoice; MAX_VOICES],
    running: bool,
    in_count_in: bool,
    transport_sample: u64,
    next_tick_index: u64,
    samples_per_tick: f64,
    last_out_left: f32,
    last_out_right: f32,
    telemetry: ClickGuideTelemetry,
    last_event: Option<ClickEvent>,
}

impl LiveClickGuideSynth {
    pub fn new(config: ClickGuideConfig) -> Result<Self, ClickGuideError> {
        config.validate()?;
        let samples_per_tick = compute_samples_per_tick(&config);
        Ok(Self {
            config,
            voices: [ClickVoice::inactive(); MAX_VOICES],
            running: false,
            in_count_in: false,
            transport_sample: 0,
            next_tick_index: 0,
            samples_per_tick,
            last_out_left: 0.0,
            last_out_right: 0.0,
            telemetry: ClickGuideTelemetry::default(),
            last_event: None,
        })
    }

    pub fn reconfigure(&mut self, config: ClickGuideConfig) -> Result<(), ClickGuideError> {
        config.validate()?;
        let new_samples_per_tick = compute_samples_per_tick(&config);
        self.config = config;
        self.samples_per_tick = new_samples_per_tick;
        if self.running {
            let approx_tick = (self.transport_sample as f64 / self.samples_per_tick).ceil() as u64;
            self.next_tick_index = approx_tick;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.voices = [ClickVoice::inactive(); MAX_VOICES];
        self.running = false;
        self.in_count_in = false;
        self.transport_sample = 0;
        self.next_tick_index = 0;
        self.last_out_left = 0.0;
        self.last_out_right = 0.0;
        self.telemetry = ClickGuideTelemetry::default();
        self.last_event = None;
    }

    pub fn start(&mut self, with_count_in: bool) {
        self.running = true;
        self.in_count_in = with_count_in && self.config.count_in_bars > 0;
        self.transport_sample = 0;
        self.next_tick_index = 0;
        self.telemetry.is_counting_in = self.in_count_in;
    }

    pub fn stop(&mut self) {
        self.running = false;
        self.in_count_in = false;
        self.telemetry.is_counting_in = false;
        for voice in &mut self.voices {
            voice.begin_stop(self.config.sample_rate_hz);
        }
    }

    pub fn trigger_manual(&mut self, kind: ClickBeatKind) {
        let gain_scale = self.gain_scale_for_kind(kind);
        self.spawn_voice(kind, gain_scale);
        self.record_trigger(kind);
        self.last_event = Some(ClickEvent {
            sample_offset: self.transport_sample,
            kind,
            bar_index: self.telemetry.current_bar,
            beat_index: self.telemetry.current_beat,
            subdivision_index: self.telemetry.current_subdivision,
            is_count_in: matches!(
                kind,
                ClickBeatKind::CountInDownbeat | ClickBeatKind::CountInUpbeat
            ),
        });
    }

    #[must_use]
    pub const fn config(&self) -> ClickGuideConfig {
        self.config
    }

    #[must_use]
    pub const fn telemetry(&self) -> ClickGuideTelemetry {
        self.telemetry
    }

    #[must_use]
    pub const fn last_event(&self) -> Option<ClickEvent> {
        self.last_event
    }

    #[must_use]
    pub const fn sample_exact_period_frames(&self) -> f64 {
        self.samples_per_tick
    }

    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.running
    }

    pub fn process_frame(&mut self) -> (f32, f32) {
        if self.running && self.config.click_enabled {
            let next_sample = (self.next_tick_index as f64 * self.samples_per_tick).round() as u64;
            if self.transport_sample >= next_sample {
                self.dispatch_scheduled_tick(self.next_tick_index);
                self.next_tick_index = self.next_tick_index.saturating_add(1);
            }
        }

        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        let mut active_count = 0_u8;

        for voice in &mut self.voices {
            if voice.active {
                let (vl, vr) = voice.next_sample(self.config.sample_rate_hz);
                sum_l += vl;
                sum_r += vr;
                if voice.active {
                    active_count = active_count.saturating_add(1);
                }
            }
        }

        let mut out_l = sanitize_sample(
            sum_l * self.config.master_gain,
            &mut self.telemetry.sanitized_non_finite_count,
        );
        let mut out_r = sanitize_sample(
            sum_r * self.config.master_gain,
            &mut self.telemetry.sanitized_non_finite_count,
        );

        out_l = out_l.clamp(-1.0, 1.0);
        out_r = out_r.clamp(-1.0, 1.0);

        let delta_l = (out_l - self.last_out_left).abs();
        let delta_r = (out_r - self.last_out_right).abs();
        let frame_delta = delta_l.max(delta_r);
        self.telemetry.last_sample_delta = frame_delta;
        if frame_delta > self.telemetry.max_sample_delta {
            self.telemetry.max_sample_delta = frame_delta;
        }

        let peak = out_l.abs().max(out_r.abs());
        if peak > self.telemetry.peak_abs {
            self.telemetry.peak_abs = peak;
        }

        self.last_out_left = out_l;
        self.last_out_right = out_r;
        self.telemetry.active_voice_count = active_count;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.running {
            self.transport_sample = self.transport_sample.saturating_add(1);
        }

        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, ClickGuideError> {
        if left.len() != right.len() {
            return Err(ClickGuideError::MismatchedStereoBuffer {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame();
            *l = out_l;
            *r = out_r;
        }
        Ok(left.len())
    }

    pub fn process_block_mono(&mut self, out: &mut [f32]) -> usize {
        for sample in out.iter_mut() {
            let (out_l, out_r) = self.process_frame();
            let mono = sanitize_sample(
                (out_l + out_r) * 0.5,
                &mut self.telemetry.sanitized_non_finite_count,
            );
            *sample = mono.clamp(-1.0, 1.0);
        }
        out.len()
    }

    fn dispatch_scheduled_tick(&mut self, tick_index: u64) {
        let subdiv = u64::from(self.config.subdivisions_per_beat);
        let beats = u64::from(self.config.beats_per_bar);
        let ticks_per_bar = beats.saturating_mul(subdiv).max(1);
        let count_in_ticks = u64::from(self.config.count_in_bars).saturating_mul(ticks_per_bar);

        let bar_index = tick_index / ticks_per_bar;
        let tick_in_bar = tick_index % ticks_per_bar;
        let beat_index = (tick_in_bar / subdiv) as u8;
        let subdivision_index = (tick_in_bar % subdiv) as u8;

        let is_count_in = self.in_count_in && tick_index < count_in_ticks;
        if self.in_count_in && tick_index >= count_in_ticks {
            self.in_count_in = false;
        }

        self.telemetry.is_counting_in = is_count_in;
        self.telemetry.current_bar = bar_index;
        self.telemetry.current_beat = beat_index;
        self.telemetry.current_subdivision = subdivision_index;

        let kind = if subdivision_index > 0 {
            if !self.config.subdivision_enabled {
                return;
            }
            ClickBeatKind::Subdivision
        } else if is_count_in {
            if beat_index == 0 && self.config.accent_first_beat {
                ClickBeatKind::CountInDownbeat
            } else {
                ClickBeatKind::CountInUpbeat
            }
        } else if beat_index == 0 && self.config.accent_first_beat {
            ClickBeatKind::Downbeat
        } else {
            ClickBeatKind::Upbeat
        };

        let gain_scale = self.gain_scale_for_kind(kind);
        self.spawn_voice(kind, gain_scale);
        self.record_trigger(kind);
        self.last_event = Some(ClickEvent {
            sample_offset: self.transport_sample,
            kind,
            bar_index,
            beat_index,
            subdivision_index,
            is_count_in,
        });
    }

    fn gain_scale_for_kind(&self, kind: ClickBeatKind) -> f32 {
        match kind {
            ClickBeatKind::Downbeat => self.config.downbeat_gain,
            ClickBeatKind::Upbeat => self.config.upbeat_gain,
            ClickBeatKind::Subdivision => self.config.subdivision_gain,
            ClickBeatKind::CountInDownbeat | ClickBeatKind::CountInUpbeat => {
                self.config.count_in_gain
            }
        }
    }

    fn record_trigger(&mut self, kind: ClickBeatKind) {
        match kind {
            ClickBeatKind::Downbeat => {
                self.telemetry.triggered_downbeats =
                    self.telemetry.triggered_downbeats.saturating_add(1);
            }
            ClickBeatKind::Upbeat => {
                self.telemetry.triggered_upbeats =
                    self.telemetry.triggered_upbeats.saturating_add(1);
            }
            ClickBeatKind::Subdivision => {
                self.telemetry.triggered_subdivisions =
                    self.telemetry.triggered_subdivisions.saturating_add(1);
            }
            ClickBeatKind::CountInDownbeat | ClickBeatKind::CountInUpbeat => {
                self.telemetry.triggered_count_in_beats =
                    self.telemetry.triggered_count_in_beats.saturating_add(1);
            }
        }
    }

    fn spawn_voice(&mut self, kind: ClickBeatKind, gain_scale: f32) {
        let profile = profile_for_kind(self.config.timbre, kind);
        let mut chosen_index = 0_usize;
        let mut found_free = false;
        let mut quietest_abs = f32::MAX;

        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                chosen_index = idx;
                found_free = true;
                break;
            }
            let amp = voice.last_raw.abs();
            if amp < quietest_abs {
                quietest_abs = amp;
                chosen_index = idx;
            }
        }

        let (prev_l, prev_r) = if found_free {
            (0.0, 0.0)
        } else {
            let v = self.voices[chosen_index];
            (v.last_raw * v.gain_left, v.last_raw * v.gain_right)
        };

        self.voices[chosen_index].trigger(
            self.config.sample_rate_hz,
            profile,
            gain_scale,
            prev_l,
            prev_r,
        );
    }
}

fn compute_samples_per_tick(config: &ClickGuideConfig) -> f64 {
    let beats_per_sec = config.bpm / 60.0;
    let ticks_per_sec = beats_per_sec * f64::from(config.subdivisions_per_beat);
    f64::from(config.sample_rate_hz) / ticks_per_sec
}

pub fn sanitize_sample(sample: f32, counter: &mut u64) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < DENORMAL_THRESHOLD) {
        *counter = counter.saturating_add(1);
        0.0
    } else {
        sample
    }
}

#[must_use]
pub fn compute_fingerprint_fnv1a(samples: &[f32]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &s in samples {
        let bits = if s == 0.0 { 0_u32 } else { s.to_bits() };
        for byte in bits.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}

#[cfg(test)]
mod tests;
