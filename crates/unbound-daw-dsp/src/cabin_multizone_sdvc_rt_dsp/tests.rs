use super::{
    CabinChannelRtParams, CabinDspError, CabinMultizoneSdvcProcessor, CabinSdvcRtParams,
    MAX_CABIN_DSP_CHANNELS,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

#[test]
fn constructor_rejects_invalid_sample_rate_and_channel_count() {
    let low_sr = CabinMultizoneSdvcProcessor::new(4000.0, 4);
    assert!(matches!(low_sr, Err(CabinDspError::InvalidSampleRate)));

    let high_sr = CabinMultizoneSdvcProcessor::new(384_000.0, 4);
    assert!(matches!(high_sr, Err(CabinDspError::InvalidSampleRate)));

    let nan_sr = CabinMultizoneSdvcProcessor::new(f32::NAN, 4);
    assert!(matches!(nan_sr, Err(CabinDspError::InvalidSampleRate)));

    let zero_ch = CabinMultizoneSdvcProcessor::new(48_000.0, 0);
    assert!(matches!(zero_ch, Err(CabinDspError::InvalidChannelCount)));

    let over_ch = CabinMultizoneSdvcProcessor::new(48_000.0, MAX_CABIN_DSP_CHANNELS + 1);
    assert!(matches!(over_ch, Err(CabinDspError::InvalidChannelCount)));
}

#[test]
fn rt_process_block_zero_heap_allocation_1024x16() -> Result<(), CabinDspError> {
    const CHANNELS: usize = 16;
    const FRAMES: usize = 1024;
    let mut proc = CabinMultizoneSdvcProcessor::new(48_000.0, CHANNELS)?;

    let mut music_l = vec![0.0_f32; FRAMES];
    let mut music_r = vec![0.0_f32; FRAMES];
    let mut chime = vec![0.0_f32; FRAMES];
    for i in 0..FRAMES {
        let t = i as f32 * 0.05;
        music_l[i] = t.sin() * 0.4;
        music_r[i] = (t * 1.1).cos() * 0.4;
        chime[i] = if i % 128 == 0 { 0.25 } else { 0.0 };
    }

    for ch in 0..CHANNELS {
        proc.set_channel_params(
            ch,
            CabinChannelRtParams {
                delay_ms: ch as f32 * 0.75,
                gain_linear: 0.85,
                polarity_sign: if ch % 3 == 0 { -1.0 } else { 1.0 },
                xtc_cancel_amount: 0.2,
                chime_pan_weight: if ch < 2 { 1.0 } else { 0.1 },
                enabled: true,
            },
        );
    }
    proc.set_sdvc_params(CabinSdvcRtParams {
        low_band_gain_linear: 1.4,
        mid_band_gain_linear: 1.1,
        high_band_gain_linear: 1.25,
        master_gain_linear: 0.9,
        music_duck_gain_linear: 0.5,
        chime_gain_linear: 1.0,
        duck_smoothing_coeff: 0.02,
    });

    let mut storage = vec![vec![0.0_f32; FRAMES]; CHANNELS];
    let mut out_slices: Vec<&mut [f32]> = Vec::with_capacity(CHANNELS);
    let mut rest: &mut [Vec<f32>] = &mut storage;
    while let Some((first, tail)) = rest.split_first_mut() {
        out_slices.push(&mut first[..]);
        rest = tail;
    }

    let telemetry = assert_no_alloc(|| {
        proc.process_block_in_place(&music_l, &music_r, &chime, &mut out_slices)
    })?;

    assert_eq!(telemetry.active_channels, CHANNELS);
    assert_eq!(telemetry.processed_frames, FRAMES as u64);
    assert!(telemetry.peak_output_linear.is_finite());
    assert!(telemetry.peak_output_linear > 0.0);

    assert_no_alloc(|| proc.reset());
    Ok(())
}

#[test]
fn rt_and_offline_reference_match_within_1e6() -> Result<(), CabinDspError> {
    const SR: f32 = 48_000.0;
    const CHANNELS: usize = 8;
    const FRAMES: usize = 640;
    const BLOCK: usize = 96;

    let mut music_l = vec![0.0_f32; FRAMES];
    let mut music_r = vec![0.0_f32; FRAMES];
    let mut chime = vec![0.0_f32; FRAMES];
    for i in 0..FRAMES {
        let phase = i as f32 * 0.08;
        music_l[i] = (phase).sin() * 0.5 + (phase * 0.13).cos() * 0.25;
        music_r[i] = (phase * 0.7).cos() * 0.5 + (phase * 2.3).sin() * 0.15;
        chime[i] = if (100..220).contains(&i) {
            (phase * 3.1).sin() * 0.3
        } else {
            0.0
        };
    }

    let ch_params: Vec<CabinChannelRtParams> = (0..CHANNELS)
        .map(|ch| CabinChannelRtParams {
            delay_ms: 0.4 + ch as f32 * 1.15,
            gain_linear: 0.7 + (ch as f32 * 0.05),
            polarity_sign: if ch % 2 == 0 { 1.0 } else { -1.0 },
            xtc_cancel_amount: 0.18,
            chime_pan_weight: if ch == 0 || ch == 1 { 0.9 } else { 0.15 },
            enabled: ch != 5,
        })
        .collect();

    let sdvc = CabinSdvcRtParams {
        low_band_gain_linear: 1.35,
        mid_band_gain_linear: 1.05,
        high_band_gain_linear: 1.2,
        master_gain_linear: 0.95,
        music_duck_gain_linear: 0.35,
        chime_gain_linear: 0.9,
        duck_smoothing_coeff: 0.03,
    };

    let offline = CabinMultizoneSdvcProcessor::render_offline_reference(
        SR, CHANNELS, &ch_params, sdvc, &music_l, &music_r, &chime,
    )?;

    let mut rt = CabinMultizoneSdvcProcessor::new(SR, CHANNELS)?;
    for (idx, p) in ch_params.iter().copied().enumerate() {
        rt.set_channel_params(idx, p);
    }
    rt.set_sdvc_params(sdvc);

    let mut rt_out = vec![vec![0.0_f32; FRAMES]; CHANNELS];
    let mut cursor = 0_usize;
    while cursor < FRAMES {
        let end = (cursor + BLOCK).min(FRAMES);
        let mut slices: Vec<&mut [f32]> = Vec::with_capacity(CHANNELS);
        let mut rest: &mut [Vec<f32>] = &mut rt_out;
        while let Some((first, tail)) = rest.split_first_mut() {
            slices.push(&mut first[cursor..end]);
            rest = tail;
        }
        rt.process_block_in_place(
            &music_l[cursor..end],
            &music_r[cursor..end],
            &chime[cursor..end],
            &mut slices,
        )?;
        cursor = end;
    }

    let mut max_err = 0.0_f32;
    for ch in 0..CHANNELS {
        for i in 0..FRAMES {
            let err = (rt_out[ch][i] - offline[ch][i]).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }
    assert!(max_err <= 1.0e-6, "max_err={max_err}");
    Ok(())
}

#[test]
fn fractional_delay_impulse_peak_within_half_sample() -> Result<(), CabinDspError> {
    const SR: f32 = 48_000.0;
    const FRAMES: usize = 512;
    let target_delay_ms = 2.35_f32;
    let expected_samples = target_delay_ms * 0.001 * SR;

    let mut proc = CabinMultizoneSdvcProcessor::new(SR, 1)?;
    proc.set_channel_params(
        0,
        CabinChannelRtParams {
            delay_ms: target_delay_ms,
            gain_linear: 1.0,
            polarity_sign: 1.0,
            xtc_cancel_amount: 0.0,
            chime_pan_weight: 1.0,
            enabled: true,
        },
    );
    proc.set_sdvc_params(CabinSdvcRtParams {
        chime_gain_linear: 1.0,
        master_gain_linear: 1.0,
        ..CabinSdvcRtParams::default()
    });

    let silence = vec![0.0_f32; FRAMES];
    let mut impulse = vec![0.0_f32; FRAMES];
    impulse[0] = 1.0;
    let mut out = vec![0.0_f32; FRAMES];
    proc.process_block_in_place(&silence, &silence, &impulse, &mut [&mut out])?;

    let mut peak_idx = 0_usize;
    let mut peak_val = 0.0_f32;
    for (idx, val) in out.iter().copied().enumerate() {
        if val.abs() > peak_val {
            peak_val = val.abs();
            peak_idx = idx;
        }
    }

    let sample_err = (peak_idx as f32 - expected_samples).abs();
    assert!(
        sample_err <= 0.5,
        "peak_idx={peak_idx}, expected={expected_samples}, err={sample_err}"
    );
    assert!(peak_val >= 0.5);
    Ok(())
}

#[test]
fn ducking_polarity_and_non_finite_sanitization() -> Result<(), CabinDspError> {
    const SR: f32 = 48_000.0;
    const FRAMES: usize = 1024;

    let mut music_l = vec![0.5_f32; FRAMES];
    let mut music_r = vec![0.5_f32; FRAMES];
    let chime = vec![0.0_f32; FRAMES];
    music_l[10] = f32::NAN;
    music_r[11] = f32::INFINITY;

    let mut proc = CabinMultizoneSdvcProcessor::new(SR, 2)?;
    proc.set_channel_params(
        0,
        CabinChannelRtParams {
            delay_ms: 0.0,
            gain_linear: 1.0,
            polarity_sign: 1.0,
            xtc_cancel_amount: 0.0,
            chime_pan_weight: 0.0,
            enabled: true,
        },
    );
    proc.set_channel_params(
        1,
        CabinChannelRtParams {
            delay_ms: 0.0,
            gain_linear: 1.0,
            polarity_sign: -1.0,
            xtc_cancel_amount: 0.0,
            chime_pan_weight: 0.0,
            enabled: true,
        },
    );
    proc.set_sdvc_params(CabinSdvcRtParams {
        low_band_gain_linear: 1.0,
        mid_band_gain_linear: 1.0,
        high_band_gain_linear: 1.0,
        master_gain_linear: 1.0,
        music_duck_gain_linear: 0.25,
        chime_gain_linear: 1.0,
        duck_smoothing_coeff: 0.05,
    });

    let mut out0 = vec![0.0_f32; FRAMES];
    let mut out1 = vec![0.0_f32; FRAMES];
    let telemetry =
        proc.process_block_in_place(&music_l, &music_r, &chime, &mut [&mut out0, &mut out1])?;

    assert!((telemetry.current_duck_gain_linear - 0.25).abs() < 1.0e-3);
    assert!(out0.iter().all(|v| v.is_finite()));
    assert!(out1.iter().all(|v| v.is_finite()));

    let tail_l = out0[FRAMES - 1];
    let tail_r = out1[FRAMES - 1];
    assert!(tail_l > 0.0);
    assert!(tail_r < 0.0);
    assert!((tail_l + tail_r).abs() < 1.0e-3);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let mod_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cabin_multizone_sdvc_rt_dsp");
    let slash_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let kw_unsafe = format!("{}{}", "un", "safe");
    let kw_extern = format!("{}{}", "ex", "tern");
    let kw_hashmap = format!("{}{}", "Hash", "Map");
    let kw_hashset = format!("{}{}", "Hash", "Set");
    let call_unwrap = format!("{}{}", ".un", "wrap(");
    let call_expect = format!("{}{}", ".ex", "pect(");
    let mac_panic = format!("{}{}", "pan", "ic!");
    let mac_todo = format!("{}{}", "to", "do!");
    let mac_unimpl = format!("{}{}", "unimple", "mented!");

    for entry in fs::read_dir(&mod_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let forbidden = [
            &slash_slash,
            &block_open,
            &block_close,
            &kw_unsafe,
            &kw_extern,
            &kw_hashmap,
            &kw_hashset,
            &call_unwrap,
            &call_expect,
            &mac_panic,
            &mac_todo,
            &mac_unimpl,
        ];
        for token in forbidden {
            assert!(
                !content.contains(token.as_str()),
                "{file_name} 含违禁片段: {token}"
            );
        }
    }
    Ok(())
}
