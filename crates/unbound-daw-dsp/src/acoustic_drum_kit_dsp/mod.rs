pub mod cymbal_hihat;
pub mod engine;
pub mod membrane_shell;
pub mod mic_bleed_mixer;
pub mod snare_wires;

#[cfg(test)]
mod tests;

pub use engine::AcousticDrumKitDsp;

pub const ACDRUM_DELAY_RING_LEN: usize = 2048;
pub const ACDRUM_MIC_CHANNELS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumHitEvent {
    pub piece_index: u8,
    pub velocity: f32,
    pub strike_radius: f32,
    pub hihat_openness: f32,
    pub sample_offset: usize,
}

impl Default for DrumHitEvent {
    fn default() -> Self {
        Self {
            piece_index: 0,
            velocity: 0.85,
            strike_radius: 0.2,
            hihat_openness: 0.25,
            sample_offset: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceDspParams {
    pub tuning_hz: f32,
    pub shell_material_index: u8,
    pub damping: f32,
    pub strike_radius: f32,
    pub snare_wire_tension: f32,
    pub snare_sympathetic_gain: f32,
    pub hihat_openness: f32,
    pub gain_linear: f32,
    pub pan: f32,
    pub muted: bool,
}

impl Default for PieceDspParams {
    fn default() -> Self {
        Self {
            tuning_hz: 185.0,
            shell_material_index: 0,
            damping: 0.4,
            strike_radius: 0.25,
            snare_wire_tension: 0.0,
            snare_sympathetic_gain: 0.0,
            hihat_openness: 0.0,
            gain_linear: 0.9,
            pan: 0.0,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicBusDspParams {
    pub gain_linear: f32,
    pub pan: f32,
    pub phase_invert: bool,
    pub hpf_hz: f32,
    pub bleed_amount: f32,
    pub muted: bool,
    pub solo: bool,
}

impl Default for MicBusDspParams {
    fn default() -> Self {
        Self {
            gain_linear: 0.8,
            pan: 0.0,
            phase_invert: false,
            hpf_hz: 80.0,
            bleed_amount: 0.4,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticDrumDspParams {
    pub pieces: [PieceDspParams; 8],
    pub mics: [MicBusDspParams; 8],
    pub overhead_height_m: f32,
    pub overhead_spread_m: f32,
    pub room_distance_m: f32,
    pub room_width_m: f32,
    pub room_profile_index: u8,
    pub room_decay_s: f32,
    pub global_bleed_scale: f32,
    pub master_drive: f32,
    pub master_output_linear: f32,
}

impl Default for AcousticDrumDspParams {
    fn default() -> Self {
        let pieces = [
            PieceDspParams {
                tuning_hz: 58.0,
                shell_material_index: 0,
                damping: 0.45,
                strike_radius: 0.15,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 1.0,
                pan: 0.0,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 185.0,
                shell_material_index: 1,
                damping: 0.35,
                strike_radius: 0.2,
                snare_wire_tension: 0.65,
                snare_sympathetic_gain: 0.35,
                hihat_openness: 0.0,
                gain_linear: 0.95,
                pan: -0.08,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 420.0,
                shell_material_index: 2,
                damping: 0.4,
                strike_radius: 0.55,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.25,
                gain_linear: 0.75,
                pan: -0.45,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 165.0,
                shell_material_index: 0,
                damping: 0.38,
                strike_radius: 0.22,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 0.85,
                pan: -0.35,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 125.0,
                shell_material_index: 0,
                damping: 0.4,
                strike_radius: 0.22,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 0.88,
                pan: 0.05,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 85.0,
                shell_material_index: 0,
                damping: 0.44,
                strike_radius: 0.24,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 0.92,
                pan: 0.45,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 340.0,
                shell_material_index: 2,
                damping: 0.28,
                strike_radius: 0.65,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 0.72,
                pan: -0.55,
                muted: false,
            },
            PieceDspParams {
                tuning_hz: 480.0,
                shell_material_index: 2,
                damping: 0.32,
                strike_radius: 0.5,
                snare_wire_tension: 0.0,
                snare_sympathetic_gain: 0.0,
                hihat_openness: 0.0,
                gain_linear: 0.74,
                pan: 0.55,
                muted: false,
            },
        ];
        let mics = [
            MicBusDspParams {
                gain_linear: 1.0,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 25.0,
                bleed_amount: 0.25,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.9,
                pan: -0.08,
                phase_invert: false,
                hpf_hz: 70.0,
                bleed_amount: 0.35,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.75,
                pan: -0.08,
                phase_invert: true,
                hpf_hz: 110.0,
                bleed_amount: 0.3,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.65,
                pan: -0.45,
                phase_invert: false,
                hpf_hz: 250.0,
                bleed_amount: 0.4,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.85,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 55.0,
                bleed_amount: 0.45,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.65,
                pan: 0.25,
                phase_invert: false,
                hpf_hz: 320.0,
                bleed_amount: 0.5,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.8,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 90.0,
                bleed_amount: 0.65,
                muted: false,
                solo: false,
            },
            MicBusDspParams {
                gain_linear: 0.55,
                pan: 0.0,
                phase_invert: false,
                hpf_hz: 60.0,
                bleed_amount: 0.85,
                muted: false,
                solo: false,
            },
        ];
        Self {
            pieces,
            mics,
            overhead_height_m: 1.85,
            overhead_spread_m: 1.1,
            room_distance_m: 3.8,
            room_width_m: 2.6,
            room_profile_index: 1,
            room_decay_s: 0.55,
            global_bleed_scale: 0.5,
            master_drive: 1.15,
            master_output_linear: 0.9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDrumMeterSnapshot {
    pub piece_levels: [f32; 8],
    pub mic_peaks: [f32; 8],
    pub bleed_energy_matrix: [[f32; 8]; 8],
    pub snare_sympathetic_level: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub active_voices: u8,
}

impl Default for AcousticDrumMeterSnapshot {
    fn default() -> Self {
        Self {
            piece_levels: [0.0; 8],
            mic_peaks: [0.0; 8],
            bleed_energy_matrix: [[0.0; 8]; 8],
            snare_sympathetic_level: 0.0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
            active_voices: 0,
        }
    }
}

#[inline]
pub(crate) fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-20_f32 {
        0.0
    } else {
        x
    }
}

#[inline]
pub(crate) fn sanitize_range(x: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if !x.is_finite() {
        fallback.clamp(min, max)
    } else {
        x.clamp(min, max)
    }
}
