use serde::{Deserialize, Serialize};

use crate::patch_synth_v2::catalog::{EngineCatalog, EngineDescriptor, EngineFamily};
use crate::patch_synth_v2::features::AudioFeatureVector;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateEngineScore {
    pub engine_kind: String,
    pub family: EngineFamily,
    pub prior_score: f64,
    pub reasons: Vec<String>,
}

fn range_fit_log(value: f64, bounds: [f64; 2]) -> f64 {
    let low = bounds[0].max(0.5);
    let high = bounds[1].max(low + 0.5);
    let v = value.max(0.5);
    if v >= low && v <= high {
        1.0
    } else if v < low {
        let gap = (low / v).log2();
        (1.0 - gap / 3.0).clamp(0.0, 1.0)
    } else {
        let gap = (v / high).log2();
        (1.0 - gap / 3.0).clamp(0.0, 1.0)
    }
}

fn score_engine_prior(
    engine: &EngineDescriptor,
    target: &AudioFeatureVector,
) -> CandidateEngineScore {
    let prior = &engine.timbre_prior;
    let mut reasons = Vec::new();

    let brightness_fit = if target.spectral_centroid_hz > 20.0 {
        range_fit_log(target.spectral_centroid_hz, prior.brightness_range_hz)
    } else {
        0.5
    };
    let attack_fit = range_fit_log(target.attack_time_ms.max(0.5), prior.attack_range_ms);
    let decay_fit = range_fit_log(target.decay_time_ms.max(5.0), prior.decay_range_ms);
    let sustain_fit =
        (1.0 - (target.sustain_ratio - prior.sustain_capability).abs()).clamp(0.0, 1.0);
    let transient_fit =
        (1.0 - (target.transient_ratio - prior.transient_sharpness).abs()).clamp(0.0, 1.0);
    let harmonic_fit =
        (1.0 - (target.harmonic_ratio - prior.harmonicity_preference).abs()).clamp(0.0, 1.0);
    let pitch_fit = match target.fundamental_hz {
        Some(f0) => range_fit_log(f0, prior.pitch_range_hz),
        None => 0.45,
    };

    if attack_fit >= 0.85 && sustain_fit >= 0.70 {
        reasons.push(format!(
            "envelope profile (attack {:.1}ms, sustain {:.2}) aligns with {}",
            target.attack_time_ms, target.sustain_ratio, engine.kind
        ));
    }
    if brightness_fit >= 0.85 {
        reasons.push(format!(
            "spectral centroid {:.0}Hz falls inside {} prior range",
            target.spectral_centroid_hz, engine.kind
        ));
    }
    if let Some(f0) = target.fundamental_hz.filter(|_| pitch_fit >= 0.85) {
        reasons.push(format!(
            "fundamental {:.1}Hz matches {} register",
            f0, engine.kind
        ));
    }
    if reasons.is_empty() {
        reasons.push(format!(
            "fallback acoustic prior score for {} ({:?})",
            engine.kind, engine.family
        ));
    }

    let score = (0.20 * brightness_fit
        + 0.22 * attack_fit
        + 0.12 * decay_fit
        + 0.18 * sustain_fit
        + 0.10 * transient_fit
        + 0.08 * harmonic_fit
        + 0.10 * pitch_fit)
        .clamp(0.0, 1.0);

    CandidateEngineScore {
        engine_kind: engine.kind.clone(),
        family: engine.family,
        prior_score: score,
        reasons,
    }
}

pub fn rank_candidate_engines(
    catalog: &EngineCatalog,
    target: &AudioFeatureVector,
    allowed_families: Option<&[EngineFamily]>,
    top_k: usize,
) -> Vec<CandidateEngineScore> {
    let mut ranked: Vec<CandidateEngineScore> = catalog
        .engines
        .iter()
        .filter(|engine| {
            engine.available
                && allowed_families
                    .is_none_or(|allowed| allowed.is_empty() || allowed.contains(&engine.family))
        })
        .map(|engine| score_engine_prior(engine, target))
        .collect();

    ranked.sort_by(|a, b| {
        b.prior_score
            .total_cmp(&a.prior_score)
            .then_with(|| a.engine_kind.cmp(&b.engine_kind))
    });
    ranked.truncate(top_k.max(1));
    ranked
}
