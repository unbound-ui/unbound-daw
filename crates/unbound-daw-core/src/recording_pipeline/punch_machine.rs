use serde::{Deserialize, Serialize};

use super::RecordingPipelineError;

pub const MIN_HANDLE_MS: f64 = 0.0;
pub const MAX_HANDLE_MS: f64 = 500.0;
pub const DEFAULT_HANDLE_MS: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum RecordingPhase {
    #[default]
    Idle,
    Armed,
    CountIn {
        remaining_beats: u32,
    },
    PreRoll {
        remaining_frames: u64,
    },
    PunchWait,
    Recording {
        pass_index: u32,
        active_frames: u64,
    },
    PostRoll {
        remaining_frames: u64,
    },
    Finalizing,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PunchConfig {
    pub enabled: bool,
    pub auto_punch_in: bool,
    pub auto_punch_out: bool,
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub pre_roll_bars: u8,
    pub post_roll_bars: u8,
    pub count_in_bars: u8,
    pub handle_ms: f64,
}

impl Default for PunchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_punch_in: false,
            auto_punch_out: false,
            punch_in_tick: 0,
            punch_out_tick: 3_840,
            pre_roll_bars: 0,
            post_roll_bars: 0,
            count_in_bars: 0,
            handle_ms: DEFAULT_HANDLE_MS,
        }
    }
}

impl PunchConfig {
    pub fn validate(&self) -> Result<(), RecordingPipelineError> {
        if !self.handle_ms.is_finite() || !(MIN_HANDLE_MS..=MAX_HANDLE_MS).contains(&self.handle_ms)
        {
            return Err(RecordingPipelineError::InvalidHandleMs {
                handle_ms: self.handle_ms,
            });
        }
        if (self.enabled || self.auto_punch_in || self.auto_punch_out)
            && self.punch_in_tick >= self.punch_out_tick
        {
            return Err(RecordingPipelineError::InvalidPunchRange {
                punch_in_tick: self.punch_in_tick,
                punch_out_tick: self.punch_out_tick,
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn count_in_beats(&self, beats_per_bar: u8) -> u32 {
        u32::from(self.count_in_bars).saturating_mul(u32::from(beats_per_bar.max(1)))
    }

    pub fn frames_for_bars(
        bars: u8,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<u64, RecordingPipelineError> {
        if sample_rate_hz == 0 {
            return Err(RecordingPipelineError::InvalidSampleRate { sample_rate_hz });
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(RecordingPipelineError::InvalidBpm { bpm });
        }
        let total_beats = f64::from(bars) * f64::from(beats_per_bar.max(1));
        let seconds = total_beats * (60.0 / bpm);
        let frames = (seconds * f64::from(sample_rate_hz)).round();
        Ok(frames.max(0.0) as u64)
    }

    pub fn pre_roll_frames(
        &self,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<u64, RecordingPipelineError> {
        Self::frames_for_bars(self.pre_roll_bars, beats_per_bar, bpm, sample_rate_hz)
    }

    pub fn post_roll_frames(
        &self,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<u64, RecordingPipelineError> {
        Self::frames_for_bars(self.post_roll_bars, beats_per_bar, bpm, sample_rate_hz)
    }

    pub fn handle_frames(&self, sample_rate_hz: u32) -> Result<u64, RecordingPipelineError> {
        self.validate()?;
        if sample_rate_hz == 0 {
            return Err(RecordingPipelineError::InvalidSampleRate { sample_rate_hz });
        }
        let frames = (self.handle_ms / 1_000.0 * f64::from(sample_rate_hz)).round();
        Ok(frames.max(0.0) as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordingTransportFsm {
    phase: RecordingPhase,
    config: PunchConfig,
    beats_per_bar: u8,
    bpm: f64,
    sample_rate_hz: u32,
    total_recorded_frames: u64,
}

impl RecordingTransportFsm {
    pub fn new(
        config: PunchConfig,
        beats_per_bar: u8,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingPipelineError> {
        config.validate()?;
        if sample_rate_hz == 0 {
            return Err(RecordingPipelineError::InvalidSampleRate { sample_rate_hz });
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(RecordingPipelineError::InvalidBpm { bpm });
        }
        Ok(Self {
            phase: RecordingPhase::Idle,
            config,
            beats_per_bar: beats_per_bar.max(1),
            bpm,
            sample_rate_hz,
            total_recorded_frames: 0,
        })
    }

    #[must_use]
    pub const fn phase(&self) -> RecordingPhase {
        self.phase
    }

    #[must_use]
    pub const fn config(&self) -> &PunchConfig {
        &self.config
    }

    #[must_use]
    pub const fn total_recorded_frames(&self) -> u64 {
        self.total_recorded_frames
    }

    pub fn update_config(&mut self, config: PunchConfig) -> Result<(), RecordingPipelineError> {
        config.validate()?;
        if !matches!(self.phase, RecordingPhase::Idle | RecordingPhase::Armed) {
            return Err(RecordingPipelineError::InvalidTransition {
                from: self.phase,
                action: "update_config",
            });
        }
        self.config = config;
        Ok(())
    }

    pub fn arm(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::Idle => {
                self.phase = RecordingPhase::Armed;
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "arm",
            }),
        }
    }

    pub fn disarm(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::Armed => {
                self.phase = RecordingPhase::Idle;
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "disarm",
            }),
        }
    }

    pub fn start_transport(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingPipelineError> {
        if self.phase != RecordingPhase::Armed {
            return Err(RecordingPipelineError::InvalidTransition {
                from: self.phase,
                action: "start_transport",
            });
        }
        self.total_recorded_frames = 0;
        let count_in_beats = self.config.count_in_beats(self.beats_per_bar);
        if count_in_beats > 0 {
            self.phase = RecordingPhase::CountIn {
                remaining_beats: count_in_beats,
            };
            return Ok(self.phase);
        }
        self.enter_post_count_in_phase(current_tick)
    }

    pub fn advance_count_in_beat(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::CountIn { remaining_beats } => {
                if remaining_beats > 1 {
                    self.phase = RecordingPhase::CountIn {
                        remaining_beats: remaining_beats - 1,
                    };
                    Ok(self.phase)
                } else {
                    self.enter_post_count_in_phase(current_tick)
                }
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "advance_count_in_beat",
            }),
        }
    }

    pub fn advance_frames(
        &mut self,
        frames: u64,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::PreRoll { remaining_frames } => {
                if frames < remaining_frames {
                    self.phase = RecordingPhase::PreRoll {
                        remaining_frames: remaining_frames - frames,
                    };
                    Ok(self.phase)
                } else {
                    self.enter_post_pre_roll_phase(current_tick)
                }
            }
            RecordingPhase::PunchWait => {
                if self.config.enabled
                    && self.config.auto_punch_in
                    && current_tick >= self.config.punch_in_tick
                    && (!self.config.auto_punch_out || current_tick < self.config.punch_out_tick)
                {
                    self.phase = RecordingPhase::Recording {
                        pass_index: 0,
                        active_frames: 0,
                    };
                }
                Ok(self.phase)
            }
            RecordingPhase::Recording {
                pass_index,
                active_frames,
            } => {
                let updated_active = active_frames.saturating_add(frames);
                self.total_recorded_frames = self.total_recorded_frames.saturating_add(frames);
                if self.config.enabled
                    && self.config.auto_punch_out
                    && current_tick >= self.config.punch_out_tick
                {
                    let post_frames = self.config.post_roll_frames(
                        self.beats_per_bar,
                        self.bpm,
                        self.sample_rate_hz,
                    )?;
                    if post_frames > 0 {
                        self.phase = RecordingPhase::PostRoll {
                            remaining_frames: post_frames,
                        };
                    } else {
                        self.phase = RecordingPhase::Finalizing;
                    }
                } else {
                    self.phase = RecordingPhase::Recording {
                        pass_index,
                        active_frames: updated_active,
                    };
                }
                Ok(self.phase)
            }
            RecordingPhase::PostRoll { remaining_frames } => {
                if frames < remaining_frames {
                    self.phase = RecordingPhase::PostRoll {
                        remaining_frames: remaining_frames - frames,
                    };
                } else {
                    self.phase = RecordingPhase::Finalizing;
                }
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "advance_frames",
            }),
        }
    }

    pub fn trigger_quick_punch_in(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::PunchWait | RecordingPhase::PreRoll { .. } => {
                self.phase = RecordingPhase::Recording {
                    pass_index: 0,
                    active_frames: 0,
                };
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "trigger_quick_punch_in",
            }),
        }
    }

    pub fn trigger_quick_punch_out(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::Recording { .. } => {
                let post_frames = self.config.post_roll_frames(
                    self.beats_per_bar,
                    self.bpm,
                    self.sample_rate_hz,
                )?;
                if post_frames > 0 {
                    self.phase = RecordingPhase::PostRoll {
                        remaining_frames: post_frames,
                    };
                } else {
                    self.phase = RecordingPhase::Finalizing;
                }
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "trigger_quick_punch_out",
            }),
        }
    }

    pub fn advance_cycle_pass(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::Recording { pass_index, .. } => {
                self.phase = RecordingPhase::Recording {
                    pass_index: pass_index.saturating_add(1),
                    active_frames: 0,
                };
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "advance_cycle_pass",
            }),
        }
    }

    pub fn stop_transport(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::CountIn { .. }
            | RecordingPhase::PreRoll { .. }
            | RecordingPhase::PunchWait => {
                self.phase = RecordingPhase::Armed;
                Ok(self.phase)
            }
            RecordingPhase::Recording { .. } | RecordingPhase::PostRoll { .. } => {
                self.phase = RecordingPhase::Finalizing;
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "stop_transport",
            }),
        }
    }

    pub fn complete_finalizing(&mut self) -> Result<RecordingPhase, RecordingPipelineError> {
        match self.phase {
            RecordingPhase::Finalizing => {
                self.phase = RecordingPhase::Idle;
                Ok(self.phase)
            }
            other => Err(RecordingPipelineError::InvalidTransition {
                from: other,
                action: "complete_finalizing",
            }),
        }
    }

    fn enter_post_count_in_phase(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingPipelineError> {
        let pre_frames =
            self.config
                .pre_roll_frames(self.beats_per_bar, self.bpm, self.sample_rate_hz)?;
        if pre_frames > 0 {
            self.phase = RecordingPhase::PreRoll {
                remaining_frames: pre_frames,
            };
            return Ok(self.phase);
        }
        self.enter_post_pre_roll_phase(current_tick)
    }

    fn enter_post_pre_roll_phase(
        &mut self,
        current_tick: u64,
    ) -> Result<RecordingPhase, RecordingPipelineError> {
        if self.config.enabled
            && self.config.auto_punch_in
            && current_tick < self.config.punch_in_tick
        {
            self.phase = RecordingPhase::PunchWait;
        } else {
            self.phase = RecordingPhase::Recording {
                pass_index: 0,
                active_frames: 0,
            };
        }
        Ok(self.phase)
    }
}
