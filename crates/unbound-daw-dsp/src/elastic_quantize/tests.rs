use std::f64::consts::TAU;

use unbound_daw_core::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, SampleRate, Tick, TimeSignature};

use crate::stretch::{ElasticStretchConfig, TransientMarker};
use crate::tempo::TempoIntegrator;

use super::beat_quantizer::{AudioBeatQuantizer, AudioQuantizeConfig, AudioQuantizeGrid};
use super::multiband_transient::{
    MultibandTransient, MultibandTransientConfig, TransientBand, detect_multiband_transients,
};
use super::rt_parity::verify_elastic_rt_offline_parity;
use super::warp_bridge::{LegacyWarpAnchor, WarpContractBridge};

#[test]
fn multiband_lr4_detects_kick_snare_hihat_within_2ms() {
    let sr = 48_000_u32;
    let total = 48_000 * 2;
    let mut mono = vec![0.0_f32; total];

    let kick_pos = 12_000_usize;
    let snare_pos = 36_000_usize;
    let hihat_pos = 60_000_usize;

    for i in 0..8_000 {
        let t = (i as f64) / f64::from(sr);
        mono[kick_pos + i] += (0.9 * (-t * 18.0).exp() * (TAU * 60.0 * t).sin()) as f32;
    }
    for i in 0..6_000 {
        let t = (i as f64) / f64::from(sr);
        mono[snare_pos + i] += (0.85 * (-t * 32.0).exp() * (TAU * 800.0 * t).sin()) as f32;
    }
    for i in 0..4_000 {
        let t = (i as f64) / f64::from(sr);
        mono[hihat_pos + i] += (0.8 * (-t * 55.0).exp() * (TAU * 8_000.0 * t).sin()) as f32;
    }

    let cfg = MultibandTransientConfig::new(sr).unwrap();
    let detected = detect_multiband_transients(&mono, &mono, &cfg).unwrap();
    assert!(detected.len() >= 3, "detected={detected:?}");

    let max_err_frames = ((2.0 / 1_000.0) * f64::from(sr)).round() as usize;
    for (expected_pos, expected_band) in [
        (kick_pos, TransientBand::Low),
        (snare_pos, TransientBand::Mid),
        (hihat_pos, TransientBand::High),
    ] {
        let matched = detected.iter().find(|t| {
            t.sample_frame.abs_diff(expected_pos) <= max_err_frames && t.band == expected_band
        });
        assert!(
            matched.is_some(),
            "missing {expected_band:?} transient near {expected_pos}; got {detected:?}"
        );
    }
}

#[test]
fn beat_quantizer_handles_variable_tempo_strength_and_swing() {
    let sr = 48_000_u32;
    let tempo_map = TempoMap {
        tempo_points: vec![
            TempoPoint {
                tick: Tick::new(0),
                bpm_milli: BpmMilli::new(100_000).unwrap(),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 8),
                bpm_milli: BpmMilli::new(135_000).unwrap(),
                curve: TempoCurve::Step,
            },
        ],
        time_signature_points: vec![TimeSignaturePoint {
            tick: Tick::new(0),
            time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        }],
    };
    let integrator = TempoIntegrator::compile(tempo_map, SampleRate::new(sr).unwrap()).unwrap();
    let source_len = 240_000_usize;

    let beat_2_grid = integrator.beat_to_sample(2.0);
    let offset_25ms = 0.025 * f64::from(sr);
    let shifted_frame = (beat_2_grid + offset_25ms).round() as usize;

    let transients = vec![MultibandTransient {
        sample_frame: shifted_frame,
        band: TransientBand::Mid,
        confidence: 0.95,
        strength: 0.8,
    }];

    let cfg_full = AudioQuantizeConfig {
        grid: AudioQuantizeGrid::Sixteenth,
        strength: 1.0,
        swing: 0.5,
        ..AudioQuantizeConfig::default()
    };
    let map_full =
        AudioBeatQuantizer::quantize(source_len, sr, 0, &transients, &integrator, &cfg_full)
            .unwrap();
    let mapped_full = map_full.map_source_to_target(shifted_frame as f64);
    let err_ms = ((mapped_full - beat_2_grid).abs() / f64::from(sr)) * 1_000.0;
    assert!(err_ms <= 1.5, "err_ms={err_ms}");

    let cfg_half = AudioQuantizeConfig {
        strength: 0.5,
        ..cfg_full
    };
    let map_half =
        AudioBeatQuantizer::quantize(source_len, sr, 0, &transients, &integrator, &cfg_half)
            .unwrap();
    let mapped_half = map_half.map_source_to_target(shifted_frame as f64);
    let expected_half = beat_2_grid + offset_25ms * 0.5;
    assert!((mapped_half - expected_half).abs() <= 2.0);

    let odd_step_grid = integrator.beat_to_sample(1.25);
    let odd_frame = odd_step_grid.round() as usize;
    let odd_transients = vec![MultibandTransient {
        sample_frame: odd_frame,
        band: TransientBand::High,
        confidence: 0.9,
        strength: 0.7,
    }];
    let cfg_swing = AudioQuantizeConfig {
        grid: AudioQuantizeGrid::Sixteenth,
        strength: 1.0,
        swing: 0.66,
        ..AudioQuantizeConfig::default()
    };
    let map_swing =
        AudioBeatQuantizer::quantize(source_len, sr, 0, &odd_transients, &integrator, &cfg_swing)
            .unwrap();
    let mapped_swing = map_swing.map_source_to_target(odd_frame as f64);
    assert!(mapped_swing > odd_step_grid + 50.0);
}

#[test]
fn warp_contract_bridge_roundtrip_and_rt_offline_parity() {
    let source_len = 16_384_usize;
    let legacy = vec![
        LegacyWarpAnchor {
            source_frame: 0.0,
            target_frame: 0.0,
        },
        LegacyWarpAnchor {
            source_frame: 8_192.0,
            target_frame: 9_000.0,
        },
        LegacyWarpAnchor {
            source_frame: source_len as f64,
            target_frame: 17_200.0,
        },
    ];
    let canonical = WarpContractBridge::from_legacy_anchors(source_len, &legacy).unwrap();
    let back = WarpContractBridge::to_legacy_anchors(&canonical);
    assert_eq!(back.len(), canonical.len());
    assert!((back[1].target_frame - 9_000.0).abs() < 1e-6);

    let warp_map = WarpContractBridge::to_warp_map(source_len, &canonical).unwrap();
    let src_l: Vec<f32> = (0..source_len)
        .map(|i| (0.6 * (TAU * 330.0 * (i as f64) / 48_000.0).sin()) as f32)
        .collect();
    let src_r = src_l.clone();
    let cfg = ElasticStretchConfig::new(48_000).unwrap();
    let transients = vec![TransientMarker {
        sample_frame: 8_192,
        strength: 0.8,
        hf_flux: 0.8,
    }];
    let max_diff = verify_elastic_rt_offline_parity(
        &src_l,
        &src_r,
        cfg,
        &warp_map,
        &transients,
        &[64, 128, 256, 512],
    )
    .unwrap();
    assert!(max_diff <= 1e-6, "max_diff={max_diff}");
}
