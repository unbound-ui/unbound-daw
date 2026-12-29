mod config;
mod descriptor;
mod engine;
mod synth;

pub use config::{
    DRUM_DESIGNER_DEFAULT_BASE_NOTE, DRUM_DESIGNER_MAX_CHOKE_GROUPS,
    DRUM_DESIGNER_MAX_LAYERS_PER_PAD, DRUM_DESIGNER_MAX_VOICES, DRUM_DESIGNER_PAD_COUNT,
    DrumChokeGroupId, DrumDesignerParams, DrumLayerConfig, DrumLayerEngine, DrumPadConfig,
    DrumRoundRobinMode, DrumSampleSlice, MAX_DRUM_CHOKE_FADE_MS, MAX_PAD_FILTER_CUTOFF_HZ,
    MAX_PAD_FILTER_Q, MAX_PITCH_ENV_DECAY_MS, MAX_PITCH_ENV_ST, MIN_DRUM_CHOKE_FADE_MS,
    MIN_PAD_FILTER_CUTOFF_HZ, MIN_PAD_FILTER_Q, MIN_PITCH_ENV_DECAY_MS, MIN_PITCH_ENV_ST,
    NODE_KIND_DRUM_DESIGNER, PadFilterConfig, PadFilterMode, PitchEnvelopeConfig,
    TransientPunchConfig, VelocityZone,
};
pub use descriptor::{
    HASH_CHOKE_FADE_MS, HASH_MASTER_DRIVE, HASH_MASTER_GAIN, HASH_MASTER_PUNCH,
    HASH_ROUND_ROBIN_MODE, PAD_PARAM_FIELDS_PER_PAD, PAD_PARAM_HASH_TABLE_LEN, PadParamKind,
    build_drum_designer_descriptor, pad_param_key, pad_param_key_hash,
};
pub use engine::{DrumDesigner, PadPeakSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::NoteSource;
    use crate::{BLOCK_FRAMES, RenderSeed};

    #[test]
    fn velocity_zone_split_and_crossfade_weights() {
        let split = VelocityZone::split(60, 100);
        assert_eq!(split.weight(59), 0.0);
        assert_eq!(split.weight(60), 1.0);
        assert_eq!(split.weight(100), 1.0);
        assert_eq!(split.weight(101), 0.0);

        let xfade = VelocityZone::crossfade(40, 100, 10, 10);
        assert_eq!(xfade.weight(39), 0.0);
        assert!(xfade.weight(42) > 0.0 && xfade.weight(42) < 1.0);
        assert_eq!(xfade.weight(70), 1.0);
        assert!(xfade.weight(98) > 0.0 && xfade.weight(98) < 1.0);
        assert_eq!(xfade.weight(101), 0.0);
    }

    #[test]
    fn descriptor_contains_kind_ports_and_16_pad_params() {
        let desc = build_drum_designer_descriptor().expect("descriptor builds");
        assert_eq!(desc.kind.as_str(), NODE_KIND_DRUM_DESIGNER);
        assert_eq!(desc.ports.len(), 2);
        assert!(desc.param("gain").is_some());
        assert!(desc.param("round_robin_mode").is_some());
        assert!(desc.param("pad_00_filter_cutoff_hz").is_some());
        assert!(desc.param("pad_15_send_b").is_some());
    }

    #[test]
    fn default_kit_renders_non_silent_bounded_audio() {
        let mut drum = DrumDesigner::new(
            DrumDesignerParams::default(),
            48_000.0,
            RenderSeed::new(7),
            11,
        );
        drum.note_on(36, 120, NoteSource::Sequence);
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];
        let mut peak = 0.0_f64;
        for _ in 0..16 {
            drum.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && out_r[i].is_finite());
                assert!(out_l[i].abs() <= 1.0 && out_r[i].abs() <= 1.0);
                peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
            }
        }
        assert!(peak > 0.05);
    }
}
