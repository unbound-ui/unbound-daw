use core::f32::consts::TAU;

const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CEILING_DBFS: f32 = -12.0;
const MAX_CEILING_DBFS: f32 = -0.1;
const DB_FLOOR: f32 = -120.0;
const MAX_DUCK_DEPTH_DB: f32 = 36.0;
const CUE_DETECT_THRESHOLD: f32 = 0.008;
const SUSTAINED_WARNING_DBFS: f32 = -6.0;
const MAX_VOICES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickVoicePreset {
    PrecisionDigital,
    MapleWoodblock,
    HiHatTight,
    CowbellLive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtClickEvent {
    pub sample_offset: u32,
    pub accent_gain: f32,
    pub is_downbeat: bool,
    pub preset: ClickVoicePreset,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct IemBusTelemetry {
    pub peak_l_dbfs: f32,
    pub peak_r_dbfs: f32,
    pub limiter_gr_db: f32,
    pub cue_duck_active: bool,
    pub sustained_warning: bool,
}

#[derive(Debug, Clone, Copy)]
struct ClickVoice {
    active: bool,
    preset: ClickVoicePreset,
    phase: f32,
    phase_secondary: f32,
    age_samples: u32,
    duration_samples: u32,
    gain: f32,
    is_downbeat: bool,
    noise_state: u32,
}

impl ClickVoice {
    const fn inactive() -> Self {
        Self {
            active: false,
            preset: ClickVoicePreset::PrecisionDigital,
            phase: 0.0,
            phase_secondary: 0.0,
            age_samples: 0,
            duration_samples: 1,
            gain: 0.0,
            is_downbeat: false,
            noise_state: 0x9E37_79B9,
        }
    }

    fn trigger(&mut self, event: RtClickEvent, sample_rate: f32, seed: u32) {
        let gain = if event.accent_gain.is_finite() {
            event.accent_gain.clamp(0.0, 2.0)
        } else {
            0.0
        };
        if gain <= 0.0 {
            self.active = false;
            return;
        }
        let duration_ms = match event.preset {
            ClickVoicePreset::PrecisionDigital => 35.0,
            ClickVoicePreset::MapleWoodblock => 45.0,
            ClickVoicePreset::HiHatTight => {
                if event.is_downbeat {
                    28.0
                } else {
                    20.0
                }
            }
            ClickVoicePreset::CowbellLive => 65.0,
        };
        self.active = true;
        self.preset = event.preset;
        self.phase = 0.0;
        self.phase_secondary = 0.0;
        self.age_samples = 0;
        self.duration_samples = ((sample_rate * duration_ms * 0.001).round() as u32).max(16);
        self.gain = gain;
        self.is_downbeat = event.is_downbeat;
        self.noise_state = if seed == 0 { 0x6D2B_79F5 } else { seed };
    }

    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = x;
        let normalized = (x as f32) * (1.0 / u32::MAX as f32);
        normalized * 2.0 - 1.0
    }

    fn next_sample(&mut self, sample_rate: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let age = self.age_samples;
        if age >= self.duration_samples {
            self.active = false;
            return 0.0;
        }
        let inv_sr = 1.0 / sample_rate;
        let t = age as f32 * inv_sr;
        let attack = (age as f32 / 16.0).min(1.0);
        let raw = match self.preset {
            ClickVoicePreset::PrecisionDigital => {
                let freq = if self.is_downbeat { 1_500.0 } else { 1_000.0 };
                let env = (-t * 115.0).exp();
                let s = (self.phase * TAU).sin();
                self.phase = (self.phase + freq * inv_sr).fract();
                s * env
            }
            ClickVoicePreset::MapleWoodblock => {
                let (f1, f2) = if self.is_downbeat {
                    (980.0, 1_470.0)
                } else {
                    (740.0, 1_110.0)
                };
                let env1 = (-t * 95.0).exp();
                let env2 = (-t * 165.0).exp();
                let s = 0.72 * (self.phase * TAU).sin() * env1
                    + 0.28 * (self.phase_secondary * TAU).sin() * env2;
                self.phase = (self.phase + f1 * inv_sr).fract();
                self.phase_secondary = (self.phase_secondary + f2 * inv_sr).fract();
                s
            }
            ClickVoicePreset::HiHatTight => {
                let (f1, f2) = if self.is_downbeat {
                    (6_200.0, 8_900.0)
                } else {
                    (5_400.0, 7_800.0)
                };
                let env = if self.is_downbeat {
                    (-t * 145.0).exp()
                } else {
                    (-t * 210.0).exp()
                };
                let noise = self.next_noise();
                let metal = 0.5 * (self.phase * TAU).sin() + 0.5 * (self.phase_secondary * TAU).sin();
                self.phase = (self.phase + f1 * inv_sr).fract();
                self.phase_secondary = (self.phase_secondary + f2 * inv_sr).fract();
                (0.65 * noise + 0.35 * metal) * env
            }
            ClickVoicePreset::CowbellLive => {
                let (f1, f2) = if self.is_downbeat {
                    (587.0, 845.0)
                } else {
                    (540.0, 800.0)
                };
                let env = (-t * 62.0).exp();
                let sq1 = (self.phase * TAU).sin() * 2.4;
                let sq2 = (self.phase_secondary * TAU).sin() * 2.4;
                self.phase = (self.phase + f1 * inv_sr).fract();
                self.phase_secondary = (self.phase_secondary + f2 * inv_sr).fract();
                (0.55 * sq1.tanh() + 0.45 * sq2.tanh()) * env * 0.75
            }
        };
        self.age_samples = age.saturating_add(1);
        let out = raw * attack * self.gain;
        if out.is_finite() { out } else { 0.0 }
    }
}

pub struct ClickCueIemRtEngine {
    sample_rate: f32,
    ceiling_dbfs: f32,
    ceiling_lin: f32,
    voices: [ClickVoice; MAX_VOICES],
    voice_seed: u32,
    cue_env: f32,
    cue_env_attack_coeff: f32,
    cue_env_release_coeff: f32,
    duck_gain: f32,
    duck_attack_coeff: f32,
    duck_release_coeff: f32,
    limiter_gain: f32,
    limiter_release_coeff: f32,
    sustained_rms_sq: f32,
    sustained_rms_coeff: f32,
    sustained_threshold_lin: f32,
}

impl ClickCueIemRtEngine {
    pub const MAX_EVENTS_PER_BLOCK: usize = 64;
    pub const MAX_CHANNELS: usize = 2;

    pub fn new(sample_rate: f32, ceiling_dbfs: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        let ceil_db = sanitize_ceiling_dbfs(ceiling_dbfs);
        Self {
            sample_rate: sr,
            ceiling_dbfs: ceil_db,
            ceiling_lin: db_to_lin(ceil_db),
            voices: [ClickVoice::inactive(); MAX_VOICES],
            voice_seed: 0xA511_E9B3,
            cue_env: 0.0,
            cue_env_attack_coeff: one_pole_coeff(sr, 2.0),
            cue_env_release_coeff: one_pole_coeff(sr, 180.0),
            duck_gain: 1.0,
            duck_attack_coeff: one_pole_coeff(sr, 8.0),
            duck_release_coeff: one_pole_coeff(sr, 160.0),
            limiter_gain: 1.0,
            limiter_release_coeff: one_pole_coeff(sr, 65.0),
            sustained_rms_sq: 0.0,
            sustained_rms_coeff: one_pole_coeff(sr, 300.0),
            sustained_threshold_lin: db_to_lin(SUSTAINED_WARNING_DBFS),
        }
    }

    pub fn reset(&mut self) {
        self.voices = [ClickVoice::inactive(); MAX_VOICES];
        self.voice_seed = 0xA511_E9B3;
        self.cue_env = 0.0;
        self.duck_gain = 1.0;
        self.limiter_gain = 1.0;
        self.sustained_rms_sq = 0.0;
    }

    pub fn set_hearing_ceiling_dbfs(&mut self, ceiling_dbfs: f32) {
        self.ceiling_dbfs = sanitize_ceiling_dbfs(ceiling_dbfs);
        self.ceiling_lin = db_to_lin(self.ceiling_dbfs);
    }

    pub fn process_click_block(
        &mut self,
        events: &[RtClickEvent],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let len = out_l.len().min(out_r.len());
        let event_count = events.len().min(Self::MAX_EVENTS_PER_BLOCK);
        let mut consumed = [false; Self::MAX_EVENTS_PER_BLOCK];

        for i in 0..len {
            let offset = i as u32;
            for ev_idx in 0..event_count {
                if !consumed[ev_idx] && events[ev_idx].sample_offset == offset {
                    self.trigger_voice(events[ev_idx]);
                    consumed[ev_idx] = true;
                }
            }
            let mut sum = 0.0_f32;
            for voice in &mut self.voices {
                if voice.active {
                    sum += voice.next_sample(self.sample_rate);
                }
            }
            let safe = sanitize_sample(sum).clamp(-1.0, 1.0);
            out_l[i] = safe;
            out_r[i] = safe;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_iem_bus(
        &mut self,
        click_in: &[f32],
        cue_in: &[f32],
        backing_l: &[f32],
        backing_r: &[f32],
        duck_depth_db: f32,
        master_gain_lin: f32,
        split_mono: bool,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> IemBusTelemetry {
        let len = out_l
            .len()
            .min(out_r.len())
            .min(click_in.len())
            .min(cue_in.len())
            .min(backing_l.len())
            .min(backing_r.len());

        let safe_duck_db = if duck_depth_db.is_finite() {
            duck_depth_db.abs().clamp(0.0, MAX_DUCK_DEPTH_DB)
        } else {
            0.0
        };
        let duck_target_lin = db_to_lin(-safe_duck_db);
        let safe_master_gain = if master_gain_lin.is_finite() {
            master_gain_lin.clamp(0.0, 16.0)
        } else {
            0.0
        };
        let ceiling_lin = self.ceiling_lin;

        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut min_limiter_gain = 1.0_f32;
        let mut cue_duck_active = false;
        let mut sustained_warning = false;

        for i in 0..len {
            let click = sanitize_sample(click_in[i]);
            let cue = sanitize_sample(cue_in[i]);
            let back_l = sanitize_sample(backing_l[i]);
            let back_r = sanitize_sample(backing_r[i]);

            let cue_abs = cue.abs();
            let env_coeff = if cue_abs > self.cue_env {
                self.cue_env_attack_coeff
            } else {
                self.cue_env_release_coeff
            };
            self.cue_env += (cue_abs - self.cue_env) * env_coeff;

            let is_cue_active = self.cue_env > CUE_DETECT_THRESHOLD;
            if is_cue_active {
                cue_duck_active = true;
            }
            let target_duck = if is_cue_active { duck_target_lin } else { 1.0 };
            let duck_coeff = if target_duck < self.duck_gain {
                self.duck_attack_coeff
            } else {
                self.duck_release_coeff
            };
            self.duck_gain += (target_duck - self.duck_gain) * duck_coeff;

            let (raw_l, raw_r) = if split_mono {
                let backing_mono = 0.5 * (back_l + back_r) * self.duck_gain;
                (
                    (click + cue) * safe_master_gain,
                    backing_mono * safe_master_gain,
                )
            } else {
                (
                    (click + cue + back_l * self.duck_gain) * safe_master_gain,
                    (click + cue + back_r * self.duck_gain) * safe_master_gain,
                )
            };

            let sample_peak = raw_l.abs().max(raw_r.abs());
            let target_lim = if sample_peak > ceiling_lin && sample_peak > 0.0 {
                ceiling_lin / sample_peak
            } else {
                1.0
            };

            if target_lim < self.limiter_gain {
                self.limiter_gain = target_lim;
            } else {
                self.limiter_gain += (target_lim - self.limiter_gain) * self.limiter_release_coeff;
            }
            if self.limiter_gain < min_limiter_gain {
                min_limiter_gain = self.limiter_gain;
            }

            let final_l = sanitize_sample(raw_l * self.limiter_gain).clamp(-ceiling_lin, ceiling_lin);
            let final_r = sanitize_sample(raw_r * self.limiter_gain).clamp(-ceiling_lin, ceiling_lin);

            out_l[i] = final_l;
            out_r[i] = final_r;

            let abs_l = final_l.abs();
            let abs_r = final_r.abs();
            if abs_l > peak_l {
                peak_l = abs_l;
            }
            if abs_r > peak_r {
                peak_r = abs_r;
            }

            let stereo_power = 0.5 * (final_l * final_l + final_r * final_r);
            self.sustained_rms_sq += (stereo_power - self.sustained_rms_sq) * self.sustained_rms_coeff;
            if self.sustained_rms_sq.sqrt() >= self.sustained_threshold_lin {
                sustained_warning = true;
            }
        }

        let limiter_gr_db = if min_limiter_gain < 1.0 {
            (-20.0 * min_limiter_gain.max(1e-6).log10()).max(0.0)
        } else {
            0.0
        };

        IemBusTelemetry {
            peak_l_dbfs: lin_to_dbfs(peak_l),
            peak_r_dbfs: lin_to_dbfs(peak_r),
            limiter_gr_db,
            cue_duck_active,
            sustained_warning,
        }
    }

    fn trigger_voice(&mut self, event: RtClickEvent) {
        self.voice_seed = self.voice_seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let seed = self.voice_seed;
        if let Some(slot) = self.voices.iter_mut().find(|v| !v.active) {
            slot.trigger(event, self.sample_rate, seed);
            return;
        }
        let mut oldest_idx = 0_usize;
        let mut max_age = 0_u32;
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.age_samples >= max_age {
                max_age = voice.age_samples;
                oldest_idx = idx;
            }
        }
        self.voices[oldest_idx].trigger(event, self.sample_rate, seed);
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() {
        sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE)
    } else {
        DEFAULT_SAMPLE_RATE
    }
}

fn sanitize_ceiling_dbfs(ceiling_dbfs: f32) -> f32 {
    if ceiling_dbfs.is_finite() {
        ceiling_dbfs.clamp(MIN_CEILING_DBFS, MAX_CEILING_DBFS)
    } else {
        -1.0
    }
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db * 0.05)
}

fn lin_to_dbfs(lin: f32) -> f32 {
    if lin.is_finite() && lin > 1e-6 {
        (20.0 * lin.log10()).max(DB_FLOOR)
    } else {
        DB_FLOOR
    }
}

fn one_pole_coeff(sample_rate: f32, time_ms: f32) -> f32 {
    let time_s = (time_ms * 0.001).max(1e-5);
    1.0 - (-1.0 / (sample_rate * time_s)).exp()
}
