use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{
    ListenerPhaseError, ListenerPhasePlan, MAX_BAND_BOOST_DB, MAX_COMPENSATION_BANDS,
    MAX_COMPENSATION_PROFILES, MAX_FILTER_HZ, MAX_FILTER_Q, MAX_SAFE_PREAMP_CUT_DB, MAX_TRIM_DB,
    MIN_BAND_GAIN_DB, MIN_FILTER_HZ, MIN_FILTER_Q, MIN_TRIM_DB, SCHEMA_VERSION,
    SpeakerAlignmentChannel, canonicalize_f64, validate_phase_plan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FilterShape {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

impl FilterShape {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Peak => "峰值均衡",
            Self::LowShelf => "低架滤波",
            Self::HighShelf => "高架滤波",
            Self::LowPass => "低通滤波",
            Self::HighPass => "高通滤波",
        }
    }

    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::Peak => 0,
            Self::LowShelf => 1,
            Self::HighShelf => 2,
            Self::LowPass => 3,
            Self::HighPass => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PhaseTargetCurve {
    StudioFlat,
    HarmanReference,
    DiffuseField,
    Custom,
}

impl PhaseTargetCurve {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::StudioFlat => "监听平坦参考",
            Self::HarmanReference => "哈曼参考曲线",
            Self::DiffuseField => "扩散场参考",
            Self::Custom => "自定义目标",
        }
    }

    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::StudioFlat => 0,
            Self::HarmanReference => 1,
            Self::DiffuseField => 2,
            Self::Custom => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseCompensationBand {
    pub band_index: u8,
    pub shape: FilterShape,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseCompensationProfile {
    pub id: String,
    pub display_name: String,
    pub target_curve: PhaseTargetCurve,
    pub preamp_db: f64,
    pub max_boost_db: f64,
    pub bypass: bool,
    pub bands: Vec<PhaseCompensationBand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListenerPhaseAlignmentState {
    pub schema_version: u32,
    pub active_profile_id: Option<String>,
    pub phase_plan: ListenerPhasePlan,
    pub profiles: Vec<PhaseCompensationProfile>,
    pub global_bypass: bool,
}

pub fn build_default_compensation_profile(
    id: &str,
    display_name: &str,
    target_curve: PhaseTargetCurve,
) -> PhaseCompensationProfile {
    let bands = match target_curve {
        PhaseTargetCurve::StudioFlat => vec![
            PhaseCompensationBand {
                band_index: 0,
                shape: FilterShape::LowShelf,
                freq_hz: 80.0,
                gain_db: 0.0,
                q: 0.71,
                enabled: true,
            },
            PhaseCompensationBand {
                band_index: 1,
                shape: FilterShape::Peak,
                freq_hz: 1_000.0,
                gain_db: 0.0,
                q: 1.0,
                enabled: true,
            },
            PhaseCompensationBand {
                band_index: 2,
                shape: FilterShape::HighShelf,
                freq_hz: 8_000.0,
                gain_db: 0.0,
                q: 0.71,
                enabled: true,
            },
        ],
        PhaseTargetCurve::HarmanReference => vec![
            PhaseCompensationBand {
                band_index: 0,
                shape: FilterShape::LowShelf,
                freq_hz: 105.0,
                gain_db: 3.5,
                q: 0.71,
                enabled: true,
            },
            PhaseCompensationBand {
                band_index: 1,
                shape: FilterShape::Peak,
                freq_hz: 3_000.0,
                gain_db: 1.5,
                q: 1.2,
                enabled: true,
            },
            PhaseCompensationBand {
                band_index: 2,
                shape: FilterShape::HighShelf,
                freq_hz: 10_000.0,
                gain_db: -1.0,
                q: 0.71,
                enabled: true,
            },
        ],
        PhaseTargetCurve::DiffuseField => vec![
            PhaseCompensationBand {
                band_index: 0,
                shape: FilterShape::LowShelf,
                freq_hz: 120.0,
                gain_db: -1.5,
                q: 0.71,
                enabled: true,
            },
            PhaseCompensationBand {
                band_index: 1,
                shape: FilterShape::Peak,
                freq_hz: 2_800.0,
                gain_db: 2.0,
                q: 1.4,
                enabled: true,
            },
        ],
        PhaseTargetCurve::Custom => Vec::new(),
    };
    let mut profile = PhaseCompensationProfile {
        id: id.to_string(),
        display_name: display_name.to_string(),
        target_curve,
        preamp_db: 0.0,
        max_boost_db: 6.0,
        bypass: false,
        bands,
    };
    if let Ok(preamp) = compute_safe_preamp_db(&profile) {
        profile.preamp_db = preamp;
    }
    profile
}

pub fn compute_safe_preamp_db(
    profile: &PhaseCompensationProfile,
) -> Result<f64, ListenerPhaseError> {
    if profile.bands.len() > MAX_COMPENSATION_BANDS {
        return Err(ListenerPhaseError::TooManyBands {
            actual: profile.bands.len(),
            max: MAX_COMPENSATION_BANDS,
        });
    }
    let max_boost = canonicalize_f64(profile.max_boost_db)?;
    if !(0.0..=MAX_BAND_BOOST_DB).contains(&max_boost) {
        return Err(ListenerPhaseError::InvalidFilterParams {
            freq_hz: 1000.0,
            gain_db: max_boost,
            q: 1.0,
        });
    }
    if profile.bypass {
        return Ok(0.0);
    }
    let mut peak_boost = 0.0_f64;
    for band in &profile.bands {
        let freq = canonicalize_f64(band.freq_hz)?;
        let gain = canonicalize_f64(band.gain_db)?;
        let q = canonicalize_f64(band.q)?;
        if !(MIN_FILTER_HZ..=MAX_FILTER_HZ).contains(&freq)
            || !(MIN_BAND_GAIN_DB..=MAX_BAND_BOOST_DB).contains(&gain)
            || !(MIN_FILTER_Q..=MAX_FILTER_Q).contains(&q)
        {
            return Err(ListenerPhaseError::InvalidFilterParams {
                freq_hz: freq,
                gain_db: gain,
                q,
            });
        }
        if band.enabled && gain > 0.0 {
            peak_boost += gain.min(max_boost);
        }
    }
    let cut = (-peak_boost).clamp(MAX_SAFE_PREAMP_CUT_DB, 0.0);
    canonicalize_f64(cut)
}

pub fn compute_effective_trim_db(
    channel: &SpeakerAlignmentChannel,
    preamp_db: f64,
) -> Result<f64, ListenerPhaseError> {
    let trim = canonicalize_f64(channel.trim_db)?;
    if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&trim) {
        return Err(ListenerPhaseError::InvalidTrimDb(trim));
    }
    let preamp = canonicalize_f64(preamp_db)?;
    if !(MAX_SAFE_PREAMP_CUT_DB..=0.0).contains(&preamp) {
        return Err(ListenerPhaseError::InvalidTrimDb(preamp));
    }
    canonicalize_f64((trim + preamp).clamp(MAX_SAFE_PREAMP_CUT_DB, MAX_TRIM_DB))
}

pub fn validate_alignment_state(
    state: &ListenerPhaseAlignmentState,
) -> Result<(), ListenerPhaseError> {
    if state.schema_version != SCHEMA_VERSION {
        return Err(ListenerPhaseError::UnsupportedSchemaVersion(
            state.schema_version,
        ));
    }
    validate_phase_plan(&state.phase_plan)?;
    if state.profiles.len() > MAX_COMPENSATION_PROFILES {
        return Err(ListenerPhaseError::TooManyProfiles {
            actual: state.profiles.len(),
            max: MAX_COMPENSATION_PROFILES,
        });
    }
    let mut profile_ids = BTreeSet::new();
    for profile in &state.profiles {
        if profile.id.trim().is_empty() || !profile_ids.insert(profile.id.as_str()) {
            return Err(ListenerPhaseError::InvalidProfileId(profile.id.clone()));
        }
        let preamp = canonicalize_f64(profile.preamp_db)?;
        if !(MAX_SAFE_PREAMP_CUT_DB..=0.0).contains(&preamp) {
            return Err(ListenerPhaseError::InvalidTrimDb(preamp));
        }
        let _safe = compute_safe_preamp_db(profile)?;
    }
    if let Some(active_id) = &state.active_profile_id
        && !profile_ids.contains(active_id.as_str())
    {
        return Err(ListenerPhaseError::MissingActiveProfile(active_id.clone()));
    }
    Ok(())
}

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn hash_f64(state: &mut u64, value: f64) {
    let normalized = if !value.is_finite() || value == 0.0 {
        0.0
    } else {
        value
    };
    hash_bytes(state, &normalized.to_bits().to_le_bytes());
}

fn hash_str(state: &mut u64, value: &str) {
    hash_bytes(state, &(value.len() as u64).to_le_bytes());
    hash_bytes(state, value.as_bytes());
}

pub fn compute_state_fingerprint(state: &ListenerPhaseAlignmentState) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash_str(&mut hash, "listener_phase_alignment_v1");
    hash_bytes(&mut hash, &state.schema_version.to_le_bytes());
    hash_bytes(&mut hash, &[u8::from(state.global_bypass)]);
    match &state.active_profile_id {
        Some(id) => {
            hash_bytes(&mut hash, &[1]);
            hash_str(&mut hash, id);
        }
        None => hash_bytes(&mut hash, &[0]),
    }
    let plan = &state.phase_plan;
    hash_bytes(&mut hash, &[plan.reference_channel]);
    hash_f64(&mut hash, plan.speed_of_sound_mps);
    hash_f64(&mut hash, plan.temperature_c);
    hash_bytes(&mut hash, &plan.sample_rate_hz.to_le_bytes());
    hash_bytes(&mut hash, &[u8::from(plan.auto_delay_enabled)]);
    hash_bytes(&mut hash, &(plan.channels.len() as u64).to_le_bytes());
    for ch in &plan.channels {
        hash_bytes(&mut hash, &[ch.channel_index, ch.role.as_discriminant()]);
        hash_str(&mut hash, &ch.label);
        hash_f64(&mut hash, ch.distance_m);
        hash_f64(&mut hash, ch.delay_ms);
        hash_bytes(&mut hash, &[u8::from(ch.polarity_inverted)]);
        hash_f64(&mut hash, ch.phase_offset_deg);
        hash_f64(&mut hash, ch.trim_db);
    }
    hash_bytes(&mut hash, &(state.profiles.len() as u64).to_le_bytes());
    for profile in &state.profiles {
        hash_str(&mut hash, &profile.id);
        hash_str(&mut hash, &profile.display_name);
        hash_bytes(&mut hash, &[profile.target_curve.as_discriminant()]);
        hash_f64(&mut hash, profile.preamp_db);
        hash_f64(&mut hash, profile.max_boost_db);
        hash_bytes(&mut hash, &[u8::from(profile.bypass)]);
        hash_bytes(&mut hash, &(profile.bands.len() as u64).to_le_bytes());
        for band in &profile.bands {
            hash_bytes(&mut hash, &[band.band_index, band.shape.as_discriminant()]);
            hash_f64(&mut hash, band.freq_hz);
            hash_f64(&mut hash, band.gain_db);
            hash_f64(&mut hash, band.q);
            hash_bytes(&mut hash, &[u8::from(band.enabled)]);
        }
    }
    hash
}
