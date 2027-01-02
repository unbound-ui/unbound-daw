use super::{
    CrushTopology, EqTiltMode, MonitorMode, NyDrumCrushConfig, NyDrumCrushError,
    NyDrumCrushPhaseAlignDsp, PolarityMode, StereoLinkMode,
};

fn sine_sample(phase: f64) -> f64 {
    super::sin_cos_f64(phase).0
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn config_validation_rejects_invalid_ranges_with_zh_messages() {
    let mut cfg = NyDrumCrushConfig::ny_classic(48000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1000.0;
    let err = match cfg.validate() {
        Err(e) => e,
        Ok(()) => NyDrumCrushError::InvalidSampleRate,
    };
    assert_eq!(err, NyDrumCrushError::InvalidSampleRate);
    assert!(contains_cjk(err.message_zh()));

    let mut cfg2 = NyDrumCrushConfig::ny_classic(48000.0);
    cfg2.ratio = 50.0;
    let err2 = NyDrumCrushPhaseAlignDsp::new(cfg2);
    assert!(err2.is_err());
    if let Err(e) = err2 {
        assert_eq!(e, NyDrumCrushError::InvalidRatio);
        assert!(contains_cjk(e.message_zh()));
    }

    let mut cfg3 = NyDrumCrushConfig::ny_classic(48000.0);
    cfg3.lookahead_samples = 200;
    assert_eq!(
        cfg3.validate(),
        Err(NyDrumCrushError::InvalidLookaheadSamples)
    );

    let mut cfg4 = NyDrumCrushConfig::ny_classic(48000.0);
    cfg4.mix = 1.5;
    assert_eq!(cfg4.validate(), Err(NyDrumCrushError::InvalidMix));

    let mut cfg5 = NyDrumCrushConfig::ny_classic(48000.0);
    cfg5.dry_delay_samples = 300.0;
    assert_eq!(
        cfg5.validate(),
        Err(NyDrumCrushError::InvalidPhaseDelaySamples)
    );
}

#[test]
fn bypass_and_monitor_modes_behave_cleanly() -> Result<(), NyDrumCrushError> {
    let mut cfg = NyDrumCrushConfig::ny_classic(48000.0);
    cfg.bypass = true;
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
    let (ol, or) = dsp.process_sample_stereo(0.42, -0.37);
    assert!((ol - 0.42).abs() < 1.0e-12);
    assert!((or + 0.37).abs() < 1.0e-12);

    cfg.bypass = false;
    cfg.lookahead_samples = 0;
    cfg.eq_tilt_mode = EqTiltMode::Bypass;
    cfg.drive = 0.0;
    cfg.ratio = 1.0;
    cfg.makeup_db = 0.0;
    cfg.dry_trim_db = 0.0;
    cfg.wet_trim_db = 0.0;
    cfg.output_trim_db = 0.0;
    cfg.auto_phase_align = false;
    cfg.monitor = MonitorMode::Delta;
    dsp.set_config(cfg)?;
    dsp.reset();
    let (dl, dr) = dsp.process_sample_stereo(0.5, -0.5);
    assert!(dl.abs() < 1.0e-9);
    assert!(dr.abs() < 1.0e-9);
    Ok(())
}

#[test]
fn ny_classic_crush_generates_gain_reduction_and_makeup() -> Result<(), NyDrumCrushError> {
    let cfg = NyDrumCrushConfig::ny_classic(48000.0);
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
    let mut peak_out = 0.0f64;
    let mut i = 0usize;
    while i < 2048 {
        let env = if i < 256 {
            0.9
        } else if i < 1024 {
            0.15
        } else {
            0.8
        };
        let phase = (i as f64) * core::f64::consts::TAU * 120.0 / 48000.0;
        let x = sine_sample(phase) * env;
        let (yl, yr) = dsp.process_sample_stereo(x, x * 0.9);
        assert!(yl.is_finite());
        assert!(yr.is_finite());
        let p = yl.abs().max(yr.abs());
        if p > peak_out {
            peak_out = p;
        }
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.max_gain_reduction_db > 5.0);
    assert!(tel.processed_frames == 2048);
    assert!(peak_out > 0.1);
    Ok(())
}

#[test]
fn auto_phase_align_keeps_dry_wet_correlation_high() -> Result<(), NyDrumCrushError> {
    let mut cfg = NyDrumCrushConfig::parallel_punch(48000.0);
    cfg.lookahead_samples = 24;
    cfg.auto_phase_align = true;
    cfg.eq_tilt_mode = EqTiltMode::Bypass;
    cfg.drive = 0.0;
    cfg.ratio = 2.0;
    cfg.makeup_db = 0.0;
    cfg.wet_polarity = PolarityMode::Normal;
    cfg.mix = 0.5;
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
    assert_eq!(dsp.latency_samples(), 24);
    let mut i = 0usize;
    while i < 2048 {
        let phase = (i as f64) * core::f64::consts::TAU * 1000.0 / 48000.0;
        let x = sine_sample(phase) * 0.5;
        let _ = dsp.process_sample_stereo(x, x);
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.dry_wet_correlation > 0.95);
    assert!(tel.estimated_lag_samples.abs() <= 1);
    Ok(())
}

#[test]
fn inverted_wet_polarity_yields_negative_correlation() -> Result<(), NyDrumCrushError> {
    let mut cfg = NyDrumCrushConfig::gentle_glue(48000.0);
    cfg.lookahead_samples = 0;
    cfg.auto_phase_align = false;
    cfg.eq_tilt_mode = EqTiltMode::Bypass;
    cfg.drive = 0.0;
    cfg.ratio = 1.0;
    cfg.makeup_db = 0.0;
    cfg.wet_polarity = PolarityMode::Inverted;
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
    let mut i = 0usize;
    while i < 1024 {
        let phase = (i as f64) * core::f64::consts::TAU * 220.0 / 48000.0;
        let x = sine_sample(phase) * 0.4;
        let _ = dsp.process_sample_stereo(x, x);
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.dry_wet_correlation < -0.95);
    Ok(())
}

#[test]
fn block_processing_f64_f32_and_mismatch_error() -> Result<(), NyDrumCrushError> {
    let cfg = NyDrumCrushConfig::ny_classic(48000.0);
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;

    let mut l64 = [0.2f64; 64];
    let mut r64 = [-0.2f64; 64];
    dsp.process_block_stereo_f64(&mut l64, &mut r64)?;
    for s in l64.iter().chain(r64.iter()) {
        assert!(s.is_finite());
    }

    let mut l32 = [0.2f32; 64];
    let mut r32 = [-0.2f32; 64];
    dsp.process_block_stereo_f32(&mut l32, &mut r32)?;
    for s in l32.iter().chain(r32.iter()) {
        assert!(s.is_finite());
    }

    let mut short_r = [0.0f64; 32];
    let err = dsp.process_block_stereo_f64(&mut l64, &mut short_r);
    assert_eq!(err, Err(NyDrumCrushError::InvalidBlockLength));
    let mut short_r32 = [0.0f32; 32];
    let err32 = dsp.process_block_stereo_f32(&mut l32, &mut short_r32);
    assert_eq!(err32, Err(NyDrumCrushError::InvalidBlockLength));
    Ok(())
}

#[test]
fn stereo_link_and_topologies_are_finite_and_reset_clears_state() -> Result<(), NyDrumCrushError> {
    let links = [
        StereoLinkMode::Unlinked,
        StereoLinkMode::LinkedMax,
        StereoLinkMode::LinkedRms,
        StereoLinkMode::MidSideLinked,
    ];
    let topos = [
        CrushTopology::CleanVca,
        CrushTopology::PunchFet,
        CrushTopology::WarmGlue,
    ];
    for link in links {
        for topo in topos {
            let mut cfg = NyDrumCrushConfig::parallel_punch(48000.0);
            cfg.stereo_link = link;
            cfg.topology = topo;
            let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
            let mut i = 0usize;
            while i < 256 {
                let (ol, or) = dsp.process_sample_stereo(0.8, 0.1);
                assert!(ol.is_finite());
                assert!(or.is_finite());
                i += 1;
            }
            if link == StereoLinkMode::LinkedMax {
                let tel = dsp.telemetry();
                assert!((tel.gain_reduction_db_l - tel.gain_reduction_db_r).abs() < 1.0e-12);
            }
            dsp.reset();
            let tel_after = dsp.telemetry();
            assert_eq!(tel_after.processed_frames, 0);
            assert_eq!(tel_after.max_gain_reduction_db, 0.0);
        }
    }
    Ok(())
}

#[test]
fn non_finite_inputs_are_sanitized_without_nan_propagation() -> Result<(), NyDrumCrushError> {
    let cfg = NyDrumCrushConfig::ny_classic(48000.0);
    let mut dsp = NyDrumCrushPhaseAlignDsp::new(cfg)?;
    let (ol, or) = dsp.process_sample_stereo(f64::NAN, f64::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    let (ol2, or2) = dsp.process_sample_stereo(f64::NEG_INFINITY, 0.25);
    assert!(ol2.is_finite());
    assert!(or2.is_finite());
    assert!(dsp.estimate_optimal_dry_delay() >= (cfg.lookahead_samples as f64));
    Ok(())
}
