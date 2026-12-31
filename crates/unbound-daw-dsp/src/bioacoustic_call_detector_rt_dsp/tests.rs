use super::{
    BioacousticCallDetectorRt, CallDetectorConfig, CallEventClass, DetectorConfigError,
    MAX_CALL_BANDS, MAX_RT_EVENT_CAPACITY,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn append_sine(out: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    for (idx, slot) in out.iter_mut().enumerate() {
        let t = (idx as f32) / sample_rate_hz;
        *slot = amp * (core::f32::consts::TAU * freq_hz * t).sin();
    }
}

#[test]
fn rt_detector_zero_alloc_guard() -> Result<(), DetectorConfigError> {
    let mut cfg = CallDetectorConfig::default();
    cfg.min_event_samples = 64;
    cfg.snr_trigger_db = 6.0;
    cfg.snr_release_db = 2.0;
    cfg.noise_floor_attack_coeff = 0.0001;
    let mut detector = BioacousticCallDetectorRt::new(cfg)?;

    let mut pulse = [0.0_f32; 256];
    append_sine(&mut pulse, 4_000.0, cfg.sample_rate_hz, 0.45);
    let silence = [0.0_f32; 1024];

    let telemetry = assert_no_alloc(|| {
        let mut last = detector.telemetry();
        for _ in 0..(MAX_RT_EVENT_CAPACITY + 12) {
            let _ = detector.process_block(&pulse);
            last = detector.process_block(&silence);
        }
        last
    });

    assert!(telemetry.biophony_rms.is_finite());
    assert!(telemetry.anthrophony_rms.is_finite());
    assert!(telemetry.noise_floor_rms.is_finite());
    assert!(telemetry.estimated_ndsi >= -1.0 && telemetry.estimated_ndsi <= 1.0);
    assert_eq!(telemetry.active_event_count as usize, MAX_RT_EVENT_CAPACITY);
    assert!(telemetry.dropped_event_count > 0);

    let prev_dropped = telemetry.dropped_event_count;
    let after_more = assert_no_alloc(|| {
        let _ = detector.process_block(&pulse);
        detector.process_block(&silence)
    });
    assert!(after_more.dropped_event_count >= prev_dropped);

    let mut popped = 0_usize;
    let drain_ok = assert_no_alloc(|| {
        while let Some(ev) = detector.pop_event() {
            assert!(ev.duration_samples >= cfg.min_event_samples);
            assert!(ev.peak_snr_db.is_finite());
            popped += 1;
        }
        true
    });
    assert!(drain_ok);
    assert_eq!(popped, MAX_RT_EVENT_CAPACITY);
    assert!(detector.pop_event().is_none());
    Ok(())
}

#[test]
fn rt_detector_hysteresis_and_reset() -> Result<(), DetectorConfigError> {
    assert_eq!(MAX_CALL_BANDS, 16);
    assert_eq!(MAX_RT_EVENT_CAPACITY, 64);

    let mut bad_sr = CallDetectorConfig::default();
    bad_sr.sample_rate_hz = 0.0;
    assert_eq!(
        BioacousticCallDetectorRt::new(bad_sr).err(),
        Some(DetectorConfigError::InvalidSampleRate)
    );
    assert!(
        !DetectorConfigError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    let mut bad_band = CallDetectorConfig::default();
    bad_band.biophony_high_hz = 25_000.0;
    assert_eq!(
        BioacousticCallDetectorRt::new(bad_band).err(),
        Some(DetectorConfigError::InvalidBandRange)
    );
    assert!(
        !DetectorConfigError::InvalidBandRange
            .message_zh()
            .is_empty()
    );

    let mut bad_hyst = CallDetectorConfig::default();
    bad_hyst.snr_trigger_db = 4.0;
    bad_hyst.snr_release_db = 4.0;
    assert_eq!(
        BioacousticCallDetectorRt::new(bad_hyst).err(),
        Some(DetectorConfigError::InvalidHysteresis)
    );
    assert!(
        !DetectorConfigError::InvalidHysteresis
            .message_zh()
            .is_empty()
    );

    let mut bad_dur = CallDetectorConfig::default();
    bad_dur.min_event_samples = 0;
    assert_eq!(
        BioacousticCallDetectorRt::new(bad_dur).err(),
        Some(DetectorConfigError::InvalidMinDuration)
    );
    assert!(
        !DetectorConfigError::InvalidMinDuration
            .message_zh()
            .is_empty()
    );

    let mut cfg = CallDetectorConfig::default();
    cfg.min_event_samples = 240;
    let mut detector = BioacousticCallDetectorRt::new(cfg)?;

    let mut tone = [0.0_f32; 960];
    append_sine(&mut tone, 3_500.0, cfg.sample_rate_hz, 0.5);
    let silence = [0.0_f32; 1_536];
    let _ = detector.process_block(&tone);
    let _ = detector.process_block(&silence);

    let event = detector.pop_event();
    assert!(event.is_some());
    if let Some(ev) = event {
        assert!(ev.duration_samples >= cfg.min_event_samples);
        assert!(ev.peak_freq_hz >= cfg.biophony_low_hz && ev.peak_freq_hz <= cfg.biophony_high_hz);
        assert_ne!(ev.class, CallEventClass::AnthrophonyHum);
    }

    let _ = detector.process_block(&tone);
    detector.reset();
    let t = detector.telemetry();
    assert_eq!(t.biophony_rms, 0.0);
    assert_eq!(t.anthrophony_rms, 0.0);
    assert_eq!(t.active_event_count, 0);
    assert_eq!(t.dropped_event_count, 0);
    assert!((t.noise_floor_rms - 1.0e-4).abs() < 1.0e-6);
    assert!(detector.pop_event().is_none());
    Ok(())
}

#[test]
fn rt_detector_ndsi_polarity_and_sanitize() -> Result<(), DetectorConfigError> {
    let cfg = CallDetectorConfig::default();
    let mut detector = BioacousticCallDetectorRt::new(cfg)?;

    let mut bio_block = [0.0_f32; 2048];
    append_sine(&mut bio_block, 4_500.0, cfg.sample_rate_hz, 0.4);
    let bio_tel = detector.process_block(&bio_block);
    assert!(bio_tel.estimated_ndsi > 0.2);

    detector.reset();
    let mut anthro_block = [0.0_f32; 2048];
    append_sine(&mut anthro_block, 1_400.0, cfg.sample_rate_hz, 0.4);
    let anthro_tel = detector.process_block(&anthro_block);
    assert!(anthro_tel.estimated_ndsi < -0.2);

    let bad = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        -1.0e-30,
    ];
    let safe_tel = detector.process_block(&bad);
    assert!(safe_tel.biophony_rms.is_finite());
    assert!(safe_tel.anthrophony_rms.is_finite());
    assert!(safe_tel.noise_floor_rms.is_finite());
    assert!(safe_tel.estimated_ndsi.is_finite());
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bioacoustic_call_detector_rt_dsp");
    let forbidden_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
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
    let gen_kw = ["g", "en"].concat();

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
                gen_kw.as_str(),
                "源码卫生检查失败：{:?} 使用保留字 {}",
                path,
                gen_kw
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
    Ok(())
}
