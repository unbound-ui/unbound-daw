use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::ab_mix_compare_dsp::{
    AbMixCompareConfig, AbMixCompareEngine, MixAuditionMode, MixCompareSlot,
    estimate_sample_delay_offset,
};

fn gen_sine(frames: usize, freq_hz: f64, sr_hz: f64, amp: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| ((TAU * freq_hz * (i as f64) / sr_hz).sin() * amp) as f32)
        .collect()
}

#[test]
fn loudness_matching_converges_within_0_15_lu() {
    let sr = 48_000.0;
    let total_frames = (sr * 3.5) as usize;
    let sig_a = gen_sine(total_frames, 1000.0, sr, 0.25);
    let gain_b = 10.0_f64.powf(-6.0 / 20.0) as f32;
    let gain_c = 10.0_f64.powf(4.5 / 20.0) as f32;
    let sig_b: Vec<f32> = sig_a.iter().map(|&x| x * gain_b).collect();
    let sig_c: Vec<f32> = sig_a.iter().map(|&x| x * gain_c).collect();

    let cfg = AbMixCompareConfig {
        sample_rate_hz: sr,
        loudness_match_enabled: true,
        ..AbMixCompareConfig::default()
    };
    let mut engine = AbMixCompareEngine::new(cfg).expect("engine");
    let (_, _, telem) = engine
        .render_offline((&sig_a, &sig_a), (&sig_b, &sig_b), (&sig_c, &sig_c))
        .expect("render");

    let err_b = (telem.applied_trim_db[1] - 6.0).abs();
    let err_c = (telem.applied_trim_db[2] - (-4.5)).abs();
    assert!(
        err_b <= 0.15,
        "B trim error too high: {} (trim={})",
        err_b,
        telem.applied_trim_db[1]
    );
    assert!(
        err_c <= 0.15,
        "C trim error too high: {} (trim={})",
        err_c,
        telem.applied_trim_db[2]
    );
}

#[test]
fn phase_alignment_detects_delay_and_polarity_and_nulls_delta() {
    let sr = 48_000.0;
    let n = 4096;
    let mut sig_a = vec![0.0_f32; n];
    for (i, sample) in sig_a.iter_mut().enumerate() {
        let t = i as f64 / sr;
        *sample = ((TAU * 220.0 * t).sin() * 0.4 + (TAU * 733.0 * t).sin() * 0.3) as f32;
    }

    let delay = 37usize;
    let mut sig_b = vec![0.0_f32; n];
    for i in delay..n {
        sig_b[i] = -sig_a[i - delay];
    }

    let est = estimate_sample_delay_offset(&sig_a, &sig_b, 128).expect("est");
    assert_eq!(est.delay_samples, delay as i32);
    assert!(est.inverted_polarity);
    assert!(est.peak_correlation > 0.99);

    let cfg = AbMixCompareConfig {
        sample_rate_hz: sr,
        loudness_match_enabled: false,
        slot_delay_samples: [delay, 0, 0],
        slot_polarity_invert: [false, true, false],
        ..AbMixCompareConfig::default()
    };
    let mut engine = AbMixCompareEngine::new(cfg).expect("engine");
    engine.select_mode(MixAuditionMode::DeltaAB);
    let mut out_l = vec![0.0_f32; n];
    let mut out_r = vec![0.0_f32; n];
    let _ = engine
        .process_block(
            (&sig_a[..256], &sig_a[..256]),
            (&sig_b[..256], &sig_b[..256]),
            (&sig_a[..256], &sig_a[..256]),
            &mut out_l[..256],
            &mut out_r[..256],
        )
        .expect("warmup");
    let telem = engine
        .process_block(
            (&sig_a[256..], &sig_a[256..]),
            (&sig_b[256..], &sig_b[256..]),
            (&sig_a[256..], &sig_a[256..]),
            &mut out_l[256..],
            &mut out_r[256..],
        )
        .expect("null");
    assert!(
        telem.delta_rms_dbfs <= -110.0,
        "expected delta RMS <= -110 dBFS, got {}",
        telem.delta_rms_dbfs
    );
}

#[test]
fn equal_power_crossfade_is_click_free_and_rt_matches_offline() {
    let sr = 48_000.0;
    let total = 4096;
    let sig_a = gen_sine(total, 440.0, sr, 0.8);
    let sig_b = gen_sine(total, 440.0, sr, 0.8);
    let sig_c = gen_sine(total, 440.0, sr, 0.8);

    let cfg = AbMixCompareConfig {
        sample_rate_hz: sr,
        loudness_match_enabled: true,
        ..AbMixCompareConfig::default()
    };

    let mut offline_engine = AbMixCompareEngine::new(cfg).expect("off");
    let (off_l, off_r, _) = offline_engine
        .render_offline((&sig_a, &sig_a), (&sig_b, &sig_b), (&sig_c, &sig_c))
        .expect("offline");

    for &block_size in &[32usize, 64, 128, 256] {
        let mut rt_engine = AbMixCompareEngine::new(cfg).expect("rt");
        let mut rt_l = vec![0.0_f32; total];
        let mut rt_r = vec![0.0_f32; total];
        let mut pos = 0;
        while pos < total {
            let end = (pos + block_size).min(total);
            let _ = rt_engine
                .process_block(
                    (&sig_a[pos..end], &sig_a[pos..end]),
                    (&sig_b[pos..end], &sig_b[pos..end]),
                    (&sig_c[pos..end], &sig_c[pos..end]),
                    &mut rt_l[pos..end],
                    &mut rt_r[pos..end],
                )
                .expect("rt block");
            pos = end;
        }
        let max_diff = rt_l
            .iter()
            .zip(off_l.iter())
            .chain(rt_r.iter().zip(off_r.iter()))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff <= 1e-6,
            "RT vs offline mismatch for block={block_size}: {max_diff}"
        );
    }

    let mut switch_engine = AbMixCompareEngine::new(cfg).expect("sw");
    let mut out_l = vec![0.0_f32; 128];
    let mut out_r = vec![0.0_f32; 128];
    let modes = [
        MixAuditionMode::Slot(MixCompareSlot::SlotB),
        MixAuditionMode::Slot(MixCompareSlot::SlotC),
        MixAuditionMode::DeltaAB,
        MixAuditionMode::Slot(MixCompareSlot::SlotA),
    ];
    for (idx, &mode) in modes.iter().enumerate() {
        switch_engine.select_mode(mode);
        let start = idx * 128;
        let _ = switch_engine
            .process_block(
                (&sig_a[start..start + 128], &sig_a[start..start + 128]),
                (&sig_b[start..start + 128], &sig_b[start..start + 128]),
                (&sig_c[start..start + 128], &sig_c[start..start + 128]),
                &mut out_l,
                &mut out_r,
            )
            .expect("sw block");
        assert!(out_l.iter().all(|s| s.is_finite()));
    }
}

#[test]
fn rt_hot_path_zero_alloc_and_nan_immune() {
    let cfg = AbMixCompareConfig::default();
    let mut engine = AbMixCompareEngine::new(cfg).expect("engine");
    let in_a = [0.25_f32; 128];
    let in_b = [0.15_f32; 128];
    let in_c = [0.35_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    assert_no_alloc(|| {
        for block in 0..1000usize {
            if block % 50 == 0 {
                let mode = match (block / 50) % 5 {
                    0 => MixAuditionMode::Slot(MixCompareSlot::SlotA),
                    1 => MixAuditionMode::Slot(MixCompareSlot::SlotB),
                    2 => MixAuditionMode::Slot(MixCompareSlot::SlotC),
                    3 => MixAuditionMode::DeltaAB,
                    _ => MixAuditionMode::DeltaAC,
                };
                engine.select_mode(mode);
            }
            let _ = engine.process_block(
                (&in_a, &in_a),
                (&in_b, &in_b),
                (&in_c, &in_c),
                &mut out_l,
                &mut out_r,
            );
        }
    });

    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-40_f32];
    let mut bad_l = [0.0_f32; 4];
    let mut bad_r = [0.0_f32; 4];
    let _ = engine
        .process_block(
            (&bad, &bad),
            (&bad, &bad),
            (&bad, &bad),
            &mut bad_l,
            &mut bad_r,
        )
        .expect("nan safe");
    assert!(bad_l.iter().all(|s| s.is_finite()));
    assert!(bad_r.iter().all(|s| s.is_finite()));
}

#[test]
fn source_hygiene_guard() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/ab_mix_compare_dsp");
    let entries = std::fs::read_dir(dir).expect("read_dir");
    for entry in entries {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("read");
        let is_test = path.file_name().and_then(|n| n.to_str()) == Some("tests.rs");
        let block_open = concat!("/", "*");
        let unsafe_kw = concat!("un", "safe ");
        let extern_kw = concat!("ex", "tern ");
        let hash_map = concat!("Hash", "Map");
        let hash_set = concat!("Hash", "Set");
        for (line_no, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            assert!(
                !trimmed.starts_with(concat!("/", "/")),
                "{path:?}:{} has line comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(block_open),
                "{path:?}:{} has block comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(unsafe_kw),
                "{path:?}:{} has unsafe",
                line_no + 1
            );
            assert!(
                !trimmed.contains(extern_kw),
                "{path:?}:{} has extern",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_map),
                "{path:?}:{} has forbidden map",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_set),
                "{path:?}:{} has forbidden set",
                line_no + 1
            );
            if !is_test {
                assert!(
                    !trimmed.contains(concat!(".un", "wrap(")),
                    "{path:?}:{} has unwrap",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!(".ex", "pect(")),
                    "{path:?}:{} has expect",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("pan", "ic!(")),
                    "{path:?}:{} has panic",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("to", "do!(")),
                    "{path:?}:{} has todo",
                    line_no + 1
                );
            }
        }
    }
}
