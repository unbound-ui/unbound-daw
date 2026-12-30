use assert_no_alloc::assert_no_alloc;

use super::{
    IntercomBlockControl, IntercomDspError, IntercomMixMinusConfig, IntercomMixMinusProcessor,
    MAX_INTERCOM_RT_BUSES, MAX_INTERCOM_RT_FRAMES,
};

fn build_unity_crosspoint_control() -> IntercomBlockControl {
    let mut control = IntercomBlockControl::default();
    for src in 0..MAX_INTERCOM_RT_BUSES {
        for dst in 0..MAX_INTERCOM_RT_BUSES {
            control.crosspoint_gains[src][dst] = 0.2;
        }
    }
    control
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut bad_sr = IntercomMixMinusConfig::default();
    bad_sr.sample_rate_hz = 22_050.0;
    assert_eq!(
        IntercomMixMinusProcessor::new(bad_sr).err(),
        Some(IntercomDspError::InvalidSampleRate)
    );

    let mut bad_buses = IntercomMixMinusConfig::default();
    bad_buses.bus_count = 0;
    assert_eq!(
        IntercomMixMinusProcessor::new(bad_buses).err(),
        Some(IntercomDspError::InvalidBusCount)
    );

    let mut bad_buses_high = IntercomMixMinusConfig::default();
    bad_buses_high.bus_count = MAX_INTERCOM_RT_BUSES + 1;
    assert_eq!(
        IntercomMixMinusProcessor::new(bad_buses_high).err(),
        Some(IntercomDspError::InvalidBusCount)
    );

    let mut bad_filter = IntercomMixMinusConfig::default();
    bad_filter.voice_hpf_hz = 4_000.0;
    bad_filter.voice_lpf_hz = 2_000.0;
    assert_eq!(
        IntercomMixMinusProcessor::new(bad_filter).err(),
        Some(IntercomDspError::InvalidFilterOrEnvelopeParam)
    );

    let mut bad_env = IntercomMixMinusConfig::default();
    bad_env.ifb_duck_attack_ms = f32::NAN;
    assert_eq!(
        IntercomMixMinusProcessor::new(bad_env).err(),
        Some(IntercomDspError::InvalidFilterOrEnvelopeParam)
    );
}

#[test]
fn slice_and_block_length_validation() -> Result<(), IntercomDspError> {
    let mut config = IntercomMixMinusConfig::default();
    config.bus_count = 2;
    let mut proc = IntercomMixMinusProcessor::new(config)?;
    let control = IntercomBlockControl::default();

    let in0 = [0.0_f32; 64];
    let ifb0 = [0.0_f32; 64];
    let mut out0 = [0.0_f32; 64];
    let inputs = [&in0[..]];
    let ifbs = [&ifb0[..]];
    let mut outputs = [&mut out0[..]];
    assert_eq!(
        proc.process_block_rt(&inputs, &ifbs, &control, &mut outputs),
        Err(IntercomDspError::ChannelSliceMismatch)
    );

    let empty = [0.0_f32; 0];
    let mut out_empty0 = [0.0_f32; 0];
    let mut out_empty1 = [0.0_f32; 0];
    let in_empty = [&empty[..], &empty[..]];
    let ifb_empty = [&empty[..], &empty[..]];
    let mut outs_empty = [&mut out_empty0[..], &mut out_empty1[..]];
    assert_eq!(
        proc.process_block_rt(&in_empty, &ifb_empty, &control, &mut outs_empty),
        Err(IntercomDspError::InvalidBlockLength)
    );

    let too_long = vec![0.0_f32; MAX_INTERCOM_RT_FRAMES + 1];
    let mut out_long0 = vec![0.0_f32; MAX_INTERCOM_RT_FRAMES + 1];
    let mut out_long1 = vec![0.0_f32; MAX_INTERCOM_RT_FRAMES + 1];
    let in_long = [&too_long[..], &too_long[..]];
    let ifb_long = [&too_long[..], &too_long[..]];
    let mut outs_long = [&mut out_long0[..], &mut out_long1[..]];
    assert_eq!(
        proc.process_block_rt(&in_long, &ifb_long, &control, &mut outs_long),
        Err(IntercomDspError::InvalidBlockLength)
    );

    Ok(())
}

#[test]
fn rt_process_block_zero_heap_alloc() -> Result<(), IntercomDspError> {
    let config = IntercomMixMinusConfig::default();
    let mut proc = IntercomMixMinusProcessor::new(config)?;
    let control = build_unity_crosspoint_control();

    let mut in_buf = [[0.0_f32; 512]; MAX_INTERCOM_RT_BUSES];
    let ifb_buf = [[0.0_f32; 512]; MAX_INTERCOM_RT_BUSES];
    let mut out_buf = [[0.0_f32; 512]; MAX_INTERCOM_RT_BUSES];

    for bus in 0..MAX_INTERCOM_RT_BUSES {
        for frame in 0..512 {
            let phase = ((bus * 17 + frame) as f32) * 0.05;
            in_buf[bus][frame] = phase.sin() * 0.25;
        }
    }

    let in_refs: [&[f32]; MAX_INTERCOM_RT_BUSES] = [
        &in_buf[0], &in_buf[1], &in_buf[2], &in_buf[3], &in_buf[4], &in_buf[5], &in_buf[6],
        &in_buf[7],
    ];
    let ifb_refs: [&[f32]; MAX_INTERCOM_RT_BUSES] = [
        &ifb_buf[0],
        &ifb_buf[1],
        &ifb_buf[2],
        &ifb_buf[3],
        &ifb_buf[4],
        &ifb_buf[5],
        &ifb_buf[6],
        &ifb_buf[7],
    ];
    let [o0, o1, o2, o3, o4, o5, o6, o7] = &mut out_buf;
    let mut out_refs: [&mut [f32]; MAX_INTERCOM_RT_BUSES] = [o0, o1, o2, o3, o4, o5, o6, o7];

    assert_no_alloc(|| {
        for _ in 0..1000 {
            let result = proc.process_block_rt(&in_refs, &ifb_refs, &control, &mut out_refs);
            assert!(result.is_ok());
        }
    });

    Ok(())
}

#[test]
fn rt_vs_offline_numerical_parity() -> Result<(), IntercomDspError> {
    let mut config = IntercomMixMinusConfig::default();
    config.bus_count = 4;
    let mut control = IntercomBlockControl::default();
    for src in 0..4 {
        for dst in 0..4 {
            control.crosspoint_gains[src][dst] = if src == dst { 0.8 } else { 0.35 };
        }
    }
    control.ifb_talk_active[1] = true;
    control.ifb_duck_gain_lin[1] = 0.2;

    let total_frames = 3072usize;
    let chunk_size = 512usize;
    let mut inputs_data = vec![vec![0.0_f32; total_frames]; 4];
    let mut ifb_data = vec![vec![0.0_f32; total_frames]; 4];
    for bus in 0..4 {
        for frame in 0..total_frames {
            let t = frame as f32 / config.sample_rate_hz;
            inputs_data[bus][frame] =
                (core::f32::consts::TAU * (300.0 + bus as f32 * 180.0) * t).sin() * 0.4;
            if bus == 1 {
                ifb_data[bus][frame] = (core::f32::consts::TAU * 1000.0 * t).sin() * 0.25;
            }
        }
    }

    let mut proc_offline = IntercomMixMinusProcessor::new(config)?;
    let mut out_offline = vec![vec![0.0_f32; total_frames]; 4];
    let in_all = [
        &inputs_data[0][..],
        &inputs_data[1][..],
        &inputs_data[2][..],
        &inputs_data[3][..],
    ];
    let ifb_all = [
        &ifb_data[0][..],
        &ifb_data[1][..],
        &ifb_data[2][..],
        &ifb_data[3][..],
    ];
    let [of0, of1, of2, of3] = &mut out_offline[..] else {
        return Err(IntercomDspError::ChannelSliceMismatch);
    };
    let mut out_all_refs: [&mut [f32]; 4] = [of0, of1, of2, of3];
    let offline_meter =
        proc_offline.process_offline_buffer(&in_all, &ifb_all, &control, &mut out_all_refs)?;

    let mut proc_rt = IntercomMixMinusProcessor::new(config)?;
    let mut out_rt = vec![vec![0.0_f32; total_frames]; 4];
    let mut offset = 0usize;
    while offset < total_frames {
        let end = (offset + chunk_size).min(total_frames);
        let in_chunk = [
            &inputs_data[0][offset..end],
            &inputs_data[1][offset..end],
            &inputs_data[2][offset..end],
            &inputs_data[3][offset..end],
        ];
        let ifb_chunk = [
            &ifb_data[0][offset..end],
            &ifb_data[1][offset..end],
            &ifb_data[2][offset..end],
            &ifb_data[3][offset..end],
        ];
        let [r0, r1, r2, r3] = &mut out_rt[..] else {
            return Err(IntercomDspError::ChannelSliceMismatch);
        };
        let mut out_chunk: [&mut [f32]; 4] = [
            &mut r0[offset..end],
            &mut r1[offset..end],
            &mut r2[offset..end],
            &mut r3[offset..end],
        ];
        let _ = proc_rt.process_block_rt(&in_chunk, &ifb_chunk, &control, &mut out_chunk)?;
        offset = end;
    }

    let mut max_err = 0.0_f32;
    for bus in 0..4 {
        for frame in 0..total_frames {
            let err = (out_offline[bus][frame] - out_rt[bus][frame]).abs();
            if err > max_err {
                max_err = err;
            }
        }
        assert!(offline_meter.output_peak_lin[bus].is_finite());
    }
    assert!(max_err <= 1.0e-6);

    Ok(())
}

#[test]
fn mix_minus_null_self_and_ifb_ducking_and_feedback_guard() -> Result<(), IntercomDspError> {
    let mut config = IntercomMixMinusConfig::default();
    config.bus_count = 2;
    config.feedback_guard_ceiling_lin = 0.5;
    config.ifb_duck_attack_ms = 2.0;
    config.ifb_duck_release_ms = 20.0;
    config.feedback_hold_ms = 10.0;

    let mut proc = IntercomMixMinusProcessor::new(config)?;
    let frames = 1024usize;
    let mut control = IntercomBlockControl::default();
    control.crosspoint_gains[0][0] = 1.0;
    control.crosspoint_gains[1][0] = 1.0;
    control.crosspoint_gains[0][1] = 1.0;
    control.exclude_self_mask[0] = true;
    control.exclude_self_mask[1] = true;

    let mut bus0_in = vec![0.0_f32; frames];
    let bus1_zero = vec![0.0_f32; frames];
    let ifb_zero = vec![0.0_f32; frames];
    for frame in 0..frames {
        let t = frame as f32 / config.sample_rate_hz;
        bus0_in[frame] = (core::f32::consts::TAU * 1000.0 * t).sin() * 0.4;
    }
    let mut out0 = vec![0.0_f32; frames];
    let mut out1 = vec![0.0_f32; frames];
    let meter_mm = proc.process_block_rt(
        &[&bus0_in, &bus1_zero],
        &[&ifb_zero, &ifb_zero],
        &control,
        &mut [&mut out0, &mut out1],
    )?;
    let self_peak = out0.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    assert!(self_peak <= 1.0e-7);
    assert!(meter_mm.output_peak_lin[1] > 0.05);

    proc.reset();
    let mut duck_ctrl = IntercomBlockControl::default();
    duck_ctrl.crosspoint_gains[0][1] = 1.0;
    duck_ctrl.ifb_talk_active[1] = true;
    duck_ctrl.ifb_duck_gain_lin[1] = 0.1;
    let meter_duck = proc.process_block_rt(
        &[&bus0_in, &bus1_zero],
        &[&ifb_zero, &ifb_zero],
        &duck_ctrl,
        &mut [&mut out0, &mut out1],
    )?;
    assert!(meter_duck.ifb_duck_gain_applied[1] < 0.25);

    let mut spike = vec![0.0_f32; frames];
    for frame in 0..frames {
        let t = frame as f32 / config.sample_rate_hz;
        spike[frame] = (core::f32::consts::TAU * 1000.0 * t).sin() * 4.0;
    }
    proc.reset();
    let mut guard_ctrl = IntercomBlockControl::default();
    guard_ctrl.crosspoint_gains[0][1] = 1.0;
    let meter_guard = proc.process_block_rt(
        &[&spike, &bus1_zero],
        &[&ifb_zero, &ifb_zero],
        &guard_ctrl,
        &mut [&mut out0, &mut out1],
    )?;
    assert!(meter_guard.feedback_guard_active[1]);
    for &s in &out1 {
        assert!(s.is_finite());
        assert!(s.abs() <= config.feedback_guard_ceiling_lin + 1.0e-4);
    }

    let mut poison = vec![0.0_f32; frames];
    poison[0] = f32::NAN;
    poison[1] = f32::INFINITY;
    poison[2] = f32::NEG_INFINITY;
    poison[3] = 1.0e-42;
    poison[4] = -1.0e-42;
    proc.reset();
    let _ = proc.process_block_rt(
        &[&poison, &bus1_zero],
        &[&poison, &ifb_zero],
        &guard_ctrl,
        &mut [&mut out0, &mut out1],
    )?;
    for &s in out0.iter().chain(out1.iter()) {
        assert!(s.is_finite());
    }

    let mut mute_ctrl = guard_ctrl;
    mute_ctrl.tally_speaker_mute[1] = true;
    let meter_mute = proc.process_block_rt(
        &[&bus0_in, &bus1_zero],
        &[&ifb_zero, &ifb_zero],
        &mute_ctrl,
        &mut [&mut out0, &mut out1],
    )?;
    assert_eq!(meter_mute.output_peak_lin[1], 0.0);
    assert!(out1.iter().all(|&s| s == 0.0));

    Ok(())
}
