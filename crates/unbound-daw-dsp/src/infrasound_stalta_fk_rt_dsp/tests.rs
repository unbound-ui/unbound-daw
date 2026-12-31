use super::{
    InfrasoundDetectorConfig, InfrasoundStaltaFkRt, MAX_ARRAY_CHANNELS, MAX_DELAY_BUFFER_LEN,
    MAX_RT_TRIGGER_CAPACITY, TriggerConfigError,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    for (idx, slot) in buf.iter_mut().enumerate() {
        let phase = core::f32::consts::TAU * freq_hz * (idx as f32) / sample_rate_hz;
        *slot = amp * phase.sin();
    }
}

fn trigger_one_event(detector: &mut InfrasoundStaltaFkRt) {
    let burst_len = 32_usize;
    let quiet_len = 480_usize;
    let mut burst = [0.0_f32; 32];
    fill_sine(&mut burst, 4.0, 100.0, 2.0);
    let burst_refs = [
        burst.as_slice(),
        burst.as_slice(),
        burst.as_slice(),
        burst.as_slice(),
    ];
    let _ = detector.process_frame_block(&burst_refs);

    let quiet = [0.0_f32; 480];
    let quiet_refs = [
        quiet.as_slice(),
        quiet.as_slice(),
        quiet.as_slice(),
        quiet.as_slice(),
    ];
    let _ = quiet_len;
    let _ = burst_len;
    let _ = detector.process_frame_block(&quiet_refs);
}

#[test]
fn rt_stalta_zero_alloc_guard() -> Result<(), TriggerConfigError> {
    let cfg = InfrasoundDetectorConfig {
        sample_rate_hz: 100.0,
        channel_count: 4,
        bandpass_low_hz: 0.05,
        bandpass_high_hz: 12.0,
        sta_samples: 8,
        lta_samples: 128,
        trigger_ratio: 3.0,
        detrigger_ratio: 1.5,
        min_event_samples: 1,
        array_spacing_m: 120.0,
    };
    let mut detector = InfrasoundStaltaFkRt::new(cfg)?;

    let mut ch_bufs = [[0.0_f32; 64]; MAX_ARRAY_CHANNELS];
    for (ch, buf) in ch_bufs.iter_mut().enumerate() {
        fill_sine(buf, 3.0 + (ch as f32) * 0.2, 100.0, 0.5);
    }
    let refs: [&[f32]; 4] = [&ch_bufs[0], &ch_bufs[1], &ch_bufs[2], &ch_bufs[3]];

    let telemetry = assert_no_alloc(|| {
        let mut last = detector.telemetry();
        for _ in 0..8 {
            last = detector.process_frame_block(&refs);
            let _ = detector.pop_trigger();
        }
        last
    });
    assert!(telemetry.stalta_ratio.is_finite());
    assert!(telemetry.rms_amplitude.is_finite());
    assert!(telemetry.coherence_score.is_finite());
    assert!(telemetry.azimuth_deg.is_finite());
    assert!(telemetry.slowness_s_per_km.is_finite());

    let mut overflow_detector = InfrasoundStaltaFkRt::new(cfg)?;
    assert_no_alloc(|| {
        for _ in 0..(MAX_RT_TRIGGER_CAPACITY + 10) {
            trigger_one_event(&mut overflow_detector);
        }
    });
    let after = overflow_detector.telemetry();
    assert_eq!(after.queued_trigger_count, MAX_RT_TRIGGER_CAPACITY as u32);
    assert!(after.dropped_trigger_count > 0);
    let first_drop = after.dropped_trigger_count;
    trigger_one_event(&mut overflow_detector);
    let after_more = overflow_detector.telemetry();
    assert!(after_more.dropped_trigger_count >= first_drop);
    assert!(overflow_detector.pop_trigger().is_some());
    Ok(())
}

#[test]
fn rt_stalta_hysteresis_and_reset() -> Result<(), TriggerConfigError> {
    let mut cfg = InfrasoundDetectorConfig::default();
    cfg.sample_rate_hz = 0.0;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidSampleRate)
    );
    assert!(
        !TriggerConfigError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    cfg = InfrasoundDetectorConfig::default();
    cfg.channel_count = 0;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidChannelCount)
    );
    cfg.channel_count = MAX_ARRAY_CHANNELS + 1;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidChannelCount)
    );

    cfg = InfrasoundDetectorConfig::default();
    cfg.sta_samples = 200;
    cfg.lta_samples = 200;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidWindowLength)
    );

    cfg = InfrasoundDetectorConfig::default();
    cfg.trigger_ratio = 1.5;
    cfg.detrigger_ratio = 1.5;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidHysteresis)
    );

    cfg = InfrasoundDetectorConfig::default();
    cfg.bandpass_low_hz = 15.0;
    cfg.bandpass_high_hz = 12.0;
    assert_eq!(
        InfrasoundStaltaFkRt::new(cfg).err(),
        Some(TriggerConfigError::InvalidBandpass)
    );

    cfg = InfrasoundDetectorConfig::default();
    cfg.sta_samples = 8;
    cfg.lta_samples = 128;
    cfg.trigger_ratio = 3.0;
    cfg.detrigger_ratio = 1.5;
    cfg.min_event_samples = 1;
    let mut detector = InfrasoundStaltaFkRt::new(cfg)?;
    trigger_one_event(&mut detector);
    assert!(detector.telemetry().queued_trigger_count >= 1);

    let nan_buf = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.0];
    let nan_refs = [
        nan_buf.as_slice(),
        nan_buf.as_slice(),
        nan_buf.as_slice(),
        nan_buf.as_slice(),
    ];
    let sanitized = detector.process_frame_block(&nan_refs);
    assert!(sanitized.stalta_ratio.is_finite());
    assert!(sanitized.rms_amplitude.is_finite());
    assert!(sanitized.coherence_score.is_finite());

    detector.reset();
    let reset_tel = detector.telemetry();
    assert_eq!(reset_tel.stalta_ratio, 0.0);
    assert_eq!(reset_tel.rms_amplitude, 0.0);
    assert_eq!(reset_tel.coherence_score, 0.0);
    assert_eq!(reset_tel.azimuth_deg, 0.0);
    assert_eq!(reset_tel.in_trigger, false);
    assert_eq!(reset_tel.queued_trigger_count, 0);
    assert_eq!(reset_tel.dropped_trigger_count, 0);
    assert!(detector.pop_trigger().is_none());
    assert!(MAX_DELAY_BUFFER_LEN >= 64);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("infrasound_stalta_fk_rt_dsp");
    let slash_pair = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let forbidden_tokens = [
        slash_pair,
        block_open,
        block_close,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();

    let mut checked = 0_usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        for token in &forbidden_tokens {
            assert!(
                !text.contains(token.as_str()),
                "源码卫生检查失败：{:?} 包含禁用标记 {}",
                path,
                token
            );
        }
        for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
            assert_ne!(
                word,
                reserved_kw.as_str(),
                "源码卫生检查失败：{:?} 使用保留字 {}",
                path,
                reserved_kw
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
    Ok(())
}
