use super::{
    FNV1A_OFFSET_BASIS_64, MAX_MPE_CHANNELS, MPE_BEND_CENTER, MPE_BEND_MAX, MPE_BEND_MIN,
    MpeBendRange, MpePitchBendQuantizeConfig, MpePitchBendQuantizeError,
    MpePitchBendQuantizeProcessor, bend_14bit_to_semitones, fnv1a_digest_f32,
    normalize_mpe_bend_14bit, sanitize_f32, scale_nearest_semitone_offset, semitones_to_bend_14bit,
};

const C_MAJOR_MASK: u16 = 0b1010_1011_0101;

#[test]
fn test_bend_range_normalization_all_ranges() {
    let ranges = [
        (MpeBendRange::Semitones2, 2.0_f32, 2_u8),
        (MpeBendRange::Semitones12, 12.0_f32, 12_u8),
        (MpeBendRange::Semitones24, 24.0_f32, 24_u8),
        (MpeBendRange::Semitones48, 48.0_f32, 48_u8),
    ];

    let mut idx = 0usize;
    while idx < ranges.len() {
        let (range, expected, semitones_u8) = ranges[idx];
        assert_eq!(MpeBendRange::from_semitones(semitones_u8), Ok(range));
        assert_eq!(range.as_semitones(), expected);
        assert_eq!(bend_14bit_to_semitones(MPE_BEND_CENTER, range), Ok(0.0));
        assert_eq!(bend_14bit_to_semitones(MPE_BEND_MIN, range), Ok(-expected));
        assert_eq!(bend_14bit_to_semitones(MPE_BEND_MAX, range), Ok(expected));
        assert_eq!(semitones_to_bend_14bit(0.0, range), MPE_BEND_CENTER);
        assert_eq!(semitones_to_bend_14bit(-expected, range), MPE_BEND_MIN);
        assert_eq!(semitones_to_bend_14bit(expected, range), MPE_BEND_MAX);
        assert_eq!(semitones_to_bend_14bit(expected * 2.0, range), MPE_BEND_MAX);
        assert_eq!(
            semitones_to_bend_14bit(-expected * 2.0, range),
            MPE_BEND_MIN
        );
        idx += 1;
    }

    assert_eq!(
        MpeBendRange::from_semitones(7),
        Err(MpePitchBendQuantizeError::InvalidBendRange { semitones: 7 })
    );
    assert_eq!(
        normalize_mpe_bend_14bit(16384),
        Err(MpePitchBendQuantizeError::InvalidBendValue { raw_value: 16384 })
    );
}

#[test]
fn test_scale_quantize_snap_and_smooth_transition() {
    let config = MpePitchBendQuantizeConfig {
        sample_rate_hz: 48_000.0,
        bend_range: MpeBendRange::Semitones12,
        scale_mask: C_MAJOR_MASK,
        scale_quantize_enabled: true,
        snap_strength: 0.0,
        snap_transition_ms: 10.0,
        glide_lpf_cutoff_hz: 500.0,
        glide_lpf_enabled: false,
        root_pc: 0,
        base_midi_note: 60,
    };

    let mut proc = match MpePitchBendQuantizeProcessor::new(config) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("初始化失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };

    let unquantized = scale_nearest_semitone_offset(60, 0.9, C_MAJOR_MASK, 0);
    assert!((unquantized - 0.0).abs() < 1e-6);

    let step_off = proc.process_semitone_sample(0, 0.9);
    assert_eq!(step_off, Ok(0.9));

    assert_eq!(proc.set_channel_snap_strength(0, 1.0), Ok(()));
    let mut prev = 0.9_f32;
    let mut i = 0usize;
    while i < 64 {
        let out = match proc.process_semitone_sample(0, 0.9) {
            Ok(v) => v,
            Err(err) => {
                let msg = format!("处理失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };
        assert!(out <= prev + 1e-6);
        prev = out;
        i += 1;
    }

    let mut j = 0usize;
    while j < 4_800 {
        prev = match proc.process_semitone_sample(0, 0.9) {
            Ok(v) => v,
            Err(err) => {
                let msg = format!("处理失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };
        j += 1;
    }
    assert!(prev.abs() < 1e-3);
}

#[test]
fn test_glide_jitter_low_pass_filter_reduces_variance() {
    let base = MpePitchBendQuantizeConfig {
        sample_rate_hz: 48_000.0,
        bend_range: MpeBendRange::Semitones24,
        scale_quantize_enabled: false,
        glide_lpf_cutoff_hz: 15.0,
        glide_lpf_enabled: true,
        ..MpePitchBendQuantizeConfig::default()
    };

    let mut filtered = match MpePitchBendQuantizeProcessor::new(base) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("初始化失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };
    let mut bypassed = match MpePitchBendQuantizeProcessor::new(MpePitchBendQuantizeConfig {
        glide_lpf_enabled: false,
        ..base
    }) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("初始化失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };

    let mut input = [0.0_f32; 256];
    let mut idx = 0usize;
    while idx < input.len() {
        let jitter = if idx % 2 == 0 { 0.8_f32 } else { -0.8_f32 };
        input[idx] = 2.0 + jitter;
        idx += 1;
    }

    let mut out_lpf = [0.0_f32; 256];
    let mut out_raw = [0.0_f32; 256];
    assert!(
        filtered
            .process_semitone_block(1, &input, &mut out_lpf)
            .is_ok()
    );
    assert!(
        bypassed
            .process_semitone_block(1, &input, &mut out_raw)
            .is_ok()
    );

    let mut delta_lpf = 0.0_f32;
    let mut delta_raw = 0.0_f32;
    let mut i = 1usize;
    while i < 256 {
        delta_lpf += (out_lpf[i] - out_lpf[i - 1]).abs();
        delta_raw += (out_raw[i] - out_raw[i - 1]).abs();
        i += 1;
    }
    assert!(delta_lpf < delta_raw * 0.1);
}

#[test]
fn test_sanitize_nan_inf_subnormal() {
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::MIN_POSITIVE * 0.25), 0.0);
    assert_eq!(sanitize_f32(-0.0), 0.0);
    assert_eq!(sanitize_f32(-0.0).to_bits(), 0.0_f32.to_bits());

    let mut proc = match MpePitchBendQuantizeProcessor::new(MpePitchBendQuantizeConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("初始化失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };

    let dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MIN_POSITIVE * 0.5,
        -f32::MIN_POSITIVE * 0.5,
        -0.0,
    ];
    let mut out = [99.0_f32; 6];
    let hash = match proc.process_semitone_block(0, &dirty, &mut out) {
        Ok(h) => h,
        Err(err) => {
            let msg = format!("处理失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };

    let mut i = 0usize;
    while i < out.len() {
        assert!(out[i].is_finite());
        assert!(!out[i].is_subnormal());
        assert_eq!(out[i], 0.0);
        assert_eq!(out[i].to_bits(), 0.0_f32.to_bits());
        i += 1;
    }
    assert_eq!(hash, fnv1a_digest_f32(&out));
    assert_ne!(hash, FNV1A_OFFSET_BASIS_64);
}

#[test]
fn test_multisample_rate_deterministic_fnv1a_digest() {
    let sample_rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32];
    let mut raw_input = [MPE_BEND_CENTER; 128];
    let mut i = 0usize;
    while i < raw_input.len() {
        raw_input[i] = MPE_BEND_CENTER.saturating_add((i as u16).saturating_mul(48));
        i += 1;
    }

    let mut digests = [0_u64; 3];
    let mut r = 0usize;
    while r < sample_rates.len() {
        let cfg = MpePitchBendQuantizeConfig {
            sample_rate_hz: sample_rates[r],
            bend_range: MpeBendRange::Semitones48,
            scale_mask: C_MAJOR_MASK,
            scale_quantize_enabled: true,
            snap_strength: 0.75,
            snap_transition_ms: 20.0,
            glide_lpf_cutoff_hz: 30.0,
            glide_lpf_enabled: true,
            root_pc: 0,
            base_midi_note: 60,
        };

        let mut p1 = match MpePitchBendQuantizeProcessor::new(cfg) {
            Ok(p) => p,
            Err(err) => {
                let msg = format!("初始化失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };
        let mut p2 = match MpePitchBendQuantizeProcessor::new(cfg) {
            Ok(p) => p,
            Err(err) => {
                let msg = format!("初始化失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };

        let mut out1 = [0.0_f32; 128];
        let mut out2 = [0.0_f32; 128];
        let h1 = match p1.process_raw_block(3, &raw_input, &mut out1) {
            Ok(h) => h,
            Err(err) => {
                let msg = format!("处理失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };
        let h2 = match p2.process_raw_block(3, &raw_input, &mut out2) {
            Ok(h) => h,
            Err(err) => {
                let msg = format!("处理失败: {err}");
                assert!(msg.is_empty(), "{msg}");
                return;
            }
        };

        assert_eq!(h1, h2);
        assert_eq!(h1, fnv1a_digest_f32(&out1));
        digests[r] = h1;
        r += 1;
    }

    assert_ne!(digests[0], digests[1]);
    assert_ne!(digests[1], digests[2]);
}

#[test]
fn test_error_messages_are_simplified_chinese_and_validation() {
    let invalid_cases = [
        MpePitchBendQuantizeConfig {
            sample_rate_hz: 1_000.0,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            scale_mask: 0x1FFF,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            scale_mask: 0,
            scale_quantize_enabled: true,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            snap_strength: 1.5,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            glide_lpf_cutoff_hz: 5_000.0,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            root_pc: 12,
            ..MpePitchBendQuantizeConfig::default()
        },
        MpePitchBendQuantizeConfig {
            base_midi_note: 128,
            ..MpePitchBendQuantizeConfig::default()
        },
    ];

    let mut i = 0usize;
    while i < invalid_cases.len() {
        let err = match MpePitchBendQuantizeProcessor::new(invalid_cases[i]) {
            Ok(_) => {
                assert!(false, "预期返回校验错误");
                return;
            }
            Err(e) => e,
        };
        let msg = err.to_string();
        assert!(!msg.is_ascii());
        i += 1;
    }

    let mut proc = match MpePitchBendQuantizeProcessor::new(MpePitchBendQuantizeConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            let msg = format!("初始化失败: {err}");
            assert!(msg.is_empty(), "{msg}");
            return;
        }
    };
    let bad_ch = proc.process_raw_sample(MAX_MPE_CHANNELS as u8, MPE_BEND_CENTER);
    assert_eq!(
        bad_ch,
        Err(MpePitchBendQuantizeError::InvalidChannelIndex {
            channel: MAX_MPE_CHANNELS as u8
        })
    );
    let mut short_out = [0.0_f32; 1];
    let bad_len = proc.process_raw_block(0, &[MPE_BEND_CENTER, MPE_BEND_MAX], &mut short_out);
    assert_eq!(
        bad_len,
        Err(MpePitchBendQuantizeError::InvalidBufferLength {
            input_len: 2,
            output_len: 1
        })
    );
}
