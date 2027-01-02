use super::{
    ChaseAction, ChaseConfig, ChaseEngine, ChaseState, FullFrameMessage, MtcChaseHub, MtcError,
    MtcFrameRate, QuarterFrameAssembler, QuarterFrameMessage, SmpteTimecode, TransportDirection,
};

fn feed_cycle(
    engine: &mut ChaseEngine,
    tc: SmpteTimecode,
    start_us: u64,
    direction: TransportDirection,
) -> Result<super::ChaseDecision, MtcError> {
    let seq = QuarterFrameMessage::encode_sequence(&tc, direction)?;
    let qf_step = tc.rate.quarter_frame_period_us();
    let mut last_decision = None;
    for (idx, msg) in seq.iter().enumerate() {
        let t = start_us + (idx as u64) * qf_step;
        last_decision = Some(engine.ingest_quarter_frame(msg.encode_bytes(), t)?);
    }
    match last_decision {
        Some(d) => Ok(d),
        None => Err(MtcError::InvalidConfig {
            reason: "空四分之一帧序列",
        }),
    }
}

#[test]
fn frame_rate_and_drop_frame_round_trip() -> Result<(), MtcError> {
    assert_eq!(MtcFrameRate::from_rate_code(0)?, MtcFrameRate::Fps24);
    assert_eq!(MtcFrameRate::from_rate_code(1)?, MtcFrameRate::Fps25);
    assert_eq!(MtcFrameRate::from_rate_code(2)?, MtcFrameRate::Fps2997Drop);
    assert_eq!(MtcFrameRate::from_rate_code(3)?, MtcFrameRate::Fps30NonDrop);
    assert!(MtcFrameRate::from_rate_code(4).is_err());

    let bad_df = SmpteTimecode::new(0, 1, 0, 0, MtcFrameRate::Fps2997Drop);
    assert!(bad_df.is_err());
    if let Err(err) = bad_df {
        assert!(err.to_string().contains("丢帧"));
    }

    let ok_10m = SmpteTimecode::new(0, 10, 0, 0, MtcFrameRate::Fps2997Drop)?;
    assert_eq!(ok_10m.format_display(), "00:10:00;00");
    let total = ok_10m.to_total_frames()?;
    let decoded = SmpteTimecode::from_total_frames(total, MtcFrameRate::Fps2997Drop);
    assert_eq!(decoded, ok_10m);

    let ndf = SmpteTimecode::new(1, 23, 45, 12, MtcFrameRate::Fps25)?;
    let samples = ndf.to_samples(48_000)?;
    let back = SmpteTimecode::from_samples(samples, 48_000, MtcFrameRate::Fps25)?;
    assert_eq!(back, ndf);
    Ok(())
}

#[test]
fn quarter_frame_and_full_frame_codec_round_trip() -> Result<(), MtcError> {
    let tc = SmpteTimecode::new(12, 34, 56, 23, MtcFrameRate::Fps30NonDrop)?;
    let seq = QuarterFrameMessage::encode_sequence(&tc, TransportDirection::Forward)?;
    for msg in seq {
        let raw = msg.encode_bytes();
        let parsed = QuarterFrameMessage::decode_bytes(raw)?;
        assert_eq!(parsed, msg);
    }

    let bad_status = QuarterFrameMessage::decode_bytes([0xF2, 0x00]);
    assert!(bad_status.is_err());
    let bad_data = QuarterFrameMessage::decode_bytes([0xF1, 0x80]);
    assert!(bad_data.is_err());

    let ff = FullFrameMessage::new(0x7F, tc)?;
    let encoded = ff.encode();
    let decoded = FullFrameMessage::decode(&encoded)?;
    assert_eq!(decoded, ff);
    assert!(FullFrameMessage::decode(&encoded[..9]).is_err());
    Ok(())
}

#[test]
fn assembler_handles_forward_reverse_and_discontinuity() -> Result<(), MtcError> {
    let mut asm = QuarterFrameAssembler::new();
    let tc = SmpteTimecode::new(0, 0, 10, 0, MtcFrameRate::Fps30NonDrop)?;
    let step = tc.rate.quarter_frame_period_us();
    let fwd = QuarterFrameMessage::encode_sequence(&tc, TransportDirection::Forward)?;
    let mut assembled = None;
    for (i, msg) in fwd.iter().enumerate() {
        assembled = asm.push_message(*msg, (i as u64) * step)?;
    }
    let frame = match assembled {
        Some(f) => f,
        None => {
            return Err(MtcError::InvalidConfig {
                reason: "正向序列未完成装配",
            });
        }
    };
    assert_eq!(frame.direction, TransportDirection::Forward);
    assert_eq!(
        frame.timecode,
        SmpteTimecode::new(0, 0, 10, 2, MtcFrameRate::Fps30NonDrop)?
    );

    let rev = QuarterFrameMessage::encode_sequence(&tc, TransportDirection::Reverse)?;
    let base_t = 200_000u64;
    let mut rev_assembled = None;
    for (i, msg) in rev.iter().enumerate() {
        rev_assembled = asm.push_message(*msg, base_t + (i as u64) * step)?;
    }
    let rev_frame = match rev_assembled {
        Some(f) => f,
        None => {
            return Err(MtcError::InvalidConfig {
                reason: "反向序列未完成装配",
            });
        }
    };
    assert_eq!(rev_frame.direction, TransportDirection::Reverse);
    assert_eq!(
        rev_frame.timecode,
        SmpteTimecode::new(0, 0, 9, 28, MtcFrameRate::Fps30NonDrop)?
    );
    assert!(asm.direction_flips() >= 1);

    let jump = QuarterFrameMessage::new(super::QuarterFramePiece::MinutesMs, 1)?;
    let _ = asm.push_message(jump, 400_000)?;
    assert!(asm.discontinuities() >= 1);
    Ok(())
}

#[test]
fn chase_engine_locks_debounces_glitches_and_relocates() -> Result<(), MtcError> {
    let mut cfg = ChaseConfig::studio_default();
    cfg.lock_acquire_frames = 3;
    cfg.debounce_consecutive_jumps = 3;
    let mut engine = ChaseEngine::new(cfg)?;
    let rate = MtcFrameRate::Fps30NonDrop;
    let cycle_us = rate.full_cycle_period_us();
    let mut tc = SmpteTimecode::new(0, 0, 0, 0, rate)?;
    let mut t = 0u64;

    let d1 = feed_cycle(&mut engine, tc, t, TransportDirection::Forward)?;
    assert_eq!(d1.state, ChaseState::Acquiring);
    tc = tc.advance_frames(2)?;
    t += cycle_us;
    let d2 = feed_cycle(&mut engine, tc, t, TransportDirection::Forward)?;
    assert_eq!(d2.state, ChaseState::Acquiring);
    tc = tc.advance_frames(2)?;
    t += cycle_us;
    let d3 = feed_cycle(&mut engine, tc, t, TransportDirection::Forward)?;
    assert_eq!(d3.state, ChaseState::Locked);

    let glitch_tc = tc.advance_frames(20)?;
    t += cycle_us;
    let dg = feed_cycle(&mut engine, glitch_tc, t, TransportDirection::Forward)?;
    assert_eq!(dg.state, ChaseState::Locked);
    assert!(matches!(
        dg.action,
        ChaseAction::DebouncedGlitch {
            consecutive_count: 1,
            ..
        }
    ));

    let mut last_reloc = None;
    for offset in [22i64, 24i64] {
        let jtc = tc.advance_frames(offset)?;
        t += cycle_us;
        last_reloc = Some(feed_cycle(
            &mut engine,
            jtc,
            t,
            TransportDirection::Forward,
        )?);
    }
    let final_d = match last_reloc {
        Some(d) => d,
        None => {
            return Err(MtcError::InvalidConfig {
                reason: "缺少重定位结果",
            });
        }
    };
    assert!(matches!(final_d.action, ChaseAction::HardRelocate { .. }));
    assert_eq!(final_d.state, ChaseState::Acquiring);
    assert!(engine.telemetry().debounced_glitches >= 2);
    assert!(engine.telemetry().hard_relocates >= 1);
    Ok(())
}

#[test]
fn chase_engine_soft_slew_and_freewheel_timeout() -> Result<(), MtcError> {
    let mut cfg = ChaseConfig::studio_default();
    cfg.lock_acquire_frames = 1;
    let mut engine = ChaseEngine::new(cfg)?;
    let rate = MtcFrameRate::Fps30NonDrop;
    let cycle_us = rate.full_cycle_period_us();
    let tc0 = SmpteTimecode::new(0, 1, 0, 0, rate)?;
    let d0 = feed_cycle(&mut engine, tc0, 0, TransportDirection::Forward)?;
    assert_eq!(d0.state, ChaseState::Locked);

    let tc_slew = tc0.advance_frames(3)?;
    let ds = feed_cycle(&mut engine, tc_slew, cycle_us, TransportDirection::Forward)?;
    assert!(matches!(ds.action, ChaseAction::SlewAdjust { .. }));

    let df = engine.tick(cycle_us + 350_000)?;
    assert_eq!(df.state, ChaseState::Freewheeling);
    assert!(matches!(df.action, ChaseAction::FreewheelAdvance { .. }));

    let du = engine.tick(cycle_us + 2_500_000)?;
    assert_eq!(du.state, ChaseState::Unlocked);
    Ok(())
}

#[test]
fn chase_engine_full_frame_device_filter() -> Result<(), MtcError> {
    let mut cfg = ChaseConfig::broadcast_strict();
    cfg.expected_device_id = Some(0x05);
    let mut engine = ChaseEngine::new(cfg)?;

    let tc = SmpteTimecode::new(2, 0, 0, 0, MtcFrameRate::Fps24)?;
    let ignored = FullFrameMessage::new(0x09, tc)?.encode();
    let d_ign = engine.ingest_full_frame(&ignored, 1_000)?;
    assert!(matches!(
        d_ign.action,
        ChaseAction::IgnoredDevice { device_id: 0x09 }
    ));
    assert_eq!(engine.telemetry().ignored_full_frames, 1);

    let accepted = FullFrameMessage::new(0x05, tc)?.encode();
    let d_acc = engine.ingest_full_frame(&accepted, 2_000)?;
    assert_eq!(d_acc.state, ChaseState::Acquiring);
    assert!(matches!(d_acc.action, ChaseAction::HardRelocate { .. }));
    Ok(())
}

#[test]
fn hub_routes_mutes_and_produces_deterministic_checksum() -> Result<(), MtcError> {
    let mut hub = MtcChaseHub::new();
    hub.register_session("stage_a", ChaseConfig::live_stage())?;
    hub.register_session("stage_b", ChaseConfig::studio_default())?;
    assert!(
        hub.register_session("stage_a", ChaseConfig::studio_default())
            .is_err()
    );
    assert!(
        hub.register_session("   ", ChaseConfig::studio_default())
            .is_err()
    );

    let tc = SmpteTimecode::new(0, 5, 0, 0, MtcFrameRate::Fps30NonDrop)?;
    let ff = FullFrameMessage::new(0x7F, tc)?.encode();
    let r_a = hub.ingest_full_frame_for("stage_a", &ff, 5_000)?;
    assert!(r_a.is_some());

    hub.set_session_muted("stage_b", true)?;
    let r_b = hub.ingest_full_frame_for("stage_b", &ff, 5_000)?;
    assert!(r_b.is_none());

    let report = hub.summary_report_zh();
    assert!(report.contains("MTC 追随中心概览"));
    assert!(report.contains("stage_a"));
    assert!(report.contains("静音"));

    let sum1 = hub.hub_checksum();
    let sum2 = hub.hub_checksum();
    assert_eq!(sum1, sum2);

    hub.unregister_session("stage_b")?;
    assert_eq!(hub.session_count(), 1);
    Ok(())
}
