use crate::hearing_audiogram_profile_model::error::AudiogramModelError;
use crate::hearing_audiogram_profile_model::types::{
    AUDIOGRAM_BAND_COUNT, AUDIOGRAM_BAND_FREQS_HZ, BandWdrcTarget, BilateralWdrcPrescription,
    EarAudiogramCurve, FittingFormula, HearingAudiogramProfile, TinnitusNotchSpec,
    validate_profile,
};

const NAL_NL2_WEIGHTS: [f32; AUDIOGRAM_BAND_COUNT] =
    [0.24, 0.30, 0.42, 0.50, 0.54, 0.52, 0.44, 0.38];

const DSL_V5_WEIGHTS: [f32; AUDIOGRAM_BAND_COUNT] =
    [0.32, 0.38, 0.48, 0.56, 0.60, 0.58, 0.50, 0.44];

const CONSONANT_BAND_WEIGHTS: [f32; AUDIOGRAM_BAND_COUNT] =
    [0.0, 0.0, 0.0, 0.25, 1.0, 1.0, 0.5, 0.0];

fn notch_attenuation_db(center_hz: u32, notch: &TinnitusNotchSpec) -> f32 {
    if !notch.enabled || notch.depth_db <= 0.0 {
        return 0.0;
    }
    let ratio = (center_hz as f32 / notch.center_hz).ln();
    let bandwidth = (1.0 / notch.q_factor.max(0.5)).max(0.05);
    let normalized = ratio / bandwidth;
    notch.depth_db * (-0.5 * normalized * normalized).exp()
}

fn solve_ear_bands(
    ear: &EarAudiogramCurve,
    formula: FittingFormula,
    consonant_boost_db: f32,
    tinnitus_notch: &TinnitusNotchSpec,
) -> [BandWdrcTarget; AUDIOGRAM_BAND_COUNT] {
    let mut bands = [BandWdrcTarget {
        center_hz: 0,
        soft_gain_db: 0.0,
        medium_gain_db: 0.0,
        loud_gain_db: 0.0,
        compression_ratio: 1.0,
        kneepoint_dbfs: -20.0,
    }; AUDIOGRAM_BAND_COUNT];

    for idx in 0..AUDIOGRAM_BAND_COUNT {
        let center_hz = AUDIOGRAM_BAND_FREQS_HZ[idx];
        let loss = ear.thresholds_db_hl[idx].max(0.0);
        let boost = consonant_boost_db * CONSONANT_BAND_WEIGHTS[idx];
        let notch_cut = notch_attenuation_db(center_hz, tinnitus_notch);

        let (soft, medium, loud, ratio, knee) = match formula {
            FittingFormula::NalNl2Approx => {
                let w = NAL_NL2_WEIGHTS[idx];
                let med = (loss * w + boost - notch_cut).clamp(-24.0, 48.0);
                let soft = (loss * (w * 1.25) + boost * 1.15 - notch_cut).clamp(-24.0, 54.0);
                let loud = (loss * (w * 0.65) + boost * 0.45 - notch_cut).clamp(-24.0, 36.0);
                let cr = (1.0 + loss / 35.0).clamp(1.0, 8.0);
                let kp = (-38.0 + (loss * 0.12)).clamp(-45.0, -18.0);
                (soft, med, loud, cr, kp)
            }
            FittingFormula::DslV5Approx => {
                let w = DSL_V5_WEIGHTS[idx];
                let med = (loss * w + boost - notch_cut).clamp(-24.0, 52.0);
                let soft = (loss * (w * 1.30) + boost * 1.20 - notch_cut).clamp(-24.0, 58.0);
                let loud = (loss * (w * 0.60) + boost * 0.40 - notch_cut).clamp(-24.0, 38.0);
                let cr = (1.0 + loss / 28.0).clamp(1.0, 8.0);
                let kp = (-42.0 + (loss * 0.10)).clamp(-48.0, -20.0);
                (soft, med, loud, cr, kp)
            }
            FittingFormula::HalfGainRule => {
                let med = (loss * 0.50 + boost - notch_cut).clamp(-24.0, 48.0);
                let soft = (loss * 0.62 + boost * 1.10 - notch_cut).clamp(-24.0, 54.0);
                let loud = (loss * 0.35 + boost * 0.40 - notch_cut).clamp(-24.0, 36.0);
                let cr = (1.0 + loss / 40.0).clamp(1.0, 8.0);
                let kp = -30.0;
                (soft, med, loud, cr, kp)
            }
            FittingFormula::FlatMonitorSimulation => (0.0, 0.0, 0.0, 1.0, -20.0),
        };

        let headroom_limit = (ear.uncomfortable_level_db_spl - 65.0).clamp(12.0, 60.0);
        bands[idx] = BandWdrcTarget {
            center_hz,
            soft_gain_db: soft.min(headroom_limit),
            medium_gain_db: medium.min(headroom_limit),
            loud_gain_db: loud.min(headroom_limit),
            compression_ratio: ratio.clamp(1.0, 8.0),
            kneepoint_dbfs: knee,
        };
    }

    bands
}

pub fn solve_bilateral_wdrc_prescription(
    profile: &HearingAudiogramProfile,
) -> Result<BilateralWdrcPrescription, AudiogramModelError> {
    validate_profile(profile)?;

    let left_bands = solve_ear_bands(
        &profile.left_ear,
        profile.formula,
        profile.consonant_boost_db,
        &profile.tinnitus_notch,
    );
    let right_bands = solve_ear_bands(
        &profile.right_ear,
        profile.formula,
        profile.consonant_boost_db,
        &profile.tinnitus_notch,
    );

    let left_pta4_db_hl = profile.left_ear.pta4_db_hl();
    let right_pta4_db_hl = profile.right_ear.pta4_db_hl();

    Ok(BilateralWdrcPrescription {
        left_bands,
        right_bands,
        left_pta4_db_hl,
        right_pta4_db_hl,
        left_grade: profile.left_ear.who_grade(),
        right_grade: profile.right_ear.who_grade(),
    })
}
