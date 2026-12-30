use serde::{Deserialize, Serialize};

use super::error::InstrumentBuilderError;
use super::types::{AutoSamplerCaptureJob, AutoSamplerScanPlan, MAX_AUTOSAMPLE_STEPS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoSamplerPhase {
    Idle,
    Planning,
    Capturing,
    Trimming,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSamplerProgressState {
    pub phase: AutoSamplerPhase,
    pub total_jobs: u16,
    pub completed_jobs: u16,
    pub current_job_index: Option<u16>,
    pub last_error: Option<String>,
}

impl Default for AutoSamplerProgressState {
    fn default() -> Self {
        Self {
            phase: AutoSamplerPhase::Idle,
            total_jobs: 0,
            completed_jobs: 0,
            current_job_index: None,
            last_error: None,
        }
    }
}

impl AutoSamplerProgressState {
    pub fn start(&mut self, total_jobs: u16) -> Result<(), InstrumentBuilderError> {
        if self.phase != AutoSamplerPhase::Idle
            && self.phase != AutoSamplerPhase::Completed
            && self.phase != AutoSamplerPhase::Cancelled
        {
            return Err(InstrumentBuilderError::InvalidStateTransition(format!(
                "cannot start from {:?}",
                self.phase
            )));
        }
        if total_jobs == 0 {
            return Err(InstrumentBuilderError::InvalidScanPlan(String::from(
                "total_jobs must be greater than 0",
            )));
        }
        self.phase = AutoSamplerPhase::Capturing;
        self.total_jobs = total_jobs;
        self.completed_jobs = 0;
        self.current_job_index = Some(0);
        self.last_error = None;
        Ok(())
    }

    pub fn advance(&mut self) -> Result<(), InstrumentBuilderError> {
        if self.phase != AutoSamplerPhase::Capturing {
            return Err(InstrumentBuilderError::InvalidStateTransition(format!(
                "cannot advance from {:?}",
                self.phase
            )));
        }
        if self.completed_jobs < self.total_jobs {
            self.completed_jobs += 1;
        }
        if self.completed_jobs >= self.total_jobs {
            self.current_job_index = None;
            self.phase = AutoSamplerPhase::Trimming;
        } else {
            self.current_job_index = Some(self.completed_jobs);
        }
        Ok(())
    }

    pub fn complete(&mut self) -> Result<(), InstrumentBuilderError> {
        if self.phase != AutoSamplerPhase::Trimming && self.phase != AutoSamplerPhase::Capturing {
            return Err(InstrumentBuilderError::InvalidStateTransition(format!(
                "cannot complete from {:?}",
                self.phase
            )));
        }
        self.completed_jobs = self.total_jobs;
        self.current_job_index = None;
        self.phase = AutoSamplerPhase::Completed;
        Ok(())
    }

    pub fn cancel(&mut self, reason: Option<String>) {
        self.current_job_index = None;
        self.phase = AutoSamplerPhase::Cancelled;
        self.last_error = reason;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn fraction(&self) -> f32 {
        if self.total_jobs == 0 {
            return 0.0;
        }
        (f32::from(self.completed_jobs) / f32::from(self.total_jobs)).clamp(0.0, 1.0)
    }
}

pub fn validate_scan_plan(plan: &AutoSamplerScanPlan) -> Result<(), InstrumentBuilderError> {
    if plan.low_midi_key > 127 || plan.high_midi_key > 127 || plan.low_midi_key > plan.high_midi_key
    {
        return Err(InstrumentBuilderError::InvalidKeyRange {
            low: plan.low_midi_key,
            high: plan.high_midi_key,
        });
    }
    if plan.pitch_step_semitones == 0 {
        return Err(InstrumentBuilderError::InvalidScanPlan(String::from(
            "pitch_step_semitones must be greater than 0",
        )));
    }
    if plan.velocity_layers.is_empty() {
        return Err(InstrumentBuilderError::InvalidScanPlan(String::from(
            "velocity_layers must not be empty",
        )));
    }
    for &vel in &plan.velocity_layers {
        if vel == 0 || vel > 127 {
            return Err(InstrumentBuilderError::InvalidScanPlan(format!(
                "velocity layer {vel} must be within 1..=127"
            )));
        }
    }
    if plan.round_robin_takes == 0 {
        return Err(InstrumentBuilderError::InvalidScanPlan(String::from(
            "round_robin_takes must be greater than 0",
        )));
    }
    if !plan.auto_trim_silence_db.is_finite() {
        return Err(InstrumentBuilderError::NonFiniteFloat {
            field: String::from("scan_plan.auto_trim_silence_db"),
        });
    }
    Ok(())
}

pub fn compile_autosampler_jobs(
    plan: &AutoSamplerScanPlan,
) -> Result<Vec<AutoSamplerCaptureJob>, InstrumentBuilderError> {
    validate_scan_plan(plan)?;

    let mut pitches = Vec::new();
    let mut current = u16::from(plan.low_midi_key);
    let high = u16::from(plan.high_midi_key);
    let step = u16::from(plan.pitch_step_semitones);
    while current <= high {
        pitches.push(current as u8);
        current += step;
    }
    if pitches.last().copied() != Some(plan.high_midi_key) {
        pitches.push(plan.high_midi_key);
    }

    let mut sorted_vels = plan.velocity_layers.clone();
    sorted_vels.sort_unstable();
    sorted_vels.dedup();

    let take_multiplier = if plan.capture_release_triggers {
        2usize
    } else {
        1usize
    };
    let total_expected = pitches
        .len()
        .saturating_mul(sorted_vels.len())
        .saturating_mul(usize::from(plan.round_robin_takes))
        .saturating_mul(take_multiplier);

    if total_expected > MAX_AUTOSAMPLE_STEPS {
        return Err(InstrumentBuilderError::TooManyAutosampleSteps {
            count: total_expected,
            max: MAX_AUTOSAMPLE_STEPS,
        });
    }

    let mut jobs = Vec::with_capacity(total_expected);
    let mut job_index: u16 = 0;

    let mut low_key_cursor: u8 = plan.low_midi_key;
    for (pitch_idx, &midi_key) in pitches.iter().enumerate() {
        let high_key_bound = if pitch_idx + 1 == pitches.len() {
            plan.high_midi_key
        } else {
            let next_key = pitches[pitch_idx + 1];
            ((u16::from(midi_key) + u16::from(next_key)) / 2) as u8
        };

        let mut low_vel_cursor: u8 = 1;
        for (vel_idx, &velocity) in sorted_vels.iter().enumerate() {
            let high_vel_bound = if vel_idx + 1 == sorted_vels.len() {
                127
            } else {
                let next_vel = sorted_vels[vel_idx + 1];
                ((u16::from(velocity) + u16::from(next_vel)) / 2) as u8
            };

            for rr in 1..=plan.round_robin_takes {
                jobs.push(AutoSamplerCaptureJob {
                    job_index,
                    midi_key,
                    low_key: low_key_cursor,
                    high_key: high_key_bound,
                    velocity,
                    low_vel: low_vel_cursor,
                    high_vel: high_vel_bound,
                    round_robin_index: rr,
                    is_release_take: false,
                    sustain_ms: plan.sustain_duration_ms,
                    tail_ms: plan.release_tail_ms,
                    suggested_filename: format!("k{midi_key:03}_v{velocity:03}_rr{rr:02}_att.wav"),
                });
                job_index += 1;

                if plan.capture_release_triggers {
                    jobs.push(AutoSamplerCaptureJob {
                        job_index,
                        midi_key,
                        low_key: low_key_cursor,
                        high_key: high_key_bound,
                        velocity,
                        low_vel: low_vel_cursor,
                        high_vel: high_vel_bound,
                        round_robin_index: rr,
                        is_release_take: true,
                        sustain_ms: plan.sustain_duration_ms,
                        tail_ms: plan.release_tail_ms,
                        suggested_filename: format!(
                            "k{midi_key:03}_v{velocity:03}_rr{rr:02}_rel.wav"
                        ),
                    });
                    job_index += 1;
                }
            }

            low_vel_cursor = high_vel_bound.saturating_add(1).min(127);
        }

        low_key_cursor = high_key_bound.saturating_add(1).min(plan.high_midi_key);
    }

    Ok(jobs)
}
