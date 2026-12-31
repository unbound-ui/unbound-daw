use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::cmp_wafer_ae_endpoint_model::{
    CmpAeFeatureFrame, CmpLayerKind, CmpModelError, EXTRA_FIELDS_KEY, EndpointState,
    compute_assessment_fingerprint, decode_extra_fields, encode_extra_fields,
    evaluate_cmp_endpoint, fnv1a_64, is_overpolish_exceeded, load_from_extra_fields,
    save_to_extra_fields, verify_assessment_fingerprint,
};

fn build_step_sequence(
    base_rms: f32,
    step_rms: f32,
    base_hf: f32,
    step_hf: f32,
    base_centroid: f32,
    step_centroid: f32,
    step_index: usize,
    total_frames: usize,
    step_ms: u64,
) -> Vec<CmpAeFeatureFrame> {
    let mut frames = Vec::with_capacity(total_frames);
    for idx in 0..total_frames {
        let is_post = idx >= step_index;
        frames.push(CmpAeFeatureFrame {
            timestamp_ms: (idx as u64) * step_ms,
            platen_rpm: 65.0,
            downforce_psi: 3.5,
            ae_rms_norm: if is_post { step_rms } else { base_rms },
            hf_lf_band_ratio: if is_post { step_hf } else { base_hf },
            spectral_centroid_khz: if is_post {
                step_centroid
            } else {
                base_centroid
            },
            kurtosis: 3.1,
            scratch_burst_count: 0,
        });
    }
    frames
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325_u64);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c_u64);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8_u64);
}

#[test]
fn synthetic_endpoint_detection_cu_tan_sti_accuracy_100_pct() {
    let cu_frames = build_step_sequence(0.42, 0.16, 1.10, 1.85, 140.0, 168.0, 5, 6, 500);
    let cu_res = evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &cu_frames, 3_000);
    assert!(cu_res.is_ok());
    if let Ok(cu) = cu_res {
        assert_eq!(cu.state, EndpointState::EndpointReached);
        assert!(cu.endpoint_confidence_pct >= 72.0);
        assert!(verify_assessment_fingerprint(&cu).is_ok());
    }

    let tan_frames = build_step_sequence(0.28, 0.58, 1.25, 2.15, 155.0, 190.0, 4, 6, 500);
    let tan_res = evaluate_cmp_endpoint(CmpLayerKind::BarrierTaN, &tan_frames, 3_000);
    assert!(tan_res.is_ok());
    if let Ok(tan) = tan_res {
        assert_eq!(tan.state, EndpointState::EndpointReached);
        assert!(tan.endpoint_confidence_pct >= 72.0);
        assert!(verify_assessment_fingerprint(&tan).is_ok());
    }

    let sti_frames = build_step_sequence(0.50, 0.25, 0.95, 1.55, 128.0, 150.0, 5, 6, 500);
    let sti_res = evaluate_cmp_endpoint(CmpLayerKind::ShallowTrenchOxide, &sti_frames, 3_000);
    assert!(sti_res.is_ok());
    if let Ok(sti) = sti_res {
        assert_eq!(sti.state, EndpointState::EndpointReached);
        assert!(sti.endpoint_confidence_pct >= 72.0);
        assert!(verify_assessment_fingerprint(&sti).is_ok());
    }
}

#[test]
fn overpolish_limit_triggers_overpolish_window() {
    let frames = build_step_sequence(0.42, 0.15, 1.10, 1.90, 140.0, 170.0, 3, 10, 1_000);
    let res = evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &frames, 2_500);
    assert!(res.is_ok());
    if let Ok(assessment) = res {
        assert_eq!(assessment.state, EndpointState::OverpolishWindow);
        assert!(assessment.overpolish_elapsed_ms > 2_500);
        assert!(is_overpolish_exceeded(&assessment, 2_500));
    }
}

#[test]
fn extra_fields_roundtrip_and_tamper_detection() {
    let frames = build_step_sequence(0.35, 0.36, 1.05, 1.06, 130.0, 131.0, 4, 6, 500);
    let assessment_res = evaluate_cmp_endpoint(CmpLayerKind::InterLayerDielectric, &frames, 3_000);
    assert!(assessment_res.is_ok());
    if let Ok(assessment) = assessment_res {
        assert_eq!(assessment.state, EndpointState::SteadyPolish);

        let encoded_res = encode_extra_fields(&assessment);
        assert!(encoded_res.is_ok());
        if let Ok(encoded) = encoded_res {
            let decoded_res = decode_extra_fields(&encoded);
            assert_eq!(decoded_res, Ok(assessment.clone()));
        }

        let mut extra_fields = BTreeMap::new();
        assert!(save_to_extra_fields(&mut extra_fields, &assessment).is_ok());
        assert!(extra_fields.contains_key(EXTRA_FIELDS_KEY));
        let loaded_res = load_from_extra_fields(&extra_fields);
        assert_eq!(loaded_res, Ok(Some(assessment.clone())));

        let mut tampered = assessment;
        tampered.pad_wear_index += 1.0;
        let expected = compute_assessment_fingerprint(&tampered);
        assert_eq!(
            verify_assessment_fingerprint(&tampered),
            Err(CmpModelError::FingerprintMismatch {
                expected,
                actual: tampered.fingerprint_fnv1a64,
            })
        );
    }
}

#[test]
fn invalid_inputs_return_explicit_errors() {
    let empty: Vec<CmpAeFeatureFrame> = Vec::new();
    assert_eq!(
        evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &empty, 1_000),
        Err(CmpModelError::EmptyFrames)
    );

    let valid_frame = CmpAeFeatureFrame {
        timestamp_ms: 0,
        platen_rpm: 60.0,
        downforce_psi: 3.0,
        ae_rms_norm: 0.4,
        hf_lf_band_ratio: 1.1,
        spectral_centroid_khz: 140.0,
        kurtosis: 3.0,
        scratch_burst_count: 0,
    };
    assert_eq!(
        evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &[valid_frame], 0),
        Err(CmpModelError::InvalidOverpolishLimit)
    );

    let mut nan_frame = valid_frame;
    nan_frame.ae_rms_norm = f32::NAN;
    assert_eq!(
        evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &[nan_frame], 1_000),
        Err(CmpModelError::InvalidAeRms { index: 0 })
    );

    let mut zero_psi_frame = valid_frame;
    zero_psi_frame.downforce_psi = 0.0;
    assert_eq!(
        evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &[zero_psi_frame], 1_000),
        Err(CmpModelError::InvalidDownforce { index: 0 })
    );

    let mut neg_psi_frame = valid_frame;
    neg_psi_frame.downforce_psi = -1.5;
    assert_eq!(
        evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &[neg_psi_frame], 1_000),
        Err(CmpModelError::InvalidDownforce { index: 0 })
    );

    let earlier_frame = CmpAeFeatureFrame {
        timestamp_ms: 100,
        ..valid_frame
    };
    let later_frame = CmpAeFeatureFrame {
        timestamp_ms: 50,
        ..valid_frame
    };
    assert_eq!(
        evaluate_cmp_endpoint(
            CmpLayerKind::TungstenPlug,
            &[earlier_frame, later_frame],
            1_000
        ),
        Err(CmpModelError::NonMonotonicTimestamp { index: 1 })
    );
}

#[test]
fn abort_and_ramp_up_states_are_classified() {
    let ramp = [CmpAeFeatureFrame {
        timestamp_ms: 0,
        platen_rpm: 10.0,
        downforce_psi: 2.0,
        ae_rms_norm: 0.1,
        hf_lf_band_ratio: 0.8,
        spectral_centroid_khz: 100.0,
        kurtosis: 3.0,
        scratch_burst_count: 0,
    }];
    let ramp_res = evaluate_cmp_endpoint(CmpLayerKind::CopperBulk, &ramp, 1_000);
    assert!(ramp_res.is_ok());
    if let Ok(assessment) = ramp_res {
        assert_eq!(assessment.state, EndpointState::RampUp);
    }

    let abort = [CmpAeFeatureFrame {
        timestamp_ms: 0,
        platen_rpm: 60.0,
        downforce_psi: 3.5,
        ae_rms_norm: 0.9,
        hf_lf_band_ratio: 3.2,
        spectral_centroid_khz: 240.0,
        kurtosis: 30.0,
        scratch_burst_count: 60,
    }];
    let abort_res = evaluate_cmp_endpoint(CmpLayerKind::TungstenPlug, &abort, 1_000);
    assert!(abort_res.is_ok());
    if let Ok(assessment) = abort_res {
        assert_eq!(assessment.state, EndpointState::Aborted);
        assert_eq!(assessment.scratch_risk_score, 100.0);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cmp_wafer_ae_endpoint_model");

    let k01 = ["/", "/"].concat();
    let k02 = ["/", "*"].concat();
    let k03 = ["*", "/"].concat();
    let k04 = ["un", "safe"].concat();
    let k05 = ["ex", "tern"].concat();
    let k06 = ["trans", "mute"].concat();
    let k07 = ["Hash", "Map"].concat();
    let k08 = ["Hash", "Set"].concat();
    let k09 = [".un", "wrap("].concat();
    let k10 = [".ex", "pect("].concat();
    let k11 = ["pan", "ic!"].concat();
    let k12 = ["to", "do!"].concat();
    let k13 = ["unimple", "mented!"].concat();
    let k14 = ["unreach", "able!"].concat();
    let reserved_kw = ["g", "en"].concat();

    let forbidden = [
        k01, k02, k03, k04, k05, k06, k07, k08, k09, k10, k11, k12, k13, k14,
    ];

    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    if let Ok(entries) = entries_res {
        for entry_res in entries {
            assert!(entry_res.is_ok());
            if let Ok(entry) = entry_res {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let content_res = fs::read_to_string(&path);
                assert!(content_res.is_ok());
                if let Ok(content) = content_res {
                    for token in &forbidden {
                        assert!(
                            !content.contains(token.as_str()),
                            "文件 {:?} 命中禁用标记 {}",
                            path,
                            token
                        );
                    }
                    for word in content.split(|ch: char| !ch.is_alphanumeric() && ch != '_') {
                        assert_ne!(
                            word, reserved_kw,
                            "文件 {:?} 命中保留关键字 {}",
                            path, reserved_kw
                        );
                    }
                }
            }
        }
    }
}
