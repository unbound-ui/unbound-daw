use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    DrumGrooveExtractorError, DrumPieceKind, TransientHitEvent, sanitize_clamped_f64,
    validate_sample_rate,
};

pub const DEFAULT_HOLDOFF_MS: f64 = 8.0;
pub const DEFAULT_MASK_WINDOW_MS: f64 = 40.0;
pub const DEFAULT_MASK_SLOPE_DB_PER_MS: f64 = 0.20;
pub const DEFAULT_RETRIGGER_MIN_PEAK_DB: f64 = -72.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetriggerGuardConfig {
    pub holdoff_ms: f64,
    pub mask_window_ms: f64,
    pub mask_slope_db_per_ms: f64,
    pub min_peak_db: f64,
    pub per_channel_isolation: bool,
}

impl Default for RetriggerGuardConfig {
    fn default() -> Self {
        Self {
            holdoff_ms: DEFAULT_HOLDOFF_MS,
            mask_window_ms: DEFAULT_MASK_WINDOW_MS,
            mask_slope_db_per_ms: DEFAULT_MASK_SLOPE_DB_PER_MS,
            min_peak_db: DEFAULT_RETRIGGER_MIN_PEAK_DB,
            per_channel_isolation: true,
        }
    }
}

impl RetriggerGuardConfig {
    pub fn validate(&self) -> Result<(), DrumGrooveExtractorError> {
        if !self.holdoff_ms.is_finite() || self.holdoff_ms < 0.0 || self.holdoff_ms > 500.0 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "holdoff_ms must be finite and within 0.0..=500.0".to_string(),
            ));
        }
        if !self.mask_window_ms.is_finite()
            || self.mask_window_ms < 0.0
            || self.mask_window_ms > 1000.0
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "mask_window_ms must be finite and within 0.0..=1000.0".to_string(),
            ));
        }
        if !self.mask_slope_db_per_ms.is_finite()
            || self.mask_slope_db_per_ms < 0.0
            || self.mask_slope_db_per_ms > 20.0
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "mask_slope_db_per_ms must be finite and within 0.0..=20.0".to_string(),
            ));
        }
        if !self.min_peak_db.is_finite() || self.min_peak_db < -144.0 || self.min_peak_db > 0.0 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "min_peak_db must be finite and within -144.0..=0.0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionReason {
    BelowNoiseFloor,
    FixedHoldoff,
    DecayMaskEnvelope,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuppressedHitRecord {
    pub event: TransientHitEvent,
    pub reason: SuppressionReason,
    pub dt_ms: f64,
    pub mask_threshold_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetriggerFilterReport {
    pub accepted: Vec<TransientHitEvent>,
    pub suppressed: Vec<SuppressedHitRecord>,
}

#[derive(Debug, Clone, Copy)]
struct LastHitState {
    sample_frame: u64,
    peak_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetriggerGuard {
    config: RetriggerGuardConfig,
}

impl RetriggerGuard {
    pub fn new(config: RetriggerGuardConfig) -> Result<Self, DrumGrooveExtractorError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &RetriggerGuardConfig {
        &self.config
    }

    pub fn mask_level_db(peak_db: f64, dt_ms: f64, slope_db_per_ms: f64) -> f64 {
        let clean_peak = sanitize_clamped_f64(peak_db, -144.0, 24.0, -144.0);
        let clean_dt = sanitize_clamped_f64(dt_ms, 0.0, 10_000.0, 0.0);
        let clean_slope = sanitize_clamped_f64(slope_db_per_ms, 0.0, 20.0, 0.0);
        clean_peak - clean_slope * clean_dt
    }

    pub fn filter_events(
        &self,
        events: &[TransientHitEvent],
        sample_rate_hz: u32,
    ) -> Result<RetriggerFilterReport, DrumGrooveExtractorError> {
        let sr = f64::from(validate_sample_rate(sample_rate_hz)?);
        let mut ordered: Vec<TransientHitEvent> = events
            .iter()
            .copied()
            .map(TransientHitEvent::sanitized)
            .collect();
        ordered.sort_by(|a, b| {
            a.sample_frame
                .cmp(&b.sample_frame)
                .then_with(|| a.channel_id.cmp(&b.channel_id))
                .then_with(|| a.piece.cmp(&b.piece))
                .then_with(|| b.peak_db.total_cmp(&a.peak_db))
        });

        let mut states: BTreeMap<(u32, DrumPieceKind), LastHitState> = BTreeMap::new();
        let mut accepted = Vec::with_capacity(ordered.len());
        let mut suppressed = Vec::new();

        for event in ordered {
            if event.peak_db < self.config.min_peak_db {
                suppressed.push(SuppressedHitRecord {
                    event,
                    reason: SuppressionReason::BelowNoiseFloor,
                    dt_ms: 0.0,
                    mask_threshold_db: self.config.min_peak_db,
                });
                continue;
            }

            let key = if self.config.per_channel_isolation {
                (event.channel_id, event.piece)
            } else {
                (0, DrumPieceKind::Kick)
            };

            if let Some(prev) = states.get(&key).copied() {
                let delta_samples = event.sample_frame.saturating_sub(prev.sample_frame);
                let dt_ms = (delta_samples as f64) * 1000.0 / sr;
                let mask_db =
                    Self::mask_level_db(prev.peak_db, dt_ms, self.config.mask_slope_db_per_ms);

                if dt_ms < self.config.holdoff_ms {
                    suppressed.push(SuppressedHitRecord {
                        event,
                        reason: SuppressionReason::FixedHoldoff,
                        dt_ms,
                        mask_threshold_db: mask_db,
                    });
                    continue;
                }

                if dt_ms <= self.config.mask_window_ms && event.peak_db <= mask_db {
                    suppressed.push(SuppressedHitRecord {
                        event,
                        reason: SuppressionReason::DecayMaskEnvelope,
                        dt_ms,
                        mask_threshold_db: mask_db,
                    });
                    continue;
                }
            }

            states.insert(
                key,
                LastHitState {
                    sample_frame: event.sample_frame,
                    peak_db: event.peak_db,
                },
            );
            accepted.push(event);
        }

        Ok(RetriggerFilterReport {
            accepted,
            suppressed,
        })
    }
}
