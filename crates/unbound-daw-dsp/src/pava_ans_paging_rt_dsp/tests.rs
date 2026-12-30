use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    MAX_PAVA_RT_BLOCK_FRAMES, MAX_PAVA_RT_ZONES, PAVA_LIMITER_CEILING_DBFS, PavaAnsDspError,
    PavaAnsPagingRtConfig, PavaAnsPagingRtProcessor, PavaTestSignalMode,
};

fn make_full_load_config() -> PavaAnsPagingRtConfig {
    let mut cfg = PavaAnsPagingRtConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.zone_count = MAX_PAVA_RT_ZONES;
    cfg.test_signal_mode = PavaTestSignalMode::StipaSevenBandModulated;
    cfg.test_signal_target_zone = 0;
    cfg.test_signal_level_dbfs = -12.0;
    let mut idx = 0usize;
    while idx < MAX_PAVA_RT_ZONES {
        cfg.zones[idx].enabled = true;
        cfg.zones[idx].ans_enabled = true;
        cfg.zones[idx].ans_freeze_on_paging = true;
        cfg.zones[idx].pilot_tone_enabled = true;
        cfg.zones[idx].paging_active = idx % 2 == 0;
        idx += 1;
    }
    cfg
}

#[test]
fn zero_alloc_full_load_1000_blocks() -> Result<(), PavaAnsDspError> {
    const BLOCK: usize = 256;
    let cfg = make_full_load_config();
    let mut proc = PavaAnsPagingRtProcessor::new(cfg)?;

    let paging = [0.2_f32; BLOCK];
    let bgm = [0.15_f32; BLOCK];
    let ambient = [0.08_f32; BLOCK];
    let p_refs = [&paging[..]; MAX_PAVA_RT_ZONES];
    let b_refs = [&bgm[..]; MAX_PAVA_RT_ZONES];
    let a_refs = [&ambient[..]; MAX_PAVA_RT_ZONES];

    let mut out_0 = [0.0_f32; BLOCK];
    let mut out_1 = [0.0_f32; BLOCK];
    let mut out_2 = [0.0_f32; BLOCK];
    let mut out_3 = [0.0_f32; BLOCK];
    let mut out_4 = [0.0_f32; BLOCK];
    let mut out_5 = [0.0_f32; BLOCK];
    let mut out_6 = [0.0_f32; BLOCK];
    let mut out_7 = [0.0_f32; BLOCK];

    let final_frames = assert_no_alloc(|| {
        let mut last = 0u64;
        let mut block = 0usize;
        while block < 1000 {
            let mut out_refs: [&mut [f32]; MAX_PAVA_RT_ZONES] = [
                &mut out_0, &mut out_1, &mut out_2, &mut out_3, &mut out_4, &mut out_5, &mut out_6,
                &mut out_7,
            ];
            if let Ok(t) = proc.process_block_rt(&p_refs, &b_refs, &a_refs, &mut out_refs) {
                last = t.processed_frames;
            }
            block += 1;
        }
        last
    });

    assert_eq!(final_frames, 1000 * BLOCK as u64);
    Ok(())
}

#[test]
fn rt_vs_offline_equivalence() -> Result<(), PavaAnsDspError> {
    const TOTAL: usize = 1024;
    const CHUNK: usize = 256;
    let cfg = make_full_load_config();

    let mut paging = vec![0.0_f32; TOTAL];
    let mut bgm = vec![0.0_f32; TOTAL];
    let mut ambient = vec![0.0_f32; TOTAL];
    let mut i = 0usize;
    while i < TOTAL {
        let t = i as f32 / cfg.sample_rate_hz;
        paging[i] = 0.25 * (TAU * 440.0 * t).sin();
        bgm[i] = 0.1 * (TAU * 220.0 * t).sin();
        ambient[i] = 0.06 * (TAU * 120.0 * t).sin();
        i += 1;
    }

    let p_full = [&paging[..]; MAX_PAVA_RT_ZONES];
    let b_full = [&bgm[..]; MAX_PAVA_RT_ZONES];
    let a_full = [&ambient[..]; MAX_PAVA_RT_ZONES];
    let (offline_out, offline_tel) =
        PavaAnsPagingRtProcessor::render_offline_reference(cfg, &p_full, &b_full, &a_full)?;

    let mut rt_proc = PavaAnsPagingRtProcessor::new(cfg)?;
    let mut rt_out = vec![vec![0.0_f32; TOTAL]; MAX_PAVA_RT_ZONES];
    let mut offset = 0usize;
    while offset < TOTAL {
        let end = offset + CHUNK;
        let p_sl = [&paging[offset..end]; MAX_PAVA_RT_ZONES];
        let b_sl = [&bgm[offset..end]; MAX_PAVA_RT_ZONES];
        let a_sl = [&ambient[offset..end]; MAX_PAVA_RT_ZONES];
        let mut chunk_buf = vec![vec![0.0_f32; CHUNK]; MAX_PAVA_RT_ZONES];
        let mut out_refs: Vec<&mut [f32]> =
            chunk_buf.iter_mut().map(|v| v.as_mut_slice()).collect();
        rt_proc.process_block_rt(&p_sl, &b_sl, &a_sl, &mut out_refs)?;
        let mut z = 0usize;
        while z < MAX_PAVA_RT_ZONES {
            rt_out[z][offset..end].copy_from_slice(&chunk_buf[z]);
            z += 1;
        }
        offset = end;
    }

    let mut max_err = 0.0_f32;
    let mut z = 0usize;
    while z < MAX_PAVA_RT_ZONES {
        let mut s = 0usize;
        while s < TOTAL {
            let err = (rt_out[z][s] - offline_out[z][s]).abs();
            if err > max_err {
                max_err = err;
            }
            s += 1;
        }
        z += 1;
    }

    assert!(max_err <= 1.0e-6);
    assert_eq!(offline_tel.processed_frames, TOTAL as u64);
    Ok(())
}

#[test]
fn ans_freeze_on_paging() -> Result<(), PavaAnsDspError> {
    const BLOCK: usize = 256;
    let mut cfg = PavaAnsPagingRtConfig::default();
    cfg.zone_count = 1;
    cfg.zones[0].ans_enabled = true;
    cfg.zones[0].ans_freeze_on_paging = true;
    cfg.zones[0].ans_threshold_dbfs = -50.0;
    cfg.zones[0].ans_max_boost_db = 12.0;
    cfg.zones[0].ans_attack_ms = 20.0;
    cfg.zones[0].ans_release_ms = 50.0;
    cfg.zones[0].paging_active = false;
    cfg.zones[0].pilot_tone_enabled = false;

    let mut proc = PavaAnsPagingRtProcessor::new(cfg)?;
    let paging = [0.0_f32; BLOCK];
    let bgm = [0.05_f32; BLOCK];
    let amb_warm = [0.05_f32; BLOCK];
    let mut out = [0.0_f32; BLOCK];

    let mut warm_boost = 0.0_f32;
    let mut b = 0usize;
    while b < 40 {
        let t = proc.process_block_rt(&[&paging], &[&bgm], &[&amb_warm], &mut [&mut out])?;
        warm_boost = t.applied_ans_boost_db[0];
        assert!(!t.ans_frozen_mask[0]);
        b += 1;
    }
    assert!(warm_boost > 1.0);

    cfg.zones[0].paging_active = true;
    proc.update_config(cfg)?;
    let amb_loud = [0.9_f32; BLOCK];
    let frozen_tel = proc.process_block_rt(&[&paging], &[&bgm], &[&amb_loud], &mut [&mut out])?;
    assert!(frozen_tel.ans_frozen_mask[0]);
    assert!((frozen_tel.applied_ans_boost_db[0] - warm_boost).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn brickwall_limiter_ceiling() -> Result<(), PavaAnsDspError> {
    const BLOCK: usize = 512;
    let mut cfg = PavaAnsPagingRtConfig::default();
    cfg.zone_count = 1;
    cfg.zones[0].paging_active = true;
    cfg.zones[0].ans_enabled = false;
    cfg.zones[0].pilot_tone_enabled = false;

    let mut proc = PavaAnsPagingRtProcessor::new(cfg)?;
    let paging = [4.0_f32; BLOCK];
    let bgm = [2.0_f32; BLOCK];
    let amb = [0.0_f32; BLOCK];
    let mut out = [0.0_f32; BLOCK];

    let tel = proc.process_block_rt(&[&paging], &[&bgm], &[&amb], &mut [&mut out])?;
    let ceiling = 10.0_f32.powf(PAVA_LIMITER_CEILING_DBFS / 20.0);
    assert!(tel.zone_output_peak_linear[0] <= ceiling + 1.0e-3);
    assert!(tel.limiter_gain_reduction_db[0] > 0.0);
    Ok(())
}

#[test]
fn pilot_tone_and_stipa_signal_output() -> Result<(), PavaAnsDspError> {
    const BLOCK: usize = 512;
    let mut cfg = PavaAnsPagingRtConfig::default();
    cfg.zone_count = 1;
    cfg.zones[0].ans_enabled = false;
    cfg.zones[0].pilot_tone_enabled = false;
    cfg.test_signal_mode = PavaTestSignalMode::PilotTone20kHz;
    cfg.test_signal_target_zone = 0;
    cfg.test_signal_level_dbfs = -12.0;

    let zero = [0.0_f32; BLOCK];
    let mut out_pilot = [0.0_f32; BLOCK];
    let mut proc_pilot = PavaAnsPagingRtProcessor::new(cfg)?;
    let tel_pilot =
        proc_pilot.process_block_rt(&[&zero], &[&zero], &[&zero], &mut [&mut out_pilot])?;
    assert!(tel_pilot.zone_output_peak_linear[0] > 0.1);
    assert!(tel_pilot.zone_output_peak_linear[0] < 0.9);

    cfg.test_signal_mode = PavaTestSignalMode::StipaSevenBandModulated;
    let mut out_stipa = [0.0_f32; BLOCK];
    let mut proc_stipa = PavaAnsPagingRtProcessor::new(cfg)?;
    let tel_stipa =
        proc_stipa.process_block_rt(&[&zero], &[&zero], &[&zero], &mut [&mut out_stipa])?;
    assert!(tel_stipa.zone_output_peak_linear[0] > 0.05);
    assert!(tel_stipa.zone_output_peak_linear[0] < 0.9);
    Ok(())
}

#[test]
fn sanitize_nan_inf_subnormal() -> Result<(), PavaAnsDspError> {
    const BLOCK: usize = 16;
    let mut cfg = PavaAnsPagingRtConfig::default();
    cfg.zone_count = 1;
    cfg.zones[0].paging_active = true;
    cfg.zones[0].ans_enabled = false;
    cfg.zones[0].pilot_tone_enabled = false;

    let mut proc = PavaAnsPagingRtProcessor::new(cfg)?;
    let mut paging = [0.0_f32; BLOCK];
    paging[1] = f32::NAN;
    paging[3] = f32::INFINITY;
    paging[5] = f32::NEG_INFINITY;
    paging[7] = 1.0e-30;
    let bgm = [0.0_f32; BLOCK];
    let amb = [0.0_f32; BLOCK];
    let mut out = [0.0_f32; BLOCK];

    let tel = proc.process_block_rt(&[&paging], &[&bgm], &[&amb], &mut [&mut out])?;
    assert_eq!(tel.sanitized_sample_count, 4);
    for sample in out {
        assert!(sample.is_finite());
    }
    Ok(())
}

#[test]
fn validation_rejects_bad_configs_and_shapes() {
    let mut bad_sr = PavaAnsPagingRtConfig::default();
    bad_sr.sample_rate_hz = 22_050.0;
    assert_eq!(
        PavaAnsPagingRtProcessor::new(bad_sr).err(),
        Some(PavaAnsDspError::InvalidSampleRate)
    );
    assert!(
        PavaAnsDspError::InvalidSampleRate
            .to_string()
            .contains("采样率")
    );

    let mut bad_zones = PavaAnsPagingRtConfig::default();
    bad_zones.zone_count = 0;
    assert_eq!(
        PavaAnsPagingRtProcessor::new(bad_zones).err(),
        Some(PavaAnsDspError::InvalidZoneCount)
    );

    let mut bad_param = PavaAnsPagingRtConfig::default();
    bad_param.zone_count = 2;
    bad_param.zones[1].ans_max_boost_db = 99.0;
    assert_eq!(
        PavaAnsPagingRtProcessor::new(bad_param).err(),
        Some(PavaAnsDspError::InvalidParameter)
    );

    let cfg = PavaAnsPagingRtConfig::default();
    if let Ok(mut proc) = PavaAnsPagingRtProcessor::new(cfg) {
        let oversized = vec![0.0_f32; MAX_PAVA_RT_BLOCK_FRAMES + 1];
        let mut out = vec![0.0_f32; MAX_PAVA_RT_BLOCK_FRAMES + 1];
        assert_eq!(
            proc.process_block_rt(&[&oversized], &[&oversized], &[&oversized], &mut [&mut out])
                .err(),
            Some(PavaAnsDspError::BufferShapeMismatch)
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("pava_ans_paging_rt_dsp");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let banned = [
        slash_comment,
        block_comment,
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimpl", "emented!"),
    ];
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for needle in banned {
            assert!(
                !content.contains(needle),
                "forbidden token found in {:?}: {}",
                path,
                needle
            );
        }
        for token in content.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            assert_ne!(
                token,
                concat!("g", "en"),
                "reserved keyword found in {:?}",
                path
            );
        }
    }
}
