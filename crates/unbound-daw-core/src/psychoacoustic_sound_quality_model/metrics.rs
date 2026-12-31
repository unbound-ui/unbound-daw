use crate::psychoacoustic_sound_quality_model::types::{
    BARK_BAND_COUNT, SoundQualityError, SoundQualityEvaluation, SoundQualityGrade,
    SoundQualityRunEntry, SoundQualityThreshold, validate_threshold,
};

pub fn compute_zwicker_total_loudness_sone(
    specific_loudness: &[f64; BARK_BAND_COUNT],
) -> Result<f64, SoundQualityError> {
    let mut sum = 0.0;
    for &val in specific_loudness {
        if !val.is_finite() || val < 0.0 {
            return Err(SoundQualityError::InvalidSpecificLoudness);
        }
        sum += val;
    }
    Ok(sum)
}

pub fn compute_din45692_sharpness_acum(
    specific_loudness: &[f64; BARK_BAND_COUNT],
) -> Result<f64, SoundQualityError> {
    let total = compute_zwicker_total_loudness_sone(specific_loudness)?;
    if total <= 1.0e-12 {
        return Ok(0.0);
    }
    let mut weighted = 0.0;
    for (idx, &val) in specific_loudness.iter().enumerate() {
        let z = (idx + 1) as f64;
        let g = if z <= 15.8 {
            1.0
        } else {
            0.15 * (0.23 * (z - 15.8)).exp() + 0.85
        };
        weighted += val * g * z;
    }
    Ok(0.11 * weighted / total)
}

pub fn evaluate_sound_quality_run(
    entry: &SoundQualityRunEntry,
    threshold: &SoundQualityThreshold,
) -> Result<SoundQualityEvaluation, SoundQualityError> {
    validate_threshold(threshold)?;
    let loudness = compute_zwicker_total_loudness_sone(&entry.specific_loudness_sone_per_bark)?;
    let sharpness = compute_din45692_sharpness_acum(&entry.specific_loudness_sone_per_bark)?;
    let over_loudness = loudness > threshold.max_loudness_sone;
    let over_sharpness = sharpness > threshold.max_sharpness_acum;
    let over_tonal = entry.tonal_prominence_db > threshold.max_tonal_prominence_db;
    let violations =
        usize::from(over_loudness) + usize::from(over_sharpness) + usize::from(over_tonal);
    let (grade, summary_zh) = match violations {
        0 => {
            if loudness <= threshold.max_loudness_sone * 0.75
                && sharpness <= threshold.max_sharpness_acum * 0.8
            {
                (
                    SoundQualityGrade::Excellent,
                    String::from("主观听感优良，各项指标留有充足裕度"),
                )
            } else {
                (
                    SoundQualityGrade::Acceptable,
                    String::from("满足声品质合规限值，允许放行"),
                )
            }
        }
        1 => (
            SoundQualityGrade::MarginalWarning,
            String::from("单项指标越限，建议优化谐波抑振策略"),
        ),
        _ => (
            SoundQualityGrade::FailedReject,
            String::from("多项声品质指标超限，判定不合格需整改"),
        ),
    };
    Ok(SoundQualityEvaluation {
        run_id: entry.run_id,
        total_loudness_sone: loudness,
        sharpness_acum: sharpness,
        tonal_prominence_db: entry.tonal_prominence_db,
        grade,
        summary_zh,
    })
}
