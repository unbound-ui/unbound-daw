use super::{
    BUBBLE_BAND_HIGH_HZ, BUBBLE_BAND_LOW_HZ, CRYOSEISM_BAND_HIGH_HZ, CRYOSEISM_BAND_LOW_HZ,
    CryoseismBubbleFrameMetrics, IceBubbleCryoseismRtProcessor, IceBubbleDspError,
    RT_RING_CAPACITY, sanitize_f32,
};
use assert_no_alloc::assert_no_alloc;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

fn is_non_subnormal_finite(value: f32) -> bool {
    value.is_finite() && (value == 0.0 || value.abs() >= f32::MIN_POSITIVE)
}

#[test]
fn zero_alloc_process_block_deterministic() {
    let mut proc_a = IceBubbleCryoseismRtProcessor::new(48_000.0);
    let mut proc_b = IceBubbleCryoseismRtProcessor::new(48_000.0);
    let mut block_a = [0.0_f32; 256];
    let mut block_b = [0.0_f32; 256];
    for idx in 0..256 {
        let t = (idx as f32) / 48_000.0;
        let sample = 0.4 * (TAU * 35.0 * t).sin() + 0.25 * (TAU * 2_400.0 * t).sin();
        block_a[idx] = sample;
        block_b[idx] = sample;
    }

    let mut metrics_a = CryoseismBubbleFrameMetrics::zeroed();
    let mut metrics_b = CryoseismBubbleFrameMetrics::zeroed();
    assert_no_alloc(|| {
        metrics_a = proc_a.process_block_in_place(&mut block_a);
        metrics_b = proc_b.process_block_in_place(&mut block_b);
    });

    assert_eq!(metrics_a, metrics_b);
    assert_eq!(block_a, block_b);
    assert!(metrics_a.cryoseism_rms > 0.0);
    assert!(metrics_a.bubble_band_rms > 0.0);
    assert!(is_non_subnormal_finite(proc_a.current_ring_mean_energy()));
    assert!(proc_a.current_ring_mean_energy() > 0.0);
}

#[test]
fn cryoseism_impulse_triggers_alert() {
    let sr = 4_000.0_f32;
    let mut processor = IceBubbleCryoseismRtProcessor::new(sr);
    processor.set_thresholds(6.0, 3.5);

    let mut quiet = [0.0_f32; 1_024];
    for (idx, sample) in quiet.iter_mut().enumerate() {
        let t = (idx as f32) / sr;
        *sample = 0.005 * (TAU * 25.0 * t).sin();
    }
    let quiet_metrics = processor.process_block_in_place(&mut quiet);
    assert!(!quiet_metrics.impulsive_cryoseism_triggered);

    let mut triggered = false;
    let mut impulse = [0.0_f32; 256];
    for (idx, sample) in impulse.iter_mut().enumerate() {
        let t = (idx as f32) / sr;
        *sample = 0.85 * (TAU * 35.0 * t).sin();
        let m = processor.process_sample(*sample);
        if m.impulsive_cryoseism_triggered {
            triggered = true;
        }
    }
    assert!(triggered);
}

#[test]
fn bubble_band_detects_burst() {
    let sr = 48_000.0_f32;
    let mut processor = IceBubbleCryoseismRtProcessor::new(sr);
    processor.set_thresholds(6.0, 2.5);

    let mut burst = [0.0_f32; 1_024];
    for (idx, sample) in burst.iter_mut().enumerate() {
        let t = (idx as f32) / sr;
        let carrier = (TAU * 3_200.0 * t).sin();
        *sample = if (200..232).contains(&idx) {
            0.9 * carrier
        } else {
            0.002 * carrier
        };
    }

    let mut detected = false;
    let mut peak_minnaert = 0.0_f32;
    for sample in burst {
        let m = processor.process_sample(sample);
        if m.bubble_burst_detected {
            detected = true;
        }
        if m.estimated_minnaert_freq_hz > peak_minnaert {
            peak_minnaert = m.estimated_minnaert_freq_hz;
        }
    }
    assert!(detected);
    assert!(peak_minnaert >= BUBBLE_BAND_LOW_HZ);
    assert!(peak_minnaert <= BUBBLE_BAND_HIGH_HZ);
}

#[test]
fn reset_clears_state() {
    let mut processor = IceBubbleCryoseismRtProcessor::new(48_000.0);
    let mut samples = [0.5_f32; RT_RING_CAPACITY];
    let before = processor.process_block_in_place(&mut samples);
    assert!(before.cryoseism_rms > 0.0 || before.bubble_band_rms > 0.0);
    assert!(processor.current_ring_mean_energy() > 0.0);

    processor.reset();
    assert_eq!(processor.current_ring_mean_energy(), 0.0);
    let after = processor.process_sample(0.0);
    assert_eq!(after.cryoseism_rms, 0.0);
    assert_eq!(after.low_band_rms, 0.0);
    assert_eq!(after.high_band_rms, 0.0);
    assert_eq!(after.bubble_band_rms, 0.0);
    assert_eq!(after.bubble_crest_factor, 0.0);
    assert_eq!(after.energy_ratio_low_high, 0.0);
    assert_eq!(after.estimated_minnaert_freq_hz, 0.0);
    assert!(!after.impulsive_cryoseism_triggered);
    assert!(!after.bubble_burst_detected);
}

#[test]
fn sanitizes_nan_inf_and_subnormals() {
    let subnormal = f32::from_bits(1);
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f32(subnormal), 0.0);
    assert_eq!(sanitize_f32(-subnormal), 0.0);

    let mut processor = IceBubbleCryoseismRtProcessor::new(48_000.0);
    let mut dirty = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        -subnormal,
        0.25,
        -0.25,
    ];
    let metrics = processor.process_block_in_place(&mut dirty);
    for &sample in &dirty {
        assert!(is_non_subnormal_finite(sample));
    }
    assert!(is_non_subnormal_finite(metrics.cryoseism_rms));
    assert!(is_non_subnormal_finite(metrics.low_band_rms));
    assert!(is_non_subnormal_finite(metrics.high_band_rms));
    assert!(is_non_subnormal_finite(metrics.bubble_band_rms));
    assert!(is_non_subnormal_finite(metrics.bubble_crest_factor));
    assert!(is_non_subnormal_finite(metrics.energy_ratio_low_high));
    assert!(is_non_subnormal_finite(metrics.estimated_minnaert_freq_hz));
    assert!(is_non_subnormal_finite(
        processor.current_ring_mean_energy()
    ));
    const { assert!(CRYOSEISM_BAND_LOW_HZ < CRYOSEISM_BAND_HIGH_HZ) };
}

#[test]
fn error_messages_zh_non_empty() {
    assert_eq!(
        IceBubbleCryoseismRtProcessor::try_new(f32::NAN).err(),
        Some(IceBubbleDspError::InvalidSampleRate)
    );
    assert_eq!(
        IceBubbleCryoseismRtProcessor::try_new(4.0).err(),
        Some(IceBubbleDspError::InvalidSampleRate)
    );
    let mut processor = IceBubbleCryoseismRtProcessor::new(48_000.0);
    assert_eq!(
        processor.try_set_thresholds(0.0, 2.0),
        Err(IceBubbleDspError::InvalidThreshold)
    );
    assert_eq!(
        processor.try_set_thresholds(2.0, -1.0),
        Err(IceBubbleDspError::InvalidThreshold)
    );
    for err in [
        IceBubbleDspError::InvalidSampleRate,
        IceBubbleDspError::InvalidThreshold,
    ] {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ice_bubble_cryoseism_rt_dsp");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let gen_kw = concat!("g", "en");

    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let mut checked_files = 0_usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        let name = path.display();
        for token in forbidden_tokens {
            if content.contains(token) {
                return Err(format!("文件 {name} 命中禁用标记 {token}"));
            }
        }
        for raw_word in content.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if raw_word == gen_kw {
                return Err(format!("文件 {name} 命中保留关键字 {gen_kw}"));
            }
        }
        checked_files += 1;
    }
    assert!(checked_files >= 4);
    Ok(())
}
