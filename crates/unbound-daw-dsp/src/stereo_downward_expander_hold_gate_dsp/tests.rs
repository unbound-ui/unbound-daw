use super::*;
use core::fmt::Write;

struct FixedBuf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> FixedBuf<N> {
    fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl<const N: usize> fmt::Write for FixedBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let take = bytes.len().min(avail);
        self.data[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn format_error(err: ExpanderGateError) -> FixedBuf<160> {
    let mut buf = FixedBuf::<160>::new();
    let _ = write!(&mut buf, "{err}");
    buf
}

fn make_processor(cfg: ExpanderGateConfig) -> StereoDownwardExpanderHoldGate {
    match StereoDownwardExpanderHoldGate::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(e, ExpanderGateError::EmptyBuffer);
            let fallback = ExpanderGateConfig::default_for_sample_rate(48_000.0);
            match StereoDownwardExpanderHoldGate::new(fallback) {
                Ok(p2) => p2,
                Err(_) => loop {},
            }
        }
    }
}

fn synth_sine_sample(freq_hz: f32, sample_rate: f32, idx: usize, amp: f32) -> f32 {
    let phase = TWO_PI_F32 * freq_hz * (idx as f32) / sample_rate;
    let (s, _) = sin_cos_f32(phase);
    s * amp
}

fn measure_rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return MIN_DETECTED_DB;
    }
    let mut acc = 0.0_f32;
    for &s in samples {
        acc += s * s;
    }
    linear_to_db(sqrt_f32(acc / (samples.len() as f32)))
}

#[test]
fn math_primitives_accuracy_in_no_std() {
    assert!((sqrt_f32(4.0) - 2.0).abs() < 1.0e-5);
    assert!((sqrt_f32(2.0) - SQRT_2).abs() < 1.0e-5);
    assert_eq!(sqrt_f32(-1.0), 0.0);
    assert_eq!(sqrt_f32(f32::NAN), 0.0);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-5);
    assert!((db_to_linear(-6.020_6) - 0.5).abs() < 1.0e-3);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-4);
    assert!((db_to_linear(-40.0) - 0.01).abs() < 1.0e-4);

    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db(0.1) + 20.0).abs() < 1.0e-3);
    assert!((linear_to_db(0.01) + 40.0).abs() < 1.0e-3);
    assert_eq!(linear_to_db(0.0), MIN_DETECTED_DB);
    assert_eq!(linear_to_db(f32::NAN), MIN_DETECTED_DB);

    let (s0, c0) = sin_cos_f32(0.0);
    assert!(s0.abs() < 1.0e-5 && (c0 - 1.0).abs() < 1.0e-5);
    let (sp, cp) = sin_cos_f32(HALF_PI_F32);
    assert!((sp - 1.0).abs() < 1.0e-4 && cp.abs() < 1.0e-4);
    let (spi, cpi) = sin_cos_f32(PI_F32);
    assert!(spi.abs() < 1.0e-4 && (cpi + 1.0).abs() < 1.0e-4);
}

#[test]
fn config_validation_rejects_out_of_range_with_chinese_messages() {
    let base = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    assert!(base.validate().is_ok());
    assert!((base.hysteresis_db() - 6.0).abs() < 1.0e-4);

    let mut c = base;
    c.sample_rate = 4_000.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidSampleRate));
    assert!(
        format_error(ExpanderGateError::InvalidSampleRate)
            .as_str()
            .contains("采样率")
    );

    c = base;
    c.open_threshold_db = 3.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidOpenThreshold));
    assert!(
        format_error(ExpanderGateError::InvalidOpenThreshold)
            .as_str()
            .contains("开启门限")
    );

    c = base;
    c.close_threshold_db = -120.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidCloseThreshold));

    c = base;
    c.open_threshold_db = -30.0;
    c.close_threshold_db = -25.0;
    assert_eq!(
        c.validate(),
        Err(ExpanderGateError::CloseThresholdExceedsOpen)
    );
    assert!(
        format_error(ExpanderGateError::CloseThresholdExceedsOpen)
            .as_str()
            .contains("迟滞")
    );

    c = base;
    c.ratio = 1.2;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidRatio));
    c.ratio = 25.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidRatio));

    c = base;
    c.knee_db = 30.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidKneeWidth));

    c = base;
    c.range_db = 2.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidRangeDb));

    c = base;
    c.attack_ms = 0.01;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidAttackMs));

    c = base;
    c.hold_ms = 3_000.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidHoldMs));

    c = base;
    c.release_ms = 1.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidReleaseMs));

    c = base;
    c.stereo_link = 1.5;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidStereoLink));

    c = base;
    c.rms_window_ms = 0.1;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidRmsWindowMs));

    c = base;
    c.wet_mix = -0.1;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidWetMix));

    c = base;
    c.sidechain.hpf_hz = 4_000.0;
    c.sidechain.lpf_hz = 2_000.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::SidechainBandInverted));

    let mut nyq = ExpanderGateConfig::default_for_sample_rate(8_000.0);
    nyq.sidechain.lpf_hz = 4_000.0;
    assert_eq!(
        nyq.validate(),
        Err(ExpanderGateError::SidechainFreqExceedsNyquist)
    );

    c = base;
    c.sidechain.q = 12.0;
    assert_eq!(c.validate(), Err(ExpanderGateError::InvalidSidechainQ));
}

#[test]
fn all_presets_validate_across_standard_sample_rates() {
    let rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32, 192_000.0_f32];
    let presets = [
        ExpanderGatePreset::DrumTightGate,
        ExpanderGatePreset::VocalGentleExpander,
        ExpanderGatePreset::BroadcastSpeechGate,
    ];
    for &sr in &rates {
        for &preset in &presets {
            let res = StereoDownwardExpanderHoldGate::from_preset(preset, sr);
            assert!(res.is_ok());
            if let Ok(proc_unit) = res {
                assert_eq!(proc_unit.config().sample_rate, sr);
                assert!(proc_unit.evaluate_static_gain_db(-100.0) >= proc_unit.config().range_db);
            }
        }
    }
}

#[test]
fn dual_threshold_hysteresis_prevents_chatter() {
    let mut cfg = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -30.0;
    cfg.ratio = 10.0;
    cfg.knee_db = 0.0;
    cfg.range_db = -50.0;
    cfg.attack_ms = 0.2;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 10.0;
    cfg.sidechain.hpf_enabled = false;
    cfg.sidechain.lpf_enabled = false;
    cfg.detector_mode = DetectorMode::Peak;

    let mut proc_unit = make_processor(cfg);

    let mid_amp = db_to_linear(-25.0);
    for _ in 0..1_200 {
        let _ = proc_unit.process_sample(mid_amp, mid_amp);
    }
    let m1 = proc_unit.meter();
    assert_eq!(m1.left.phase, GatePhase::Closed);
    assert_eq!(m1.left.open_events, 0);

    let loud_amp = db_to_linear(-12.0);
    for _ in 0..1_200 {
        let _ = proc_unit.process_sample(loud_amp, loud_amp);
    }
    let m2 = proc_unit.meter();
    assert_eq!(m2.left.phase, GatePhase::Open);
    assert_eq!(m2.left.open_events, 1);

    for i in 0..2_400 {
        let wobble_db = if (i / 48) % 2 == 0 { -23.0 } else { -27.0 };
        let amp = db_to_linear(wobble_db);
        let _ = proc_unit.process_sample(amp, amp);
    }
    let m3 = proc_unit.meter();
    assert_eq!(m3.left.phase, GatePhase::Open);
    assert_eq!(m3.left.open_events, 1);
    assert_eq!(m3.left.close_events, 0);

    let quiet_amp = db_to_linear(-45.0);
    for _ in 0..4_800 {
        let _ = proc_unit.process_sample(quiet_amp, quiet_amp);
    }
    let m4 = proc_unit.meter();
    assert_eq!(m4.left.phase, GatePhase::Closed);
    assert_eq!(m4.left.close_events, 1);
}

#[test]
fn hold_stage_keeps_gate_open_for_exact_duration_and_retriggers() {
    let sr = 48_000.0_f32;
    let mut cfg = ExpanderGateConfig::default_for_sample_rate(sr);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.ratio = 12.0;
    cfg.knee_db = 0.0;
    cfg.range_db = -60.0;
    cfg.attack_ms = 0.1;
    cfg.hold_ms = 50.0;
    cfg.release_ms = 20.0;
    cfg.sidechain.hpf_enabled = false;
    cfg.sidechain.lpf_enabled = false;
    cfg.detector_mode = DetectorMode::Peak;

    let mut proc_unit = make_processor(cfg);
    let loud = db_to_linear(-10.0);
    for _ in 0..1_000 {
        let _ = proc_unit.process_sample(loud, loud);
    }
    assert_eq!(proc_unit.meter().left.phase, GatePhase::Open);

    let mut entered_hold_at = 0_usize;
    for step in 0..3_000 {
        let _ = proc_unit.process_sample(0.0, 0.0);
        if proc_unit.meter().left.phase == GatePhase::Holding {
            entered_hold_at = step;
            break;
        }
    }
    assert!(entered_hold_at > 0);

    for _ in 0..1_200 {
        let _ = proc_unit.process_sample(0.0, 0.0);
    }
    let mid_hold = proc_unit.meter();
    assert_eq!(mid_hold.left.phase, GatePhase::Holding);
    assert!(mid_hold.left.gain_reduction_db > -0.2);
    assert!(mid_hold.left.hold_remaining_ms > 20.0 && mid_hold.left.hold_remaining_ms < 30.0);

    for _ in 0..100 {
        let _ = proc_unit.process_sample(loud, loud);
    }
    let retriggered = proc_unit.meter();
    assert_eq!(retriggered.left.phase, GatePhase::Open);
    assert_eq!(retriggered.left.close_events, 0);

    let mut saw_closing = false;
    for _ in 0..5_000 {
        let _ = proc_unit.process_sample(0.0, 0.0);
        if proc_unit.meter().left.phase == GatePhase::Closing {
            saw_closing = true;
            break;
        }
    }
    assert!(saw_closing);
    assert_eq!(proc_unit.meter().left.close_events, 1);
}

#[test]
fn floor_range_clamp_and_downward_expansion_ratios() {
    let g_hard = compute_downward_expansion_db(-40.0, -30.0, 2.0, 0.0, -60.0);
    assert!((g_hard + 10.0).abs() < 1.0e-4);

    let g_high = compute_downward_expansion_db(-35.0, -30.0, 20.0, 0.0, -96.0);
    assert!((g_high + 95.0).abs() < 1.0e-3);

    let g_clamped = compute_downward_expansion_db(-70.0, -30.0, 8.0, 0.0, -24.0);
    assert!((g_clamped + 24.0).abs() < 1.0e-4);
    assert_eq!(
        compute_downward_expansion_db(-10.0, -30.0, 4.0, 0.0, -40.0),
        0.0
    );

    let g_knee = compute_downward_expansion_db(-30.0, -30.0, 4.0, 8.0, -40.0);
    assert!(g_knee < 0.0 && g_knee > -4.0);

    let mut cfg = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -24.0;
    cfg.ratio = 20.0;
    cfg.knee_db = 0.0;
    cfg.range_db = -18.0;
    cfg.attack_ms = 0.2;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 10.0;
    cfg.sidechain.hpf_enabled = false;
    cfg.sidechain.lpf_enabled = false;

    let mut proc_unit = make_processor(cfg);
    let very_quiet = db_to_linear(-70.0);
    for _ in 0..4_800 {
        let _ = proc_unit.process_sample(very_quiet, very_quiet);
    }
    let m = proc_unit.meter();
    assert!((m.left.gain_reduction_db + 18.0).abs() < 0.15);
    assert!(m.left.gain_reduction_db >= -18.001);
}

#[test]
fn sidechain_bandpass_rejects_out_of_band_signals() {
    let sr = 48_000.0_f32;
    let mut cfg = ExpanderGateConfig::default_for_sample_rate(sr);
    cfg.open_threshold_db = -18.0;
    cfg.close_threshold_db = -24.0;
    cfg.ratio = 10.0;
    cfg.range_db = -50.0;
    cfg.attack_ms = 0.5;
    cfg.hold_ms = 10.0;
    cfg.release_ms = 40.0;
    cfg.sidechain = SidechainFilterConfig {
        hpf_enabled: true,
        hpf_hz: 600.0,
        lpf_enabled: true,
        lpf_hz: 2_400.0,
        q: 0.707_106_77,
        listen: false,
    };

    let mut proc_unit = make_processor(cfg);
    assert!(proc_unit.sidechain_magnitude_db(1_200.0) > -3.0);
    assert!(proc_unit.sidechain_magnitude_db(60.0) < -30.0);
    assert!(proc_unit.sidechain_magnitude_db(12_000.0) < -20.0);

    let amp = db_to_linear(-10.0);
    for i in 0..4_800 {
        let s = synth_sine_sample(50.0, sr, i, amp);
        let _ = proc_unit.process_sample(s, s);
    }
    assert_eq!(proc_unit.meter().left.phase, GatePhase::Closed);

    for i in 0..4_800 {
        let s = synth_sine_sample(1_200.0, sr, i, amp);
        let _ = proc_unit.process_sample(s, s);
    }
    assert_eq!(proc_unit.meter().left.phase, GatePhase::Open);

    let mut listen_cfg = cfg;
    listen_cfg.sidechain.listen = true;
    assert!(proc_unit.update_config(listen_cfg).is_ok());
    proc_unit.reset();
    let mut low_out = [0.0_f32; 2_048];
    let mut mid_out = [0.0_f32; 2_048];
    for i in 0..low_out.len() {
        let s = synth_sine_sample(50.0, sr, i, 0.5);
        (low_out[i], _) = proc_unit.process_sample(s, s);
    }
    proc_unit.reset();
    for i in 0..mid_out.len() {
        let s = synth_sine_sample(1_200.0, sr, i, 0.5);
        (mid_out[i], _) = proc_unit.process_sample(s, s);
    }
    assert!(measure_rms_db(&mid_out[512..]) > measure_rms_db(&low_out[512..]) + 25.0);
}

#[test]
fn stereo_link_modes_and_detector_modes_behave_accurately() {
    let mut base = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    base.open_threshold_db = -20.0;
    base.close_threshold_db = -26.0;
    base.ratio = 10.0;
    base.range_db = -48.0;
    base.attack_ms = 0.2;
    base.hold_ms = 10.0;
    base.release_ms = 30.0;
    base.sidechain.hpf_enabled = false;
    base.sidechain.lpf_enabled = false;

    let loud = db_to_linear(-10.0);
    let quiet = db_to_linear(-60.0);

    let mut linked = make_processor(base);
    for _ in 0..1_200 {
        let _ = linked.process_sample(loud, quiet);
    }
    let ml = linked.meter();
    assert_eq!(ml.left.phase, GatePhase::Open);
    assert_eq!(ml.right.phase, GatePhase::Open);
    assert!((ml.left.gain_reduction_db - ml.right.gain_reduction_db).abs() < 1.0e-4);

    let mut unlinked_cfg = base;
    unlinked_cfg.stereo_link = 0.0;
    let mut unlinked = make_processor(unlinked_cfg);
    for _ in 0..1_200 {
        let _ = unlinked.process_sample(loud, quiet);
    }
    let mu = unlinked.meter();
    assert_eq!(mu.left.phase, GatePhase::Open);
    assert_eq!(mu.right.phase, GatePhase::Closed);

    let mut avg_cfg = base;
    avg_cfg.stereo_link_mode = StereoLinkMode::Average;
    avg_cfg.detector_mode = DetectorMode::Rms;
    let mut avg_proc = make_processor(avg_cfg);
    for _ in 0..2_400 {
        let _ = avg_proc.process_sample(loud, 0.0);
    }
    assert_eq!(avg_proc.meter().left.phase, GatePhase::Open);

    let mut rms_sum_cfg = base;
    rms_sum_cfg.stereo_link_mode = StereoLinkMode::RmsSum;
    rms_sum_cfg.detector_mode = DetectorMode::PeakRmsBlend;
    let mut rms_sum_proc = make_processor(rms_sum_cfg);
    for _ in 0..2_400 {
        let _ = rms_sum_proc.process_sample(loud, 0.0);
    }
    assert_eq!(rms_sum_proc.meter().right.phase, GatePhase::Open);
}

#[test]
fn block_processing_external_sidechain_and_error_guards() {
    let mut cfg = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    cfg.open_threshold_db = -24.0;
    cfg.close_threshold_db = -30.0;
    cfg.ratio = 8.0;
    cfg.range_db = -40.0;
    cfg.attack_ms = 0.3;
    cfg.hold_ms = 5.0;
    cfg.release_ms = 20.0;
    cfg.sidechain.hpf_enabled = false;
    cfg.sidechain.lpf_enabled = false;

    let mut proc_unit = make_processor(cfg);
    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        proc_unit.process_block(&mut empty_l, &mut empty_r),
        Err(ExpanderGateError::EmptyBuffer)
    );

    let mut short_l = [0.1_f32; 8];
    let mut long_r = [0.1_f32; 16];
    assert_eq!(
        proc_unit.process_block(&mut short_l, &mut long_r),
        Err(ExpanderGateError::BufferLengthMismatch)
    );

    let mut audio_l = [db_to_linear(-45.0); 512];
    let mut audio_r = [db_to_linear(-45.0); 512];
    let key_l = [db_to_linear(-6.0); 512];
    let key_r = [db_to_linear(-6.0); 512];
    assert!(
        proc_unit
            .process_block_with_sidechain(&mut audio_l, &mut audio_r, &key_l, &key_r)
            .is_ok()
    );
    assert_eq!(proc_unit.meter().left.phase, GatePhase::Open);
    assert!(audio_l[511] > db_to_linear(-46.0));
}

#[test]
fn bypass_wet_mix_nan_sanitization_and_reset_stability() {
    let mut cfg = ExpanderGateConfig::default_for_sample_rate(48_000.0);
    cfg.open_threshold_db = -10.0;
    cfg.close_threshold_db = -16.0;
    cfg.ratio = 10.0;
    cfg.range_db = -60.0;
    cfg.sidechain.hpf_enabled = false;
    cfg.sidechain.lpf_enabled = false;
    cfg.bypass = true;

    let mut proc_unit = make_processor(cfg);
    let (ol, or) = proc_unit.process_sample(0.25, -0.5);
    assert!((ol - 0.25).abs() < 1.0e-6 && (or + 0.5).abs() < 1.0e-6);

    cfg.bypass = false;
    cfg.wet_mix = 0.5;
    assert!(proc_unit.update_config(cfg).is_ok());
    let (wl, wr) = proc_unit.process_sample(0.2, 0.2);
    assert!(wl > 0.09 && wl < 0.11 && wr > 0.09 && wr < 0.11);

    let (nl, nr) = proc_unit.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
    let (al, ar) = proc_unit.process_sample(0.01, -0.01);
    assert!(al.is_finite() && ar.is_finite());

    proc_unit.reset();
    proc_unit.reset_peak_meters();
    let m = proc_unit.meter();
    assert_eq!(m.left.phase, GatePhase::Closed);
    assert_eq!(m.left.open_events, 0);
    assert_eq!(m.left.close_events, 0);
}
