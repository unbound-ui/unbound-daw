use super::{
    HYDRO_DENORMAL_FLOOR, HydroPassiveSonarProcessor, HydroSonarDspConfig, HydroSonarDspError,
    MAX_DELAY_LINE_SAMPLES, MAX_HYDRO_RT_CHANNELS,
};
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn make_default_config(channel_count: usize) -> HydroSonarDspConfig {
    let mut weights = [0.0_f32; MAX_HYDRO_RT_CHANNELS];
    let uniform = 1.0 / (channel_count as f32);
    for slot in weights.iter_mut().take(channel_count) {
        *slot = uniform;
    }
    HydroSonarDspConfig {
        sample_rate_hz: 48_000.0,
        channel_count,
        highpass_cutoff_hz: 20.0,
        transient_threshold_linear: 0.5,
        delay_samples: [0; MAX_HYDRO_RT_CHANNELS],
        channel_weights: weights,
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32, phase_offset: f32) {
    for (i, slot) in buf.iter_mut().enumerate() {
        let t = (i as f32) / sample_rate_hz;
        *slot = amp * (core::f32::consts::TAU * freq_hz * t + phase_offset).sin();
    }
}

#[test]
fn config_validation_rejects_invalid_params() {
    let mut cfg = make_default_config(4);
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        HydroPassiveSonarProcessor::new(cfg).err(),
        Some(HydroSonarDspError::InvalidSampleRate)
    );

    cfg = make_default_config(4);
    cfg.channel_count = 0;
    assert_eq!(
        HydroPassiveSonarProcessor::new(cfg).err(),
        Some(HydroSonarDspError::InvalidChannelCount)
    );

    cfg = make_default_config(4);
    cfg.channel_count = MAX_HYDRO_RT_CHANNELS + 1;
    assert_eq!(
        HydroPassiveSonarProcessor::new(cfg).err(),
        Some(HydroSonarDspError::InvalidChannelCount)
    );

    cfg = make_default_config(4);
    cfg.delay_samples[2] = MAX_DELAY_LINE_SAMPLES;
    assert_eq!(
        HydroPassiveSonarProcessor::new(cfg).err(),
        Some(HydroSonarDspError::DelayOutOfRange)
    );

    cfg = make_default_config(4);
    cfg.highpass_cutoff_hz = 25_000.0;
    assert_eq!(
        HydroPassiveSonarProcessor::new(cfg).err(),
        Some(HydroSonarDspError::InvalidFilterCutoff)
    );
}

#[test]
fn zero_alloc_rt_multichannel() -> Result<(), HydroSonarDspError> {
    let cfg = make_default_config(MAX_HYDRO_RT_CHANNELS);
    let mut processor = HydroPassiveSonarProcessor::new(cfg)?;
    let block = 128_usize;
    let mut ch_buffers = [[0.0_f32; 128]; MAX_HYDRO_RT_CHANNELS];
    for (ch, buf) in ch_buffers.iter_mut().enumerate() {
        fill_sine(buf, 500.0 + (ch as f32) * 15.0, 48_000.0, 0.2, 0.0);
    }
    let refs: [&[f32]; MAX_HYDRO_RT_CHANNELS] = [
        &ch_buffers[0],
        &ch_buffers[1],
        &ch_buffers[2],
        &ch_buffers[3],
        &ch_buffers[4],
        &ch_buffers[5],
        &ch_buffers[6],
        &ch_buffers[7],
    ];
    let mut out = [0.0_f32; 128];

    let metrics = assert_no_alloc(|| {
        let mut last = Ok(Default::default());
        for _ in 0..32 {
            last = processor
                .process_multichannel_block(&refs[..block.min(MAX_HYDRO_RT_CHANNELS)], &mut out);
        }
        last
    })?;
    assert!(metrics.beam_rms_linear.is_finite());
    assert!(metrics.snr_estimate_db.is_finite());
    Ok(())
}

#[test]
fn delay_and_sum_coherent_gain() -> Result<(), HydroSonarDspError> {
    let n = 8_usize;
    let frames = 2048_usize;
    let sample_rate = 48_000.0_f32;
    let freq = 1000.0_f32;
    let amp = 0.25_f32;

    let mut cfg_single = make_default_config(1);
    cfg_single.channel_weights[0] = 1.0;
    let mut proc_single = HydroPassiveSonarProcessor::new(cfg_single)?;

    let mut cfg_array = make_default_config(n);
    cfg_array.channel_weights = [1.0; MAX_HYDRO_RT_CHANNELS];

    let mut base = vec![0.0_f32; frames];
    fill_sine(&mut base, freq, sample_rate, amp, 0.0);
    let mut delayed_channels = vec![vec![0.0_f32; frames]; n];
    for (ch, ch_buf) in delayed_channels.iter_mut().enumerate() {
        let delay = ch * 4;
        cfg_array.delay_samples[ch] = (n - 1 - ch) * 4;
        for i in delay..frames {
            ch_buf[i] = base[i - delay];
        }
    }
    let mut proc_array = HydroPassiveSonarProcessor::new(cfg_array)?;

    let single_refs = [base.as_slice()];
    let mut single_out = vec![0.0_f32; frames];
    let m_single = proc_single.process_multichannel_block(&single_refs, &mut single_out)?;

    let array_refs: Vec<&[f32]> = delayed_channels.iter().map(Vec::as_slice).collect();
    let mut array_out = vec![0.0_f32; frames];
    let _m_array = proc_array.process_multichannel_block(&array_refs, &mut array_out)?;

    let steady_start = 512_usize;
    let single_rms = (single_out[steady_start..]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / ((frames - steady_start) as f64))
        .sqrt();
    let array_rms = (array_out[steady_start..]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / ((frames - steady_start) as f64))
        .sqrt();

    let measured_gain_db = 20.0 * (array_rms / single_rms).log10();
    let theoretical_gain_db = 20.0 * (n as f64).log10();
    assert!((measured_gain_db - theoretical_gain_db).abs() <= 0.1);
    assert!(m_single.beam_rms_linear > 0.0);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), HydroSonarDspError> {
    let cfg = make_default_config(2);
    let mut processor = HydroPassiveSonarProcessor::new(cfg)?;
    let ch0 = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        HYDRO_DENORMAL_FLOOR * 0.1,
        0.5,
        0.0,
    ];
    let ch1 = [
        0.2,
        f32::NAN,
        -HYDRO_DENORMAL_FLOOR * 0.5,
        0.1,
        f32::INFINITY,
        0.0,
    ];
    let inputs = [ch0.as_slice(), ch1.as_slice()];
    let mut out = [0.0_f32; 6];
    let metrics = processor.process_multichannel_block(&inputs, &mut out)?;

    assert_eq!(metrics.sanitized_sample_count, 7);
    assert!(out.iter().all(|s| s.is_finite()));
    assert!(metrics.beam_rms_linear.is_finite());
    assert!(metrics.beam_rms_dbfs.is_finite());
    assert!(metrics.snr_estimate_db.is_finite());
    Ok(())
}

#[test]
fn transient_event_counter() -> Result<(), HydroSonarDspError> {
    let mut cfg = make_default_config(2);
    cfg.transient_threshold_linear = 0.4;
    cfg.highpass_cutoff_hz = 10.0;
    let mut processor = HydroPassiveSonarProcessor::new(cfg)?;

    let mut ch = vec![0.0_f32; 256];
    for i in 10..20 {
        ch[i] = 0.8;
    }
    for i in 80..95 {
        ch[i] = 0.9;
    }
    for i in 160..170 {
        ch[i] = -0.85;
    }
    let inputs = [ch.as_slice(), ch.as_slice()];
    let mut out = vec![0.0_f32; 256];
    let metrics = processor.process_multichannel_block(&inputs, &mut out)?;
    assert_eq!(metrics.transient_event_count, 3);

    processor.reset();
    let silent = vec![0.0_f32; 64];
    let silent_inputs = [silent.as_slice(), silent.as_slice()];
    let mut silent_out = vec![0.0_f32; 64];
    let m2 = processor.process_multichannel_block(&silent_inputs, &mut silent_out)?;
    assert_eq!(m2.transient_event_count, 0);
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), HydroSonarDspError> {
    let mut cfg = make_default_config(4);
    cfg.delay_samples = [0, 3, 7, 11, 0, 0, 0, 0];
    let frames = 1024_usize;
    let mut channels = vec![vec![0.0_f32; frames]; 4];
    for (ch, buf) in channels.iter_mut().enumerate() {
        fill_sine(
            buf,
            440.0 + (ch as f32) * 30.0,
            48_000.0,
            0.3,
            (ch as f32) * 0.4,
        );
    }

    let mut offline_proc = HydroPassiveSonarProcessor::new(cfg)?;
    let full_refs: Vec<&[f32]> = channels.iter().map(Vec::as_slice).collect();
    let mut offline_out = vec![0.0_f32; frames];
    let _offline_m = offline_proc.process_multichannel_block(&full_refs, &mut offline_out)?;

    let mut rt_proc = HydroPassiveSonarProcessor::new(cfg)?;
    let mut rt_out = vec![0.0_f32; frames];
    let block = 128_usize;
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let slice_refs: Vec<&[f32]> = channels.iter().map(|c| &c[start..end]).collect();
        let _rt_m = rt_proc.process_multichannel_block(&slice_refs, &mut rt_out[start..end])?;
    }

    let max_diff = offline_out
        .iter()
        .zip(rt_out.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff <= 1.0e-6);
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("hydro_passive_sonar_rt_dsp");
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
    assert_eq!(checked, 6);
    Ok(())
}
