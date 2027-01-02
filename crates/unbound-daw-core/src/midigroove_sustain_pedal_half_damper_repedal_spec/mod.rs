use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalZone {
    Dry,
    HalfDamper,
    FullSustain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PedalPolarity {
    Normal,
    Inverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceState {
    KeyDown,
    Sustained,
    Releasing,
    Caught,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpecError {
    CcOutOfRange { value: u8 },
    InvalidThresholds { dry_max: u8, full_min: u8 },
    PitchOutOfRange { pitch: u8 },
    VelocityOutOfRange { velocity: u8 },
    InvalidEnergy { energy: f64 },
    InvalidTime { time_ms: f64 },
    TimeRegression { current_ms: f64, previous_ms: f64 },
    InvalidCurveExponent { exponent: f64 },
    InvalidDecayRate { rate: f64 },
    InvalidCatchParameter { value: f64 },
    InvalidRetriggerPolicy,
    InvalidPolarityConfig,
    UnknownVoice { pitch: u8 },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CcOutOfRange { value } => {
                write!(f, "CC64 数值 {} 超出合法范围 0..=127", value)
            }
            Self::InvalidThresholds { dry_max, full_min } => {
                write!(
                    f,
                    "踏板分区阈值无效：干音上限 {}，全延音下限 {}",
                    dry_max, full_min
                )
            }
            Self::PitchOutOfRange { pitch } => {
                write!(f, "MIDI 音高 {} 超出合法范围 0..=127", pitch)
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "MIDI 力度 {} 超出合法范围 0..=127", velocity)
            }
            Self::InvalidEnergy { energy } => {
                write!(f, "余振能量 {} 必须为 0.0..=1.0 之间的有限浮点数", energy)
            }
            Self::InvalidTime { time_ms } => {
                write!(f, "时间戳 {} 必须为非负有限浮点数", time_ms)
            }
            Self::TimeRegression {
                current_ms,
                previous_ms,
            } => {
                write!(
                    f,
                    "事件时间戳发生倒退：当前 {} 毫秒，先前 {} 毫秒",
                    current_ms, previous_ms
                )
            }
            Self::InvalidCurveExponent { exponent } => {
                write!(f, "阻尼曲线指数 {} 必须为正有限浮点数", exponent)
            }
            Self::InvalidDecayRate { rate } => {
                write!(f, "衰减速率 {} 必须为非负有限浮点数", rate)
            }
            Self::InvalidCatchParameter { value } => {
                write!(f, "重踩捉音参数 {} 超出合法范围 0.0..=1.0", value)
            }
            Self::InvalidRetriggerPolicy => {
                write!(f, "同音高复奏防叠加策略参数无效")
            }
            Self::InvalidPolarityConfig => {
                write!(f, "踏板极性反转校验参数无效")
            }
            Self::UnknownVoice { pitch } => {
                write!(f, "未找到音高 {} 对应的活跃声部", pitch)
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct HalfDamperConfig {
    pub dry_max_cc: u8,
    pub full_sustain_min_cc: u8,
    pub damping_curve_exponent: f64,
    pub polarity: PedalPolarity,
    pub polarity_min_samples: usize,
    pub polarity_invert_ratio: f64,
    pub bass_pitch_ref: u8,
    pub treble_pitch_ref: u8,
    pub bass_catch_bonus: f64,
    pub min_catch_energy: f64,
    pub repedal_window_ms: f64,
    pub dry_decay_per_sec: f64,
    pub full_sustain_decay_per_sec: f64,
    pub retrigger_min_interval_ms: f64,
    pub retrigger_attenuation: f64,
    pub max_stacked_voices_per_pitch: usize,
}

impl HalfDamperConfig {
    pub fn default_piano() -> Self {
        Self {
            dry_max_cc: 31,
            full_sustain_min_cc: 96,
            damping_curve_exponent: 1.35,
            polarity: PedalPolarity::Normal,
            polarity_min_samples: 6,
            polarity_invert_ratio: 0.75,
            bass_pitch_ref: 21,
            treble_pitch_ref: 108,
            bass_catch_bonus: 0.25,
            min_catch_energy: 0.03,
            repedal_window_ms: 180.0,
            dry_decay_per_sec: 16.0,
            full_sustain_decay_per_sec: 0.45,
            retrigger_min_interval_ms: 12.0,
            retrigger_attenuation: 0.72,
            max_stacked_voices_per_pitch: 1,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.full_sustain_min_cc > 127
            || self.dry_max_cc >= self.full_sustain_min_cc
            || self.full_sustain_min_cc.saturating_sub(self.dry_max_cc) < 2
        {
            return Err(SpecError::InvalidThresholds {
                dry_max: self.dry_max_cc,
                full_min: self.full_sustain_min_cc,
            });
        }
        if !self.damping_curve_exponent.is_finite() || self.damping_curve_exponent <= 0.0 {
            return Err(SpecError::InvalidCurveExponent {
                exponent: self.damping_curve_exponent,
            });
        }
        if self.polarity_min_samples == 0
            || !self.polarity_invert_ratio.is_finite()
            || self.polarity_invert_ratio <= 0.5
            || self.polarity_invert_ratio > 1.0
        {
            return Err(SpecError::InvalidPolarityConfig);
        }
        if self.bass_pitch_ref > 127 {
            return Err(SpecError::PitchOutOfRange {
                pitch: self.bass_pitch_ref,
            });
        }
        if self.treble_pitch_ref > 127 {
            return Err(SpecError::PitchOutOfRange {
                pitch: self.treble_pitch_ref,
            });
        }
        if self.bass_pitch_ref >= self.treble_pitch_ref {
            return Err(SpecError::InvalidCatchParameter {
                value: self.bass_pitch_ref as f64 / 127.0,
            });
        }
        if !self.bass_catch_bonus.is_finite()
            || self.bass_catch_bonus < 0.0
            || self.bass_catch_bonus > 1.0
        {
            return Err(SpecError::InvalidCatchParameter {
                value: self.bass_catch_bonus,
            });
        }
        if !self.min_catch_energy.is_finite()
            || self.min_catch_energy < 0.0
            || self.min_catch_energy > 1.0
        {
            return Err(SpecError::InvalidCatchParameter {
                value: self.min_catch_energy,
            });
        }
        if !self.repedal_window_ms.is_finite() || self.repedal_window_ms <= 0.0 {
            return Err(SpecError::InvalidTime {
                time_ms: self.repedal_window_ms,
            });
        }
        if !self.dry_decay_per_sec.is_finite() || self.dry_decay_per_sec < 0.0 {
            return Err(SpecError::InvalidDecayRate {
                rate: self.dry_decay_per_sec,
            });
        }
        if !self.full_sustain_decay_per_sec.is_finite() || self.full_sustain_decay_per_sec < 0.0 {
            return Err(SpecError::InvalidDecayRate {
                rate: self.full_sustain_decay_per_sec,
            });
        }
        if self.full_sustain_decay_per_sec > self.dry_decay_per_sec {
            return Err(SpecError::InvalidDecayRate {
                rate: self.full_sustain_decay_per_sec,
            });
        }
        if !self.retrigger_min_interval_ms.is_finite() || self.retrigger_min_interval_ms < 0.0 {
            return Err(SpecError::InvalidRetriggerPolicy);
        }
        if !self.retrigger_attenuation.is_finite()
            || self.retrigger_attenuation <= 0.0
            || self.retrigger_attenuation > 1.0
        {
            return Err(SpecError::InvalidRetriggerPolicy);
        }
        if self.max_stacked_voices_per_pitch == 0 {
            return Err(SpecError::InvalidRetriggerPolicy);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PedalReading {
    pub raw_cc: u8,
    pub effective_cc: u8,
    pub polarity: PedalPolarity,
    pub zone: PedalZone,
    pub normalized_travel: f64,
    pub damping_factor: f64,
    pub sustain_factor: f64,
    pub decay_rate_per_sec: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PolarityCheckReport {
    pub configured: PedalPolarity,
    pub suspected_inversion: bool,
    pub resting_cc_avg: f64,
    pub idle_high_ratio: f64,
    pub sample_count: usize,
    pub recommended: PedalPolarity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepedalCatchResult {
    pub pitch: u8,
    pub caught: bool,
    pub catch_coefficient: f64,
    pub residual_energy_before: f64,
    pub residual_energy_after: f64,
    pub elapsed_since_release_ms: f64,
    pub pitch_weight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DamperVoice {
    pub pitch: u8,
    pub velocity: u8,
    pub state: VoiceState,
    pub energy: f64,
    pub note_on_ms: f64,
    pub release_ms: Option<f64>,
    pub retrigger_count: u32,
    pub repedal_catch_count: u32,
    pub active_layers: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteOnDecision {
    pub pitch: u8,
    pub replaced_existing: bool,
    pub attenuated_velocity: u8,
    pub effective_energy: f64,
    pub active_layers: usize,
    pub retrigger_count: u32,
}

#[derive(Clone, Debug)]
pub struct SustainPedalEngine {
    config: HalfDamperConfig,
    current_reading: PedalReading,
    previous_zone: PedalZone,
    last_time_ms: f64,
    voices: BTreeMap<u8, DamperVoice>,
    suppressed_pitches: BTreeSet<u8>,
    polarity_samples: Vec<(bool, u8)>,
}

fn check_cc(raw_cc: u8) -> Result<(), SpecError> {
    if raw_cc > 127 {
        return Err(SpecError::CcOutOfRange { value: raw_cc });
    }
    Ok(())
}

fn check_pitch(pitch: u8) -> Result<(), SpecError> {
    if pitch > 127 {
        return Err(SpecError::PitchOutOfRange { pitch });
    }
    Ok(())
}

fn check_velocity(velocity: u8) -> Result<(), SpecError> {
    if velocity > 127 {
        return Err(SpecError::VelocityOutOfRange { velocity });
    }
    Ok(())
}

fn check_energy(energy: f64) -> Result<(), SpecError> {
    if !energy.is_finite() || energy < 0.0 || energy > 1.0 {
        return Err(SpecError::InvalidEnergy { energy });
    }
    Ok(())
}

fn check_time(time_ms: f64) -> Result<(), SpecError> {
    if !time_ms.is_finite() || time_ms < 0.0 {
        return Err(SpecError::InvalidTime { time_ms });
    }
    Ok(())
}

fn apply_polarity(raw_cc: u8, polarity: PedalPolarity) -> u8 {
    match polarity {
        PedalPolarity::Normal => raw_cc,
        PedalPolarity::Inverted => 127_u8.saturating_sub(raw_cc),
    }
}

fn evaluate_reading(config: &HalfDamperConfig, raw_cc: u8) -> Result<PedalReading, SpecError> {
    check_cc(raw_cc)?;
    let effective_cc = apply_polarity(raw_cc, config.polarity);
    let zone = if effective_cc <= config.dry_max_cc {
        PedalZone::Dry
    } else if effective_cc >= config.full_sustain_min_cc {
        PedalZone::FullSustain
    } else {
        PedalZone::HalfDamper
    };

    let (normalized_travel, damping_factor) = match zone {
        PedalZone::Dry => (0.0, 1.0),
        PedalZone::FullSustain => (1.0, 0.0),
        PedalZone::HalfDamper => {
            let span = (config.full_sustain_min_cc - config.dry_max_cc) as f64;
            let raw_norm = ((effective_cc - config.dry_max_cc) as f64 / span).clamp(0.0, 1.0);
            let sustain = raw_norm.powf(config.damping_curve_exponent).clamp(0.0, 1.0);
            (raw_norm, (1.0 - sustain).clamp(0.0, 1.0))
        }
    };
    let sustain_factor = (1.0 - damping_factor).clamp(0.0, 1.0);
    let decay_rate_per_sec = config.full_sustain_decay_per_sec
        + damping_factor * (config.dry_decay_per_sec - config.full_sustain_decay_per_sec);

    Ok(PedalReading {
        raw_cc,
        effective_cc,
        polarity: config.polarity,
        zone,
        normalized_travel,
        damping_factor,
        sustain_factor,
        decay_rate_per_sec,
    })
}

fn compute_pitch_weight(config: &HalfDamperConfig, pitch: u8) -> f64 {
    let clamped = pitch.clamp(config.bass_pitch_ref, config.treble_pitch_ref);
    let span = (config.treble_pitch_ref - config.bass_pitch_ref) as f64;
    let rel = (clamped - config.bass_pitch_ref) as f64 / span;
    let base = 1.0 - rel;
    (1.0 + base * config.bass_catch_bonus).clamp(0.0, 1.0 + config.bass_catch_bonus)
}

impl SustainPedalEngine {
    pub fn new(config: HalfDamperConfig) -> Result<Self, SpecError> {
        config.validate()?;
        let initial_raw = apply_polarity(0, config.polarity);
        let current_reading = evaluate_reading(&config, initial_raw)?;
        let previous_zone = current_reading.zone;
        Ok(Self {
            config,
            current_reading,
            previous_zone,
            last_time_ms: 0.0,
            voices: BTreeMap::new(),
            suppressed_pitches: BTreeSet::new(),
            polarity_samples: Vec::new(),
        })
    }

    pub fn config(&self) -> &HalfDamperConfig {
        &self.config
    }

    pub fn current_reading(&self) -> &PedalReading {
        &self.current_reading
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn active_pitches(&self) -> BTreeSet<u8> {
        self.voices.keys().copied().collect()
    }

    pub fn suppressed_pitches(&self) -> &BTreeSet<u8> {
        &self.suppressed_pitches
    }

    pub fn voice(&self, pitch: u8) -> Option<&DamperVoice> {
        self.voices.get(&pitch)
    }

    pub fn classify_zone(&self, effective_cc: u8) -> Result<PedalZone, SpecError> {
        check_cc(effective_cc)?;
        let zone = if effective_cc <= self.config.dry_max_cc {
            PedalZone::Dry
        } else if effective_cc >= self.config.full_sustain_min_cc {
            PedalZone::FullSustain
        } else {
            PedalZone::HalfDamper
        };
        Ok(zone)
    }

    pub fn evaluate_cc(&self, raw_cc: u8) -> Result<PedalReading, SpecError> {
        evaluate_reading(&self.config, raw_cc)
    }

    pub fn compute_repedal_catch(
        &self,
        pitch: u8,
        residual_energy: f64,
        elapsed_since_release_ms: f64,
        pedal_depth: f64,
    ) -> Result<RepedalCatchResult, SpecError> {
        check_pitch(pitch)?;
        check_energy(residual_energy)?;
        check_time(elapsed_since_release_ms)?;
        check_energy(pedal_depth)?;

        let pitch_weight = compute_pitch_weight(&self.config, pitch);
        if residual_energy < self.config.min_catch_energy
            || elapsed_since_release_ms > self.config.repedal_window_ms
            || pedal_depth <= 0.0
        {
            return Ok(RepedalCatchResult {
                pitch,
                caught: false,
                catch_coefficient: 0.0,
                residual_energy_before: residual_energy,
                residual_energy_after: 0.0,
                elapsed_since_release_ms,
                pitch_weight,
            });
        }

        let window_factor =
            (1.0 - elapsed_since_release_ms / self.config.repedal_window_ms).clamp(0.0, 1.0);
        let energy_factor = residual_energy.sqrt().clamp(0.0, 1.0);
        let coeff = (pedal_depth * window_factor * energy_factor * pitch_weight).clamp(0.0, 1.0);
        let caught = coeff > 0.0;
        let energy_after = (residual_energy * coeff).clamp(0.0, 1.0);

        Ok(RepedalCatchResult {
            pitch,
            caught,
            catch_coefficient: coeff,
            residual_energy_before: residual_energy,
            residual_energy_after: energy_after,
            elapsed_since_release_ms,
            pitch_weight,
        })
    }

    pub fn advance_time(&mut self, time_ms: f64) -> Result<(), SpecError> {
        check_time(time_ms)?;
        if time_ms < self.last_time_ms {
            return Err(SpecError::TimeRegression {
                current_ms: time_ms,
                previous_ms: self.last_time_ms,
            });
        }
        let dt_sec = (time_ms - self.last_time_ms) / 1000.0;
        self.last_time_ms = time_ms;
        if dt_sec <= 0.0 {
            return Ok(());
        }

        let pedal_decay = self.current_reading.decay_rate_per_sec;
        let dry_decay = self.config.dry_decay_per_sec;
        let floor_energy = self.config.min_catch_energy * 0.1;
        let mut to_remove = Vec::new();

        for (pitch, voice) in self.voices.iter_mut() {
            let decay_rate = match voice.state {
                VoiceState::KeyDown => self.config.full_sustain_decay_per_sec * 0.5,
                VoiceState::Sustained | VoiceState::Caught => pedal_decay,
                VoiceState::Releasing => dry_decay,
            };
            let factor = (-decay_rate * dt_sec).exp();
            voice.energy = (voice.energy * factor).clamp(0.0, 1.0);
            if voice.state != VoiceState::KeyDown && voice.energy < floor_energy {
                to_remove.push(*pitch);
            }
        }

        for pitch in to_remove {
            self.voices.remove(&pitch);
        }
        Ok(())
    }

    pub fn apply_cc(
        &mut self,
        time_ms: f64,
        raw_cc: u8,
    ) -> Result<(PedalReading, Vec<RepedalCatchResult>), SpecError> {
        self.advance_time(time_ms)?;
        let reading = evaluate_reading(&self.config, raw_cc)?;
        let was_dry = self.previous_zone == PedalZone::Dry;
        let entering_sustain =
            matches!(reading.zone, PedalZone::HalfDamper | PedalZone::FullSustain);

        let mut catches = Vec::new();
        if was_dry && entering_sustain {
            let releasing_pitches: Vec<u8> = self
                .voices
                .iter()
                .filter_map(|(p, v)| {
                    if v.state == VoiceState::Releasing {
                        Some(*p)
                    } else {
                        None
                    }
                })
                .collect();

            for pitch in releasing_pitches {
                if let Some(voice) = self.voices.get(&pitch) {
                    let elapsed = match voice.release_ms {
                        Some(rel) => (time_ms - rel).max(0.0),
                        None => 0.0,
                    };
                    let res = self.compute_repedal_catch(
                        pitch,
                        voice.energy,
                        elapsed,
                        reading.sustain_factor,
                    )?;
                    if res.caught {
                        if let Some(v_mut) = self.voices.get_mut(&pitch) {
                            v_mut.state = VoiceState::Caught;
                            v_mut.energy = res.residual_energy_after;
                            v_mut.repedal_catch_count = v_mut.repedal_catch_count.saturating_add(1);
                        }
                    }
                    catches.push(res);
                }
            }
        } else if reading.zone == PedalZone::Dry {
            for voice in self.voices.values_mut() {
                if matches!(voice.state, VoiceState::Sustained | VoiceState::Caught) {
                    voice.state = VoiceState::Releasing;
                    voice.release_ms = Some(time_ms);
                }
            }
        } else if entering_sustain {
            for voice in self.voices.values_mut() {
                if voice.state == VoiceState::Releasing && voice.release_ms.is_some() {
                    voice.state = VoiceState::Sustained;
                }
            }
        }

        self.previous_zone = reading.zone;
        self.current_reading = reading.clone();
        Ok((reading, catches))
    }

    pub fn note_on(
        &mut self,
        time_ms: f64,
        pitch: u8,
        velocity: u8,
    ) -> Result<NoteOnDecision, SpecError> {
        check_pitch(pitch)?;
        check_velocity(velocity)?;
        self.advance_time(time_ms)?;

        if velocity == 0 {
            self.note_off(time_ms, pitch)?;
            return Ok(NoteOnDecision {
                pitch,
                replaced_existing: false,
                attenuated_velocity: 0,
                effective_energy: 0.0,
                active_layers: 0,
                retrigger_count: 0,
            });
        }

        let base_energy = (velocity as f64 / 127.0).clamp(0.0, 1.0);
        if let Some(existing) = self.voices.get(&pitch).cloned() {
            let since_last = (time_ms - existing.note_on_ms).max(0.0);
            let rapidly_retriggered = since_last < self.config.retrigger_min_interval_ms;
            let stacked = existing.active_layers >= self.config.max_stacked_voices_per_pitch;
            let attenuated_vel = if rapidly_retriggered || stacked {
                ((velocity as f64) * self.config.retrigger_attenuation)
                    .round()
                    .clamp(1.0, 127.0) as u8
            } else {
                velocity
            };
            let effective_energy = if rapidly_retriggered || stacked {
                (base_energy * self.config.retrigger_attenuation)
                    .max(existing.energy * 0.5)
                    .clamp(0.0, 1.0)
            } else {
                base_energy
            };
            let next_layers = if stacked {
                self.config.max_stacked_voices_per_pitch
            } else {
                existing.active_layers.saturating_add(1)
            };
            let next_retrigger = existing.retrigger_count.saturating_add(1);
            self.suppressed_pitches.insert(pitch);
            self.voices.insert(
                pitch,
                DamperVoice {
                    pitch,
                    velocity: attenuated_vel,
                    state: VoiceState::KeyDown,
                    energy: effective_energy,
                    note_on_ms: time_ms,
                    release_ms: None,
                    retrigger_count: next_retrigger,
                    repedal_catch_count: existing.repedal_catch_count,
                    active_layers: next_layers,
                },
            );
            return Ok(NoteOnDecision {
                pitch,
                replaced_existing: true,
                attenuated_velocity: attenuated_vel,
                effective_energy,
                active_layers: next_layers,
                retrigger_count: next_retrigger,
            });
        }

        self.suppressed_pitches.remove(&pitch);
        self.voices.insert(
            pitch,
            DamperVoice {
                pitch,
                velocity,
                state: VoiceState::KeyDown,
                energy: base_energy,
                note_on_ms: time_ms,
                release_ms: None,
                retrigger_count: 0,
                repedal_catch_count: 0,
                active_layers: 1,
            },
        );
        Ok(NoteOnDecision {
            pitch,
            replaced_existing: false,
            attenuated_velocity: velocity,
            effective_energy: base_energy,
            active_layers: 1,
            retrigger_count: 0,
        })
    }

    pub fn note_off(&mut self, time_ms: f64, pitch: u8) -> Result<(), SpecError> {
        check_pitch(pitch)?;
        self.advance_time(time_ms)?;
        let zone = self.current_reading.zone;
        let voice = self
            .voices
            .get_mut(&pitch)
            .ok_or(SpecError::UnknownVoice { pitch })?;
        voice.release_ms = Some(time_ms);
        voice.state = match zone {
            PedalZone::Dry => VoiceState::Releasing,
            PedalZone::HalfDamper | PedalZone::FullSustain => VoiceState::Sustained,
        };
        Ok(())
    }

    pub fn record_polarity_sample(
        &mut self,
        any_note_held: bool,
        raw_cc: u8,
    ) -> Result<(), SpecError> {
        check_cc(raw_cc)?;
        self.polarity_samples.push((any_note_held, raw_cc));
        Ok(())
    }

    pub fn check_polarity(&self) -> PolarityCheckReport {
        let mut idle_count = 0usize;
        let mut idle_high_count = 0usize;
        let mut idle_sum = 0u64;

        for &(any_note_held, raw_cc) in &self.polarity_samples {
            if !any_note_held {
                idle_count = idle_count.saturating_add(1);
                idle_sum = idle_sum.saturating_add(raw_cc as u64);
                let effective = apply_polarity(raw_cc, self.config.polarity);
                if effective >= self.config.full_sustain_min_cc {
                    idle_high_count = idle_high_count.saturating_add(1);
                }
            }
        }

        let resting_cc_avg = if idle_count > 0 {
            idle_sum as f64 / idle_count as f64
        } else {
            0.0
        };
        let idle_high_ratio = if idle_count > 0 {
            idle_high_count as f64 / idle_count as f64
        } else {
            0.0
        };
        let suspected_inversion = idle_count >= self.config.polarity_min_samples
            && idle_high_ratio >= self.config.polarity_invert_ratio;
        let recommended = if suspected_inversion {
            match self.config.polarity {
                PedalPolarity::Normal => PedalPolarity::Inverted,
                PedalPolarity::Inverted => PedalPolarity::Normal,
            }
        } else {
            self.config.polarity
        };

        PolarityCheckReport {
            configured: self.config.polarity,
            suspected_inversion,
            resting_cc_avg,
            idle_high_ratio,
            sample_count: idle_count,
            recommended,
        }
    }

    pub fn apply_recommended_polarity(&mut self) -> Result<PolarityCheckReport, SpecError> {
        let report = self.check_polarity();
        if report.suspected_inversion {
            self.config.polarity = report.recommended;
            let raw_cc = self.current_reading.raw_cc;
            let refreshed = evaluate_reading(&self.config, raw_cc)?;
            self.previous_zone = refreshed.zone;
            self.current_reading = refreshed;
        }
        Ok(report)
    }

    pub fn clear_polarity_history(&mut self) {
        self.polarity_samples.clear();
    }

    pub fn reset(&mut self) {
        self.voices.clear();
        self.suppressed_pitches.clear();
        self.polarity_samples.clear();
        self.last_time_ms = 0.0;
        if let Ok(reading) = evaluate_reading(&self.config, apply_polarity(0, self.config.polarity))
        {
            self.previous_zone = reading.zone;
            self.current_reading = reading;
        }
    }
}

#[cfg(test)]
mod tests;
