use super::*;

fn abs_diff(a: f64, b: f64) -> f64 {
    if a > b { a - b } else { b - a }
}

fn pseudo_sine(phase_turns: f64) -> f64 {
    let wrapped = phase_turns - (phase_turns as i64) as f64;
    let x = if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    };
    let t = (x - 0.5) * 2.0;
    let raw = 4.0 * t * (1.0 - abs_f64(t));
    raw * (0.775 + 0.225 * abs_f64(raw))
}

#[test]
fn config_validation_rejects_out_of_range_values_with_chinese_messages() {
    let mut cfg = SummingConfig::default();

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidSampleRate));
    assert!(!SummingError::InvalidSampleRate.message().is_ascii());

    cfg = SummingConfig::default();
    cfg.drive_db = 40.0;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidDriveDb));

    cfg = SummingConfig::default();
    cfg.output_trim_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidOutputTrimDb));

    cfg = SummingConfig::default();
    cfg.crosstalk_db = -2.0;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidCrosstalkDb));

    cfg = SummingConfig::default();
    cfg.crosstalk_hpf_hz = 20.0;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidCrosstalkHpfHz));

    cfg = SummingConfig::default();
    cfg.even_amount = 1.5;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidEvenAmount));

    cfg = SummingConfig::default();
    cfg.odd_amount = -0.1;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidOddAmount));

    cfg = SummingConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(SummingError::InvalidMix));
}

#[test]
fn silence_and_non_finite_inputs_stay_clean() {
    let bus_result = AnalogConsoleSummingBus::new(SummingConfig::default());
    assert!(bus_result.is_ok());
    let Ok(mut bus) = bus_result else {
        return;
    };

    let zero = bus.process_frame(StereoFrame::zero());
    assert_eq!(zero, StereoFrame::zero());

    let bad = bus.process_frame(StereoFrame::new(f64::NAN, f64::INFINITY));
    assert!(bad.left.is_finite());
    assert!(bad.right.is_finite());
    assert_eq!(bus.total_frames_processed(), 2);

    let after = bus.process_frame(StereoFrame::new(0.25, -0.25));
    assert!(after.left.is_finite());
    assert!(after.right.is_finite());
}

#[test]
fn linear_unity_pass_when_harmonics_and_crosstalk_disabled() {
    let cfg = SummingConfig {
        sample_rate_hz: 48_000.0,
        topology: ConsoleTopology::SolidStateBus,
        drive_db: 0.0,
        output_trim_db: 0.0,
        crosstalk_db: -120.0,
        crosstalk_hpf_hz: 1_500.0,
        even_amount: 0.0,
        odd_amount: 0.0,
        mix: 1.0,
        dc_block_enabled: false,
    };
    let bus_result = AnalogConsoleSummingBus::new(cfg);
    assert!(bus_result.is_ok());
    let Ok(mut bus) = bus_result else {
        return;
    };

    let channels = [
        StereoFrame::new(0.10, -0.05),
        StereoFrame::new(0.20, 0.15),
        StereoFrame::new(-0.05, 0.10),
    ];
    let summed_result = bus.sum_stereo_channels(&channels);
    assert!(summed_result.is_ok());
    let Ok(summed) = summed_result else {
        return;
    };
    assert!(abs_diff(summed.left, 0.25) < 1.0e-5);
    assert!(abs_diff(summed.right, 0.20) < 1.0e-5);
}

#[test]
fn multi_channel_errors_are_enforced() {
    let bus_result = AnalogConsoleSummingBus::new(SummingConfig::default());
    assert!(bus_result.is_ok());
    let Ok(mut bus) = bus_result else {
        return;
    };
    assert_eq!(
        bus.sum_stereo_channels(&[]),
        Err(SummingError::EmptyBusInput)
    );

    let too_many = [StereoFrame::new(0.01, 0.01); 33];
    assert_eq!(
        bus.sum_stereo_channels(&too_many),
        Err(SummingError::TooManyChannels)
    );

    let input = [0.1, -0.1, 0.2];
    let mut output = [0.0; 3];
    assert_eq!(
        bus.process_interleaved(&input, &mut output),
        Err(SummingError::BufferLengthMismatch)
    );
}

#[test]
fn even_harmonic_creates_asymmetry_and_dc_block_removes_offset() {
    let mut cfg = SummingConfig::discrete_class_a(48_000.0);
    cfg.crosstalk_db = -120.0;
    cfg.even_amount = 0.8;
    cfg.odd_amount = 0.0;
    cfg.dc_block_enabled = false;
    let bus_no_dc_result = AnalogConsoleSummingBus::new(cfg);
    assert!(bus_no_dc_result.is_ok());
    let Ok(mut bus_no_dc) = bus_no_dc_result else {
        return;
    };

    let pos = bus_no_dc.process_frame(StereoFrame::new(0.5, 0.0));
    let neg = bus_no_dc.process_frame(StereoFrame::new(-0.5, 0.0));
    assert!(pos.left > abs_f64(neg.left));

    cfg.dc_block_enabled = true;
    let bus_dc_result = AnalogConsoleSummingBus::new(cfg);
    assert!(bus_dc_result.is_ok());
    let Ok(mut bus_dc) = bus_dc_result else {
        return;
    };
    let mut mean = 0.0;
    let count = 4_000_usize;
    let mut i = 0_usize;
    while i < count {
        let s = 0.5 * pseudo_sine((i as f64) * 100.0 / 48_000.0);
        let out = bus_dc.process_frame(StereoFrame::new(s, 0.0));
        if i >= 2_000 {
            mean += out.left;
        }
        i += 1;
    }
    mean /= 2_000.0;
    assert!(abs_f64(mean) < 0.02);
}

#[test]
fn odd_harmonic_soft_compresses_high_level_peaks() {
    let mut cfg = SummingConfig::solid_state_bus(48_000.0);
    cfg.crosstalk_db = -120.0;
    cfg.even_amount = 0.0;
    cfg.odd_amount = 0.9;
    cfg.dc_block_enabled = false;
    let bus_result = AnalogConsoleSummingBus::new(cfg);
    assert!(bus_result.is_ok());
    let Ok(mut bus) = bus_result else {
        return;
    };

    let low = bus.process_frame(StereoFrame::new(0.1, 0.0)).left;
    let high = bus.process_frame(StereoFrame::new(1.0, 0.0)).left;
    assert!(high < low * 10.0);
    assert!(high > low * 5.0);
}

#[test]
fn crosstalk_leaks_left_into_right_and_prefers_high_frequencies() {
    let mut cfg = SummingConfig::transformer_balanced(48_000.0);
    cfg.drive_db = 0.0;
    cfg.output_trim_db = 0.0;
    cfg.crosstalk_db = -30.0;
    cfg.crosstalk_hpf_hz = 2_000.0;
    cfg.even_amount = 0.0;
    cfg.odd_amount = 0.0;
    cfg.dc_block_enabled = false;

    let low_result = AnalogConsoleSummingBus::new(cfg);
    let high_result = AnalogConsoleSummingBus::new(cfg);
    assert!(low_result.is_ok());
    assert!(high_result.is_ok());
    let (Ok(mut low_bus), Ok(mut high_bus)) = (low_result, high_result) else {
        return;
    };

    let mut low_leak_energy = 0.0;
    let mut high_leak_energy = 0.0;
    let mut i = 0_usize;
    while i < 512 {
        let low_s = 0.5 * pseudo_sine((i as f64) * 100.0 / 48_000.0);
        let high_s = 0.5 * pseudo_sine((i as f64) * 6_000.0 / 48_000.0);
        let low_out = low_bus.process_frame(StereoFrame::new(low_s, 0.0));
        let high_out = high_bus.process_frame(StereoFrame::new(high_s, 0.0));
        low_leak_energy += low_out.right * low_out.right;
        high_leak_energy += high_out.right * high_out.right;
        i += 1;
    }
    assert!(low_leak_energy > 0.0);
    assert!(high_leak_energy > low_leak_energy * 2.0);
}

#[test]
fn topologies_produce_distinct_coloration() {
    let mut cfg_a = SummingConfig::discrete_class_a(48_000.0);
    cfg_a.drive_db = 6.0;
    cfg_a.output_trim_db = 0.0;
    cfg_a.crosstalk_db = -120.0;
    cfg_a.dc_block_enabled = false;

    let mut cfg_b = cfg_a;
    cfg_b.topology = ConsoleTopology::TransformerBalanced;

    let mut cfg_c = cfg_a;
    cfg_c.topology = ConsoleTopology::SolidStateBus;

    let res_a = AnalogConsoleSummingBus::new(cfg_a);
    let res_b = AnalogConsoleSummingBus::new(cfg_b);
    let res_c = AnalogConsoleSummingBus::new(cfg_c);
    assert!(res_a.is_ok());
    assert!(res_b.is_ok());
    assert!(res_c.is_ok());
    let (Ok(mut bus_a), Ok(mut bus_b), Ok(mut bus_c)) = (res_a, res_b, res_c) else {
        return;
    };

    let sample = StereoFrame::new(0.45, -0.35);
    let out_a = bus_a.process_frame(sample);
    let out_b = bus_b.process_frame(sample);
    let out_c = bus_c.process_frame(sample);

    assert!(abs_diff(out_a.left, out_b.left) > 1.0e-4);
    assert!(abs_diff(out_a.left, out_c.left) > 1.0e-4);
    assert!(abs_diff(out_b.left, out_c.left) > 1.0e-4);
}

#[test]
fn reset_restores_bit_exact_determinism_and_mix_zero_bypasses() {
    let mut cfg = SummingConfig::discrete_class_a(48_000.0);
    let bus_result = AnalogConsoleSummingBus::new(cfg);
    assert!(bus_result.is_ok());
    let Ok(mut bus) = bus_result else {
        return;
    };

    let seq = [
        StereoFrame::new(0.4, -0.2),
        StereoFrame::new(-0.3, 0.5),
        StereoFrame::new(0.1, 0.1),
    ];
    let first = [
        bus.process_frame(seq[0]),
        bus.process_frame(seq[1]),
        bus.process_frame(seq[2]),
    ];
    bus.reset();
    assert_eq!(bus.total_frames_processed(), 0);
    let second = [
        bus.process_frame(seq[0]),
        bus.process_frame(seq[1]),
        bus.process_frame(seq[2]),
    ];
    assert_eq!(first, second);

    cfg.mix = 0.0;
    cfg.output_trim_db = 0.0;
    assert_eq!(bus.set_config(cfg), Ok(()));
    let dry = bus.process_frame(StereoFrame::new(0.25, -0.5));
    assert!(abs_diff(dry.left, 0.25) < 1.0e-5);
    assert!(abs_diff(dry.right, -0.5) < 1.0e-5);
}

#[test]
fn interleaved_split_and_sum_split_buses_match_frame_processing() {
    let cfg = SummingConfig::transformer_balanced(48_000.0);
    let res_i = AnalogConsoleSummingBus::new(cfg);
    let res_s = AnalogConsoleSummingBus::new(cfg);
    let res_sum = AnalogConsoleSummingBus::new(cfg);
    assert!(res_i.is_ok());
    assert!(res_s.is_ok());
    assert!(res_sum.is_ok());
    let (Ok(mut bus_interleaved), Ok(mut bus_split), Ok(mut bus_sum)) = (res_i, res_s, res_sum)
    else {
        return;
    };

    let ch1_l = [0.1, 0.2, -0.1, 0.05];
    let ch1_r = [-0.05, 0.1, 0.15, -0.1];
    let ch2_l = [0.05, -0.1, 0.2, 0.15];
    let ch2_r = [0.15, 0.0, -0.05, 0.2];

    let mut interleaved_in = [0.0; 8];
    let mut split_l = [0.0; 4];
    let mut split_r = [0.0; 4];
    let mut i = 0_usize;
    while i < 4 {
        split_l[i] = ch1_l[i] + ch2_l[i];
        split_r[i] = ch1_r[i] + ch2_r[i];
        interleaved_in[i * 2] = split_l[i];
        interleaved_in[i * 2 + 1] = split_r[i];
        i += 1;
    }

    let mut interleaved_out = [0.0; 8];
    let mut sum_l = [0.0; 4];
    let mut sum_r = [0.0; 4];

    assert_eq!(
        bus_interleaved.process_interleaved(&interleaved_in, &mut interleaved_out),
        Ok(4)
    );
    assert_eq!(bus_split.process_split(&mut split_l, &mut split_r), Ok(4));
    assert_eq!(
        bus_sum.sum_split_buses(&[&ch1_l, &ch2_l], &[&ch1_r, &ch2_r], &mut sum_l, &mut sum_r),
        Ok(4)
    );

    let mut idx = 0_usize;
    while idx < 4 {
        assert_eq!(interleaved_out[idx * 2], split_l[idx]);
        assert_eq!(interleaved_out[idx * 2 + 1], split_r[idx]);
        assert_eq!(split_l[idx], sum_l[idx]);
        assert_eq!(split_r[idx], sum_r[idx]);
        idx += 1;
    }
}
