use super::{
    MidiClockError, MidiClockJitterPll, MidiInputEvent, PllConfig, PllLockState, TransportState,
};

#[test]
fn locks_on_steady_120_bpm_clock() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let period_us = MidiClockJitterPll::bpm_to_tick_period_us(120.0).round() as u64;
    let start = pll.process_event(MidiInputEvent::Start { timestamp_us: 0 });
    assert!(start.is_ok());

    let mut out = pll.snapshot();
    for i in 0..24u64 {
        let result = pll.process_event(MidiInputEvent::Clock {
            timestamp_us: i * period_us,
        });
        assert!(result.is_ok());
        if let Ok(snapshot) = result {
            out = snapshot;
        }
    }

    assert_eq!(out.transport, TransportState::Running);
    assert_eq!(out.lock_state, PllLockState::Locked);
    assert!((out.smoothed_bpm - 120.0).abs() < 0.2);
    assert_eq!(out.clock_ticks, 24);
    assert_eq!(out.spp_sixteenths, 4);
    assert!((out.beat_position - 1.0).abs() < 1e-6);
}

#[test]
fn suppresses_usb_midi_jitter() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let nominal = MidiClockJitterPll::bpm_to_tick_period_us(120.0);
    let offsets = [-2500.0_f64, 2400.0, -1800.0, 2100.0, -2200.0, 2000.0];

    assert!(
        pll.process_event(MidiInputEvent::Start { timestamp_us: 0 })
            .is_ok()
    );
    let mut t = 0.0_f64;
    let mut last_bpm = 120.0_f64;
    let mut max_bpm_deviation = 0.0_f64;

    for i in 0..48usize {
        if i > 0 {
            let jitter = offsets[i % offsets.len()];
            t += nominal + jitter;
        }
        let result = pll.process_event(MidiInputEvent::Clock {
            timestamp_us: t.round() as u64,
        });
        assert!(result.is_ok());
        if let Ok(out) = result {
            last_bpm = out.smoothed_bpm;
            let dev = (out.smoothed_bpm - 120.0).abs();
            if dev > max_bpm_deviation {
                max_bpm_deviation = dev;
            }
        }
    }

    assert!((last_bpm - 120.0).abs() < 2.0);
    assert!(max_bpm_deviation < 4.5);
}

#[test]
fn spp_and_continue_stop_state_machine() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let spp_out = pll.process_raw_bytes(0xF2, Some(0x10), Some(0x01), 100);
    assert!(spp_out.is_ok());
    if let Ok(out) = spp_out {
        assert_eq!(out.spp_sixteenths, 144);
        assert_eq!(out.clock_ticks, 144 * 6);
        assert_eq!(out.transport, TransportState::Stopped);
    }

    let cont_out = pll.process_raw_bytes(0xFB, None, None, 200);
    assert!(cont_out.is_ok());
    if let Ok(out) = cont_out {
        assert_eq!(out.transport, TransportState::Running);
        assert_eq!(out.spp_sixteenths, 144);
    }

    for i in 1..=6u64 {
        assert!(
            pll.process_raw_bytes(0xF8, None, None, 200 + i * 20_833)
                .is_ok()
        );
    }
    let after_six = pll.snapshot();
    assert_eq!(after_six.clock_ticks, 144 * 6 + 6);
    assert_eq!(after_six.spp_sixteenths, 145);

    let stop_out = pll.process_raw_bytes(0xFC, None, None, 200 + 7 * 20_833);
    assert!(stop_out.is_ok());
    if let Ok(out) = stop_out {
        assert_eq!(out.transport, TransportState::Stopped);
        assert_eq!(out.lock_state, PllLockState::Hold);
    }
}

#[test]
fn protects_against_transient_double_and_half_speed_spikes() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let period = MidiClockJitterPll::bpm_to_tick_period_us(120.0).round() as u64;
    let mut t = 0u64;

    assert!(
        pll.process_event(MidiInputEvent::Start { timestamp_us: t })
            .is_ok()
    );
    for _ in 0..12u32 {
        t += period;
        assert!(
            pll.process_event(MidiInputEvent::Clock { timestamp_us: t })
                .is_ok()
        );
    }
    let locked = pll.snapshot();
    assert_eq!(locked.lock_state, PllLockState::Locked);

    t += period / 2;
    let double_spike = pll.process_event(MidiInputEvent::Clock { timestamp_us: t });
    assert!(double_spike.is_ok());
    if let Ok(out) = double_spike {
        assert_eq!(out.rejected_jumps, 1);
        assert!((out.smoothed_bpm - 120.0).abs() < 0.5);
    }

    t += period * 2;
    let half_spike = pll.process_event(MidiInputEvent::Clock { timestamp_us: t });
    assert!(half_spike.is_ok());
    if let Ok(out) = half_spike {
        assert_eq!(out.rejected_jumps, 2);
        assert!((out.smoothed_bpm - 120.0).abs() < 0.5);
    }
}

#[test]
fn accepts_sustained_tempo_doubling_after_confirm_ticks() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let period_120 = MidiClockJitterPll::bpm_to_tick_period_us(120.0).round() as u64;
    let period_240 = MidiClockJitterPll::bpm_to_tick_period_us(240.0).round() as u64;
    let mut t = 0u64;

    for _ in 0..10u32 {
        t += period_120;
        assert!(
            pll.process_event(MidiInputEvent::Clock { timestamp_us: t })
                .is_ok()
        );
    }

    for _ in 0..4u32 {
        t += period_240;
        assert!(
            pll.process_event(MidiInputEvent::Clock { timestamp_us: t })
                .is_ok()
        );
    }

    let out = pll.snapshot();
    assert_eq!(out.rejected_jumps, 3);
    assert!((out.smoothed_bpm - 240.0).abs() < 1.0);
}

#[test]
fn timeout_transitions_to_hold_and_preserves_smoothed_bpm() {
    let mut pll = MidiClockJitterPll::with_default_config();
    let period = MidiClockJitterPll::bpm_to_tick_period_us(140.0).round() as u64;
    let mut t = 0u64;

    for _ in 0..80u32 {
        t += period;
        assert!(
            pll.process_event(MidiInputEvent::Clock { timestamp_us: t })
                .is_ok()
        );
    }
    let before = pll.snapshot();
    assert_eq!(before.lock_state, PllLockState::Locked);

    let polled = pll.poll_timeout(t + 600_000);
    assert!(polled.is_ok());
    if let Ok(after) = polled {
        assert_eq!(after.lock_state, PllLockState::Hold);
        assert_eq!(after.timeout_holds, 1);
        assert!((after.smoothed_bpm - before.smoothed_bpm).abs() < 1e-9);
    }
}

#[test]
fn validates_errors_in_chinese() {
    let mut pll = MidiClockJitterPll::with_default_config();
    assert!(
        pll.process_event(MidiInputEvent::Clock { timestamp_us: 1000 })
            .is_ok()
    );
    let ts_err = pll.process_event(MidiInputEvent::Clock { timestamp_us: 900 });
    assert_eq!(
        ts_err,
        Err(MidiClockError::InvalidTimestamp {
            previous_us: 1000,
            current_us: 900
        })
    );
    if let Err(err) = ts_err {
        assert!(err.to_string().contains("时间戳倒退"));
    }

    let spp_err = MidiClockJitterPll::decode_spp_sixteenths(0x80, 0x00);
    assert_eq!(
        spp_err,
        Err(MidiClockError::InvalidSppDataByte { byte: 0x80 })
    );
    if let Err(err) = spp_err {
        assert!(err.to_string().contains("SPP 数据字节"));
    }

    let bad_cfg = PllConfig {
        kp: 1.5,
        ..PllConfig::default()
    };
    let cfg_err = MidiClockJitterPll::new(bad_cfg);
    assert!(cfg_err.is_err());
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("配置参数无效"));
    }

    let raw_err = pll.process_raw_bytes(0x90, None, None, 1200);
    assert_eq!(
        raw_err,
        Err(MidiClockError::UnexpectedStatus { status: 0x90 })
    );
    if let Err(err) = raw_err {
        assert!(err.to_string().contains("不支持的 MIDI 状态字节"));
    }
}
