use std::collections::BTreeSet;

use super::{
    ClipGainState, ClipId, ClipLoudnessMeasurement, ClipNormalizeConfig,
    ClipNormalizeOutcomeStatus, ClipNormalizeStore, GroupLinkMode, NormalizeError, NormalizeMode,
    TrackId, TruePeakPolicy, db_to_linear, estimate_true_peak_linear, linear_to_db,
    measure_buffer_mono,
};

fn make_sine(freq_hz: f64, amplitude: f64, sample_rate_hz: u32, duration_sec: f64) -> Vec<f64> {
    let frames = ((sample_rate_hz as f64) * duration_sec).round() as usize;
    let mut buf = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / (sample_rate_hz as f64);
        buf.push(amplitude * (2.0 * core::f64::consts::PI * freq_hz * t).sin());
    }
    buf
}

fn make_measurement(
    peak: f64,
    true_peak: f64,
    rms: f64,
    lufs: f64,
    is_silent: bool,
) -> ClipLoudnessMeasurement {
    ClipLoudnessMeasurement {
        sample_peak_dbfs: peak,
        true_peak_dbtp: true_peak,
        rms_dbfs: rms,
        integrated_lufs: lufs,
        crest_factor_db: (peak - rms).max(0.0),
        duration_frames: 48000,
        sample_rate_hz: 48000,
        channel_count: 1,
        is_silent,
    }
}

#[test]
fn db_linear_roundtrip_is_accurate() {
    for &db in &[-60.0, -24.0, -14.0, -6.0, -1.0, 0.0, 6.0, 12.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1e-6);
    }
}

#[test]
fn inter_sample_true_peak_exceeds_sample_peak() {
    let mut samples = Vec::new();
    for i in 0..64 {
        let phase = (i as f64) * core::f64::consts::FRAC_PI_2 + core::f64::consts::FRAC_PI_4;
        samples.push(0.70710678 * phase.sin());
    }
    let sample_peak = estimate_true_peak_linear(&samples, 1).ok();
    let true_peak = estimate_true_peak_linear(&samples, 4).ok();
    assert!(sample_peak.is_some());
    assert!(true_peak.is_some());
    if let (Some(sp), Some(tp)) = (sample_peak, true_peak) {
        assert!(tp > sp);
    }
}

#[test]
fn measure_buffer_detects_sine_and_silence() {
    let sine = make_sine(1000.0, 0.5, 48000, 1.0);
    let m = measure_buffer_mono(&sine, 48000, 4, -90.0);
    assert!(m.is_ok());
    if let Ok(measured) = m {
        assert!(!measured.is_silent);
        assert!((measured.sample_peak_dbfs - linear_to_db(0.5)).abs() < 0.05);
        assert!((measured.rms_dbfs - linear_to_db(0.5 / 2.0_f64.sqrt())).abs() < 0.05);
        assert!(measured.integrated_lufs < 0.0 && measured.integrated_lufs > -20.0);
    }

    let silence = vec![0.0_f64; 4800];
    let sm = measure_buffer_mono(&silence, 48000, 4, -90.0);
    assert!(sm.is_ok());
    if let Ok(measured) = sm {
        assert!(measured.is_silent);
    }
}

#[test]
fn sample_peak_normalize_hits_target_without_mutating_original() {
    let mut store = ClipNormalizeStore::new();
    let c1 = ClipGainState::new(
        ClipId(1),
        TrackId(10),
        String::from("人声片段"),
        make_measurement(-12.0, -11.5, -24.0, -23.0, false),
    );
    assert!(c1.is_ok());
    if let Ok(clip) = c1 {
        assert!(store.insert_clip(clip).is_ok());
    }

    let mut selected = BTreeSet::new();
    selected.insert(ClipId(1));
    let config = ClipNormalizeConfig {
        mode: NormalizeMode::SamplePeak { target_dbfs: -3.0 },
        true_peak: TruePeakPolicy {
            ceiling_dbtp: -1.0,
            oversample_factor: 4,
            clamp_on_exceed: true,
        },
        ..ClipNormalizeConfig::default()
    };

    let plan = store.apply_normalize(String::from("峰值归一化"), &selected, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.applied_count, 1);
        assert_eq!(p.summary.clamped_true_peak_count, 0);
        if let Some(item) = p.items.get(&ClipId(1)) {
            assert_eq!(item.status, ClipNormalizeOutcomeStatus::Applied);
            assert!((item.final_gain_db - 9.0).abs() < 1e-6);
            assert!((item.predicted_peak_dbfs - (-3.0)).abs() < 1e-6);
        }
    }
    if let Some(stored) = store.clip(ClipId(1)) {
        assert!((stored.original_gain_db - 0.0).abs() < 1e-6);
        assert!((stored.cumulative_gain_db - 9.0).abs() < 1e-6);
    }
}

#[test]
fn integrated_lufs_normalize_clamps_by_true_peak_ceiling() {
    let mut store = ClipNormalizeStore::new();
    let clip_res = ClipGainState::new(
        ClipId(2),
        TrackId(20),
        String::from("鼓组瞬态"),
        make_measurement(-8.0, -6.5, -24.0, -24.0, false),
    );
    assert!(clip_res.is_ok());
    if let Ok(clip) = clip_res {
        assert!(store.insert_clip(clip).is_ok());
    }

    let mut selected = BTreeSet::new();
    selected.insert(ClipId(2));
    let config = ClipNormalizeConfig {
        mode: NormalizeMode::IntegratedLufs { target_lufs: -14.0 },
        true_peak: TruePeakPolicy {
            ceiling_dbtp: -1.0,
            oversample_factor: 4,
            clamp_on_exceed: true,
        },
        ..ClipNormalizeConfig::default()
    };

    let plan = store.apply_normalize(String::from("响度归一化"), &selected, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.clamped_true_peak_count, 1);
        if let Some(item) = p.items.get(&ClipId(2)) {
            assert_eq!(item.status, ClipNormalizeOutcomeStatus::ClampedByTruePeak);
            assert!((item.requested_delta_db - 10.0).abs() < 1e-6);
            assert!((item.applied_delta_db - 5.5).abs() < 1e-6);
            assert!((item.true_peak_reduction_db - 4.5).abs() < 1e-6);
            assert!((item.predicted_true_peak_dbtp - (-1.0)).abs() < 1e-6);
            assert!(!item.exceeds_true_peak_ceiling);
        }
    }
}

#[test]
fn true_peak_policy_without_clamp_flags_exceed() {
    let mut store = ClipNormalizeStore::new();
    let clip_res = ClipGainState::new(
        ClipId(3),
        TrackId(20),
        String::from("贝斯片段"),
        make_measurement(-8.0, -6.5, -24.0, -24.0, false),
    );
    assert!(clip_res.is_ok());
    if let Ok(clip) = clip_res {
        assert!(store.insert_clip(clip).is_ok());
    }

    let mut selected = BTreeSet::new();
    selected.insert(ClipId(3));
    let config = ClipNormalizeConfig {
        mode: NormalizeMode::IntegratedLufs { target_lufs: -14.0 },
        true_peak: TruePeakPolicy {
            ceiling_dbtp: -1.0,
            oversample_factor: 4,
            clamp_on_exceed: false,
        },
        ..ClipNormalizeConfig::default()
    };

    let plan = store.preview_normalize(&selected, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        if let Some(item) = p.items.get(&ClipId(3)) {
            assert!(item.exceeds_true_peak_ceiling);
            assert!((item.applied_delta_db - 10.0).abs() < 1e-6);
        }
    }
}

#[test]
fn linked_relative_group_preserves_balance() {
    let mut store = ClipNormalizeStore::new();
    let c1 = ClipGainState::new(
        ClipId(11),
        TrackId(1),
        String::from("主唱"),
        make_measurement(-10.0, -9.5, -20.0, -18.0, false),
    );
    let c2 = ClipGainState::new(
        ClipId(12),
        TrackId(2),
        String::from("和声"),
        make_measurement(-16.0, -15.5, -26.0, -24.0, false),
    );
    assert!(c1.is_ok() && c2.is_ok());
    if let (Ok(a), Ok(b)) = (c1, c2) {
        assert!(store.insert_clip(a).is_ok());
        assert!(store.insert_clip(b).is_ok());
    }

    let mut selected = BTreeSet::new();
    selected.insert(ClipId(11));
    selected.insert(ClipId(12));
    let config = ClipNormalizeConfig {
        mode: NormalizeMode::IntegratedLufs { target_lufs: -14.0 },
        group_link: GroupLinkMode::LinkedRelative,
        true_peak: TruePeakPolicy {
            ceiling_dbtp: -1.0,
            oversample_factor: 4,
            clamp_on_exceed: true,
        },
        ..ClipNormalizeConfig::default()
    };

    let plan = store.apply_normalize(String::from("编组响度归一化"), &selected, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.common_group_delta_db, Some(4.0));
        let g1 = store.clip(ClipId(11)).map(|c| c.cumulative_gain_db);
        let g2 = store.clip(ClipId(12)).map(|c| c.cumulative_gain_db);
        assert_eq!(g1, Some(4.0));
        assert_eq!(g2, Some(4.0));
    }
}

#[test]
fn skips_silent_and_locked_clips_and_errors_when_no_skip() {
    let mut store = ClipNormalizeStore::new();
    let silent = ClipGainState::new(
        ClipId(21),
        TrackId(1),
        String::from("静音片段"),
        make_measurement(-120.0, -120.0, -120.0, -144.0, true),
    );
    let locked = ClipGainState::new(
        ClipId(22),
        TrackId(1),
        String::from("锁定片段"),
        make_measurement(-15.0, -14.5, -25.0, -24.0, false),
    );
    assert!(silent.is_ok() && locked.is_ok());
    if let (Ok(s), Ok(mut l)) = (silent, locked) {
        l.locked = true;
        assert!(store.insert_clip(s).is_ok());
        assert!(store.insert_clip(l).is_ok());
    }

    let mut selected = BTreeSet::new();
    selected.insert(ClipId(21));
    selected.insert(ClipId(22));
    let config = ClipNormalizeConfig::default();
    let plan = store.preview_normalize(&selected, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.skipped_silent_count, 1);
        assert_eq!(p.summary.skipped_locked_count, 1);
    }

    let mut strict_selected = BTreeSet::new();
    strict_selected.insert(ClipId(21));
    let strict_config = ClipNormalizeConfig {
        silence_skip: false,
        ..ClipNormalizeConfig::default()
    };
    assert_eq!(
        store.preview_normalize(&strict_selected, &strict_config),
        Err(NormalizeError::SilentClipMeasurement)
    );
}

#[test]
fn undo_redo_and_reset_are_exact() {
    let mut store = ClipNormalizeStore::new();
    let c1 = ClipGainState::new(
        ClipId(31),
        TrackId(1),
        String::from("吉他"),
        make_measurement(-18.0, -17.5, -28.0, -26.0, false),
    );
    assert!(c1.is_ok());
    if let Ok(clip) = c1 {
        assert!(store.insert_clip(clip).is_ok());
    }

    let initial = store.export_gain_table();
    let mut selected = BTreeSet::new();
    selected.insert(ClipId(31));
    let config = ClipNormalizeConfig {
        mode: NormalizeMode::Rms {
            target_dbfs: -18.0,
            compensate_crest_factor: false,
        },
        ..ClipNormalizeConfig::default()
    };

    assert!(
        store
            .apply_normalize(String::from("均方根归一化"), &selected, &config)
            .is_ok()
    );
    let after_apply = store.export_gain_table();
    assert_ne!(initial, after_apply);
    assert_eq!(store.revision().0, 1);

    assert!(store.undo_last().is_ok());
    assert_eq!(store.export_gain_table(), initial);
    assert_eq!(store.revision().0, 0);

    assert!(store.redo_last().is_ok());
    assert_eq!(store.export_gain_table(), after_apply);
    assert_eq!(store.revision().0, 1);

    assert!(
        store
            .reset_clips_gain(String::from("重置片段增益"), &selected)
            .is_ok()
    );
    assert_eq!(store.export_gain_table(), initial);
    assert_eq!(store.revision().0, 2);
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() {
    let err = NormalizeError::InvalidTruePeakCeiling;
    assert_eq!(err.to_string(), "真峰值上限超出允许范围");
    assert_eq!(
        NormalizeMode::IntegratedLufs { target_lufs: -14.0 }.label_zh(),
        "集成响度归一化"
    );
    assert_eq!(
        GroupLinkMode::LinkedRelative.label_zh(),
        "编组相对平衡归一化"
    );
    assert_eq!(
        ClipNormalizeOutcomeStatus::ClampedByTruePeak.label_zh(),
        "已按真峰值上限裁剪"
    );

    let bad_config = ClipNormalizeConfig {
        true_peak: TruePeakPolicy {
            ceiling_dbtp: -1.0,
            oversample_factor: 3,
            clamp_on_exceed: true,
        },
        ..ClipNormalizeConfig::default()
    };
    assert_eq!(
        bad_config.validate(),
        Err(NormalizeError::InvalidOversampleFactor)
    );

    let store = ClipNormalizeStore::new();
    let empty = BTreeSet::new();
    assert_eq!(
        store.preview_normalize(&empty, &ClipNormalizeConfig::default()),
        Err(NormalizeError::EmptySelection)
    );
}
