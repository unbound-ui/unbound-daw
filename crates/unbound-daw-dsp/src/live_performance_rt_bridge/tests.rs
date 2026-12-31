use super::{
    ActiveBusSource, BridgeCommand, BridgeError, DEFAULT_FAILOVER_RAMP_MS, DEFAULT_SAMPLE_RATE_HZ,
    LiveBusSwitchCommand, LivePerformanceRtBridge, LiveTransitionIntent, LowLatencyMode,
    MAX_CONTROL_QUEUE_CAPACITY, MAX_INSERT_SLOTS, MAX_SWITCH_PEAK_DELTA, equal_power_gains,
    sanitize_block_in_place,
};
use core::f32::consts::TAU;

fn make_sine_block(freq_hz: f32, sample_rate_hz: f32, frames: usize, amp: f32) -> Vec<f32> {
    let mut buf = Vec::with_capacity(frames);
    for idx in 0..frames {
        let phase = TAU * freq_hz * (idx as f32) / sample_rate_hz;
        buf.push(phase.sin() * amp);
    }
    buf
}

#[test]
fn constructor_rejects_invalid_parameters_with_chinese_errors() {
    let bad_sr = LivePerformanceRtBridge::new(0.0, 2, 256, 4800);
    assert_eq!(bad_sr.err(), Some(BridgeError::InvalidSampleRate));
    assert!(BridgeError::InvalidSampleRate.message().contains("采样率"));

    let bad_ch = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 0, 256, 4800);
    assert_eq!(bad_ch.err(), Some(BridgeError::InvalidChannels));
    assert!(BridgeError::InvalidChannels.message().contains("声道"));

    let bad_frames = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 2, 0, 4800);
    assert_eq!(bad_frames.err(), Some(BridgeError::InvalidBlockFrames));
    assert!(BridgeError::InvalidBlockFrames.message().contains("帧数"));
}

#[test]
fn queue_overflow_drops_command_and_counts_accurately() -> Result<(), BridgeError> {
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 2, 256, 48_000)?;
    for idx in 0..MAX_CONTROL_QUEUE_CAPACITY {
        bridge.enqueue_command(BridgeCommand::Heartbeat { seq: idx as u64 })?;
    }
    assert_eq!(bridge.pending_command_count(), MAX_CONTROL_QUEUE_CAPACITY);
    let overflow = bridge.enqueue_command(BridgeCommand::Heartbeat { seq: 999 });
    assert_eq!(overflow, Err(BridgeError::QueueFull));
    assert_eq!(bridge.telemetry_snapshot().dropped_command_count, 1);
    assert_eq!(bridge.drain_pending_commands(), MAX_CONTROL_QUEUE_CAPACITY);
    assert_eq!(
        bridge.telemetry_snapshot().applied_command_count,
        MAX_CONTROL_QUEUE_CAPACITY as u64
    );
    Ok(())
}

#[test]
fn bus_switch_1khz_sine_respects_peak_delta_threshold() -> Result<(), BridgeError> {
    let frames = 512usize;
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 2, frames, 48_000)?;
    let primary_l = make_sine_block(1000.0, DEFAULT_SAMPLE_RATE_HZ, frames, 0.8);
    let primary_r = make_sine_block(1000.0, DEFAULT_SAMPLE_RATE_HZ, frames, 0.8);
    let standby_l = make_sine_block(1000.0, DEFAULT_SAMPLE_RATE_HZ, frames, 0.8);
    let standby_r = make_sine_block(1000.0, DEFAULT_SAMPLE_RATE_HZ, frames, 0.8);
    let mut out_l = vec![0.0f32; frames];
    let mut out_r = vec![0.0f32; frames];

    bridge.enqueue_bus_switch(LiveBusSwitchCommand {
        target_bus: ActiveBusSource::StandbyBus,
        ramp_ms: DEFAULT_FAILOVER_RAMP_MS,
    })?;

    let snap = bridge.process_block(
        &[primary_l.as_slice(), primary_r.as_slice()],
        &[standby_l.as_slice(), standby_r.as_slice()],
        &mut [out_l.as_mut_slice(), out_r.as_mut_slice()],
    )?;
    assert!(
        snap.peak_delta_on_switch <= MAX_SWITCH_PEAK_DELTA,
        "peak_delta_on_switch={}",
        snap.peak_delta_on_switch
    );
    assert!(snap.peak_delta_on_switch.is_finite());
    assert_eq!(snap.active_bus, ActiveBusSource::StandbyBus);
    Ok(())
}

#[test]
fn transition_intent_drives_crossfade_and_pdc_bypass() -> Result<(), BridgeError> {
    let frames = 256usize;
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 2, frames, 48_000)?;
    let summary = bridge.set_insert_latencies(&[64, 512, 1024, 32])?;
    assert_eq!(summary.effective_latency_samples, 1632);
    assert_eq!(summary.bypassed_insert_count, 0);

    bridge.enqueue_transition(LiveTransitionIntent {
        song_id: 42,
        crossfade_ms: 10.0,
        target_latency_us: 2_000,
    })?;

    let outgoing = vec![1.0f32; frames];
    let incoming = vec![1.0f32; frames];
    let mut out_l = vec![0.0f32; frames];
    let mut out_r = vec![0.0f32; frames];

    let snap1 = bridge.process_song_crossfade(
        &[outgoing.as_slice(), outgoing.as_slice()],
        &[incoming.as_slice(), incoming.as_slice()],
        &mut [out_l.as_mut_slice(), out_r.as_mut_slice()],
    )?;
    assert_eq!(snap1.active_song_id, 42);
    assert!(snap1.crossfade_progress > 0.0 && snap1.crossfade_progress < 1.0);
    assert_eq!(snap1.bypassed_insert_count, 2);
    assert_eq!(snap1.effective_latency_samples, 96);
    assert_eq!(bridge.bypass_mask(), &[false, true, true, false]);

    let snap2 = bridge.process_song_crossfade(
        &[outgoing.as_slice(), outgoing.as_slice()],
        &[incoming.as_slice(), incoming.as_slice()],
        &mut [out_l.as_mut_slice(), out_r.as_mut_slice()],
    )?;
    assert!((snap2.crossfade_progress - 1.0).abs() <= f32::EPSILON);
    Ok(())
}

#[test]
fn heartbeat_timeout_degrades_to_standby_and_recovers() -> Result<(), BridgeError> {
    let frames = 256usize;
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 1, frames, 400)?;
    bridge.set_insert_latencies(&[128, 512])?;
    let p = vec![0.5f32; frames];
    let s = vec![0.5f32; frames];
    let mut out = vec![0.0f32; frames];

    let s1 = bridge.process_block(&[p.as_slice()], &[s.as_slice()], &mut [out.as_mut_slice()])?;
    assert!(!s1.heartbeat_degraded);
    assert_eq!(s1.active_bus, ActiveBusSource::PrimaryBus);

    let s2 = bridge.process_block(&[p.as_slice()], &[s.as_slice()], &mut [out.as_mut_slice()])?;
    assert!(s2.heartbeat_degraded);
    assert!(s2.direct_bypass_active);
    assert_eq!(bridge.effective_mode(), LowLatencyMode::EmergencyDirect);
    assert_eq!(s2.bypassed_insert_count, 2);
    assert_eq!(s2.effective_latency_samples, 0);

    let s3 = bridge.process_block(&[p.as_slice()], &[s.as_slice()], &mut [out.as_mut_slice()])?;
    assert_eq!(s3.active_bus, ActiveBusSource::StandbyBus);
    assert!(s3.peak_delta_on_switch <= MAX_SWITCH_PEAK_DELTA);

    bridge.record_heartbeat(10);
    let s4 = bridge.telemetry_snapshot();
    assert!(!s4.heartbeat_degraded);
    assert!(!s4.direct_bypass_active);
    assert_eq!(s4.effective_latency_samples, 640);
    Ok(())
}

#[test]
fn block_sanitization_clears_non_finite_and_denormals() -> Result<(), BridgeError> {
    let frames = 6usize;
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 1, frames, 48_000)?;
    let primary = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-35,
        0.25,
        -0.5,
    ];
    let standby = [0.0f32; 6];
    let mut out = [0.0f32; 6];

    let snap = bridge.process_block(&[&primary], &[&standby], &mut [&mut out])?;
    assert_eq!(snap.sanitized_non_finite_count, 3);
    assert_eq!(snap.sanitized_denormal_count, 1);
    for &sample in out.iter() {
        assert!(sample.is_finite());
    }
    assert_eq!(out[0], 0.0);
    assert_eq!(out[1], 0.0);
    assert_eq!(out[2], 0.0);
    assert_eq!(out[3], 0.0);
    assert!((out[4] - 0.25).abs() <= f32::EPSILON);
    assert!((out[5] + 0.5).abs() <= f32::EPSILON);

    let mut raw = [f32::NAN, 1.0e-38, 0.4];
    let rep = sanitize_block_in_place(&mut [&mut raw], 1, 3);
    assert_eq!(rep.non_finite_count, 1);
    assert_eq!(rep.denormal_flushed_count, 1);
    assert_eq!(raw, [0.0, 0.0, 0.4]);
    Ok(())
}

#[test]
fn equal_power_law_preserves_unity_energy() {
    for step in 0..=20 {
        let progress = (step as f32) / 20.0;
        let g = equal_power_gains(progress);
        let energy = g.outgoing * g.outgoing + g.incoming * g.incoming;
        assert!((energy - 1.0).abs() <= 1.0e-5, "energy={energy}");
    }
    let bad = equal_power_gains(f32::NAN);
    assert_eq!(bad.outgoing, 1.0);
    assert_eq!(bad.incoming, 0.0);
}

#[test]
fn insert_slot_overflow_is_rejected() -> Result<(), BridgeError> {
    let mut bridge = LivePerformanceRtBridge::new_default()?;
    let too_many = [64u32; MAX_INSERT_SLOTS + 1];
    assert_eq!(
        bridge.set_insert_latencies(&too_many),
        Err(BridgeError::InsertSlotOverflow)
    );
    Ok(())
}

#[test]
fn channel_and_block_limits_are_enforced() -> Result<(), BridgeError> {
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 1, 8, 48_000)?;
    let a = [0.0f32; 8];
    let mut o1 = [0.0f32; 8];
    let mut o2 = [0.0f32; 8];
    let ch_err = bridge.process_block(&[&a, &a], &[&a], &mut [&mut o1, &mut o2]);
    assert_eq!(ch_err, Err(BridgeError::ChannelCountExceeded));

    let b = [0.0f32; 16];
    let mut big_out = [0.0f32; 16];
    let blk_err = bridge.process_block(&[&b], &[&b], &mut [&mut big_out]);
    assert_eq!(blk_err, Err(BridgeError::BlockFramesExceeded));
    Ok(())
}

#[test]
fn source_reset_restores_initial_state() -> Result<(), BridgeError> {
    let mut bridge = LivePerformanceRtBridge::new(DEFAULT_SAMPLE_RATE_HZ, 1, 128, 100)?;
    bridge.set_insert_latencies(&[256])?;
    let p = [0.5f32; 128];
    let s = [0.5f32; 128];
    let mut out = [0.0f32; 128];
    bridge.process_block(&[&p], &[&s], &mut [&mut out])?;
    assert!(bridge.is_heartbeat_degraded());

    bridge.reset();
    let snap = bridge.telemetry_snapshot();
    assert!(!snap.heartbeat_degraded);
    assert!(!snap.direct_bypass_active);
    assert_eq!(snap.active_bus, ActiveBusSource::PrimaryBus);
    assert_eq!(snap.effective_latency_samples, 0);
    assert_eq!(snap.applied_command_count, 0);
    assert_eq!(snap.dropped_command_count, 0);
    Ok(())
}

#[test]
fn source_hygiene_redlines_hold() {
    let mod_src = include_str!("mod.rs");
    let test_src = include_str!("tests.rs");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_t = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_ur = ["unreach", "able!"].concat();
    let vec_alloc = ["Ve", "c::"].concat();
    let vec_macro = ["ve", "c!"].concat();

    let forbidden = [
        slash_slash,
        slash_star,
        kw_u,
        kw_e,
        kw_t,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_pn,
        kw_td,
        kw_ui,
        kw_ur,
    ];
    for (name, src) in [("mod.rs", mod_src), ("tests.rs", test_src)] {
        for pat in &forbidden {
            assert!(
                !src.contains(pat),
                "{name} contains forbidden pattern {pat}"
            );
        }
    }
    assert!(
        !mod_src.contains(&vec_alloc),
        "mod.rs must not allocate Vec"
    );
    assert!(
        !mod_src.contains(&vec_macro),
        "mod.rs must not use vec macro"
    );
}
