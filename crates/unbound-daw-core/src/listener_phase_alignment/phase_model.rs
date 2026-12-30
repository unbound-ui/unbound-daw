use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{
    ListenerPhaseError, MAX_ALIGNMENT_DELAY_MS, MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_CHANNELS,
    MAX_SPEAKER_DISTANCE_M, MAX_TEMPERATURE_C, MAX_TRIM_DB, MIN_FILTER_HZ, MIN_SAMPLE_RATE_HZ,
    MIN_SPEAKER_DISTANCE_M, MIN_TEMPERATURE_C, MIN_TRIM_DB, SPEED_OF_SOUND_MPS, canonicalize_f64,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpeakerRole {
    FrontLeft,
    FrontRight,
    Center,
    Subwoofer,
    SurroundLeft,
    SurroundRight,
    RearLeft,
    RearRight,
    HeightLeft,
    HeightRight,
    Custom,
}

impl SpeakerRole {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::FrontLeft => "左前置",
            Self::FrontRight => "右前置",
            Self::Center => "中置",
            Self::Subwoofer => "低音炮",
            Self::SurroundLeft => "左环绕",
            Self::SurroundRight => "右环绕",
            Self::RearLeft => "左后环绕",
            Self::RearRight => "右后环绕",
            Self::HeightLeft => "左天空",
            Self::HeightRight => "右天空",
            Self::Custom => "自定义声道",
        }
    }

    pub fn as_discriminant(self) -> u8 {
        match self {
            Self::FrontLeft => 0,
            Self::FrontRight => 1,
            Self::Center => 2,
            Self::Subwoofer => 3,
            Self::SurroundLeft => 4,
            Self::SurroundRight => 5,
            Self::RearLeft => 6,
            Self::RearRight => 7,
            Self::HeightLeft => 8,
            Self::HeightRight => 9,
            Self::Custom => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerAlignmentChannel {
    pub channel_index: u8,
    pub label: String,
    pub role: SpeakerRole,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub polarity_inverted: bool,
    pub phase_offset_deg: f64,
    pub trim_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListenerPhasePlan {
    pub reference_channel: u8,
    pub speed_of_sound_mps: f64,
    pub temperature_c: f64,
    pub sample_rate_hz: u32,
    pub auto_delay_enabled: bool,
    pub channels: Vec<SpeakerAlignmentChannel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignmentChannelReport {
    pub channel_index: u8,
    pub label: String,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub phase_at_100hz_deg: f64,
    pub phase_at_1khz_deg: f64,
    pub polarity_inverted: bool,
    pub trim_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignmentSummary {
    pub reference_channel: u8,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub min_distance_m: f64,
    pub max_distance_m: f64,
    pub max_delay_ms: f64,
    pub max_delay_samples: f64,
    pub channels: Vec<AlignmentChannelReport>,
}

pub fn default_stereo_alignment_plan(sample_rate_hz: u32) -> ListenerPhasePlan {
    ListenerPhasePlan {
        reference_channel: 0,
        speed_of_sound_mps: SPEED_OF_SOUND_MPS,
        temperature_c: 20.0,
        sample_rate_hz,
        auto_delay_enabled: true,
        channels: vec![
            SpeakerAlignmentChannel {
                channel_index: 0,
                label: "左主监听".to_string(),
                role: SpeakerRole::FrontLeft,
                distance_m: 1.5,
                delay_ms: 0.0,
                polarity_inverted: false,
                phase_offset_deg: 0.0,
                trim_db: 0.0,
            },
            SpeakerAlignmentChannel {
                channel_index: 1,
                label: "右主监听".to_string(),
                role: SpeakerRole::FrontRight,
                distance_m: 1.5,
                delay_ms: 0.0,
                polarity_inverted: false,
                phase_offset_deg: 0.0,
                trim_db: 0.0,
            },
        ],
    }
}

pub fn speed_of_sound_from_temperature_c(temperature_c: f64) -> Result<f64, ListenerPhaseError> {
    let temp = canonicalize_f64(temperature_c)?;
    if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
        return Err(ListenerPhaseError::InvalidTemperature(temp));
    }
    let speed = 331.3 + 0.606 * temp;
    canonicalize_f64(speed)
}

pub fn normalize_phase_deg(phase_deg: f64) -> Result<f64, ListenerPhaseError> {
    let clean = canonicalize_f64(phase_deg)?;
    let mut wrapped = clean.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped -= 360.0;
    }
    if wrapped == -180.0 {
        wrapped = 180.0;
    }
    canonicalize_f64(wrapped)
}

pub fn compute_delay_samples(
    delay_ms: f64,
    sample_rate_hz: u32,
) -> Result<f64, ListenerPhaseError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ListenerPhaseError::InvalidSampleRate(sample_rate_hz));
    }
    let delay = canonicalize_f64(delay_ms)?;
    if !(0.0..=MAX_ALIGNMENT_DELAY_MS).contains(&delay) {
        return Err(ListenerPhaseError::DelayOutOfRange(delay));
    }
    canonicalize_f64(delay * f64::from(sample_rate_hz) / 1000.0)
}

pub fn compute_phase_shift_deg(delay_ms: f64, freq_hz: f64) -> Result<f64, ListenerPhaseError> {
    let delay = canonicalize_f64(delay_ms)?;
    if !(0.0..=MAX_ALIGNMENT_DELAY_MS).contains(&delay) {
        return Err(ListenerPhaseError::DelayOutOfRange(delay));
    }
    let freq = canonicalize_f64(freq_hz)?;
    if !freq.is_finite() || freq < MIN_FILTER_HZ {
        return Err(ListenerPhaseError::InvalidFrequency(freq));
    }
    let raw_deg = -360.0 * freq * (delay / 1000.0);
    normalize_phase_deg(raw_deg)
}

pub fn compute_comb_filter_notch_hz(
    delay_ms: f64,
    harmonic: u32,
) -> Result<f64, ListenerPhaseError> {
    if harmonic == 0 {
        return Err(ListenerPhaseError::InvalidHarmonicOrder);
    }
    let delay = canonicalize_f64(delay_ms)?;
    if delay <= 0.0 || delay > MAX_ALIGNMENT_DELAY_MS {
        return Err(ListenerPhaseError::DelayOutOfRange(delay));
    }
    let k = f64::from(harmonic) - 0.5;
    canonicalize_f64(k * 1000.0 / delay)
}

pub fn validate_phase_plan(plan: &ListenerPhasePlan) -> Result<(), ListenerPhaseError> {
    if plan.channels.is_empty() {
        return Err(ListenerPhaseError::EmptySpeakerList);
    }
    if plan.channels.len() > MAX_SPEAKER_CHANNELS {
        return Err(ListenerPhaseError::TooManySpeakers {
            actual: plan.channels.len(),
            max: MAX_SPEAKER_CHANNELS,
        });
    }
    let speed = canonicalize_f64(plan.speed_of_sound_mps)?;
    if !(300.0..=380.0).contains(&speed) {
        return Err(ListenerPhaseError::InvalidSpeedOfSound(speed));
    }
    let temp = canonicalize_f64(plan.temperature_c)?;
    if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&temp) {
        return Err(ListenerPhaseError::InvalidTemperature(temp));
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&plan.sample_rate_hz) {
        return Err(ListenerPhaseError::InvalidSampleRate(plan.sample_rate_hz));
    }
    let mut seen_indices = BTreeSet::new();
    let mut has_reference = false;
    for ch in &plan.channels {
        if !seen_indices.insert(ch.channel_index) {
            return Err(ListenerPhaseError::DuplicateChannelIndex(ch.channel_index));
        }
        if ch.channel_index == plan.reference_channel {
            has_reference = true;
        }
        let distance = canonicalize_f64(ch.distance_m)?;
        if !(MIN_SPEAKER_DISTANCE_M..=MAX_SPEAKER_DISTANCE_M).contains(&distance) {
            return Err(ListenerPhaseError::DistanceOutOfRange(distance));
        }
        let delay = canonicalize_f64(ch.delay_ms)?;
        if !(0.0..=MAX_ALIGNMENT_DELAY_MS).contains(&delay) {
            return Err(ListenerPhaseError::DelayOutOfRange(delay));
        }
        let _phase = canonicalize_f64(ch.phase_offset_deg)?;
        let trim = canonicalize_f64(ch.trim_db)?;
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&trim) {
            return Err(ListenerPhaseError::InvalidTrimDb(trim));
        }
    }
    if !has_reference {
        return Err(ListenerPhaseError::InvalidReferenceChannel(
            plan.reference_channel,
        ));
    }
    Ok(())
}

pub fn compute_speaker_delays_from_distance(
    plan: &mut ListenerPhasePlan,
) -> Result<AlignmentSummary, ListenerPhaseError> {
    validate_phase_plan(plan)?;
    let mut min_dist = f64::INFINITY;
    let mut max_dist = f64::NEG_INFINITY;
    for ch in &plan.channels {
        if ch.distance_m < min_dist {
            min_dist = ch.distance_m;
        }
        if ch.distance_m > max_dist {
            max_dist = ch.distance_m;
        }
    }
    let speed = plan.speed_of_sound_mps;
    let mut max_delay_ms = 0.0_f64;
    let mut reports = Vec::with_capacity(plan.channels.len());
    for ch in &mut plan.channels {
        if plan.auto_delay_enabled {
            let delta_m = max_dist - ch.distance_m;
            let raw_delay_ms = (delta_m / speed) * 1000.0;
            let rounded_ms = (raw_delay_ms * 1_000_000.0).round() / 1_000_000.0;
            let delay_ms = canonicalize_f64(rounded_ms)?;
            if delay_ms > MAX_ALIGNMENT_DELAY_MS {
                return Err(ListenerPhaseError::DelayOutOfRange(delay_ms));
            }
            ch.delay_ms = delay_ms;
        }
        if ch.delay_ms > max_delay_ms {
            max_delay_ms = ch.delay_ms;
        }
        let delay_samples = compute_delay_samples(ch.delay_ms, plan.sample_rate_hz)?;
        let polarity_offset = if ch.polarity_inverted { 180.0 } else { 0.0 };
        let phase_at_100hz_deg = normalize_phase_deg(
            compute_phase_shift_deg(ch.delay_ms, 100.0)? + ch.phase_offset_deg + polarity_offset,
        )?;
        let phase_at_1khz_deg = normalize_phase_deg(
            compute_phase_shift_deg(ch.delay_ms, 1000.0)? + ch.phase_offset_deg + polarity_offset,
        )?;
        reports.push(AlignmentChannelReport {
            channel_index: ch.channel_index,
            label: ch.label.clone(),
            distance_m: ch.distance_m,
            delay_ms: ch.delay_ms,
            delay_samples,
            phase_at_100hz_deg,
            phase_at_1khz_deg,
            polarity_inverted: ch.polarity_inverted,
            trim_db: ch.trim_db,
        });
    }
    let max_delay_samples = compute_delay_samples(max_delay_ms, plan.sample_rate_hz)?;
    Ok(AlignmentSummary {
        reference_channel: plan.reference_channel,
        speed_of_sound_mps: speed,
        sample_rate_hz: plan.sample_rate_hz,
        min_distance_m: canonicalize_f64(min_dist)?,
        max_distance_m: canonicalize_f64(max_dist)?,
        max_delay_ms: canonicalize_f64(max_delay_ms)?,
        max_delay_samples,
        channels: reports,
    })
}
