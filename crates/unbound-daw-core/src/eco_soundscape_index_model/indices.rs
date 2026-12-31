use crate::eco_soundscape_index_model::types::{
    EcoAlertEvent, EcoAlertKind, EcoAlertThreshold, EcoIndexError, EcoIndexSnapshot,
    SoundscapeHealthGrade,
};

pub fn compute_ndsi(biophony_energy: f64, anthrophony_energy: f64) -> Result<f32, EcoIndexError> {
    if !biophony_energy.is_finite() || !anthrophony_energy.is_finite() {
        return Err(EcoIndexError {
            code: "INVALID_ENERGY",
            message_zh: String::from("生物声或人为声能量值必须是有限浮点数"),
        });
    }
    if biophony_energy < 0.0 || anthrophony_energy < 0.0 {
        return Err(EcoIndexError {
            code: "NEGATIVE_ENERGY",
            message_zh: String::from("声景频带能量不可为负数"),
        });
    }
    let denom = biophony_energy + anthrophony_energy;
    if denom <= 0.0 {
        return Ok(0.0);
    }
    let raw = (biophony_energy - anthrophony_energy) / denom;
    Ok(raw.clamp(-1.0, 1.0) as f32)
}

pub fn compute_aci_cluster(
    magnitude_frames: &[&[f32]],
    bin_start: usize,
    bin_end: usize,
) -> Result<f32, EcoIndexError> {
    if magnitude_frames.len() < 2 {
        return Err(EcoIndexError {
            code: "INSUFFICIENT_FRAMES",
            message_zh: String::from("计算 ACI 至少需要两帧频谱幅度数据"),
        });
    }
    if bin_start >= bin_end {
        return Err(EcoIndexError {
            code: "INVALID_BIN_RANGE",
            message_zh: String::from("频带起始索引必须严格小于结束索引"),
        });
    }
    for frame in magnitude_frames {
        if frame.len() < bin_end {
            return Err(EcoIndexError {
                code: "BIN_OUT_OF_RANGE",
                message_zh: String::from("频谱帧长度不足以覆盖指定频带索引"),
            });
        }
        for &value in &frame[bin_start..bin_end] {
            if !value.is_finite() {
                return Err(EcoIndexError {
                    code: "INVALID_MAGNITUDE",
                    message_zh: String::from("频谱幅度值必须是有限浮点数"),
                });
            }
            if value < 0.0 {
                return Err(EcoIndexError {
                    code: "NEGATIVE_MAGNITUDE",
                    message_zh: String::from("频谱幅度值不可为负数"),
                });
            }
        }
    }
    let mut aci_total: f64 = 0.0;
    for bin in bin_start..bin_end {
        let mut diff_sum: f64 = 0.0;
        let mut amp_sum: f64 = 0.0;
        for (idx, frame) in magnitude_frames.iter().enumerate() {
            let current = f64::from(frame[bin]);
            amp_sum += current;
            if idx > 0 {
                let previous = f64::from(magnitude_frames[idx - 1][bin]);
                diff_sum += (current - previous).abs();
            }
        }
        if amp_sum > 0.0 {
            aci_total += diff_sum / amp_sum;
        }
    }
    Ok(aci_total as f32)
}

pub fn compute_adi_shannon(band_dbfs: &[f32], threshold_dbfs: f32) -> Result<f32, EcoIndexError> {
    if band_dbfs.is_empty() {
        return Err(EcoIndexError {
            code: "EMPTY_BANDS",
            message_zh: String::from("声学频带分贝列表不可为空"),
        });
    }
    if !threshold_dbfs.is_finite() {
        return Err(EcoIndexError {
            code: "INVALID_THRESHOLD",
            message_zh: String::from("ADI 门限值必须是有限浮点数"),
        });
    }
    let mut max_active_db: Option<f64> = None;
    for &level in band_dbfs {
        if !level.is_finite() {
            return Err(EcoIndexError {
                code: "INVALID_BAND_LEVEL",
                message_zh: String::from("频带分贝值必须是有限浮点数"),
            });
        }
        if level > threshold_dbfs {
            let level_f64 = f64::from(level);
            max_active_db = Some(match max_active_db {
                Some(prev) => prev.max(level_f64),
                None => level_f64,
            });
        }
    }
    let Some(ref_db) = max_active_db else {
        return Ok(0.0);
    };
    let mut weight_sum: f64 = 0.0;
    let mut weights: Vec<f64> = Vec::with_capacity(band_dbfs.len());
    for &level in band_dbfs {
        if level > threshold_dbfs {
            let w = 10.0_f64.powf((f64::from(level) - ref_db) / 10.0);
            weights.push(w);
            weight_sum += w;
        }
    }
    if weight_sum <= 0.0 {
        return Ok(0.0);
    }
    let mut entropy: f64 = 0.0;
    for w in weights {
        let p = w / weight_sum;
        if p > 0.0 {
            entropy -= p * p.ln();
        }
    }
    Ok(entropy.max(0.0) as f32)
}

pub fn compute_biophony_index(
    psd_dbfs: &[f32],
    freq_step_hz: f32,
    min_hz: f32,
    max_hz: f32,
) -> Result<f32, EcoIndexError> {
    if psd_dbfs.is_empty() {
        return Err(EcoIndexError {
            code: "EMPTY_PSD",
            message_zh: String::from("功率谱密度数组不可为空"),
        });
    }
    if !freq_step_hz.is_finite() || freq_step_hz <= 0.0 {
        return Err(EcoIndexError {
            code: "INVALID_FREQ_STEP",
            message_zh: String::from("频率步进值必须是大于零的有限浮点数"),
        });
    }
    if !min_hz.is_finite() || !max_hz.is_finite() || min_hz < 0.0 || min_hz >= max_hz {
        return Err(EcoIndexError {
            code: "INVALID_FREQ_RANGE",
            message_zh: String::from("频率范围必须满足 0 <= 下限 < 上限且为有限浮点数"),
        });
    }
    let start_idx = (min_hz / freq_step_hz).ceil() as usize;
    let raw_end_idx = (max_hz / freq_step_hz).floor() as usize;
    let end_idx = raw_end_idx.min(psd_dbfs.len().saturating_sub(1));
    if start_idx >= psd_dbfs.len() || start_idx > end_idx {
        return Err(EcoIndexError {
            code: "FREQ_RANGE_OUT_OF_BOUNDS",
            message_zh: String::from("指定频率范围超出功率谱密度数组覆盖边界"),
        });
    }
    let slice = &psd_dbfs[start_idx..=end_idx];
    let mut floor_db = f64::INFINITY;
    for &value in slice {
        if !value.is_finite() {
            return Err(EcoIndexError {
                code: "INVALID_PSD_VALUE",
                message_zh: String::from("功率谱密度值必须是有限浮点数"),
            });
        }
        floor_db = floor_db.min(f64::from(value));
    }
    let bw_khz = f64::from(freq_step_hz) / 1000.0;
    let mut area: f64 = 0.0;
    for &value in slice {
        area += (f64::from(value) - floor_db) * bw_khz;
    }
    Ok(area.max(0.0) as f32)
}

pub fn classify_soundscape_health(ndsi: f32, adi: f32, entropy_norm: f32) -> SoundscapeHealthGrade {
    if ndsi >= 0.5 && adi >= 1.5 && entropy_norm >= 0.55 {
        SoundscapeHealthGrade::Pristine
    } else if ndsi >= 0.1 && adi >= 1.0 {
        SoundscapeHealthGrade::Healthy
    } else if ndsi >= -0.3 {
        SoundscapeHealthGrade::ModerateDisturbance
    } else {
        SoundscapeHealthGrade::HighDisturbance
    }
}

pub fn evaluate_alert_rules(
    snapshot: &EcoIndexSnapshot,
    threshold: &EcoAlertThreshold,
) -> Vec<EcoAlertEvent> {
    let mut events = Vec::new();
    let ts = snapshot.window_end_ms;
    if snapshot.anthrophony_energy_dbfs > threshold.max_anthrophony_dbfs {
        events.push(EcoAlertEvent {
            timestamp_ms: ts,
            kind: EcoAlertKind::AnthrophonySurge,
            measured_value: snapshot.anthrophony_energy_dbfs,
            threshold_value: threshold.max_anthrophony_dbfs,
            message_zh: String::from("人为声频带能量超过阈值，存在声景扰动激增"),
        });
    }
    if snapshot.ndsi_value < threshold.min_ndsi {
        events.push(EcoAlertEvent {
            timestamp_ms: ts,
            kind: EcoAlertKind::BiophonyDrop,
            measured_value: snapshot.ndsi_value,
            threshold_value: threshold.min_ndsi,
            message_zh: String::from("归一化声景差异指数低于阈值，生物声活跃度下降"),
        });
    }
    if snapshot.spectral_entropy_norm < threshold.min_spectral_entropy {
        events.push(EcoAlertEvent {
            timestamp_ms: ts,
            kind: EcoAlertKind::BroadbandSaturation,
            measured_value: snapshot.spectral_entropy_norm,
            threshold_value: threshold.min_spectral_entropy,
            message_zh: String::from("归一化频谱熵低于阈值，存在宽带或窄带声学饱和风险"),
        });
    }
    if snapshot.biophony_energy_dbfs < threshold.min_biophony_dbfs {
        events.push(EcoAlertEvent {
            timestamp_ms: ts,
            kind: EcoAlertKind::SilenceDropout,
            measured_value: snapshot.biophony_energy_dbfs,
            threshold_value: threshold.min_biophony_dbfs,
            message_zh: String::from("生物声频带能量低于静音下限，疑似拾音中断或环境静默失联"),
        });
    }
    events
}
