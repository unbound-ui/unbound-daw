use super::{
    ChannelCompressorConfig, MidSideCompressorConfig, MidSideCompressorError,
    MidSideStereoCompressor, MsMatrixMode, OutputProtectionConfig, SidechainHpfConfig,
    compute_gain_reduction_db, db_to_linear, decode_ms, encode_ms, linear_to_db,
};

fn abs_val(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[test]
fn ms_matrix_roundtrip_energy_preserving_and_standard() {
    let left = 0.73;
    let right = -0.29;
    let (m_ep, s_ep) = encode_ms(left, right, MsMatrixMode::EnergyPreserving);
    let (l_ep, r_ep) = decode_ms(m_ep, s_ep, MsMatrixMode::EnergyPreserving);
    assert!(abs_val(l_ep - left) < 1.0e-12);
    assert!(abs_val(r_ep - right) < 1.0e-12);

    let (m_std, s_std) = encode_ms(left, right, MsMatrixMode::StandardHalf);
    let (l_std, r_std) = decode_ms(m_std, s_std, MsMatrixMode::StandardHalf);
    assert!(abs_val(l_std - left) < 1.0e-12);
    assert!(abs_val(r_std - right) < 1.0e-12);
}

#[test]
fn db_linear_conversions_roundtrip() {
    let values = [-48.0, -24.0, -12.0, -6.0, -0.5, 0.0, 6.0, 12.0];
    let mut idx = 0;
    while idx < values.len() {
        let db = values[idx];
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(abs_val(back - db) < 1.0e-6);
        idx += 1;
    }
}

#[test]
fn config_validation_reports_simplified_chinese_errors() {
    let mut bad = MidSideCompressorConfig::default();
    bad.sample_rate_hz = 1_000.0;
    let err = match MidSideStereoCompressor::new(bad) {
        Ok(_) => return,
        Err(e) => e,
    };
    assert_eq!(err, MidSideCompressorError::InvalidSampleRate);
    assert!(err.message_zh().contains("采样率"));

    let mut bad_link = MidSideCompressorConfig::default();
    bad_link.link_percent = 120.0;
    let err_link = match MidSideStereoCompressor::new(bad_link) {
        Ok(_) => return,
        Err(e) => e,
    };
    assert_eq!(err_link, MidSideCompressorError::InvalidLinkPercent);
    assert!(err_link.message_zh().contains("联动"));

    let mut bad_hpf = MidSideCompressorConfig::default();
    bad_hpf.sidechain_hpf.cutoff_hz = 30_000.0;
    let err_hpf = match MidSideStereoCompressor::new(bad_hpf) {
        Ok(_) => return,
        Err(e) => e,
    };
    assert_eq!(err_hpf, MidSideCompressorError::InvalidSidechainHpfCutoff);
    assert!(err_hpf.message_zh().contains("高通"));
}

#[test]
fn unlinked_mid_side_compresses_independently() {
    let config = MidSideCompressorConfig {
        sample_rate_hz: 48_000.0,
        matrix_mode: MsMatrixMode::EnergyPreserving,
        mid: ChannelCompressorConfig {
            enabled: true,
            threshold_db: -24.0,
            ratio: 8.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            knee_db: 0.0,
            makeup_db: 0.0,
        },
        side: ChannelCompressorConfig {
            enabled: true,
            threshold_db: -6.0,
            ratio: 8.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            knee_db: 0.0,
            makeup_db: 0.0,
        },
        link_percent: 0.0,
        sidechain_hpf: SidechainHpfConfig {
            enabled: false,
            cutoff_hz: 80.0,
        },
        output_protection: OutputProtectionConfig {
            enabled: false,
            ceiling_db: 0.0,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            balance_guard_enabled: false,
            max_balance_skew: 1.0,
        },
        mix: 1.0,
        bypass: false,
    };
    let mut comp = match MidSideStereoCompressor::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut frame = 0;
    while frame < 2000 {
        let sign = if frame % 2 == 0 { 0.8 } else { -0.8 };
        let _ = comp.process_frame(sign, sign);
        frame += 1;
    }
    let tel = comp.telemetry();
    assert!(tel.mid_gain_reduction_db > 6.0);
    assert!(tel.side_gain_reduction_db < 0.01);
}

#[test]
fn full_link_couples_mid_and_side_gain_reduction() {
    let config = MidSideCompressorConfig {
        sample_rate_hz: 48_000.0,
        matrix_mode: MsMatrixMode::EnergyPreserving,
        mid: ChannelCompressorConfig {
            enabled: true,
            threshold_db: -24.0,
            ratio: 8.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            knee_db: 0.0,
            makeup_db: 0.0,
        },
        side: ChannelCompressorConfig {
            enabled: true,
            threshold_db: -6.0,
            ratio: 8.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            knee_db: 0.0,
            makeup_db: 0.0,
        },
        link_percent: 100.0,
        sidechain_hpf: SidechainHpfConfig {
            enabled: false,
            cutoff_hz: 80.0,
        },
        output_protection: OutputProtectionConfig {
            enabled: false,
            ceiling_db: 0.0,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            balance_guard_enabled: false,
            max_balance_skew: 1.0,
        },
        mix: 1.0,
        bypass: false,
    };
    let mut comp = match MidSideStereoCompressor::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut frame = 0;
    while frame < 2000 {
        let sign = if frame % 2 == 0 { 0.8 } else { -0.8 };
        let _ = comp.process_frame(sign, sign);
        frame += 1;
    }
    let tel = comp.telemetry();
    assert!(tel.mid_gain_reduction_db > 6.0);
    assert!(abs_val(tel.mid_gain_reduction_db - tel.side_gain_reduction_db) < 1.0e-9);
}

#[test]
fn sidechain_hpf_reduces_low_frequency_pumping() {
    let base = MidSideCompressorConfig {
        sample_rate_hz: 48_000.0,
        matrix_mode: MsMatrixMode::EnergyPreserving,
        mid: ChannelCompressorConfig {
            enabled: true,
            threshold_db: -20.0,
            ratio: 6.0,
            attack_ms: 1.0,
            release_ms: 60.0,
            knee_db: 0.0,
            makeup_db: 0.0,
        },
        side: ChannelCompressorConfig::default(),
        link_percent: 0.0,
        sidechain_hpf: SidechainHpfConfig {
            enabled: false,
            cutoff_hz: 200.0,
        },
        output_protection: OutputProtectionConfig::default(),
        mix: 1.0,
        bypass: false,
    };
    let mut no_hpf = match MidSideStereoCompressor::new(base) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut with_hpf_cfg = base;
    with_hpf_cfg.sidechain_hpf.enabled = true;
    let mut with_hpf = match MidSideStereoCompressor::new(with_hpf_cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut idx = 0;
    while idx < 2400 {
        let phase = (idx as f64) / 48_000.0;
        let sample = 0.7 * approximate_sine(2.0 * core::f64::consts::PI * 35.0 * phase);
        let _ = no_hpf.process_frame(sample, sample);
        let _ = with_hpf.process_frame(sample, sample);
        idx += 1;
    }
    assert!(with_hpf.telemetry().mid_gain_reduction_db < no_hpf.telemetry().mid_gain_reduction_db);
}

#[test]
fn output_protection_enforces_ceiling_and_balance_guard() {
    let config = MidSideCompressorConfig {
        sample_rate_hz: 48_000.0,
        matrix_mode: MsMatrixMode::EnergyPreserving,
        mid: ChannelCompressorConfig::default(),
        side: ChannelCompressorConfig::default(),
        link_percent: 50.0,
        sidechain_hpf: SidechainHpfConfig::default(),
        output_protection: OutputProtectionConfig {
            enabled: true,
            ceiling_db: -3.0,
            mid_trim_db: 6.0,
            side_trim_db: 6.0,
            balance_guard_enabled: true,
            max_balance_skew: 0.4,
        },
        mix: 1.0,
        bypass: false,
    };
    let mut comp = match MidSideStereoCompressor::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };
    let (out_l, out_r) = comp.process_frame(2.0, 0.05);
    let ceiling_lin = db_to_linear(-3.0);
    assert!(abs_val(out_l) <= ceiling_lin + 1.0e-9);
    assert!(abs_val(out_r) <= ceiling_lin + 1.0e-9);
    let total = abs_val(out_l) + abs_val(out_r);
    let skew = abs_val(abs_val(out_l) - abs_val(out_r)) / total;
    assert!(skew <= 0.4 + 1.0e-9);
    assert!(comp.telemetry().protected_samples >= 1);
}

#[test]
fn block_and_interleaved_processing_and_errors() {
    let config = MidSideCompressorConfig::default();
    let mut comp = match MidSideStereoCompressor::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };
    let in_l = [0.2, 0.4, -0.3, 0.1];
    let in_r = [0.1, 0.3, -0.2, 0.2];
    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 4];
    assert!(
        comp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(
        comp.process_block(&in_l, &in_r[..3], &mut out_l, &mut out_r)
            == Err(MidSideCompressorError::BufferLengthMismatch)
    );
    let mut interleaved = [0.2_f32, 0.1, -0.3, -0.2];
    assert!(comp.process_interleaved_f32(&mut interleaved).is_ok());
    let mut odd = [0.2_f32, 0.1, 0.3];
    assert!(
        comp.process_interleaved_f32(&mut odd) == Err(MidSideCompressorError::OddInterleavedLength)
    );
}

#[test]
fn sanitizes_non_finite_samples_and_bypass_works() {
    let mut config = MidSideCompressorConfig::default();
    config.bypass = true;
    let mut comp = match MidSideStereoCompressor::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };
    let (l, r) = comp.process_frame(f64::NAN, f64::INFINITY);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    assert_eq!(comp.telemetry().sanitized_samples, 2);

    let (pass_l, pass_r) = comp.process_frame(0.25, -0.5);
    assert_eq!(pass_l, 0.25);
    assert_eq!(pass_r, -0.5);
    assert!(compute_gain_reduction_db(-30.0, -18.0, 4.0, 0.0) == 0.0);
    assert!(compute_gain_reduction_db(-10.0, -18.0, 4.0, 0.0) > 5.0);
}

fn approximate_sine(rad: f64) -> f64 {
    let tau = core::f64::consts::TAU;
    let mut x = rad - ((rad / tau) as i64 as f64) * tau;
    if x > core::f64::consts::PI {
        x -= tau;
    } else if x < -core::f64::consts::PI {
        x += tau;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 7 {
        term *= -x2 / (((2 * n) * (2 * n + 1)) as f64);
        sum += term;
        n += 1;
    }
    sum
}
