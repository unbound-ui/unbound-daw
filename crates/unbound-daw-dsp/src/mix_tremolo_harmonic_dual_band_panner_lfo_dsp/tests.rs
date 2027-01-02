use super::{
    HarmonicTremoloError, HarmonicTremoloParams, HarmonicTremoloProcessor, LfoWaveform,
    TremoloMode, TremoloTelemetry,
};

fn build_default_processor() -> HarmonicTremoloProcessor {
    let params = HarmonicTremoloParams::default();
    match HarmonicTremoloProcessor::new(params) {
        Ok(proc) => proc,
        Err(err) => {
            assert!(false, "初始化默认处理器失败: {}", err);
            loop {}
        }
    }
}

fn eval_sine_sample(freq_hz: f64, sample_rate_hz: f64, idx: usize) -> f32 {
    let phase = core::f64::consts::TAU * freq_hz * (idx as f64) / sample_rate_hz;
    let wrapped = phase - ((phase / core::f64::consts::TAU) as i64 as f64) * core::f64::consts::TAU;
    let mut a = wrapped;
    if a > core::f64::consts::PI {
        a -= core::f64::consts::TAU;
    }
    let s = if a > core::f64::consts::FRAC_PI_2 {
        let r = core::f64::consts::PI - a;
        let r2 = r * r;
        r * (1.0 - r2 / 6.0 + r2 * r2 / 120.0 - r2 * r2 * r2 / 5_040.0)
    } else if a < -core::f64::consts::FRAC_PI_2 {
        let r = -core::f64::consts::PI - a;
        let r2 = r * r;
        r * (1.0 - r2 / 6.0 + r2 * r2 / 120.0 - r2 * r2 * r2 / 5_040.0)
    } else {
        let a2 = a * a;
        a * (1.0 - a2 / 6.0 + a2 * a2 / 120.0 - a2 * a2 * a2 / 5_040.0)
    };
    s as f32
}

#[test]
fn test_param_validation_errors_are_chinese() {
    let base = HarmonicTremoloParams::default();

    let mut p = base;
    p.sample_rate_hz = 1000.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidSampleRate));

    p = base;
    p.crossover_freq_hz = 20_000.0;
    assert_eq!(
        p.validate(),
        Err(HarmonicTremoloError::InvalidCrossoverFreq)
    );

    p = base;
    p.lfo_rate_hz = 100.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidLfoRate));

    p = base;
    p.depth = 1.5;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidDepth));

    p = base;
    p.stereo_phase_deg = -10.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidStereoPhase));

    p = base;
    p.pan_width = 1.2;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidPanWidth));

    p = base;
    p.mix = -0.1;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidMix));

    p = base;
    p.shape_skew = 0.01;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidShapeSkew));

    p = base;
    p.smoothing_ms = -1.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidSmoothingMs));

    p = base;
    p.output_gain_db = 30.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidGainDb));

    p = base;
    p.low_band_gain_db = 18.0;
    assert_eq!(p.validate(), Err(HarmonicTremoloError::InvalidBandBalance));

    p = base;
    p.cross_coupling = 2.0;
    assert_eq!(
        p.validate(),
        Err(HarmonicTremoloError::InvalidCrossCoupling)
    );

    let all_errors = [
        HarmonicTremoloError::InvalidSampleRate,
        HarmonicTremoloError::InvalidCrossoverFreq,
        HarmonicTremoloError::InvalidLfoRate,
        HarmonicTremoloError::InvalidDepth,
        HarmonicTremoloError::InvalidStereoPhase,
        HarmonicTremoloError::InvalidPanWidth,
        HarmonicTremoloError::InvalidMix,
        HarmonicTremoloError::InvalidShapeSkew,
        HarmonicTremoloError::InvalidSmoothingMs,
        HarmonicTremoloError::InvalidGainDb,
        HarmonicTremoloError::InvalidBandBalance,
        HarmonicTremoloError::InvalidCrossCoupling,
        HarmonicTremoloError::BufferLengthMismatch,
        HarmonicTremoloError::OddInterleavedLength,
    ];
    for err in all_errors {
        let msg = err.display_message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c as u32 > 127));
        let rendered = alloc_free_display_check(&err);
        assert!(rendered);
    }
}

fn alloc_free_display_check(err: &HarmonicTremoloError) -> bool {
    let mut buf = [0u8; 256];
    struct SliceWriter<'a> {
        buf: &'a mut [u8],
        pos: usize,
    }
    impl core::fmt::Write for SliceWriter<'_> {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let bytes = s.as_bytes();
            let avail = self.buf.len().saturating_sub(self.pos);
            let take = bytes.len().min(avail);
            self.buf[self.pos..self.pos + take].copy_from_slice(&bytes[..take]);
            self.pos += take;
            Ok(())
        }
    }
    let mut writer = SliceWriter {
        buf: &mut buf,
        pos: 0,
    };
    let _ = core::fmt::Write::write_fmt(&mut writer, format_args!("{}", err));
    writer.pos > 0
}

#[test]
fn test_dual_band_anti_phase_modulation() {
    let params = HarmonicTremoloParams {
        mode: TremoloMode::HarmonicDualBand,
        waveform: LfoWaveform::Sine,
        depth: 1.0,
        lfo_rate_hz: 1.0,
        stereo_phase_deg: 0.0,
        smoothing_ms: 0.0,
        cross_coupling: 0.0,
        ..HarmonicTremoloParams::default()
    };
    let mut proc = match HarmonicTremoloProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    proc.set_phase_deg(90.0);
    let _ = proc.process_frame(0.5, 0.5);
    let t_peak = proc.telemetry();
    assert!(t_peak.low_gain_left < 0.05);
    assert!(t_peak.high_gain_left > 0.95);

    proc.set_phase_deg(270.0);
    let _ = proc.process_frame(0.5, 0.5);
    let t_trough = proc.telemetry();
    assert!(t_trough.low_gain_left > 0.95);
    assert!(t_trough.high_gain_left < 0.05);
}

#[test]
fn test_lr4_crossover_unity_when_depth_zero() {
    let params = HarmonicTremoloParams {
        mode: TremoloMode::HarmonicDualBand,
        depth: 0.0,
        pan_width: 0.0,
        smoothing_ms: 0.0,
        crossover_freq_hz: 800.0,
        sample_rate_hz: 48_000.0,
        ..HarmonicTremoloParams::default()
    };
    let mut proc = match HarmonicTremoloProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut rms_in = 0.0_f64;
    let mut rms_out = 0.0_f64;
    let skip = 1024usize;
    let total = 4096usize;
    for i in 0..total {
        let s = eval_sine_sample(220.0, 48_000.0, i) * 0.5;
        let (out_l, _) = proc.process_frame(s, s);
        if i >= skip {
            rms_in += (s as f64) * (s as f64);
            rms_out += (out_l as f64) * (out_l as f64);
        }
    }
    let ratio = (rms_out / rms_in).sqrt();
    assert!(ratio > 0.95 && ratio < 1.05);
}

#[test]
fn test_all_waveforms_and_modes_finite_bounded() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::RampUp,
        LfoWaveform::RampDown,
        LfoWaveform::SquareSoft,
        LfoWaveform::VintageTube,
    ];
    let modes = [
        TremoloMode::HarmonicDualBand,
        TremoloMode::ClassicAmplitude,
        TremoloMode::StereoAutoPanner,
        TremoloMode::HybridHarmonicPan,
    ];
    let mut proc = build_default_processor();
    for wf in waveforms {
        for mode in modes {
            let params = HarmonicTremoloParams {
                waveform: wf,
                mode,
                depth: 0.85,
                pan_width: 0.8,
                stereo_phase_deg: 120.0,
                smoothing_ms: 0.0,
                ..HarmonicTremoloParams::default()
            };
            assert!(proc.update_params(params).is_ok());
            assert_eq!(proc.params().waveform, wf);
            proc.reset();
            for i in 0..512 {
                let s = eval_sine_sample(440.0, 48_000.0, i) * 0.4;
                let (l, r) = proc.process_frame(s, -s);
                assert!(l.is_finite() && r.is_finite());
                assert!(l.abs() < 2.0 && r.abs() < 2.0);
            }
        }
    }
}

#[test]
fn test_stereo_auto_panner_sweeps_left_right() {
    let params = HarmonicTremoloParams {
        mode: TremoloMode::StereoAutoPanner,
        waveform: LfoWaveform::Sine,
        pan_width: 1.0,
        depth: 0.0,
        smoothing_ms: 0.0,
        ..HarmonicTremoloParams::default()
    };
    let mut proc = match HarmonicTremoloProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    proc.set_phase_deg(90.0);
    let _ = proc.process_frame(0.5, 0.5);
    let pan_pos = proc.telemetry().pan_position;
    assert!(pan_pos > 0.9);

    proc.set_phase_deg(270.0);
    let _ = proc.process_frame(0.5, 0.5);
    let pan_neg = proc.telemetry().pan_position;
    assert!(pan_neg < -0.9);
}

#[test]
fn test_bypass_and_nan_sanitization() {
    let mut proc = build_default_processor();
    assert!(!proc.is_bypassed());
    proc.set_bypassed(true);
    assert!(proc.is_bypassed());

    let (l, r) = proc.process_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);

    let (nl, nr) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
}

#[test]
fn test_block_and_interleaved_and_errors() {
    let mut proc = build_default_processor();
    let mut l_buf = [0.2_f32; 64];
    let mut r_short = [0.2_f32; 32];
    assert_eq!(
        proc.process_block(&mut l_buf, &mut r_short),
        Err(HarmonicTremoloError::BufferLengthMismatch)
    );

    let mut r_buf = [0.2_f32; 64];
    assert!(proc.process_block(&mut l_buf, &mut r_buf).is_ok());

    let mut odd = [0.1_f32; 5];
    assert_eq!(
        proc.process_interleaved(&mut odd),
        Err(HarmonicTremoloError::OddInterleavedLength)
    );

    let mut inter = [0.15_f32; 128];
    assert!(proc.process_interleaved(&mut inter).is_ok());
    let tel: TremoloTelemetry = proc.telemetry();
    assert_eq!(tel.processed_frames, 128);
    assert!(tel.peak_in > 0.1);
    assert!(tel.peak_out > 0.0);

    let mut p = *proc.params();
    p.sample_rate_hz = 44_100.0;
    p.crossover_freq_hz = 900.0;
    assert!(proc.update_params(p).is_ok());
    proc.reset();
    assert_eq!(proc.telemetry().processed_frames, 0);
}
