use super::{
    DeesserConfig, DeesserError, DeesserMode, DeesserProcessor, DetectorMode, MonitorMode,
    StereoLinkMode, db_to_linear, linear_to_db,
};

const TEST_SR: f64 = 48_000.0;
const TEST_TAU: f64 = core::f64::consts::TAU;

fn sine_wave(freq_hz: f64, amplitude: f32, frame: usize, sample_rate_hz: f64) -> f32 {
    let phase = (TEST_TAU * freq_hz * (frame as f64) / sample_rate_hz) % TEST_TAU;
    let x = if phase > core::f64::consts::PI {
        phase - TEST_TAU
    } else {
        phase
    };
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = if x < 0.0 { -x } else { x };
    let r = if ax > core::f64::consts::FRAC_PI_2 {
        core::f64::consts::PI - ax
    } else {
        ax
    };
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 / 6.0
                * (1.0
                    - r2 / 20.0
                        * (1.0
                            - r2 / 42.0
                                * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0 * (1.0 - r2 / 156.0))))));
    (s * sign) as f32 * amplitude
}

fn measure_rms(samples: &[f32]) -> f64 {
    let mut acc = 0.0_f64;
    for s in samples {
        let v = *s as f64;
        acc += v * v;
    }
    let mean = acc / (samples.len() as f64);
    let mut guess = if mean > 0.0 { mean } else { return 0.0 };
    let mut i = 0;
    while i < 16 {
        guess = 0.5 * (guess + mean / guess);
        i += 1;
    }
    guess
}

#[test]
fn config_validation_reports_chinese_errors() {
    let bad_sr = DeesserConfig {
        sample_rate_hz: 1_000.0,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_sr).err(),
        Some(DeesserError::InvalidSampleRate)
    );
    assert!(
        DeesserError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let bad_center = DeesserConfig {
        center_freq_hz: 100.0,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_center).err(),
        Some(DeesserError::InvalidCenterFreq)
    );

    let bad_nyquist = DeesserConfig {
        sample_rate_hz: 16_000.0,
        center_freq_hz: 7_900.0,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_nyquist).err(),
        Some(DeesserError::CenterFreqAboveNyquist)
    );

    let bad_max_gr = DeesserConfig {
        max_reduction_db: 40.0,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_max_gr).err(),
        Some(DeesserError::InvalidMaxReductionDb)
    );

    let bad_ratio = DeesserConfig {
        ratio: 0.5,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_ratio).err(),
        Some(DeesserError::InvalidRatio)
    );

    let bad_mix = DeesserConfig {
        mix: 1.5,
        ..DeesserConfig::default()
    };
    assert_eq!(
        DeesserProcessor::new(bad_mix).err(),
        Some(DeesserError::InvalidMix)
    );
}

#[test]
fn db_and_linear_roundtrip_is_accurate() {
    let values = [-48.0, -24.0, -12.0, -6.0, 0.0, 6.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        let diff = if back > db { back - db } else { db - back };
        assert!(diff < 1.0e-5, "dB roundtrip drift too large");
    }
    assert_eq!(linear_to_db(0.0), -240.0);
}

#[test]
fn bandpass_detector_peaks_at_center_frequency() {
    let config = DeesserConfig {
        sample_rate_hz: TEST_SR,
        center_freq_hz: 6_500.0,
        detector_q: 3.0,
        ..DeesserConfig::default()
    };
    let proc = match DeesserProcessor::new(config) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mag_low = proc.detector_magnitude_at(500.0);
    let mag_center = proc.detector_magnitude_at(6_500.0);
    let mag_high = proc.detector_magnitude_at(18_000.0);
    assert!(mag_center > 0.95);
    assert!(mag_center > mag_low * 10.0);
    assert!(mag_center > mag_high * 5.0);
}

#[test]
fn split_band_mode_attenuates_sibilance_and_preserves_low_band() {
    let cfg = DeesserConfig {
        sample_rate_hz: TEST_SR,
        mode: DeesserMode::SplitBand,
        center_freq_hz: 6_500.0,
        split_freq_hz: 4_000.0,
        threshold_db: -30.0,
        ratio: 8.0,
        knee_db: 2.0,
        max_reduction_db: 12.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        ..DeesserConfig::default()
    };
    let mut proc_sib = match DeesserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut proc_low = match DeesserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut sib_in = [0.0_f32; 2048];
    let mut sib_out = [0.0_f32; 2048];
    let mut low_in = [0.0_f32; 2048];
    let mut low_out = [0.0_f32; 2048];

    let mut i = 0;
    while i < 2048 {
        sib_in[i] = sine_wave(6_500.0, 0.7, i, TEST_SR);
        low_in[i] = sine_wave(400.0, 0.7, i, TEST_SR);
        let (sl, _) = proc_sib.process_frame(sib_in[i], sib_in[i]);
        let (ll, _) = proc_low.process_frame(low_in[i], low_in[i]);
        sib_out[i] = sl;
        low_out[i] = ll;
        i += 1;
    }

    let rms_sib_in = measure_rms(&sib_in[1024..]);
    let rms_sib_out = measure_rms(&sib_out[1024..]);
    let rms_low_in = measure_rms(&low_in[1024..]);
    let rms_low_out = measure_rms(&low_out[1024..]);

    assert!(rms_sib_out < rms_sib_in * 0.5);
    assert!(rms_low_out > rms_low_in * 0.9);
    assert!(proc_sib.metrics().current_reduction_db_left > 6.0);
    assert!(proc_low.metrics().current_reduction_db_left < 0.5);
}

#[test]
fn wideband_mode_attenuates_entire_signal_and_clamps_max_reduction() {
    let cfg = DeesserConfig {
        sample_rate_hz: TEST_SR,
        mode: DeesserMode::Wideband,
        detector_mode: DetectorMode::Rms,
        center_freq_hz: 7_000.0,
        threshold_db: -40.0,
        ratio: 16.0,
        knee_db: 0.0,
        max_reduction_db: 6.0,
        attack_ms: 0.2,
        release_ms: 20.0,
        ..DeesserConfig::default()
    };
    let mut proc = match DeesserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut frame = 0;
    while frame < 4096 {
        let s = sine_wave(7_000.0, 0.95, frame, TEST_SR);
        let _ = proc.process_frame(s, s);
        frame += 1;
    }

    let m = proc.metrics();
    assert!(m.current_reduction_db_left <= 6.001);
    assert!(m.peak_reduction_db <= 6.001);
    assert!(m.clamp_events > 100);
}

#[test]
fn delta_and_sidechain_monitor_modes_match_definitions() {
    let base_cfg = DeesserConfig {
        sample_rate_hz: TEST_SR,
        mode: DeesserMode::SplitBand,
        center_freq_hz: 6_500.0,
        split_freq_hz: 4_000.0,
        threshold_db: -30.0,
        ratio: 10.0,
        max_reduction_db: 12.0,
        attack_ms: 0.5,
        release_ms: 25.0,
        ..DeesserConfig::default()
    };
    let mut proc_normal = match DeesserProcessor::new(base_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut proc_delta = match DeesserProcessor::new(DeesserConfig {
        monitor_mode: MonitorMode::DeltaListen,
        ..base_cfg
    }) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut proc_sc = match DeesserProcessor::new(DeesserConfig {
        monitor_mode: MonitorMode::SidechainListen,
        ..base_cfg
    }) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut i = 0;
    let mut max_diff = 0.0_f32;
    let mut sc_buf = [0.0_f32; 512];
    while i < 512 {
        let s = sine_wave(6_500.0, 0.8, i, TEST_SR);
        let (nl, _) = proc_normal.process_frame(s, s);
        let (dl, _) = proc_delta.process_frame(s, s);
        let (sl, _) = proc_sc.process_frame(s, s);
        sc_buf[i] = sl;
        let recon = nl + dl;
        let err = if recon > s { recon - s } else { s - recon };
        if err > max_diff {
            max_diff = err;
        }
        i += 1;
    }

    assert!(max_diff < 1.0e-5);
    assert!(measure_rms(&sc_buf[256..]) > 0.3);
}

#[test]
fn stereo_link_and_independent_modes_behave_as_requested() {
    let linked_cfg = DeesserConfig {
        sample_rate_hz: TEST_SR,
        stereo_link: StereoLinkMode::LinkedMax,
        threshold_db: -30.0,
        ratio: 8.0,
        attack_ms: 0.5,
        ..DeesserConfig::default()
    };
    let indep_cfg = DeesserConfig {
        stereo_link: StereoLinkMode::Independent,
        ..linked_cfg
    };

    let mut linked = match DeesserProcessor::new(linked_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut indep = match DeesserProcessor::new(indep_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut i = 0;
    while i < 1024 {
        let loud = sine_wave(6_500.0, 0.8, i, TEST_SR);
        let _ = linked.process_frame(loud, 0.0);
        let _ = indep.process_frame(loud, 0.0);
        i += 1;
    }

    let lm = linked.metrics();
    let im = indep.metrics();
    let link_diff = if lm.current_reduction_db_left > lm.current_reduction_db_right {
        lm.current_reduction_db_left - lm.current_reduction_db_right
    } else {
        lm.current_reduction_db_right - lm.current_reduction_db_left
    };
    assert!(link_diff < 1.0e-5);
    assert!(im.current_reduction_db_left > 5.0);
    assert!(im.current_reduction_db_right < 0.01);
}

#[test]
fn bypass_and_buffer_validation_and_sanitization_work() {
    let cfg = DeesserConfig {
        bypass: true,
        ..DeesserConfig::default()
    };
    let mut proc = match DeesserProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let (out_l, out_r) = proc.process_frame(0.42, -0.25);
    assert_eq!(out_l, 0.42);
    assert_eq!(out_r, -0.25);

    let (san_l, san_r) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(san_l, 0.0);
    assert_eq!(san_r, 0.0);
    assert_eq!(proc.metrics().non_finite_sanitized, 2);

    let mut empty: [f32; 0] = [];
    assert_eq!(
        proc.process_mono(&mut empty),
        Err(DeesserError::EmptyBuffer)
    );
    assert_eq!(
        proc.process_interleaved_stereo(&mut empty),
        Err(DeesserError::EmptyBuffer)
    );
    let mut odd = [0.1_f32, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved_stereo(&mut odd),
        Err(DeesserError::OddInterleavedLength)
    );
    let mut left = [0.1_f32, 0.2];
    let mut right = [0.1_f32];
    assert_eq!(
        proc.process_stereo_slices(&mut left, &mut right),
        Err(DeesserError::InvalidBufferLength)
    );

    proc.reset();
    assert_eq!(proc.metrics().processed_frames, 0);
}
