use super::{
    BarBeat, MAX_BPM, MAX_POWER_EXPONENT, MAX_SAMPLE_RATE_HZ, MIN_BPM, MIN_POWER_EXPONENT,
    MIN_SAMPLE_RATE_HZ, TEMPO_MAP_WARP_SCHEMA_VERSION_V1, TempoCurveKind, TempoMapError,
    TempoMapWarpSpec, TempoPoint, TimeSignatureChange, WarpAnchor, fnv1a_64, fnv1a_64_hex,
};

type TestResult = Result<(), String>;

fn assert_near(actual: f64, expected: f64, tol: f64, label: &str) -> TestResult {
    let diff = (actual - expected).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "{label}: 实际值 {actual} 与期望值 {expected} 偏差 {diff} 超过容差 {tol}"
        ))
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn sample_spec() -> Result<TempoMapWarpSpec, TempoMapError> {
    TempoMapWarpSpec::new(
        48_000,
        vec![
            TempoPoint {
                beat: 0.0,
                bpm: 120.0,
                curve: TempoCurveKind::Step,
            },
            TempoPoint {
                beat: 4.0,
                bpm: 120.0,
                curve: TempoCurveKind::Linear,
            },
            TempoPoint {
                beat: 12.0,
                bpm: 180.0,
                curve: TempoCurveKind::SmoothStep,
            },
            TempoPoint {
                beat: 20.0,
                bpm: 90.0,
                curve: TempoCurveKind::Power { exponent: 2.0 },
            },
            TempoPoint {
                beat: 28.0,
                bpm: 150.0,
                curve: TempoCurveKind::Step,
            },
        ],
        vec![
            TimeSignatureChange {
                bar: 1,
                numerator: 4,
                denominator: 4,
            },
            TimeSignatureChange {
                bar: 3,
                numerator: 3,
                denominator: 4,
            },
            TimeSignatureChange {
                bar: 5,
                numerator: 6,
                denominator: 8,
            },
            TimeSignatureChange {
                bar: 7,
                numerator: 7,
                denominator: 8,
            },
        ],
        vec![
            WarpAnchor {
                id: 1,
                beat: 0.0,
                sample_frame: 0.0,
                locked: true,
            },
            WarpAnchor {
                id: 2,
                beat: 4.0,
                sample_frame: 96_000.0,
                locked: false,
            },
            WarpAnchor {
                id: 3,
                beat: 12.0,
                sample_frame: 251_736.0,
                locked: true,
            },
        ],
    )
}

#[test]
fn constant_tempo_bidirectional_zero_drift() -> TestResult {
    let spec = TempoMapWarpSpec::new(
        48_000,
        vec![TempoPoint {
            beat: 0.0,
            bpm: 120.0,
            curve: TempoCurveKind::Step,
        }],
        vec![TimeSignatureChange {
            bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        Vec::new(),
    )
    .map_err(|e| e.to_string())?;

    for step in 0..=4000 {
        let beat = (step as f64) * 0.25;
        let frames = spec.beats_to_frames(beat).map_err(|e| e.to_string())?;
        let expected_frames = beat * 24_000.0;
        assert_near(frames, expected_frames, 1e-9, "定速拍子转采样帧")?;
        let back = spec.frames_to_beats(frames).map_err(|e| e.to_string())?;
        assert_near(back, beat, 1e-11, "定速采样帧回转拍子")?;
    }
    let frame_rounded = spec
        .beats_to_frame_rounded(10.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(frame_rounded, 240_000);
    let back_u64 = spec
        .frames_u64_to_beats(frame_rounded)
        .map_err(|e| e.to_string())?;
    assert_near(back_u64, 10.0, 1e-12, "整数帧回转拍子")?;
    Ok(())
}

#[test]
fn mixed_curves_bidirectional_roundtrip_is_drift_free() -> TestResult {
    let spec = sample_spec().map_err(|e| e.to_string())?;

    let mut beat = 0.0;
    while beat <= 40.0 {
        let sec = spec.beats_to_seconds(beat).map_err(|e| e.to_string())?;
        let back_from_sec = spec.seconds_to_beats(sec).map_err(|e| e.to_string())?;
        assert_near(back_from_sec, beat, 1e-10, "混合曲线秒拍往返")?;

        let frame = spec.beats_to_frames(beat).map_err(|e| e.to_string())?;
        let back_from_frame = spec.frames_to_beats(frame).map_err(|e| e.to_string())?;
        assert_near(back_from_frame, beat, 1e-10, "混合曲线帧拍往返")?;
        beat += 0.125;
    }

    let linear_sec_end = spec.beats_to_seconds(12.0).map_err(|e| e.to_string())?;
    let expected_linear_seg = (60.0 * 8.0 / 60.0) * (180.0_f64 / 120.0_f64).ln();
    assert_near(
        linear_sec_end,
        2.0 + expected_linear_seg,
        1e-12,
        "线性段解析积分",
    )?;
    assert_near(
        spec.bpm_at_beat(8.0).map_err(|e| e.to_string())?,
        150.0,
        1e-12,
        "线性段中点 BPM",
    )?;
    assert_near(
        spec.bpm_at_beat(16.0).map_err(|e| e.to_string())?,
        135.0,
        1e-12,
        "SmoothStep 中点 BPM",
    )?;
    assert_near(
        spec.bpm_at_beat(24.0).map_err(|e| e.to_string())?,
        105.0,
        1e-12,
        "Power(2.0) 中点 BPM",
    )?;
    Ok(())
}

#[test]
fn near_constant_linear_ramp_avoids_cancellation() -> TestResult {
    let spec = TempoMapWarpSpec::new(
        44_100,
        vec![
            TempoPoint {
                beat: 0.0,
                bpm: 120.0,
                curve: TempoCurveKind::Linear,
            },
            TempoPoint {
                beat: 16.0,
                bpm: 120.000_005,
                curve: TempoCurveKind::Step,
            },
        ],
        vec![TimeSignatureChange {
            bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        Vec::new(),
    )
    .map_err(|e| e.to_string())?;

    let sec = spec.beats_to_seconds(8.0).map_err(|e| e.to_string())?;
    assert_near(sec, 4.0, 1e-6, "微小线性斜率防相消")?;
    let back = spec.seconds_to_beats(sec).map_err(|e| e.to_string())?;
    assert_near(back, 8.0, 1e-10, "微小线性斜率逆向")?;
    Ok(())
}

#[test]
fn multi_time_signature_conversions_and_validation() -> TestResult {
    let spec = sample_spec().map_err(|e| e.to_string())?;

    let b_bar1 = spec
        .bar_beat_to_beat(BarBeat { bar: 1, beat: 1.0 })
        .map_err(|e| e.to_string())?;
    assert_near(b_bar1, 0.0, 1e-12, "1.1 绝对拍")?;

    let b_bar3 = spec
        .bar_beat_to_beat(BarBeat { bar: 3, beat: 1.0 })
        .map_err(|e| e.to_string())?;
    assert_near(b_bar3, 8.0, 1e-12, "3.1 绝对拍")?;

    let b_bar5 = spec
        .bar_beat_to_beat(BarBeat { bar: 5, beat: 1.0 })
        .map_err(|e| e.to_string())?;
    assert_near(b_bar5, 14.0, 1e-12, "5.1 绝对拍")?;

    let b_bar7 = spec
        .bar_beat_to_beat(BarBeat { bar: 7, beat: 1.0 })
        .map_err(|e| e.to_string())?;
    assert_near(b_bar7, 20.0, 1e-12, "7.1 绝对拍")?;

    let b_bar8_mid = spec
        .bar_beat_to_beat(BarBeat { bar: 8, beat: 2.5 })
        .map_err(|e| e.to_string())?;
    assert_near(b_bar8_mid, 25.0, 1e-12, "8.2.5 绝对拍")?;

    let back = spec
        .beat_to_bar_beat(b_bar8_mid)
        .map_err(|e| e.to_string())?;
    assert_eq!(back.bar, 8);
    assert_near(back.beat, 2.5, 1e-12, "绝对拍回转 8.2.5")?;

    let err_no_bar1 = TempoMapWarpSpec::new(
        48_000,
        vec![TempoPoint {
            beat: 0.0,
            bpm: 120.0,
            curve: TempoCurveKind::Step,
        }],
        vec![TimeSignatureChange {
            bar: 2,
            numerator: 4,
            denominator: 4,
        }],
        Vec::new(),
    );
    assert!(matches!(
        err_no_bar1,
        Err(TempoMapError::TimeSignatureMustStartAtBarOne { found_bar: 2 })
    ));

    let err_bad_den = TempoMapWarpSpec::new(
        48_000,
        vec![TempoPoint {
            beat: 0.0,
            bpm: 120.0,
            curve: TempoCurveKind::Step,
        }],
        vec![TimeSignatureChange {
            bar: 1,
            numerator: 4,
            denominator: 3,
        }],
        Vec::new(),
    );
    assert!(matches!(
        err_bad_den,
        Err(TempoMapError::InvalidTimeSignatureDenominator {
            index: 0,
            denominator: 3
        })
    ));

    let err_dup_bar = TempoMapWarpSpec::new(
        48_000,
        vec![TempoPoint {
            beat: 0.0,
            bpm: 120.0,
            curve: TempoCurveKind::Step,
        }],
        vec![
            TimeSignatureChange {
                bar: 1,
                numerator: 4,
                denominator: 4,
            },
            TimeSignatureChange {
                bar: 1,
                numerator: 3,
                denominator: 4,
            },
        ],
        Vec::new(),
    );
    assert!(matches!(
        err_dup_bar,
        Err(TempoMapError::TimeSignatureBarsNotStrictlyIncreasing { index: 1, bar: 1 })
    ));

    let err_out_bar_beat = spec.bar_beat_to_beat(BarBeat { bar: 3, beat: 4.0 });
    assert!(matches!(
        err_out_bar_beat,
        Err(TempoMapError::InvalidBarBeat { bar: 3, .. })
    ));
    Ok(())
}

#[test]
fn warp_anchor_locking_and_drift_report() -> TestResult {
    let mut spec = sample_spec().map_err(|e| e.to_string())?;

    let err_lock_update = spec.update_anchor_position(1, 0.5, 1000.0);
    assert!(matches!(
        err_lock_update,
        Err(TempoMapError::AnchorLocked { id: 1 })
    ));
    let err_lock_remove = spec.remove_anchor(3);
    assert!(matches!(
        err_lock_remove,
        Err(TempoMapError::AnchorLocked { id: 3 })
    ));

    spec.update_anchor_position(2, 4.5, 108_000.0)
        .map_err(|e| e.to_string())?;
    let interp_frame = spec.beat_to_source_frame(4.5).map_err(|e| e.to_string())?;
    assert_near(interp_frame, 108_000.0, 1e-9, "锚点拍转帧")?;
    let interp_beat = spec
        .source_frame_to_beat(108_000.0)
        .map_err(|e| e.to_string())?;
    assert_near(interp_beat, 4.5, 1e-9, "锚点帧转拍")?;

    let bad_order = spec.update_anchor_position(2, 13.0, 108_000.0);
    assert!(matches!(
        bad_order,
        Err(TempoMapError::WarpAnchorsNotStrictlyIncreasing {
            index: 2,
            field: "beat"
        })
    ));
    assert_near(spec.warp_anchors()[1].beat, 4.5, 1e-12, "失败回滚锚点拍")?;

    spec.set_anchor_locked(2, true).map_err(|e| e.to_string())?;
    assert_eq!(spec.clear_unlocked_anchors(), 0);
    spec.set_anchor_locked(2, false)
        .map_err(|e| e.to_string())?;
    assert_eq!(spec.clear_unlocked_anchors(), 1);
    assert_eq!(spec.warp_anchors().len(), 2);

    let report = spec
        .verify_anchor_alignment(10.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.items.len(), 2);
    assert!(report.items[0].within_tolerance);
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_fnv1a_digest() -> TestResult {
    let spec = sample_spec().map_err(|e| e.to_string())?;
    let json1 = spec.to_deterministic_json();
    let digest1 = spec.content_digest();
    let digest_hex1 = spec.content_digest_hex();

    assert_eq!(digest1, fnv1a_64(json1.as_bytes()));
    assert_eq!(digest_hex1, fnv1a_64_hex(json1.as_bytes()));
    assert_eq!(digest_hex1.len(), 16);

    let parsed = TempoMapWarpSpec::from_json(&json1).map_err(|e| e.to_string())?;
    assert_eq!(parsed.schema_version(), TEMPO_MAP_WARP_SCHEMA_VERSION_V1);
    let json2 = parsed.to_deterministic_json();
    assert_eq!(json1, json2);
    assert_eq!(parsed.content_digest(), digest1);

    let neg_zero_spec = TempoMapWarpSpec::new(
        48_000,
        vec![TempoPoint {
            beat: -0.0,
            bpm: 120.0,
            curve: TempoCurveKind::Step,
        }],
        vec![TimeSignatureChange {
            bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        vec![WarpAnchor {
            id: 1,
            beat: -0.0,
            sample_frame: -0.0,
            locked: false,
        }],
    )
    .map_err(|e| e.to_string())?;
    assert!(!neg_zero_spec.to_deterministic_json().contains("-0.0"));

    let mut modified_points = spec.tempo_points().to_vec();
    modified_points[0].bpm = 121.0;
    let modified = TempoMapWarpSpec::new(
        spec.sample_rate_hz(),
        modified_points,
        spec.time_signatures().to_vec(),
        spec.warp_anchors().to_vec(),
    )
    .map_err(|e| e.to_string())?;
    assert_ne!(modified.content_digest(), digest1);
    Ok(())
}

#[test]
fn strict_json_and_chinese_error_messages() -> TestResult {
    let bad_inputs = [
        "{}",
        "{\"schema_version\":2,\"sample_rate_hz\":48000,\"tempo_points\":[],\"time_signatures\":[],\"warp_anchors\":[]}",
        "{\"schema_version\":1,\"sample_rate_hz\":48000,\"tempo_points\":[],\"time_signatures\":[],\"warp_anchors\":[]} trailing",
        "{\"schema_version\":1,\"schema_version\":1,\"sample_rate_hz\":48000,\"tempo_points\":[],\"time_signatures\":[],\"warp_anchors\":[]}",
        "{\"schema_version\":1,\"sample_rate_hz\":48000,\"extra\":1,\"tempo_points\":[],\"time_signatures\":[],\"warp_anchors\":[]}",
    ];
    for raw in bad_inputs {
        let err = match TempoMapWarpSpec::from_json(raw) {
            Ok(_) => return Err(format!("非法 JSON 未被拒绝：{raw}")),
            Err(e) => e,
        };
        let msg = err.to_string();
        if !contains_cjk(&msg) {
            return Err(format!("错误文案缺少简体中文：{msg}"));
        }
    }

    let domain_errors = [
        TempoMapWarpSpec::new(MIN_SAMPLE_RATE_HZ - 1, Vec::new(), Vec::new(), Vec::new()),
        TempoMapWarpSpec::new(MAX_SAMPLE_RATE_HZ + 1, Vec::new(), Vec::new(), Vec::new()),
        TempoMapWarpSpec::new(48_000, Vec::new(), Vec::new(), Vec::new()),
        TempoMapWarpSpec::new(
            48_000,
            vec![TempoPoint {
                beat: 0.0,
                bpm: MIN_BPM - 0.5,
                curve: TempoCurveKind::Step,
            }],
            Vec::new(),
            Vec::new(),
        ),
        TempoMapWarpSpec::new(
            48_000,
            vec![TempoPoint {
                beat: 0.0,
                bpm: MAX_BPM + 1.0,
                curve: TempoCurveKind::Step,
            }],
            Vec::new(),
            Vec::new(),
        ),
        TempoMapWarpSpec::new(
            48_000,
            vec![TempoPoint {
                beat: 0.0,
                bpm: 120.0,
                curve: TempoCurveKind::Power {
                    exponent: MIN_POWER_EXPONENT - 0.05,
                },
            }],
            Vec::new(),
            Vec::new(),
        ),
        TempoMapWarpSpec::new(
            48_000,
            vec![TempoPoint {
                beat: 0.0,
                bpm: 120.0,
                curve: TempoCurveKind::Power {
                    exponent: MAX_POWER_EXPONENT + 1.0,
                },
            }],
            Vec::new(),
            Vec::new(),
        ),
    ];
    for result in domain_errors {
        let err = match result {
            Ok(_) => return Err(String::from("非法域参数未被拒绝")),
            Err(e) => e,
        };
        let msg = err.to_string();
        if !contains_cjk(&msg) {
            return Err(format!("错误文案缺少简体中文：{msg}"));
        }
    }
    Ok(())
}
