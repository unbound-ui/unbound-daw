use crate::hearing_audiogram_profile_model::error::AudiogramModelError;
use crate::hearing_audiogram_profile_model::types::{
    SpeechIntelligibilityEvaluation, SpeechIntelligibilitySpec, validate_intelligibility_spec,
};

pub fn evaluate_speech_intelligibility(
    dialogue_lufs: f32,
    background_lufs: f32,
    spec: SpeechIntelligibilitySpec,
) -> Result<SpeechIntelligibilityEvaluation, AudiogramModelError> {
    validate_intelligibility_spec(spec)?;
    if !dialogue_lufs.is_finite() || !background_lufs.is_finite() {
        return Err(AudiogramModelError::InvalidIntelligibilitySpec);
    }

    let dialogue_snr_db = dialogue_lufs - background_lufs;
    let estimated_sti = ((dialogue_snr_db + 15.0) / 30.0).clamp(0.0, 1.0);
    let snr_compliant = dialogue_snr_db >= spec.min_dialogue_to_background_db;
    let sti_compliant = estimated_sti >= spec.min_estimated_sti;

    Ok(SpeechIntelligibilityEvaluation {
        dialogue_lufs,
        background_lufs,
        dialogue_snr_db,
        estimated_sti,
        snr_compliant,
        sti_compliant,
    })
}
