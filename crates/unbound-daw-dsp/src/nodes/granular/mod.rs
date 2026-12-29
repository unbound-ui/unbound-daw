mod engine;
mod grain;
mod params;
mod source;
mod window;

pub use engine::{DEFAULT_GRANULAR_SEED, GRANULAR_MAX_VOICES, GRANULAR_RNG_SALT, GranularSynth};
pub use grain::{GrainCursorSnapshot, GranularCloudSnapshot, MAX_GRAINS};
pub use params::{
    GranularBuiltinSource, GranularParams, GranularWindowKind, HASH_ATTACK_MS, HASH_DECAY_MS,
    HASH_DENSITY_HZ, HASH_FREEZE, HASH_GAIN, HASH_GRAIN_SIZE_MS, HASH_PITCH_SEMITONES,
    HASH_POSITION, HASH_RELEASE_MS, HASH_REVERSE_PROB, HASH_SCAN_SPEED, HASH_SPRAY_PAN,
    HASH_SPRAY_PITCH_CENTS, HASH_SPRAY_POS, HASH_STEREO_WIDTH, HASH_SUSTAIN, HASH_WINDOW_KIND,
    NODE_KIND_SYNTH_GRANULAR, build_synth_granular_descriptor,
};
pub use source::{DEFAULT_ROOT_PITCH, GranularSourceBuffer};
pub use window::{density_compensation_gain, evaluate_window, window_rms_energy};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BLOCK_FRAMES;
    use crate::RenderSeed;
    use crate::nodes::NoteSource;

    #[test]
    fn windows_start_and_end_at_zero_and_peak_at_center() {
        for kind in GranularWindowKind::ALL {
            assert_eq!(evaluate_window(kind, 0.0), 0.0);
            assert_eq!(evaluate_window(kind, 1.0), 0.0);
            assert!((evaluate_window(kind, 0.5) - 1.0).abs() < 1e-9);
            assert!(window_rms_energy(kind) > 0.5);
        }
    }

    #[test]
    fn hermite_interpolation_reconstructs_smooth_sine() {
        let sr = 48_000.0;
        let src = GranularSourceBuffer::from_builtin(GranularBuiltinSource::PureSine440, sr, 1.0);
        for i in 10..200 {
            let pos = (i as f64) + 0.37;
            let (l, r) = src.sample_hermite_stereo(pos);
            let expected = 0.8 * (std::f64::consts::TAU * 440.0 * (pos / sr)).sin();
            assert!((l - expected).abs() < 1e-4);
            assert!((r - expected).abs() < 1e-4);
        }
    }

    #[test]
    fn descriptor_has_complete_chinese_metadata() {
        let desc = build_synth_granular_descriptor().expect("granular descriptor must build");
        assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_GRANULAR);
        assert_eq!(desc.display_name, "颗粒纹理合成器");
        assert!(desc.param("density_hz").is_some());
        assert!(desc.param("grain_size_ms").is_some());
        assert!(desc.param("position").is_some());
        assert!(desc.param("scan_speed").is_some());
        assert!(desc.param("pitch_semitones").is_some());
        assert!(desc.param("spray_pos").is_some());
        assert!(desc.param("spray_pitch_cents").is_some());
        assert!(desc.param("spray_pan").is_some());
        assert!(desc.param("reverse_prob").is_some());
        assert!(desc.param("freeze").is_some());
        assert!(desc.param("window_kind").is_some());
    }

    #[test]
    fn grain_snapshot_reflects_active_cloud() {
        let mut synth = GranularSynth::new(GranularParams::default(), 48_000.0, RenderSeed::new(7));
        synth.note_on(60, 110, NoteSource::Sequence);
        let mut out_l = [0.0; BLOCK_FRAMES];
        let mut out_r = [0.0; BLOCK_FRAMES];
        for _ in 0..24 {
            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        }
        let snap = synth.capture_grain_snapshot();
        assert!(snap.active_count > 0);
        assert!(snap.active_count <= MAX_GRAINS);
        for cursor in snap.active_cursors() {
            assert!((0.0..=1.0).contains(&cursor.normalized_position));
            assert!((0.0..=1.0).contains(&cursor.life_progress));
            assert!((-1.0..=1.0).contains(&cursor.pan));
        }
    }
}
