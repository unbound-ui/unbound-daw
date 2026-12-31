use super::{
    DEFAULT_XORSHIFT_SEED, HumanizeConfig, HumanizeError, HumanizeMode, MAX_TIMING_JITTER,
    MAX_VELOCITY_BIAS, MIDI_CHANNEL_MAX, MIDI_PITCH_MAX, MIDI_VELOCITY_MAX, MIDI_VELOCITY_MIN,
    MidiEvent, MidiHumanizeDsp, SWING_RATIO_MAX, SWING_RATIO_MIN, TimeRange, VelocityRange,
    Xorshift64, apply_micro_shift_in_place, shift_event_clamped,
};

fn valid_time_range(min: i64, max: i64) -> TimeRange {
    match TimeRange::new(min, max) {
        Ok(range) => range,
        Err(_) => TimeRange { min: 0, max: 0 },
    }
}

fn valid_velocity_range(min: u8, max: u8) -> VelocityRange {
    match VelocityRange::new(min, max) {
        Ok(range) => range,
        Err(_) => VelocityRange {
            min: MIDI_VELOCITY_MIN,
            max: MIDI_VELOCITY_MAX,
        },
    }
}

fn sample_config(mode: HumanizeMode) -> HumanizeConfig {
    HumanizeConfig {
        seed: 0x1234_5678_9ABC_DEF0,
        timing_jitter_max: 24,
        micro_shift: -5,
        velocity_jitter_max: 14,
        velocity_bias: 3,
        intensity: 1.0_f32,
        swing_ratio: SWING_RATIO_MIN,
        grid_quantum: 480,
        time_range: valid_time_range(0, 10_000),
        velocity_range: valid_velocity_range(1, 127),
        mode,
    }
}

#[test]
fn xorshift_zero_seed_uses_default_and_is_deterministic() {
    let mut a = Xorshift64::new(0);
    let mut b = Xorshift64::new(DEFAULT_XORSHIFT_SEED);
    assert_eq!(a.state(), DEFAULT_XORSHIFT_SEED);
    assert_eq!(
        Xorshift64::from_nonzero_seed(0),
        Err(HumanizeError::InvalidSeed)
    );
    for _ in 0..64 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    a.reset(0);
    assert_eq!(a.state(), DEFAULT_XORSHIFT_SEED);
}

#[test]
fn xorshift_ranges_stay_within_bounds() {
    let mut rng = Xorshift64::new(0xCAFE_BABE_DEAD_BEEF);
    for _ in 0..1024 {
        let t = rng.next_i64_in_range(35);
        assert!((-35..=35).contains(&t));
        let v = rng.next_i32_in_range(18);
        assert!((-18..=18).contains(&v));
        let u = rng.next_unit_f32();
        assert!((0.0_f32..1.0_f32).contains(&u));
        let bi = rng.next_bipolar_f32();
        assert!((-1.0_f32..=1.0_f32).contains(&bi));
    }
    assert_eq!(rng.next_i64_in_range(0), 0);
    assert_eq!(rng.next_i32_in_range(0), 0);
}

#[test]
fn derive_event_seed_separates_index_channel_and_pitch() {
    let base = 42;
    let s0 = Xorshift64::derive_event_seed(base, 0, 0, 60);
    let s1 = Xorshift64::derive_event_seed(base, 1, 0, 60);
    let s2 = Xorshift64::derive_event_seed(base, 0, 1, 60);
    let s3 = Xorshift64::derive_event_seed(base, 0, 0, 61);
    assert_ne!(s0, 0);
    assert_ne!(s0, s1);
    assert_ne!(s0, s2);
    assert_ne!(s0, s3);
    assert_eq!(s0, Xorshift64::derive_event_seed(base, 0, 0, 60));
}

#[test]
fn time_and_velocity_ranges_validate_and_clamp() {
    assert_eq!(
        TimeRange::new(10, 5),
        Err(HumanizeError::InvalidTimeRange { min: 10, max: 5 })
    );
    let tr = valid_time_range(100, 200);
    assert_eq!(tr.min(), 100);
    assert_eq!(tr.max(), 200);
    assert_eq!(tr.clamp(50), 100);
    assert_eq!(tr.clamp(150), 150);
    assert_eq!(tr.clamp(250), 200);
    assert!(tr.contains(100));
    assert!(tr.contains(200));
    assert!(!tr.contains(99));
    assert_eq!(tr.clamp_i128((i64::MAX as i128) + 100), 200);
    assert_eq!(tr.clamp_i128((i64::MIN as i128) - 100), 100);

    assert_eq!(
        VelocityRange::new(0, 127),
        Err(HumanizeError::InvalidVelocityRange { min: 0, max: 127 })
    );
    assert_eq!(
        VelocityRange::new(20, 128),
        Err(HumanizeError::InvalidVelocityRange { min: 20, max: 128 })
    );
    assert_eq!(
        VelocityRange::new(90, 80),
        Err(HumanizeError::InvalidVelocityRange { min: 90, max: 80 })
    );
    let vr = valid_velocity_range(16, 110);
    assert_eq!(vr.min(), 16);
    assert_eq!(vr.max(), 110);
    assert_eq!(vr.clamp(0), 0);
    assert_eq!(vr.clamp(5), 16);
    assert_eq!(vr.clamp(64), 64);
    assert_eq!(vr.clamp(127), 110);
}

#[test]
fn midi_event_validation_checks_channel_and_pitch() {
    let ok = MidiEvent::note_on(100, MIDI_CHANNEL_MAX, MIDI_PITCH_MAX, 96, 240);
    assert!(ok.is_note_on());
    assert_eq!(ok.validate(), Ok(ok));

    let off = MidiEvent::note_off(340, 0, 60);
    assert!(!off.is_note_on());
    assert_eq!(off.validate(), Ok(off));

    let bad_ch = MidiEvent::note_on(0, 16, 60, 80, 100);
    assert_eq!(
        bad_ch.validate(),
        Err(HumanizeError::InvalidChannel { channel: 16 })
    );
    let bad_pitch = MidiEvent::note_on(0, 0, 128, 80, 100);
    assert_eq!(
        bad_pitch.validate(),
        Err(HumanizeError::InvalidPitch { pitch: 128 })
    );
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.seed = 0;
    assert_eq!(MidiHumanizeDsp::new(cfg), Err(HumanizeError::InvalidSeed));

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.timing_jitter_max = MAX_TIMING_JITTER + 1;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidTimingJitter {
            value: MAX_TIMING_JITTER + 1
        })
    );

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.velocity_jitter_max = MIDI_VELOCITY_MAX + 1;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidVelocityJitter {
            value: MIDI_VELOCITY_MAX + 1
        })
    );

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.velocity_bias = MAX_VELOCITY_BIAS + 1;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidVelocityBias {
            value: MAX_VELOCITY_BIAS + 1
        })
    );

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.intensity = f32::NAN;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidIntensity {
            bits: f32::NAN.to_bits()
        })
    );

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.intensity = 1.5_f32;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidIntensity {
            bits: 1.5_f32.to_bits()
        })
    );

    cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.swing_ratio = SWING_RATIO_MAX + 0.05_f32;
    assert!(matches!(
        cfg.validate(),
        Err(HumanizeError::InvalidSwingRatio { .. })
    ));
}

#[test]
fn deterministic_mode_matches_preview_and_resets_identically() {
    let cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    let mut dsp = match MidiHumanizeDsp::new(cfg) {
        Ok(instance) => instance,
        Err(err) => {
            assert_eq!(err, HumanizeError::InvalidSeed);
            return;
        }
    };
    let input = [
        MidiEvent::note_on(0, 0, 36, 100, 120),
        MidiEvent::note_on(480, 0, 38, 92, 120),
        MidiEvent::note_off(600, 0, 38),
        MidiEvent::note_on(960, 1, 42, 75, 60),
    ];
    let mut first = input;
    let stats_a = dsp.process_in_place(&mut first);
    assert_eq!(stats_a.processed_events, 4);
    assert_eq!(stats_a.note_off_preserved, 1);
    assert_eq!(first[2].velocity, 0);
    assert_eq!(dsp.events_processed(), 4);

    for (idx, ev) in input.iter().enumerate() {
        let preview = MidiHumanizeDsp::preview_event(&cfg, *ev, idx as u64);
        assert_eq!(first[idx], preview);
    }

    dsp.reset();
    let mut out = [MidiEvent::note_off(0, 0, 0); 4];
    let stats_b = dsp.process_into(&input, &mut out);
    assert_eq!(stats_b, Ok(stats_a));
    assert_eq!(first, out);
}

#[test]
fn sequential_mode_is_reproducible_and_checks_output_capacity() {
    let cfg = sample_config(HumanizeMode::SequentialStream);
    let mut dsp_a = match MidiHumanizeDsp::new(cfg) {
        Ok(instance) => instance,
        Err(err) => {
            assert_eq!(err, HumanizeError::InvalidSeed);
            return;
        }
    };
    let mut dsp_b = match MidiHumanizeDsp::new(cfg) {
        Ok(instance) => instance,
        Err(err) => {
            assert_eq!(err, HumanizeError::InvalidSeed);
            return;
        }
    };
    let input = [
        MidiEvent::note_on(120, 0, 60, 80, 240),
        MidiEvent::note_on(600, 0, 64, 80, 240),
        MidiEvent::note_on(1080, 0, 67, 80, 240),
    ];
    let mut small = [MidiEvent::note_off(0, 0, 0); 2];
    assert_eq!(
        dsp_a.process_into(&input, &mut small),
        Err(HumanizeError::InvalidOutputCapacity {
            required: 3,
            available: 2,
        })
    );
    assert_eq!(dsp_a.events_processed(), 0);

    let mut out_a = [MidiEvent::note_off(0, 0, 0); 3];
    let mut out_b = [MidiEvent::note_off(0, 0, 0); 3];
    assert!(dsp_a.process_into(&input, &mut out_a).is_ok());
    assert!(dsp_b.process_into(&input, &mut out_b).is_ok());
    assert_eq!(out_a, out_b);
    assert_eq!(dsp_a.rng_state(), dsp_b.rng_state());
}

#[test]
fn clamping_and_overflow_safe_micro_shift_work() {
    let range = valid_time_range(10, 500);
    let ev_low = MidiEvent::note_on(15, 0, 60, 120, 100);
    let shifted_low = shift_event_clamped(ev_low, -100, range);
    assert_eq!(shifted_low.timestamp, 10);

    let ev_max = MidiEvent::note_on(i64::MAX, 0, 60, 120, 100);
    let full_range = valid_time_range(i64::MIN, i64::MAX);
    let shifted_max = shift_event_clamped(ev_max, 500, full_range);
    assert_eq!(shifted_max.timestamp, i64::MAX);

    let mut batch = [
        MidiEvent::note_on(5, 0, 60, 100, 50),
        MidiEvent::note_on(200, 0, 62, 100, 50),
        MidiEvent::note_on(495, 0, 64, 100, 50),
    ];
    let clamped = apply_micro_shift_in_place(&mut batch, 20, range);
    assert_eq!(clamped, 1);
    assert_eq!(batch[0].timestamp, 25);
    assert_eq!(batch[1].timestamp, 220);
    assert_eq!(batch[2].timestamp, 500);
}

#[test]
fn swing_offset_applies_to_offbeats_only() {
    let mut cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.timing_jitter_max = 0;
    cfg.velocity_jitter_max = 0;
    cfg.velocity_bias = 0;
    cfg.micro_shift = 0;
    cfg.swing_ratio = 0.625_f32;
    cfg.grid_quantum = 480;
    cfg.intensity = 1.0_f32;

    let dsp = match MidiHumanizeDsp::new(cfg) {
        Ok(instance) => instance,
        Err(err) => {
            assert_eq!(err, HumanizeError::InvalidSeed);
            return;
        }
    };
    assert_eq!(dsp.compute_swing_offset(0), 0);
    assert_eq!(dsp.compute_swing_offset(480), 120);
    assert_eq!(dsp.compute_swing_offset(960), 0);
    assert_eq!(dsp.compute_swing_offset(1440), 120);

    cfg.grid_quantum = 0;
    let mut dsp_no_grid = dsp;
    assert!(dsp_no_grid.set_config(cfg).is_ok());
    assert_eq!(dsp_no_grid.compute_swing_offset(480), 0);
}

#[test]
fn zero_intensity_keeps_velocity_and_applies_only_micro_shift() {
    let mut cfg = sample_config(HumanizeMode::DeterministicPerEvent);
    cfg.intensity = 0.0_f32;
    cfg.micro_shift = 12;
    cfg.time_range = valid_time_range(0, 1000);
    let mut dsp = match MidiHumanizeDsp::new(cfg) {
        Ok(instance) => instance,
        Err(err) => {
            assert_eq!(err, HumanizeError::InvalidSeed);
            return;
        }
    };
    let ev = MidiEvent::note_on(100, 0, 60, 88, 240);
    let out = dsp.process_event(ev);
    assert_eq!(out.timestamp, 112);
    assert_eq!(out.velocity, 88);
    assert_eq!(out.duration, 240);
}

#[test]
fn error_display_messages_are_non_empty() {
    let errors = [
        HumanizeError::InvalidSeed,
        HumanizeError::InvalidTimeRange { min: 2, max: 1 },
        HumanizeError::InvalidVelocityRange { min: 0, max: 127 },
        HumanizeError::InvalidTimingJitter { value: 99 },
        HumanizeError::InvalidVelocityJitter { value: 128 },
        HumanizeError::InvalidVelocityBias { value: 200 },
        HumanizeError::InvalidIntensity { bits: 0 },
        HumanizeError::InvalidSwingRatio { bits: 0 },
        HumanizeError::InvalidChannel { channel: 16 },
        HumanizeError::InvalidPitch { pitch: 128 },
        HumanizeError::InvalidOutputCapacity {
            required: 4,
            available: 2,
        },
    ];
    for err in errors {
        let mut rendered = false;
        if let HumanizeError::InvalidSeed = err {
            rendered = true;
        }
        let _ = rendered;
        assert!(!format!("{err}").is_empty());
    }
}
