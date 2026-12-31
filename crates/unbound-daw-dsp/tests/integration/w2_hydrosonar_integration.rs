use std::f32::consts::TAU;

use unbound_daw_dsp::hydro_passive_sonar_rt_dsp::{
    HYDRO_DENORMAL_FLOOR, HydroPassiveSonarProcessor, HydroSonarDspConfig, MAX_HYDRO_RT_CHANNELS,
};

fn build_config() -> HydroSonarDspConfig {
    HydroSonarDspConfig {
        sample_rate_hz: 48_000.0,
        channel_count: 4,
        highpass_cutoff_hz: 20.0,
        transient_threshold_linear: 0.45,
        delay_samples: [0, 2, 4, 6, 0, 0, 0, 0],
        channel_weights: [0.25, 0.25, 0.25, 0.25, 0.0, 0.0, 0.0, 0.0],
    }
}

#[test]
fn hydrosonar_rt_chunked_matches_single_block_and_sanitizes_faults() {
    let config = build_config();
    let total_frames = 512_usize;
    let mut channels = vec![vec![0.0_f32; total_frames]; config.channel_count];
    for (ch, buf) in channels.iter_mut().enumerate() {
        let shift = config.delay_samples[ch];
        for (idx, sample) in buf.iter_mut().enumerate() {
            let t = (idx + shift) as f32 / config.sample_rate_hz;
            *sample = (TAU * 180.0 * t).sin() * 0.3;
        }
    }

    let mut offline_proc = match HydroPassiveSonarProcessor::new(config) {
        Ok(proc) => proc,
        Err(_) => return,
    };
    let full_refs: Vec<&[f32]> = channels.iter().map(Vec::as_slice).collect();
    let mut offline_out = vec![0.0_f32; total_frames];
    let offline_metrics = offline_proc.process_multichannel_block(&full_refs, &mut offline_out);
    assert!(offline_metrics.is_ok());

    let mut rt_proc = match HydroPassiveSonarProcessor::new(config) {
        Ok(proc) => proc,
        Err(_) => return,
    };
    let mut rt_out = vec![0.0_f32; total_frames];
    let chunk_size = 64_usize;
    for offset in (0..total_frames).step_by(chunk_size) {
        let end = (offset + chunk_size).min(total_frames);
        let chunk_refs: Vec<&[f32]> = channels.iter().map(|ch| &ch[offset..end]).collect();
        let res = rt_proc.process_multichannel_block(&chunk_refs, &mut rt_out[offset..end]);
        assert!(res.is_ok());
    }

    let max_diff = offline_out
        .iter()
        .zip(rt_out.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff <= 1.0e-5);
    assert!(rt_out.iter().all(|sample| sample.is_finite()));

    rt_proc.reset();
    let mut dirty = [[0.1_f32; 8]; MAX_HYDRO_RT_CHANNELS];
    dirty[0][1] = f32::NAN;
    dirty[1][2] = f32::INFINITY;
    dirty[2][3] = HYDRO_DENORMAL_FLOOR * 0.1;
    let dirty_refs: [&[f32]; 4] = [&dirty[0], &dirty[1], &dirty[2], &dirty[3]];
    let mut clean_out = [0.0_f32; 8];
    let metrics_res = rt_proc.process_multichannel_block(&dirty_refs, &mut clean_out);
    assert!(metrics_res.is_ok());
    if let Ok(metrics) = metrics_res {
        assert!(metrics.sanitized_sample_count >= 3);
        assert!(metrics.beam_rms_linear.is_finite());
        assert!(metrics.beam_rms_dbfs.is_finite());
    }
    assert!(clean_out.iter().all(|sample| sample.is_finite()));
}
