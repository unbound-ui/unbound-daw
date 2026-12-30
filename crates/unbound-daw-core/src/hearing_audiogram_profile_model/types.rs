use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::hearing_audiogram_profile_model::error::AudiogramModelError;

pub const AUDIOGRAM_SCHEMA_VERSION: u32 = 1;
pub const AUDIOGRAM_EXTRA_FIELD_KEY: &str = "hearing_audiogram_profile_model_v1";
pub const AUDIOGRAM_BAND_COUNT: usize = 8;
pub const AUDIOGRAM_BAND_FREQS_HZ: [u32; AUDIOGRAM_BAND_COUNT] =
    [125, 250, 500, 1000, 2000, 4000, 6000, 8000];
pub const MAX_HEARING_PROFILES: usize = 32;
pub const MIN_HEARING_THRESHOLD_DB_HL: f32 = -10.0;
pub const MAX_HEARING_THRESHOLD_DB_HL: f32 = 120.0;

pub(crate) const MIN_UCL_DB_SPL: f32 = 60.0;
pub(crate) const MAX_UCL_DB_SPL: f32 = 140.0;
pub(crate) const MIN_NOTCH_HZ: f32 = 20.0;
pub(crate) const MAX_NOTCH_HZ: f32 = 20000.0;
pub(crate) const MIN_NOTCH_Q: f32 = 0.5;
pub(crate) const MAX_NOTCH_Q: f32 = 20.0;
pub(crate) const MIN_NOTCH_DEPTH_DB: f32 = 0.0;
pub(crate) const MAX_NOTCH_DEPTH_DB: f32 = 36.0;
pub(crate) const MIN_CONSONANT_BOOST_DB: f32 = 0.0;
pub(crate) const MAX_CONSONANT_BOOST_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HearingLossGrade {
    Normal,
    Mild,
    Moderate,
    ModeratelySevere,
    Severe,
    Profound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FittingFormula {
    NalNl2Approx,
    DslV5Approx,
    HalfGainRule,
    FlatMonitorSimulation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ListeningPreviewMode {
    BypassOriginal,
    SimulateHearingLoss,
    ApplyCompensation,
    SimulateThenCompensate,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EarAudiogramCurve {
    pub thresholds_db_hl: [f32; AUDIOGRAM_BAND_COUNT],
    pub uncomfortable_level_db_spl: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TinnitusNotchSpec {
    pub enabled: bool,
    pub center_hz: f32,
    pub q_factor: f32,
    pub depth_db: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HearingAudiogramProfile {
    pub profile_id: String,
    pub display_name_zh: String,
    pub left_ear: EarAudiogramCurve,
    pub right_ear: EarAudiogramCurve,
    pub formula: FittingFormula,
    pub tinnitus_notch: TinnitusNotchSpec,
    pub consonant_boost_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandWdrcTarget {
    pub center_hz: u32,
    pub soft_gain_db: f32,
    pub medium_gain_db: f32,
    pub loud_gain_db: f32,
    pub compression_ratio: f32,
    pub kneepoint_dbfs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BilateralWdrcPrescription {
    pub left_bands: [BandWdrcTarget; AUDIOGRAM_BAND_COUNT],
    pub right_bands: [BandWdrcTarget; AUDIOGRAM_BAND_COUNT],
    pub left_pta4_db_hl: f32,
    pub right_pta4_db_hl: f32,
    pub left_grade: HearingLossGrade,
    pub right_grade: HearingLossGrade,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeechIntelligibilitySpec {
    pub min_dialogue_to_background_db: f32,
    pub target_ad_ducking_db: f32,
    pub min_estimated_sti: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeechIntelligibilityEvaluation {
    pub dialogue_lufs: f32,
    pub background_lufs: f32,
    pub dialogue_snr_db: f32,
    pub estimated_sti: f32,
    pub snr_compliant: bool,
    pub sti_compliant: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HearingProfileLibrary {
    pub schema_version: u32,
    pub active_profile_id: String,
    pub preview_mode: ListeningPreviewMode,
    pub intelligibility_spec: SpeechIntelligibilitySpec,
    pub profiles: BTreeMap<String, HearingAudiogramProfile>,
}

impl EarAudiogramCurve {
    pub fn validate(&self) -> Result<(), AudiogramModelError> {
        for threshold in self.thresholds_db_hl {
            if !threshold.is_finite()
                || !(MIN_HEARING_THRESHOLD_DB_HL..=MAX_HEARING_THRESHOLD_DB_HL).contains(&threshold)
            {
                return Err(AudiogramModelError::InvalidThresholdDbHl);
            }
        }
        if !self.uncomfortable_level_db_spl.is_finite()
            || !(MIN_UCL_DB_SPL..=MAX_UCL_DB_SPL).contains(&self.uncomfortable_level_db_spl)
        {
            return Err(AudiogramModelError::InvalidThresholdDbHl);
        }
        Ok(())
    }

    pub fn pta4_db_hl(&self) -> f32 {
        (self.thresholds_db_hl[2]
            + self.thresholds_db_hl[3]
            + self.thresholds_db_hl[4]
            + self.thresholds_db_hl[5])
            * 0.25
    }

    pub fn who_grade(&self) -> HearingLossGrade {
        classify_who_grade(self.pta4_db_hl())
    }
}

pub(crate) fn classify_who_grade(pta4_db_hl: f32) -> HearingLossGrade {
    if pta4_db_hl < 20.0 {
        HearingLossGrade::Normal
    } else if pta4_db_hl < 35.0 {
        HearingLossGrade::Mild
    } else if pta4_db_hl < 50.0 {
        HearingLossGrade::Moderate
    } else if pta4_db_hl < 65.0 {
        HearingLossGrade::ModeratelySevere
    } else if pta4_db_hl < 80.0 {
        HearingLossGrade::Severe
    } else {
        HearingLossGrade::Profound
    }
}

pub(crate) fn validate_tinnitus_notch(spec: &TinnitusNotchSpec) -> Result<(), AudiogramModelError> {
    if !spec.center_hz.is_finite() || !(MIN_NOTCH_HZ..=MAX_NOTCH_HZ).contains(&spec.center_hz) {
        return Err(AudiogramModelError::InvalidTinnitusNotch);
    }
    if !spec.q_factor.is_finite() || !(MIN_NOTCH_Q..=MAX_NOTCH_Q).contains(&spec.q_factor) {
        return Err(AudiogramModelError::InvalidTinnitusNotch);
    }
    if !spec.depth_db.is_finite()
        || !(MIN_NOTCH_DEPTH_DB..=MAX_NOTCH_DEPTH_DB).contains(&spec.depth_db)
    {
        return Err(AudiogramModelError::InvalidTinnitusNotch);
    }
    Ok(())
}

pub(crate) fn validate_profile(
    profile: &HearingAudiogramProfile,
) -> Result<(), AudiogramModelError> {
    if profile.profile_id.trim().is_empty() || profile.display_name_zh.trim().is_empty() {
        return Err(AudiogramModelError::EmptyIdentifier);
    }
    profile.left_ear.validate()?;
    profile.right_ear.validate()?;
    validate_tinnitus_notch(&profile.tinnitus_notch)?;
    if !profile.consonant_boost_db.is_finite()
        || !(MIN_CONSONANT_BOOST_DB..=MAX_CONSONANT_BOOST_DB).contains(&profile.consonant_boost_db)
    {
        return Err(AudiogramModelError::InvalidConsonantBoost);
    }
    Ok(())
}

pub(crate) fn validate_intelligibility_spec(
    spec: SpeechIntelligibilitySpec,
) -> Result<(), AudiogramModelError> {
    if !spec.min_dialogue_to_background_db.is_finite()
        || !(0.0..=40.0).contains(&spec.min_dialogue_to_background_db)
    {
        return Err(AudiogramModelError::InvalidIntelligibilitySpec);
    }
    if !spec.target_ad_ducking_db.is_finite() || !(-30.0..=0.0).contains(&spec.target_ad_ducking_db)
    {
        return Err(AudiogramModelError::InvalidIntelligibilitySpec);
    }
    if !spec.min_estimated_sti.is_finite() || !(0.0..=1.0).contains(&spec.min_estimated_sti) {
        return Err(AudiogramModelError::InvalidIntelligibilitySpec);
    }
    Ok(())
}

pub(crate) fn validate_library(library: &HearingProfileLibrary) -> Result<(), AudiogramModelError> {
    if library.schema_version != AUDIOGRAM_SCHEMA_VERSION {
        return Err(AudiogramModelError::UnsupportedSchemaVersion {
            expected: AUDIOGRAM_SCHEMA_VERSION,
            actual: library.schema_version,
        });
    }
    if library.profiles.len() > MAX_HEARING_PROFILES {
        return Err(AudiogramModelError::TooManyProfiles {
            count: library.profiles.len(),
            max: MAX_HEARING_PROFILES,
        });
    }
    if library.active_profile_id.trim().is_empty() {
        return Err(AudiogramModelError::EmptyIdentifier);
    }
    validate_intelligibility_spec(library.intelligibility_spec)?;
    for (key, profile) in &library.profiles {
        if key.trim().is_empty() || key != &profile.profile_id {
            return Err(AudiogramModelError::EmptyIdentifier);
        }
        validate_profile(profile)?;
    }
    if !library.profiles.contains_key(&library.active_profile_id) {
        return Err(AudiogramModelError::ProfileNotFound(
            library.active_profile_id.clone(),
        ));
    }
    Ok(())
}

impl HearingProfileLibrary {
    pub fn with_factory_presets() -> Self {
        let mut profiles = BTreeMap::new();

        let normal = HearingAudiogramProfile {
            profile_id: "normal_reference".to_string(),
            display_name_zh: "正常听力".to_string(),
            left_ear: EarAudiogramCurve {
                thresholds_db_hl: [5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 10.0, 10.0],
                uncomfortable_level_db_spl: 110.0,
            },
            right_ear: EarAudiogramCurve {
                thresholds_db_hl: [5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 10.0, 10.0],
                uncomfortable_level_db_spl: 110.0,
            },
            formula: FittingFormula::FlatMonitorSimulation,
            tinnitus_notch: TinnitusNotchSpec {
                enabled: false,
                center_hz: 4000.0,
                q_factor: 4.0,
                depth_db: 0.0,
            },
            consonant_boost_db: 0.0,
        };
        profiles.insert(normal.profile_id.clone(), normal);

        let mild_presbycusis = HearingAudiogramProfile {
            profile_id: "mild_presbycusis".to_string(),
            display_name_zh: "轻度老年高频听损".to_string(),
            left_ear: EarAudiogramCurve {
                thresholds_db_hl: [10.0, 10.0, 15.0, 20.0, 30.0, 40.0, 45.0, 50.0],
                uncomfortable_level_db_spl: 105.0,
            },
            right_ear: EarAudiogramCurve {
                thresholds_db_hl: [10.0, 10.0, 15.0, 20.0, 30.0, 40.0, 45.0, 50.0],
                uncomfortable_level_db_spl: 105.0,
            },
            formula: FittingFormula::NalNl2Approx,
            tinnitus_notch: TinnitusNotchSpec {
                enabled: false,
                center_hz: 4000.0,
                q_factor: 4.0,
                depth_db: 0.0,
            },
            consonant_boost_db: 3.0,
        };
        profiles.insert(mild_presbycusis.profile_id.clone(), mild_presbycusis);

        let moderate_snhl = HearingAudiogramProfile {
            profile_id: "moderate_sensorineural".to_string(),
            display_name_zh: "中度感音神经性听损".to_string(),
            left_ear: EarAudiogramCurve {
                thresholds_db_hl: [25.0, 30.0, 35.0, 40.0, 45.0, 55.0, 60.0, 60.0],
                uncomfortable_level_db_spl: 100.0,
            },
            right_ear: EarAudiogramCurve {
                thresholds_db_hl: [25.0, 30.0, 35.0, 40.0, 45.0, 55.0, 60.0, 60.0],
                uncomfortable_level_db_spl: 100.0,
            },
            formula: FittingFormula::DslV5Approx,
            tinnitus_notch: TinnitusNotchSpec {
                enabled: false,
                center_hz: 4000.0,
                q_factor: 4.0,
                depth_db: 0.0,
            },
            consonant_boost_db: 4.5,
        };
        profiles.insert(moderate_snhl.profile_id.clone(), moderate_snhl);

        let asymmetric = HearingAudiogramProfile {
            profile_id: "asymmetric_unilateral".to_string(),
            display_name_zh: "非对称单耳听损".to_string(),
            left_ear: EarAudiogramCurve {
                thresholds_db_hl: [10.0, 10.0, 10.0, 10.0, 15.0, 15.0, 20.0, 20.0],
                uncomfortable_level_db_spl: 110.0,
            },
            right_ear: EarAudiogramCurve {
                thresholds_db_hl: [35.0, 40.0, 45.0, 55.0, 60.0, 65.0, 70.0, 70.0],
                uncomfortable_level_db_spl: 98.0,
            },
            formula: FittingFormula::HalfGainRule,
            tinnitus_notch: TinnitusNotchSpec {
                enabled: false,
                center_hz: 3000.0,
                q_factor: 4.0,
                depth_db: 0.0,
            },
            consonant_boost_db: 3.5,
        };
        profiles.insert(asymmetric.profile_id.clone(), asymmetric);

        let tinnitus = HearingAudiogramProfile {
            profile_id: "tinnitus_notch_protect".to_string(),
            display_name_zh: "耳鸣陷波保护".to_string(),
            left_ear: EarAudiogramCurve {
                thresholds_db_hl: [15.0, 15.0, 20.0, 25.0, 35.0, 50.0, 45.0, 40.0],
                uncomfortable_level_db_spl: 95.0,
            },
            right_ear: EarAudiogramCurve {
                thresholds_db_hl: [15.0, 15.0, 20.0, 25.0, 35.0, 50.0, 45.0, 40.0],
                uncomfortable_level_db_spl: 95.0,
            },
            formula: FittingFormula::NalNl2Approx,
            tinnitus_notch: TinnitusNotchSpec {
                enabled: true,
                center_hz: 4000.0,
                q_factor: 6.0,
                depth_db: 12.0,
            },
            consonant_boost_db: 2.0,
        };
        profiles.insert(tinnitus.profile_id.clone(), tinnitus);

        Self {
            schema_version: AUDIOGRAM_SCHEMA_VERSION,
            active_profile_id: "normal_reference".to_string(),
            preview_mode: ListeningPreviewMode::BypassOriginal,
            intelligibility_spec: SpeechIntelligibilitySpec {
                min_dialogue_to_background_db: 12.0,
                target_ad_ducking_db: -12.0,
                min_estimated_sti: 0.60,
            },
            profiles,
        }
    }

    pub fn upsert_profile(
        &mut self,
        profile: HearingAudiogramProfile,
    ) -> Result<(), AudiogramModelError> {
        validate_profile(&profile)?;
        let is_new = !self.profiles.contains_key(&profile.profile_id);
        if is_new && self.profiles.len() >= MAX_HEARING_PROFILES {
            return Err(AudiogramModelError::TooManyProfiles {
                count: self.profiles.len() + 1,
                max: MAX_HEARING_PROFILES,
            });
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn set_active_profile(&mut self, profile_id: &str) -> Result<(), AudiogramModelError> {
        if profile_id.trim().is_empty() {
            return Err(AudiogramModelError::EmptyIdentifier);
        }
        if !self.profiles.contains_key(profile_id) {
            return Err(AudiogramModelError::ProfileNotFound(profile_id.to_string()));
        }
        self.active_profile_id = profile_id.to_string();
        Ok(())
    }

    pub fn compute_active_prescription(
        &self,
    ) -> Result<BilateralWdrcPrescription, AudiogramModelError> {
        let profile = self
            .profiles
            .get(&self.active_profile_id)
            .ok_or_else(|| AudiogramModelError::ProfileNotFound(self.active_profile_id.clone()))?;
        crate::hearing_audiogram_profile_model::prescription::solve_bilateral_wdrc_prescription(
            profile,
        )
    }
}
