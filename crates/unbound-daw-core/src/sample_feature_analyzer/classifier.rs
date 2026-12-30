use super::types::{
    LoopClassification, SampleAudioFeatures, SpectralProfile, TempoEstimate, pitch_class_slug,
};
use std::collections::BTreeSet;

pub fn classify_loop(
    duration_ms: u32,
    peak_rms: f64,
    tail_rms: f64,
    tempo: &TempoEstimate,
    transient_count: usize,
) -> LoopClassification {
    if peak_rms <= 1e-6 || duration_ms < 500 {
        return LoopClassification {
            is_loop: false,
            confidence: 0.9,
        };
    }

    let dur = f64::from(duration_ms);
    let duration_score = if dur < 600.0 {
        0.0
    } else if dur < 1_500.0 {
        ((dur - 600.0) / 900.0) * 0.6
    } else {
        (0.6 + ((dur - 1_500.0) / 2_500.0).min(1.0) * 0.4).clamp(0.0, 1.0)
    };

    let tail_ratio = (tail_rms / peak_rms.max(1e-12)).clamp(0.0, 1.0);
    let sustain_score = ((tail_ratio - 0.08) / 0.32).clamp(0.0, 1.0);

    let periodicity = f64::from(tempo.periodicity_ratio).clamp(0.0, 1.0);
    let bpm_conf = f64::from(tempo.confidence).clamp(0.0, 1.0);
    let rhythm_score = (0.6 * periodicity + 0.4 * bpm_conf).clamp(0.0, 1.0);

    let transient_score = if transient_count >= 4 {
        1.0
    } else if transient_count >= 2 {
        0.5
    } else {
        0.0
    };

    let loop_score = (0.30 * duration_score
        + 0.25 * sustain_score
        + 0.30 * rhythm_score
        + 0.15 * transient_score)
        .clamp(0.0, 1.0);

    let is_loop = loop_score >= 0.50;
    let confidence = if is_loop {
        (0.5 + (loop_score - 0.5)).clamp(0.5, 1.0)
    } else {
        (0.5 + (0.5 - loop_score)).clamp(0.5, 1.0)
    };

    LoopClassification {
        is_loop,
        confidence: confidence as f32,
    }
}

pub fn build_auto_tags(
    features: &SampleAudioFeatures,
    spectral: &SpectralProfile,
) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();

    if features.peak_dbfs <= -90.0 {
        tags.insert(String::from("silent"));
        tags.insert(String::from("one-shot"));
        return tags;
    }

    if features.is_loop {
        tags.insert(String::from("loop"));
    } else {
        tags.insert(String::from("one-shot"));
    }

    if features.brightness_norm >= 0.65 {
        tags.insert(String::from("bright"));
    } else if features.brightness_norm <= 0.35 {
        tags.insert(String::from("warm"));
    } else {
        tags.insert(String::from("balanced"));
    }

    if features.punch_norm >= 0.55 {
        tags.insert(String::from("punchy"));
    }

    if spectral.low_energy_ratio >= 0.45 {
        tags.insert(String::from("low-end"));
    }

    if features.spectral_flatness <= 0.20 && features.key_confidence >= 0.35 {
        tags.insert(String::from("tonal"));
    } else if features.spectral_flatness >= 0.45 || features.transients.len() >= 4 {
        tags.insert(String::from("percussive"));
    }

    if features.bpm_confidence >= 0.35 && features.bpm > 0.0 {
        if features.bpm < 90.0 {
            tags.insert(String::from("slow"));
        } else if features.bpm < 125.0 {
            tags.insert(String::from("mid-tempo"));
        } else {
            tags.insert(String::from("upbeat"));
        }
    }

    if features.key_confidence >= 0.45 {
        let mode = if features.key_is_minor {
            "minor"
        } else {
            "major"
        };
        tags.insert(format!(
            "key-{}-{mode}",
            pitch_class_slug(features.key_pitch_class)
        ));
    }

    tags
}
