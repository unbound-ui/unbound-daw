use super::types::{
    DominantPestSpecies, InfestationDensityGrade, PestDensityAssessment, SiloPestModelError,
    StoredGrainKind,
};

pub fn grain_kind_label_zh(kind: StoredGrainKind) -> &'static str {
    match kind {
        StoredGrainKind::Wheat => "小麦",
        StoredGrainKind::PaddyRice => "稻谷",
        StoredGrainKind::CornMaize => "玉米",
        StoredGrainKind::Soybean => "大豆",
    }
}

pub fn species_label_zh(species: DominantPestSpecies) -> &'static str {
    match species {
        DominantPestSpecies::NoneDetected => "未检出明显害虫",
        DominantPestSpecies::RiceWeevil => "米象",
        DominantPestSpecies::LesserGrainBorer => "谷蠹",
        DominantPestSpecies::RustRedFlourBeetle => "赤拟谷盗",
        DominantPestSpecies::MixedInfestation => "混合虫害",
    }
}

pub fn grade_label_zh(grade: InfestationDensityGrade) -> &'static str {
    match grade {
        InfestationDensityGrade::VirtuallyPestFree => "基本无虫",
        InfestationDensityGrade::LightInfestation => "轻度害虫",
        InfestationDensityGrade::ModerateInfestation => "中度害虫",
        InfestationDensityGrade::SevereInfestation => "重度害虫",
    }
}

pub fn assess_pest_density(
    probe_id: u16,
    chew_pulses_per_min: f64,
    dominant_freq_hz: f64,
    pulse_duration_ms: f64,
    grain_kind: StoredGrainKind,
) -> Result<PestDensityAssessment, SiloPestModelError> {
    if !chew_pulses_per_min.is_finite()
        || chew_pulses_per_min < 0.0
        || !dominant_freq_hz.is_finite()
        || !(200.0..=16_000.0).contains(&dominant_freq_hz)
        || !pulse_duration_ms.is_finite()
        || !(0.2..=200.0).contains(&pulse_duration_ms)
    {
        return Err(SiloPestModelError::InvalidAcousticObservation);
    }
    let scale = match grain_kind {
        StoredGrainKind::Wheat => 0.42,
        StoredGrainKind::PaddyRice => 0.48,
        StoredGrainKind::CornMaize => 0.36,
        StoredGrainKind::Soybean => 0.38,
    };
    let estimated_insects_per_kg = chew_pulses_per_min * scale;
    let species_hint = if chew_pulses_per_min < 1.0 {
        DominantPestSpecies::NoneDetected
    } else if (2_500.0..=4_800.0).contains(&dominant_freq_hz) && pulse_duration_ms <= 6.0 {
        DominantPestSpecies::RiceWeevil
    } else if dominant_freq_hz > 4_800.0 && pulse_duration_ms <= 8.0 {
        DominantPestSpecies::LesserGrainBorer
    } else if dominant_freq_hz < 2_500.0 && pulse_duration_ms > 6.0 {
        DominantPestSpecies::RustRedFlourBeetle
    } else {
        DominantPestSpecies::MixedInfestation
    };
    let grade = if estimated_insects_per_kg <= 2.0 {
        InfestationDensityGrade::VirtuallyPestFree
    } else if estimated_insects_per_kg <= 10.0 {
        InfestationDensityGrade::LightInfestation
    } else if estimated_insects_per_kg <= 30.0 {
        InfestationDensityGrade::ModerateInfestation
    } else {
        InfestationDensityGrade::SevereInfestation
    };
    Ok(PestDensityAssessment {
        probe_id,
        chew_pulses_per_min,
        estimated_insects_per_kg,
        species_hint,
        grade,
    })
}
