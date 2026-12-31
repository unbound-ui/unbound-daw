use std::cmp::Ordering;

use unbound_daw_core::automix::AutoMixTrackRole;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::SampleRate;

use super::filter_bank::{
    MIX_DOCTOR_BAND_CENTERS_HZ, MIX_DOCTOR_BAND_COUNT, SpectrumAnalyzer24, SpectrumBandSnapshot,
};

pub const MASKING_FLOOR_DBFS: f64 = -48.0;
pub const MASKING_DYNAMIC_RANGE_DB: f64 = 36.0;
pub const MASKING_PROXIMITY_DECAY_DB: f64 = 6.0;
pub const MASKING_MIN_REPORT_SEVERITY: f64 = 0.25;
pub const MASKING_PAN_ATTENUATION_MAX: f64 = 0.65;
pub const MASKING_PAN_SEPARATION_SCALE: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskingStemProfile {
    pub track_id: TrackId,
    pub role: AutoMixTrackRole,
    pub pan: f64,
    pub spectrum: SpectrumBandSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskingCollision {
    pub dominant_track: TrackId,
    pub masked_track: TrackId,
    pub band_index: usize,
    pub center_hz: f64,
    pub severity: f64,
    pub dominant_energy_dbfs: f64,
    pub masked_energy_dbfs: f64,
    pub pan_weight: f64,
    pub recommended_cut_db: f64,
    pub recommended_q: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaskingMatrixReport {
    pub collisions: Vec<MaskingCollision>,
    pub total_masking_score: f64,
    pub worst_severity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemMaskingAudioRef<'a> {
    pub track_id: TrackId,
    pub role: AutoMixTrackRole,
    pub pan: f64,
    pub left: &'a [f32],
    pub right: &'a [f32],
}

pub fn role_priority_rank(role: AutoMixTrackRole) -> u8 {
    match role {
        AutoMixTrackRole::Vocal => 8,
        AutoMixTrackRole::Lead => 7,
        AutoMixTrackRole::Drums => 6,
        AutoMixTrackRole::Bass => 5,
        AutoMixTrackRole::Harmony => 4,
        AutoMixTrackRole::Pad => 3,
        AutoMixTrackRole::Fx => 2,
        AutoMixTrackRole::Other => 1,
    }
}

pub fn pan_separation_weight(pan_a: f64, pan_b: f64) -> f64 {
    let a = if pan_a.is_finite() {
        pan_a.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let b = if pan_b.is_finite() {
        pan_b.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let sep = ((a - b).abs() / MASKING_PAN_SEPARATION_SCALE).min(1.0);
    (1.0 - MASKING_PAN_ATTENUATION_MAX * sep).clamp(0.0, 1.0)
}

pub fn role_band_weight(
    dominant: AutoMixTrackRole,
    masked: AutoMixTrackRole,
    center_hz: f64,
) -> f64 {
    let low_band = center_hz <= 200.0;
    let presence_band = (800.0..=5_000.0).contains(&center_hz);
    match (dominant, masked) {
        (AutoMixTrackRole::Drums, AutoMixTrackRole::Bass)
        | (AutoMixTrackRole::Bass, AutoMixTrackRole::Drums)
            if low_band =>
        {
            1.15
        }
        (AutoMixTrackRole::Vocal, _) | (AutoMixTrackRole::Lead, _) if presence_band => 1.15,
        _ => 1.0,
    }
}

pub fn compute_band_masking_severity(
    energy_a_dbfs: f64,
    energy_b_dbfs: f64,
    pan_a: f64,
    pan_b: f64,
    dominant_role: AutoMixTrackRole,
    masked_role: AutoMixTrackRole,
    center_hz: f64,
) -> f64 {
    let min_db = energy_a_dbfs.min(energy_b_dbfs);
    if !energy_a_dbfs.is_finite() || !energy_b_dbfs.is_finite() || min_db <= MASKING_FLOOR_DBFS {
        return 0.0;
    }
    let diff = (energy_a_dbfs - energy_b_dbfs).abs();
    let proximity = (-diff / MASKING_PROXIMITY_DECAY_DB).exp();
    let level_factor = ((min_db - MASKING_FLOOR_DBFS) / MASKING_DYNAMIC_RANGE_DB).clamp(0.0, 1.0);
    let pan_weight = pan_separation_weight(pan_a, pan_b);
    let role_weight = role_band_weight(dominant_role, masked_role, center_hz);
    (proximity * level_factor * role_weight * pan_weight).clamp(0.0, 1.0)
}

pub fn recommended_notch_params(severity: f64, center_hz: f64) -> (f64, f64) {
    let s = severity.clamp(0.0, 1.0);
    let cut_db = -(1.5 + 3.0 * s);
    let base_q = if center_hz <= 200.0 {
        2.0
    } else if center_hz <= 1_000.0 {
        1.6
    } else {
        1.4
    };
    let q = (base_q + 1.5 * s).clamp(1.2, 3.5);
    (cut_db, q)
}

fn select_dominant_and_masked(
    a: &MaskingStemProfile,
    b: &MaskingStemProfile,
    energy_a: f64,
    energy_b: f64,
) -> (
    TrackId,
    AutoMixTrackRole,
    f64,
    TrackId,
    AutoMixTrackRole,
    f64,
) {
    let rank_a = role_priority_rank(a.role);
    let rank_b = role_priority_rank(b.role);
    let a_dominant = match rank_a.cmp(&rank_b) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match energy_a.total_cmp(&energy_b) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => a.track_id <= b.track_id,
        },
    };
    if a_dominant {
        (a.track_id, a.role, energy_a, b.track_id, b.role, energy_b)
    } else {
        (b.track_id, b.role, energy_b, a.track_id, a.role, energy_a)
    }
}

pub fn compute_masking_matrix(
    stems: &[MaskingStemProfile],
    max_collisions: usize,
) -> MaskingMatrixReport {
    let mut collisions = Vec::new();
    let mut total_score = 0.0;
    let mut worst_severity = 0.0_f64;

    for i in 0..stems.len() {
        for j in (i + 1)..stems.len() {
            let a = &stems[i];
            let b = &stems[j];
            let pan_weight = pan_separation_weight(a.pan, b.pan);
            for band_index in 0..MIX_DOCTOR_BAND_COUNT {
                let energy_a = a.spectrum.band_energies_dbfs[band_index];
                let energy_b = b.spectrum.band_energies_dbfs[band_index];
                let (dom_id, dom_role, dom_db, msk_id, msk_role, msk_db) =
                    select_dominant_and_masked(a, b, energy_a, energy_b);
                let center_hz = MIX_DOCTOR_BAND_CENTERS_HZ[band_index];
                let severity = compute_band_masking_severity(
                    energy_a, energy_b, a.pan, b.pan, dom_role, msk_role, center_hz,
                );
                if severity >= MASKING_MIN_REPORT_SEVERITY {
                    total_score += severity;
                    if severity > worst_severity {
                        worst_severity = severity;
                    }
                    let (recommended_cut_db, recommended_q) =
                        recommended_notch_params(severity, center_hz);
                    collisions.push(MaskingCollision {
                        dominant_track: dom_id,
                        masked_track: msk_id,
                        band_index,
                        center_hz,
                        severity,
                        dominant_energy_dbfs: dom_db,
                        masked_energy_dbfs: msk_db,
                        pan_weight,
                        recommended_cut_db,
                        recommended_q,
                    });
                }
            }
        }
    }

    collisions.sort_by(|lhs, rhs| {
        rhs.severity
            .total_cmp(&lhs.severity)
            .then_with(|| lhs.band_index.cmp(&rhs.band_index))
            .then_with(|| lhs.dominant_track.cmp(&rhs.dominant_track))
            .then_with(|| lhs.masked_track.cmp(&rhs.masked_track))
    });

    if max_collisions > 0 && collisions.len() > max_collisions {
        collisions.truncate(max_collisions);
    }

    MaskingMatrixReport {
        collisions,
        total_masking_score: total_score,
        worst_severity,
    }
}

pub fn analyze_stems_masking(
    stems: &[StemMaskingAudioRef<'_>],
    sample_rate: SampleRate,
    max_collisions: usize,
) -> MaskingMatrixReport {
    let mut profiles = Vec::with_capacity(stems.len());
    for stem in stems {
        let mut analyzer = SpectrumAnalyzer24::new(sample_rate);
        analyzer.process_block(stem.left, stem.right);
        profiles.push(MaskingStemProfile {
            track_id: stem.track_id,
            role: stem.role,
            pan: stem.pan,
            spectrum: analyzer.snapshot(),
        });
    }
    compute_masking_matrix(&profiles, max_collisions)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualStemMaskingSnapshot {
    pub band_severities: [f64; MIX_DOCTOR_BAND_COUNT],
    pub worst_band_index: usize,
    pub worst_center_hz: f64,
    pub worst_severity: f64,
    pub total_masking_score: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct DualStemMaskingMeter {
    analyzer_a: SpectrumAnalyzer24,
    analyzer_b: SpectrumAnalyzer24,
    pan_a: f64,
    pan_b: f64,
    role_a: AutoMixTrackRole,
    role_b: AutoMixTrackRole,
}

impl DualStemMaskingMeter {
    pub fn new(
        sample_rate: SampleRate,
        pan_a: f64,
        pan_b: f64,
        role_a: AutoMixTrackRole,
        role_b: AutoMixTrackRole,
    ) -> Self {
        Self {
            analyzer_a: SpectrumAnalyzer24::new(sample_rate),
            analyzer_b: SpectrumAnalyzer24::new(sample_rate),
            pan_a,
            pan_b,
            role_a,
            role_b,
        }
    }

    pub fn reset(&mut self) {
        self.analyzer_a.reset();
        self.analyzer_b.reset();
    }

    pub fn process_block(
        &mut self,
        left_a: &[f32],
        right_a: &[f32],
        left_b: &[f32],
        right_b: &[f32],
    ) {
        self.analyzer_a.process_block(left_a, right_a);
        self.analyzer_b.process_block(left_b, right_b);
    }

    pub fn snapshot(&self) -> DualStemMaskingSnapshot {
        let spec_a = self.analyzer_a.snapshot();
        let spec_b = self.analyzer_b.snapshot();
        let mut band_severities = [0.0; MIX_DOCTOR_BAND_COUNT];
        let mut worst_band_index = 0;
        let mut worst_severity = 0.0;
        let mut total_masking_score = 0.0;
        let (dom_role, msk_role) =
            if role_priority_rank(self.role_a) >= role_priority_rank(self.role_b) {
                (self.role_a, self.role_b)
            } else {
                (self.role_b, self.role_a)
            };
        for idx in 0..MIX_DOCTOR_BAND_COUNT {
            let sev = compute_band_masking_severity(
                spec_a.band_energies_dbfs[idx],
                spec_b.band_energies_dbfs[idx],
                self.pan_a,
                self.pan_b,
                dom_role,
                msk_role,
                MIX_DOCTOR_BAND_CENTERS_HZ[idx],
            );
            band_severities[idx] = sev;
            total_masking_score += sev;
            if sev > worst_severity {
                worst_severity = sev;
                worst_band_index = idx;
            }
        }
        DualStemMaskingSnapshot {
            band_severities,
            worst_band_index,
            worst_center_hz: MIX_DOCTOR_BAND_CENTERS_HZ[worst_band_index],
            worst_severity,
            total_masking_score,
        }
    }
}
