use unbound_ui::math::Rect;

pub type Draw2dRect = Rect;

pub const FORENSIC_HUD_MAX_PRIMITIVES: usize = 1000;
pub const FORENSIC_SCORE_HISTORY_LEN: usize = 32;
pub const LOCK_CONFIDENCE_THRESHOLD: f32 = 0.85;
pub const WARN_CONFIDENCE_THRESHOLD: f32 = 0.50;
pub const VERIFIED_MAX_BER: f32 = 0.02;
pub const WARN_MAX_BER: f32 = 0.10;
pub const SNR_DISPLAY_MIN_DB: f32 = 0.0;
pub const SNR_DISPLAY_MAX_DB: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForensicIntegrityTier {
    Verified,
    Warning,
    Pending,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForensicWatermarkHudState {
    pub frame_locked: bool,
    pub confidence_ratio: f32,
    pub estimated_snr_db: f32,
    pub bit_error_rate: f32,
    pub matched_isrc: Option<String>,
    pub recent_scores: [f32; FORENSIC_SCORE_HISTORY_LEN],
}

impl Default for ForensicWatermarkHudState {
    fn default() -> Self {
        Self {
            frame_locked: false,
            confidence_ratio: 0.0,
            estimated_snr_db: 0.0,
            bit_error_rate: 1.0,
            matched_isrc: None,
            recent_scores: [0.0; FORENSIC_SCORE_HISTORY_LEN],
        }
    }
}

impl ForensicWatermarkHudState {
    #[must_use]
    pub fn clamped_confidence(&self) -> f32 {
        clamp_unit(self.confidence_ratio)
    }

    #[must_use]
    pub fn clamped_ber(&self) -> f32 {
        clamp_unit(self.bit_error_rate)
    }

    #[must_use]
    pub fn normalized_snr(&self) -> f32 {
        if !self.estimated_snr_db.is_finite() {
            return 0.0;
        }
        let span = (SNR_DISPLAY_MAX_DB - SNR_DISPLAY_MIN_DB).max(1.0);
        ((self.estimated_snr_db - SNR_DISPLAY_MIN_DB) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn clamped_snr_db(&self) -> f32 {
        if !self.estimated_snr_db.is_finite() {
            return 0.0;
        }
        self.estimated_snr_db.clamp(-120.0, 120.0)
    }

    #[must_use]
    pub fn score_at(&self, index: usize) -> f32 {
        let clamped_idx = index.min(FORENSIC_SCORE_HISTORY_LEN - 1);
        clamp_unit(self.recent_scores[clamped_idx])
    }

    #[must_use]
    pub fn integrity_tier(&self) -> ForensicIntegrityTier {
        let conf = self.clamped_confidence();
        let ber = self.clamped_ber();
        if self.frame_locked && conf >= LOCK_CONFIDENCE_THRESHOLD && ber <= VERIFIED_MAX_BER {
            ForensicIntegrityTier::Verified
        } else if conf >= WARN_CONFIDENCE_THRESHOLD && ber <= WARN_MAX_BER {
            ForensicIntegrityTier::Warning
        } else {
            ForensicIntegrityTier::Pending
        }
    }

    #[must_use]
    pub fn peak_score_index(&self) -> usize {
        let mut best_idx = 0usize;
        let mut best_val = -1.0f32;
        for idx in 0..FORENSIC_SCORE_HISTORY_LEN {
            let val = self.score_at(idx);
            if val > best_val {
                best_val = val;
                best_idx = idx;
            }
        }
        best_idx
    }
}

#[must_use]
pub fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}
