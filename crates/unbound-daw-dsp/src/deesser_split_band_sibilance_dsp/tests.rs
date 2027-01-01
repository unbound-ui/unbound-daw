#[path = "mod.rs"]
mod deesser_split_band_sibilance_dsp;

use deesser_split_band_sibilance_dsp::{
    DeEsserConfig, DeEsserError, DeEsserMode, ListenMode, SplitBandDeEsser, StereoLinkMode,
    ThresholdMode,
};

const PI_F32: f32 = core::f32::consts::PI;

fn sin_f32(x: f32) -> f32 {
    let mut a = x;
    let two_pi = 2.0 * PI_F32;
    let turns = (a / two_pi) as i64;
    a -= (turns as f32) * two_pi;
    while a > PI_F32 {
        a -= two_pi;
    }
    while a < -PI_F32 {
        a += two_pi;
    }
    let a2 = a * a;
    let mut term = a;
    let mut sum = a;
    let mut n = 1;
    while n <= 9 {
        let k1 = (2 * n) as f32;
        let k2 = (2 * n + 1) as f32;
        term *= -a2 / (k1 * k2);
        sum += term;
        n += 1;
    }
    sum
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for s in buf {
        let v = *s as f64;
        acc += v * v;
    }
    let mean = acc / (buf.len() as f64);
    let mut y = mean;
    if y <= 0.0 {
        return 0.0;
    }
    if y < 1.0 {
        y = 1.0;
    }
    let mut i = 0;
    while i < 20 {
        y = 0.5 * (y + mean / y);
        i += 1;
    }
    y as f32
}

fn sine_block(sr: f32, freq: f32, amp: f32, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let phase = 2.0 * PI_F32 * freq * (n as f32) / sr;
        out.push(amp * sin_f32(phase));
    }
    out
}

#[test]
fn config_validation_and_chinese_errors() {
    let mut cfg = DeEsserConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 0.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidSampleRate));
    assert!(format!("{}", DeEsserError::InvalidSampleRate).contains("采样率"));

    cfg = DeEsserConfig::default();
    cfg.center_freq_hz = 200.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidFrequency));
    assert!(format!("{}", DeEsserError::InvalidFrequency).contains("频率"));

    cfg = DeEsserConfig::default();
    cfg.sidechain_q = 0.1;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidQ));
    assert!(format!("{}", DeEsserError::InvalidQ).contains("品质因数"));

    cfg = DeEsserConfig::default();
    cfg.threshold_db = 5.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidThresholdDb));
    assert!(format!("{}", DeEsserError::InvalidThresholdDb).contains("绝对阈值"));

    cfg = DeEsserConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidRatio));
    assert!(format!("{}", DeEsserError::InvalidRatio).contains("压缩比"));

    cfg = DeEsserConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidAttackMs));
    assert!(format!("{}", DeEsserError::InvalidAttackMs).contains("起音"));

    cfg = DeEsserConfig::default();
    cfg.release_ms = 1.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidReleaseMs));
    assert!(format!("{}", DeEsserError::InvalidReleaseMs).contains("释放"));

    assert!(format!("{}", DeEsserError::BufferLengthMismatch).contains("长度不一致"));
}

#[test]
fn split_band_attenuates_sibilance_and_preserves_low_body() {
    let cfg = DeEsserConfig {
        center_freq_hz: 6_500.0,
        split_freq_hz: 4_000.0,
        threshold_db: -28.0,
        max_range_db: 18.0,
        ratio: 8.0,
        attack_ms: 0.5,
        release_ms: 40.0,
        mode: DeEsserMode::SplitBand,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(proc.config(), cfg);

    let mut sib = sine_block(cfg.sample_rate, 6_500.0, 0.5, 4_096);
    let in_sib_rms = rms(&sib[2_048..]);
    proc.process_block_mono(&mut sib);
    let out_sib_rms = rms(&sib[2_048..]);
    assert!(out_sib_rms < in_sib_rms * 0.5);
    assert!(proc.telemetry().active_reduction);

    proc.reset();
    let mut low = sine_block(cfg.sample_rate, 500.0, 0.5, 4_096);
    let in_low_rms = rms(&low[2_048..]);
    proc.process_block_mono(&mut low);
    let out_low_rms = rms(&low[2_048..]);
    assert!(out_low_rms > in_low_rms * 0.9);
}

#[test]
fn wideband_mode_attenuates_full_signal() {
    let cfg = DeEsserConfig {
        mode: DeEsserMode::WideBand,
        threshold_db: -28.0,
        max_range_db: 18.0,
        ratio: 8.0,
        attack_ms: 0.5,
        release_ms: 40.0,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = sine_block(cfg.sample_rate, 6_500.0, 0.5, 4_096);
    let in_rms = rms(&buf[2_048..]);
    proc.process_block_mono(&mut buf);
    let out_rms = rms(&buf[2_048..]);
    assert!(out_rms < in_rms * 0.5);
}

#[test]
fn relative_threshold_mode_tracks_program_level() {
    let cfg = DeEsserConfig {
        threshold_mode: ThresholdMode::Relative,
        relative_offset_db: -6.0,
        max_range_db: 18.0,
        ratio: 8.0,
        attack_ms: 0.5,
        release_ms: 40.0,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = sine_block(cfg.sample_rate, 6_500.0, 0.4, 4_800);
    proc.process_block_mono(&mut buf);
    assert!(proc.telemetry().reduction_db_left > 1.0);
}

#[test]
fn listen_modes_sidechain_and_delta_produce_expected_output() {
    let mut cfg = DeEsserConfig {
        listen_mode: ListenMode::Sidechain,
        threshold_db: -28.0,
        max_range_db: 18.0,
        ratio: 8.0,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut low = sine_block(cfg.sample_rate, 400.0, 0.5, 2_048);
    let low_in_rms = rms(&low[1_024..]);
    proc.process_block_mono(&mut low);
    let low_sc_rms = rms(&low[1_024..]);
    assert!(low_sc_rms < low_in_rms * 0.25);

    cfg.listen_mode = ListenMode::Delta;
    assert!(proc.set_config(cfg).is_ok());
    proc.reset();
    let mut sib = sine_block(cfg.sample_rate, 6_500.0, 0.5, 4_096);
    proc.process_block_mono(&mut sib);
    assert!(rms(&sib[2_048..]) > 0.05);
}

#[test]
fn stereo_link_modes_and_length_mismatch() {
    let cfg = DeEsserConfig {
        stereo_link: StereoLinkMode::LinkedMax,
        threshold_db: -28.0,
        max_range_db: 18.0,
        ratio: 8.0,
        attack_ms: 0.5,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = sine_block(cfg.sample_rate, 6_500.0, 0.5, 2_048);
    let mut right = vec![0.0_f32; 2_048];
    assert!(proc.process_block_stereo(&mut left, &mut right).is_ok());
    let tel = proc.telemetry();
    assert!((tel.reduction_db_left - tel.reduction_db_right).abs() < 0.01);

    let mut cfg_avg = cfg;
    cfg_avg.stereo_link = StereoLinkMode::LinkedAverage;
    assert!(proc.set_config(cfg_avg).is_ok());
    proc.reset();
    let mut la = sine_block(cfg.sample_rate, 6_500.0, 0.5, 2_048);
    let mut ra = sine_block(cfg.sample_rate, 6_500.0, 0.25, 2_048);
    assert!(proc.process_block_stereo(&mut la, &mut ra).is_ok());
    let tel_avg = proc.telemetry();
    assert!((tel_avg.reduction_db_left - tel_avg.reduction_db_right).abs() < 0.01);
    assert!(tel_avg.reduction_db_left > 1.0);

    let mut cfg_ind = cfg;
    cfg_ind.stereo_link = StereoLinkMode::Independent;
    assert!(proc.set_config(cfg_ind).is_ok());
    proc.reset();
    let mut l2 = sine_block(cfg.sample_rate, 6_500.0, 0.5, 2_048);
    let mut r2 = vec![0.0_f32; 2_048];
    assert!(proc.process_block_stereo(&mut l2, &mut r2).is_ok());
    let tel2 = proc.telemetry();
    assert!(tel2.reduction_db_left > 1.0);
    assert!(tel2.reduction_db_right < 0.01);

    let mut short = vec![0.0_f32; 16];
    assert_eq!(
        proc.process_block_stereo(&mut l2, &mut short),
        Err(DeEsserError::BufferLengthMismatch)
    );
}

#[test]
fn nan_inf_denormal_and_reset_safety() {
    let mut proc = SplitBandDeEsser::default_48k();
    let bad = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-40_f32,
        -1.0e-40_f32,
        0.5_f32,
    ];
    for s in bad {
        let out = proc.process_sample_mono(s);
        assert!(out.is_finite());
    }
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.reduction_db_left, 0.0);
    assert_eq!(tel.reduction_db_right, 0.0);
    assert!(!tel.active_reduction);
}

#[test]
fn bypass_passes_input_through_cleanly() {
    let cfg = DeEsserConfig {
        bypass: true,
        ..DeEsserConfig::default()
    };
    let mut proc = match SplitBandDeEsser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sample = 0.42_f32;
    assert_eq!(proc.process_sample_mono(sample), sample);
    let (l, r) = proc.process_frame_stereo(0.25, -0.35);
    assert_eq!(l, 0.25);
    assert_eq!(r, -0.35);
    assert!(!proc.telemetry().active_reduction);
}
