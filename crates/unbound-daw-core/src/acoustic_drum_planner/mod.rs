mod modal_spectrum;
mod preset_bank;
mod propagation_solver;

#[cfg(test)]
mod tests;

pub use modal_spectrum::{
    ACDRUM_BESSEL_MODES, ACDRUM_SPECTRUM_POINTS, ModalSpectrumPoint,
    evaluate_drum_modal_spectrum_64,
};
pub use preset_bank::{
    ACDRUM_PRESET_COUNT, CommercialDrumPreset, DrumPresetCategory, commercial_acdrum_presets,
    find_acdrum_preset, presets_by_category,
};
pub use propagation_solver::{
    MicPropagationLink, SPEED_OF_SOUND_M_S, StudioPropagationPlan, Vec3Meters,
    solve_studio_mic_propagation,
};
