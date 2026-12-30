use std::collections::BTreeMap;

use super::types::{
    AnthropometricProfile, BINAURAL_HRTF_SCHEMA_VERSION, BinauralCueSummary, BinauralDistanceMode,
    BinauralHrtfPlan, BinauralPlannerError, ListenerHeadPose, MAX_CROSSFEED_TRIM_DB,
    MAX_EAR_TILT_DEG, MAX_HEAD_RADIUS_CM, MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_DELAY_MS,
    MAX_SPEAKER_TRIM_GAIN_DB, MIN_CROSSFEED_TRIM_DB, MIN_EAR_TILT_DEG, MIN_HEAD_RADIUS_CM,
    MIN_SAMPLE_RATE_HZ, MIN_SPEAKER_DELAY_MS, MIN_SPEAKER_TRIM_GAIN_DB, SPEED_OF_SOUND_M_PER_S,
    SpeakerCalibrationEntry,
};

const REFERENCE_HEAD_RADIUS_M: f32 = 0.0875;
const MIN_TARGET_LOUDNESS_LKFS: f32 = -70.0;
const MAX_TARGET_LOUDNESS_LKFS: f32 = 0.0;
const MIN_TRUE_PEAK_CEILING_DBTP: f32 = -24.0;
const MAX_TRUE_PEAK_CEILING_DBTP: f32 = 0.0;

pub(crate) fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn ensure_finite(value: f32, name: &str) -> Result<(), BinauralPlannerError> {
    if !value.is_finite() {
        return Err(BinauralPlannerError::NonFiniteParameter(name.to_string()));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BinauralPlannerError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BinauralPlannerError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_profile(profile: &AnthropometricProfile) -> Result<(), BinauralPlannerError> {
    ensure_finite(profile.head_radius_cm, "head_radius_cm")?;
    ensure_finite(profile.ear_tilt_deg, "ear_tilt_deg")?;
    ensure_finite(profile.crossfeed_trim_db, "crossfeed_trim_db")?;

    if !(MIN_HEAD_RADIUS_CM..=MAX_HEAD_RADIUS_CM).contains(&profile.head_radius_cm) {
        return Err(BinauralPlannerError::InvalidHeadRadius(format!(
            "{} cm 不在 [{MIN_HEAD_RADIUS_CM}, {MAX_HEAD_RADIUS_CM}] 范围内",
            profile.head_radius_cm
        )));
    }
    if !(MIN_EAR_TILT_DEG..=MAX_EAR_TILT_DEG).contains(&profile.ear_tilt_deg) {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "耳廓倾角 {}° 不在 [{MIN_EAR_TILT_DEG}, {MAX_EAR_TILT_DEG}] 范围内",
            profile.ear_tilt_deg
        )));
    }
    if !(MIN_CROSSFEED_TRIM_DB..=MAX_CROSSFEED_TRIM_DB).contains(&profile.crossfeed_trim_db) {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "串扰微调 {} dB 不在 [{MIN_CROSSFEED_TRIM_DB}, {MAX_CROSSFEED_TRIM_DB}] 范围内",
            profile.crossfeed_trim_db
        )));
    }
    Ok(())
}

fn validate_calibration_entry(
    key: &str,
    entry: &SpeakerCalibrationEntry,
) -> Result<(), BinauralPlannerError> {
    if key.is_empty() || entry.channel_id.is_empty() {
        return Err(BinauralPlannerError::CalibrationOutOfRange(
            "扬声器通道标识不能为空".to_string(),
        ));
    }
    if key != entry.channel_id {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "通道键 {key} 与校准条目标识 {} 不一致",
            entry.channel_id
        )));
    }
    ensure_finite(entry.trim_gain_db, "trim_gain_db")?;
    ensure_finite(entry.delay_ms, "delay_ms")?;

    if !(MIN_SPEAKER_TRIM_GAIN_DB..=MAX_SPEAKER_TRIM_GAIN_DB).contains(&entry.trim_gain_db) {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "通道 {key} 增益微调 {} dB 不在 [{MIN_SPEAKER_TRIM_GAIN_DB}, {MAX_SPEAKER_TRIM_GAIN_DB}] 范围内",
            entry.trim_gain_db
        )));
    }
    if !(MIN_SPEAKER_DELAY_MS..=MAX_SPEAKER_DELAY_MS).contains(&entry.delay_ms) {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "通道 {key} 延时 {} ms 不在 [{MIN_SPEAKER_DELAY_MS}, {MAX_SPEAKER_DELAY_MS}] 范围内",
            entry.delay_ms
        )));
    }
    Ok(())
}

pub fn normalize_azimuth_deg(angle_deg: f32) -> f32 {
    let mut normalized = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if normalized == -180.0 && angle_deg > 0.0 {
        normalized = 180.0;
    }
    normalize_zero(normalized)
}

pub fn validate_binaural_plan(plan: &BinauralHrtfPlan) -> Result<(), BinauralPlannerError> {
    if plan.schema_version != BINAURAL_HRTF_SCHEMA_VERSION {
        return Err(BinauralPlannerError::UnsupportedSchemaVersion(
            plan.schema_version,
        ));
    }
    validate_sample_rate(plan.sample_rate_hz)?;
    validate_profile(&plan.profile)?;

    ensure_finite(plan.target_loudness_lkfs, "target_loudness_lkfs")?;
    ensure_finite(plan.true_peak_ceiling_dbtp, "true_peak_ceiling_dbtp")?;

    if !(MIN_TARGET_LOUDNESS_LKFS..=MAX_TARGET_LOUDNESS_LKFS).contains(&plan.target_loudness_lkfs) {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "目标响度 {} LKFS 不在 [{MIN_TARGET_LOUDNESS_LKFS}, {MAX_TARGET_LOUDNESS_LKFS}] 范围内",
            plan.target_loudness_lkfs
        )));
    }
    if !(MIN_TRUE_PEAK_CEILING_DBTP..=MAX_TRUE_PEAK_CEILING_DBTP)
        .contains(&plan.true_peak_ceiling_dbtp)
    {
        return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
            "真峰值上限 {} dBTP 不在 [{MIN_TRUE_PEAK_CEILING_DBTP}, {MAX_TRUE_PEAK_CEILING_DBTP}] 范围内",
            plan.true_peak_ceiling_dbtp
        )));
    }

    for object_id in plan.object_distance_modes.keys() {
        if object_id.is_empty() {
            return Err(BinauralPlannerError::CalibrationOutOfRange(
                "对象距离模式标识不能为空".to_string(),
            ));
        }
    }

    for (channel_id, entry) in &plan.speaker_calibrations {
        validate_calibration_entry(channel_id, entry)?;
    }

    Ok(())
}

pub fn compute_binaural_cue_summary(
    source_azimuth_deg: f32,
    source_elevation_deg: f32,
    mode: BinauralDistanceMode,
    head_pose: ListenerHeadPose,
    profile: AnthropometricProfile,
    sample_rate_hz: u32,
) -> Result<BinauralCueSummary, BinauralPlannerError> {
    ensure_finite(source_azimuth_deg, "source_azimuth_deg")?;
    ensure_finite(source_elevation_deg, "source_elevation_deg")?;
    ensure_finite(head_pose.yaw_deg, "head_pose.yaw_deg")?;
    ensure_finite(head_pose.pitch_deg, "head_pose.pitch_deg")?;
    ensure_finite(head_pose.roll_deg, "head_pose.roll_deg")?;
    validate_profile(&profile)?;
    validate_sample_rate(sample_rate_hz)?;

    let relative_azimuth_deg = normalize_azimuth_deg(source_azimuth_deg - head_pose.yaw_deg);
    let relative_elevation_deg = normalize_zero(
        (source_elevation_deg - head_pose.pitch_deg + profile.ear_tilt_deg).clamp(-90.0, 90.0),
    );

    let az_rad = relative_azimuth_deg.to_radians();
    let el_rad = relative_elevation_deg.to_radians();
    let sin_lateral = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let lateral_angle_rad = sin_lateral.asin();

    let head_radius_m = profile.head_radius_cm * 0.01;
    let itd_seconds = (head_radius_m / SPEED_OF_SOUND_M_PER_S) * (lateral_angle_rad + sin_lateral);
    let itd_samples = normalize_zero(itd_seconds * sample_rate_hz as f32);

    let head_scale = (head_radius_m / REFERENCE_HEAD_RADIUS_M).clamp(0.7, 1.35);
    let crossfeed_linear = 10.0_f32.powf((profile.crossfeed_trim_db / 20.0).clamp(-1.0, 1.0));
    let crossfeed_damping = (1.0 / crossfeed_linear).clamp(0.25, 2.5);
    let ild_db = normalize_zero(12.0 * sin_lateral * head_scale * crossfeed_damping);

    let distance_attenuation_db = match mode {
        BinauralDistanceMode::Off => 0.0,
        BinauralDistanceMode::Near => -1.5,
        BinauralDistanceMode::Mid => -4.5,
        BinauralDistanceMode::Far => -9.0,
    };

    Ok(BinauralCueSummary {
        relative_azimuth_deg,
        relative_elevation_deg,
        itd_samples,
        ild_db,
        distance_attenuation_db,
    })
}

pub fn compute_speaker_alignment_delays_ms(
    distances_m: &BTreeMap<String, f32>,
) -> Result<BTreeMap<String, f32>, BinauralPlannerError> {
    if distances_m.is_empty() {
        return Ok(BTreeMap::new());
    }

    let mut max_distance_m = 0.0_f32;
    for (channel_id, &distance_m) in distances_m {
        if channel_id.is_empty() {
            return Err(BinauralPlannerError::CalibrationOutOfRange(
                "扬声器通道标识不能为空".to_string(),
            ));
        }
        ensure_finite(distance_m, "distance_m")?;
        if distance_m < 0.0 {
            return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
                "通道 {channel_id} 声学距离不能为负数: {distance_m} m"
            )));
        }
        if distance_m > max_distance_m {
            max_distance_m = distance_m;
        }
    }

    let mut delays = BTreeMap::new();
    for (channel_id, &distance_m) in distances_m {
        let delay_ms =
            normalize_zero(((max_distance_m - distance_m) / SPEED_OF_SOUND_M_PER_S) * 1000.0);
        if !(MIN_SPEAKER_DELAY_MS..=MAX_SPEAKER_DELAY_MS).contains(&delay_ms) {
            return Err(BinauralPlannerError::CalibrationOutOfRange(format!(
                "通道 {channel_id} 对齐延时 {delay_ms} ms 超出 [{MIN_SPEAKER_DELAY_MS}, {MAX_SPEAKER_DELAY_MS}] 范围"
            )));
        }
        delays.insert(channel_id.clone(), delay_ms);
    }

    Ok(delays)
}

pub fn plan_speaker_array_calibration(
    distances_m: &BTreeMap<String, f32>,
    trim_gains_db: &BTreeMap<String, f32>,
    polarity_inversions: &BTreeMap<String, bool>,
    muted_channels: &BTreeMap<String, bool>,
) -> Result<BTreeMap<String, SpeakerCalibrationEntry>, BinauralPlannerError> {
    let delays = compute_speaker_alignment_delays_ms(distances_m)?;
    let mut entries = BTreeMap::new();

    for (channel_id, delay_ms) in delays {
        let trim_gain_db = match trim_gains_db.get(&channel_id) {
            Some(&gain) => normalize_zero(gain),
            None => 0.0,
        };
        let invert_polarity = match polarity_inversions.get(&channel_id) {
            Some(&flag) => flag,
            None => false,
        };
        let muted = match muted_channels.get(&channel_id) {
            Some(&flag) => flag,
            None => false,
        };

        let entry = SpeakerCalibrationEntry {
            channel_id: channel_id.clone(),
            trim_gain_db,
            delay_ms,
            invert_polarity,
            muted,
        };
        validate_calibration_entry(&channel_id, &entry)?;
        entries.insert(channel_id, entry);
    }

    Ok(entries)
}
