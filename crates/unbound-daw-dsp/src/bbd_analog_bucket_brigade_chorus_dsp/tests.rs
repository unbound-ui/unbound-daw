use super::{
    BbdAnalogChorusProcessor, BbdChipModel, BbdChorusConfig, BbdChorusError, BbdChorusMode,
};

const TEST_SR: f32 = 48_000.0;
const TEST_TWO_PI: f32 = 6.283185307179586;

fn make_sine_sample(freq_hz: f32, sample_index: usize, sr: f32) -> f32 {
    let phase = TEST_TWO_PI * freq_hz * (sample_index as f32) / sr;
    let wrapped = wrap_rad(phase);
    let x = if wrapped > 1.5707963 {
        3.1415927 - wrapped
    } else if wrapped < -1.5707963 {
        -3.1415927 - wrapped
    } else {
        wrapped
    };
    let x2 = x * x;
    x - x * x2 / 6.0 + x * x2 * x2 / 120.0 - x * x2 * x2 * x2 / 5040.0
}

fn wrap_rad(x: f32) -> f32 {
    let mut v = x;
    let turns = (v / TEST_TWO_PI) as i32;
    v -= (turns as f32) * TEST_TWO_PI;
    if v > 3.1415927 {
        v -= TEST_TWO_PI;
    } else if v < -3.1415927 {
        v += TEST_TWO_PI;
    }
    v
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn config_validation_rejects_invalid_parameters_with_zh_messages() {
    let base = BbdChorusConfig::default_juno_warm(TEST_SR);

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(BbdChorusError::InvalidSampleRate));

    let mut bad_lfo = base;
    bad_lfo.lfo_rate_hz = 25.0;
    assert_eq!(bad_lfo.validate(), Err(BbdChorusError::InvalidLfoRate));

    let mut bad_depth = base;
    bad_depth.lfo_depth = 1.5;
    assert_eq!(bad_depth.validate(), Err(BbdChorusError::InvalidDepth));

    let mut bad_delay = base;
    bad_delay.base_delay_ms = 2.0;
    bad_delay.modulation_swing_ms = 1.8;
    assert_eq!(bad_delay.validate(), Err(BbdChorusError::InvalidDelayRange));

    let mut bad_fb = base;
    bad_fb.feedback = 0.95;
    assert_eq!(bad_fb.validate(), Err(BbdChorusError::InvalidFeedback));

    let mut bad_fc = base;
    bad_fc.anti_alias_cutoff_hz = 23_500.0;
    assert_eq!(bad_fc.validate(), Err(BbdChorusError::InvalidFilterCutoff));

    let mut bad_q = base;
    bad_q.clock_notch_q = 0.5;
    assert_eq!(bad_q.validate(), Err(BbdChorusError::InvalidNotchQ));

    let mut bad_bleed = base;
    bad_bleed.clock_bleed_level = 0.2;
    assert_eq!(bad_bleed.validate(), Err(BbdChorusError::InvalidClockBleed));

    let mut bad_mix = base;
    bad_mix.dry_wet_mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(BbdChorusError::InvalidMixOrWidth));

    let mut bad_trim = base;
    bad_trim.output_trim_db = 18.0;
    assert_eq!(bad_trim.validate(), Err(BbdChorusError::InvalidOutputTrim));
}

#[test]
fn default_presets_and_all_chip_models_produce_finite_stereo_output() {
    let presets = [
        BbdChorusConfig::default_juno_warm(TEST_SR),
        BbdChorusConfig::dimension_studio(TEST_SR),
        BbdChorusConfig::vintage_vibrato(TEST_SR),
    ];
    let chips = [
        BbdChipModel::Mn3007,
        BbdChipModel::Mn3005,
        BbdChipModel::Mn3207,
        BbdChipModel::Sad1024,
    ];

    for preset in presets {
        for chip in chips {
            let mut cfg = preset;
            cfg.chip_model = chip;
            let built = BbdAnalogChorusProcessor::new(cfg);
            assert!(built.is_ok());
            if let Ok(mut proc_unit) = built {
                let mut energy = 0.0_f64;
                for i in 0..512 {
                    let s = 0.4 * make_sine_sample(440.0, i, TEST_SR);
                    let (l, r) = proc_unit.process_frame(s, s);
                    assert!(l.is_finite());
                    assert!(r.is_finite());
                    energy += (l as f64) * (l as f64) + (r as f64) * (r as f64);
                }
                assert!(energy > 1.0);
                let telem = proc_unit.telemetry();
                assert_eq!(telem.processed_frames, 512);
                assert!(telem.current_left_clock_hz > 1_000.0);
                assert!(telem.current_right_clock_hz > 1_000.0);
            }
        }
    }
}

#[test]
fn bypass_mode_passes_dry_signal_without_modification() {
    let cfg = BbdChorusConfig::default_juno_warm(TEST_SR);
    let built = BbdAnalogChorusProcessor::new(cfg);
    assert!(built.is_ok());
    if let Ok(mut proc_unit) = built {
        proc_unit.set_bypass(true);
        assert!(proc_unit.is_bypassed());
        for i in 0..128 {
            let in_l = 0.5 * make_sine_sample(330.0, i, TEST_SR);
            let in_r = -0.3 * make_sine_sample(550.0, i, TEST_SR);
            let (out_l, out_r) = proc_unit.process_frame(in_l, in_r);
            assert_eq!(out_l, in_l);
            assert_eq!(out_r, in_r);
        }
        let diag = proc_unit.diagnostic();
        assert!(diag.bypassed);
        assert!(has_cjk(diag.summary_zh));
        assert!(!proc_unit.telemetry().clock_suppression_active);
    }
}

#[test]
fn stereo_phase_offset_creates_measurable_interchannel_decorrelation() {
    let mut cfg = BbdChorusConfig::default_juno_warm(TEST_SR);
    cfg.stereo_phase_deg = 180.0;
    cfg.lfo_rate_hz = 1.5;
    cfg.lfo_depth = 0.9;
    cfg.dry_wet_mix = 0.8;

    let built = BbdAnalogChorusProcessor::new(cfg);
    assert!(built.is_ok());
    if let Ok(mut proc_unit) = built {
        let mut diff_energy = 0.0_f64;
        for i in 0..2048 {
            let mono = 0.5 * make_sine_sample(440.0, i, TEST_SR);
            let (l, r) = proc_unit.process_frame(mono, mono);
            let d = (l - r) as f64;
            if i > 600 {
                diff_energy += d * d;
            }
        }
        assert!(diff_energy > 5.0);
    }
}

#[test]
fn clock_notch_filter_suppresses_clock_bleed_noise_energy() {
    let mut cfg_off = BbdChorusConfig::default_juno_warm(TEST_SR);
    cfg_off.chip_model = BbdChipModel::Sad1024;
    cfg_off.base_delay_ms = 22.0;
    cfg_off.modulation_swing_ms = 0.0;
    cfg_off.lfo_depth = 0.0;
    cfg_off.compander_amount = 0.0;
    cfg_off.clock_bleed_level = 0.04;
    cfg_off.dry_wet_mix = 1.0;
    cfg_off.anti_alias_cutoff_hz = 15_000.0;
    cfg_off.reconstruction_cutoff_hz = 15_000.0;
    cfg_off.clock_notch_enable = false;

    let mut cfg_on = cfg_off;
    cfg_on.clock_notch_enable = true;
    cfg_on.clock_notch_q = 4.0;

    let built_off = BbdAnalogChorusProcessor::new(cfg_off);
    let built_on = BbdAnalogChorusProcessor::new(cfg_on);
    assert!(built_off.is_ok());
    assert!(built_on.is_ok());

    if let (Ok(mut proc_off), Ok(mut proc_on)) = (built_off, built_on) {
        let mut energy_off = 0.0_f64;
        let mut energy_on = 0.0_f64;
        for i in 0..2400 {
            let (l0, r0) = proc_off.process_frame(0.0, 0.0);
            let (l1, r1) = proc_on.process_frame(0.0, 0.0);
            if i >= 400 {
                energy_off += (l0 as f64) * (l0 as f64) + (r0 as f64) * (r0 as f64);
                energy_on += (l1 as f64) * (l1 as f64) + (r1 as f64) * (r1 as f64);
            }
        }
        assert!(energy_off > 0.01);
        assert!(energy_on < energy_off * 0.25);
    }
}

#[test]
fn compander_suppresses_idle_noise_floor_relative_to_uncompanded() {
    let mut cfg_no_comp = BbdChorusConfig::default_juno_warm(TEST_SR);
    cfg_no_comp.compander_amount = 0.0;
    cfg_no_comp.clock_bleed_level = 0.02;
    cfg_no_comp.clock_notch_enable = false;
    cfg_no_comp.dry_wet_mix = 1.0;

    let mut cfg_with_comp = cfg_no_comp;
    cfg_with_comp.compander_amount = 1.0;

    let built_a = BbdAnalogChorusProcessor::new(cfg_no_comp);
    let built_b = BbdAnalogChorusProcessor::new(cfg_with_comp);
    assert!(built_a.is_ok());
    assert!(built_b.is_ok());

    if let (Ok(mut proc_a), Ok(mut proc_b)) = (built_a, built_b) {
        let mut noise_a = 0.0_f64;
        let mut noise_b = 0.0_f64;
        for i in 0..2000 {
            let (la, ra) = proc_a.process_frame(0.0, 0.0);
            let (lb, rb) = proc_b.process_frame(0.0, 0.0);
            if i >= 500 {
                noise_a += (la as f64) * (la as f64) + (ra as f64) * (ra as f64);
                noise_b += (lb as f64) * (lb as f64) + (rb as f64) * (rb as f64);
            }
        }
        assert!(noise_b < noise_a * 0.35);
    }
}

#[test]
fn longer_bbd_delay_exhibits_stronger_high_frequency_cti_rolloff() {
    let mut cfg_fast = BbdChorusConfig::default_juno_warm(TEST_SR);
    cfg_fast.chip_model = BbdChipModel::Mn3005;
    cfg_fast.base_delay_ms = 2.0;
    cfg_fast.modulation_swing_ms = 0.0;
    cfg_fast.lfo_depth = 0.0;
    cfg_fast.feedback = 0.0;
    cfg_fast.compander_amount = 0.0;
    cfg_fast.clock_bleed_level = 0.0;
    cfg_fast.clock_notch_enable = false;
    cfg_fast.dry_wet_mix = 1.0;
    cfg_fast.anti_alias_cutoff_hz = 16_000.0;
    cfg_fast.reconstruction_cutoff_hz = 16_000.0;

    let mut cfg_slow = cfg_fast;
    cfg_slow.base_delay_ms = 20.0;

    let built_fast = BbdAnalogChorusProcessor::new(cfg_fast);
    let built_slow = BbdAnalogChorusProcessor::new(cfg_slow);
    assert!(built_fast.is_ok());
    assert!(built_slow.is_ok());

    if let (Ok(mut proc_fast), Ok(mut proc_slow)) = (built_fast, built_slow) {
        let mut hf_fast = 0.0_f64;
        let mut hf_slow = 0.0_f64;
        for i in 0..3000 {
            let s = 0.3 * make_sine_sample(5_000.0, i, TEST_SR);
            let (lf, rf) = proc_fast.process_frame(s, s);
            let (ls, rs) = proc_slow.process_frame(s, s);
            if i >= 1500 {
                hf_fast += (lf as f64) * (lf as f64) + (rf as f64) * (rf as f64);
                hf_slow += (ls as f64) * (ls as f64) + (rs as f64) * (rs as f64);
            }
        }
        assert!(hf_fast > 0.5);
        assert!(hf_slow < hf_fast);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_internal_state() {
    let cfg = BbdChorusConfig::default_juno_warm(TEST_SR);
    let built = BbdAnalogChorusProcessor::new(cfg);
    assert!(built.is_ok());
    if let Ok(mut proc_unit) = built {
        let (l0, r0) = proc_unit.process_frame(f32::NAN, f32::INFINITY);
        let (l1, r1) = proc_unit.process_frame(f32::NEG_INFINITY, f32::NAN);
        assert!(l0.is_finite());
        assert!(r0.is_finite());
        assert!(l1.is_finite());
        assert!(r1.is_finite());

        for i in 0..512 {
            let s = 0.4 * make_sine_sample(440.0, i, TEST_SR);
            let (l, r) = proc_unit.process_frame(s, s);
            assert!(l.is_finite());
            assert!(r.is_finite());
        }
    }
}

#[test]
fn process_block_matches_frame_processing_and_checks_buffer_length() {
    let cfg = BbdChorusConfig::dimension_studio(TEST_SR);
    let built_a = BbdAnalogChorusProcessor::new(cfg);
    let built_b = BbdAnalogChorusProcessor::new(cfg);
    assert!(built_a.is_ok());
    assert!(built_b.is_ok());

    if let (Ok(mut proc_frame), Ok(mut proc_block)) = (built_a, built_b) {
        let mut left_block = [0.0_f32; 256];
        let mut right_block = [0.0_f32; 256];
        let mut left_expected = [0.0_f32; 256];
        let mut right_expected = [0.0_f32; 256];

        for i in 0..256 {
            let l = 0.4 * make_sine_sample(220.0, i, TEST_SR);
            let r = 0.4 * make_sine_sample(330.0, i, TEST_SR);
            left_block[i] = l;
            right_block[i] = r;
            let (el, er) = proc_frame.process_frame(l, r);
            left_expected[i] = el;
            right_expected[i] = er;
        }

        let block_res = proc_block.process_block(&mut left_block, &mut right_block);
        assert_eq!(block_res, Ok(()));
        for i in 0..256 {
            assert_eq!(left_block[i].to_bits(), left_expected[i].to_bits());
            assert_eq!(right_block[i].to_bits(), right_expected[i].to_bits());
        }

        let mut short_right = [0.0_f32; 128];
        let mismatch = proc_block.process_block(&mut left_block, &mut short_right);
        assert_eq!(mismatch, Err(BbdChorusError::BufferLengthMismatch));
    }
}

#[test]
fn reset_restores_strictly_deterministic_output_trajectory() {
    let cfg = BbdChorusConfig::default_juno_warm(TEST_SR);
    let built = BbdAnalogChorusProcessor::new(cfg);
    assert!(built.is_ok());
    if let Ok(mut proc_unit) = built {
        let mut pass1_l = [0.0_f32; 320];
        let mut pass1_r = [0.0_f32; 320];
        for i in 0..320 {
            let s = 0.45 * make_sine_sample(440.0, i, TEST_SR);
            let (l, r) = proc_unit.process_frame(s, -s);
            pass1_l[i] = l;
            pass1_r[i] = r;
        }

        proc_unit.reset();
        assert_eq!(proc_unit.telemetry().processed_frames, 0);

        for i in 0..320 {
            let s = 0.45 * make_sine_sample(440.0, i, TEST_SR);
            let (l, r) = proc_unit.process_frame(s, -s);
            assert_eq!(l.to_bits(), pass1_l[i].to_bits());
            assert_eq!(r.to_bits(), pass1_r[i].to_bits());
        }
    }
}

#[test]
fn set_config_updates_mode_and_vibrato_is_pure_wet() {
    let cfg = BbdChorusConfig::default_juno_warm(TEST_SR);
    let built = BbdAnalogChorusProcessor::new(cfg);
    assert!(built.is_ok());
    if let Ok(mut proc_unit) = built {
        let vib = BbdChorusConfig::vintage_vibrato(TEST_SR);
        assert_eq!(proc_unit.set_config(vib), Ok(()));
        assert_eq!(proc_unit.config().mode, BbdChorusMode::VibratoWet);

        let (l0, r0) = proc_unit.process_frame(1.0, 1.0);
        assert!(l0.abs() < 0.15);
        assert!(r0.abs() < 0.15);

        let mut detune = BbdChorusConfig::default_juno_warm(TEST_SR);
        detune.mode = BbdChorusMode::DualDetune;
        assert_eq!(proc_unit.set_config(detune), Ok(()));
        for i in 0..256 {
            let s = 0.3 * make_sine_sample(300.0, i, TEST_SR);
            let (l, r) = proc_unit.process_frame(s, s);
            assert!(l.is_finite());
            assert!(r.is_finite());
        }
    }
}

#[test]
fn all_enum_labels_and_error_messages_are_simplified_chinese() {
    let chips = [
        BbdChipModel::Mn3007,
        BbdChipModel::Mn3005,
        BbdChipModel::Mn3207,
        BbdChipModel::Sad1024,
    ];
    for chip in chips {
        assert!(has_cjk(chip.label_zh()));
    }

    let modes = [
        BbdChorusMode::ClassicStereo,
        BbdChorusMode::DimensionWide,
        BbdChorusMode::DualDetune,
        BbdChorusMode::VibratoWet,
    ];
    for mode in modes {
        assert!(has_cjk(mode.label_zh()));
    }

    let errors = [
        BbdChorusError::InvalidSampleRate,
        BbdChorusError::InvalidLfoRate,
        BbdChorusError::InvalidDepth,
        BbdChorusError::InvalidDelayRange,
        BbdChorusError::InvalidFeedback,
        BbdChorusError::InvalidFilterCutoff,
        BbdChorusError::InvalidNotchQ,
        BbdChorusError::InvalidClockBleed,
        BbdChorusError::InvalidMixOrWidth,
        BbdChorusError::InvalidOutputTrim,
        BbdChorusError::BufferLengthMismatch,
    ];
    for err in errors {
        assert!(has_cjk(err.message_zh()));
    }
}
