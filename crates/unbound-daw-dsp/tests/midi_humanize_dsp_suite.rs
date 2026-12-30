#[allow(clippy::enum_variant_names)]
#[path = "../../unbound-daw-audio/src/midi_humanize_dsp/mod.rs"]
mod midi_humanize_dsp;

use core::error::Error;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use midi_humanize_dsp::{
    DEFAULT_XORSHIFT_SEED, HumanizeConfig, HumanizeError, HumanizeMode, HumanizeSampleStats,
    MAX_TIMING_JITTER, MAX_VELOCITY_BIAS, MIDI_CHANNEL_MAX, MIDI_PITCH_MAX, MIDI_VELOCITY_MAX,
    MIDI_VELOCITY_MIN, MidiEvent, MidiHumanizeDsp, SWING_RATIO_MAX, SWING_RATIO_MIN, TimeRange,
    VelocityRange, Xorshift64, apply_micro_shift_in_place, shift_event_clamped,
};

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

fn base_config(mode: HumanizeMode) -> Result<HumanizeConfig, HumanizeError> {
    Ok(HumanizeConfig {
        seed: 0x243F_6A88_85A3_08D3,
        timing_jitter_max: 24,
        micro_shift: -5,
        velocity_jitter_max: 14,
        velocity_bias: 3,
        intensity: 1.0_f32,
        swing_ratio: SWING_RATIO_MIN,
        grid_quantum: 480,
        time_range: TimeRange::new(0, 100_000)?,
        velocity_range: VelocityRange::new(MIDI_VELOCITY_MIN, MIDI_VELOCITY_MAX)?,
        mode,
    })
}

fn verify_no_alloc_stats(
    dsp: &mut MidiHumanizeDsp,
    input: &[MidiEvent; 16],
    scratch: &mut [MidiEvent; 16],
    output: &mut [MidiEvent; 16],
) -> Result<(HumanizeSampleStats, HumanizeSampleStats), HumanizeError> {
    let mut in_place_stats = HumanizeSampleStats::empty();
    let mut into_stats = HumanizeSampleStats::empty();
    let mut err_seen: Option<HumanizeError> = None;

    assert_no_alloc(|| {
        for _ in 0..8 {
            *scratch = *input;
            in_place_stats = dsp.process_in_place(scratch);
            match dsp.process_into(input, output) {
                Ok(stats) => into_stats = stats,
                Err(err) => err_seen = Some(err),
            }
            let _ = dsp.compute_swing_offset(480);
            let _ = shift_event_clamped(input[0], 17, dsp.config().time_range);
            let _ = apply_micro_shift_in_place(scratch, -9, dsp.config().time_range);
        }
    });

    if let Some(err) = err_seen {
        return Err(err);
    }
    Ok((in_place_stats, into_stats))
}

#[test]
fn xorshift_seed_defaults_reset_and_nonzero_validation() {
    let mut from_zero = Xorshift64::new(0);
    let mut from_default = Xorshift64::new(DEFAULT_XORSHIFT_SEED);
    assert_eq!(from_zero.state(), DEFAULT_XORSHIFT_SEED);
    assert_eq!(from_default.state(), DEFAULT_XORSHIFT_SEED);
    assert_eq!(
        Xorshift64::from_nonzero_seed(0),
        Err(HumanizeError::InvalidSeed)
    );
    assert!(Xorshift64::from_nonzero_seed(1).is_ok());

    for _ in 0..128 {
        let a = from_zero.next_u64();
        let b = from_default.next_u64();
        assert_eq!(a, b);
        assert_ne!(a, 0);
    }

    from_zero.reset(0);
    assert_eq!(from_zero.state(), DEFAULT_XORSHIFT_SEED);
    from_zero.reset(0x55AA_55AA_55AA_55AA);
    assert_eq!(from_zero.state(), 0x55AA_55AA_55AA_55AA);
}

#[test]
fn xorshift_sampling_bounds_and_extreme_half_spans() {
    let mut rng = Xorshift64::new(0xB7E1_5162_8AED_2A6A);
    assert_eq!(rng.next_i64_in_range(0), 0);
    assert_eq!(rng.next_i32_in_range(0), 0);

    for _ in 0..2048 {
        let timing = rng.next_i64_in_range(40);
        assert!((-40..=40).contains(&timing));
        let vel = rng.next_i32_in_range(20);
        assert!((-20..=20).contains(&vel));
        let unit = rng.next_unit_f32();
        assert!(unit.is_finite());
        assert!((0.0_f32..1.0_f32).contains(&unit));
        let bipolar = rng.next_bipolar_f32();
        assert!(bipolar.is_finite());
        assert!((-1.0_f32..=1.0_f32).contains(&bipolar));
    }

    let wide_i64 = rng.next_i64_in_range(u32::MAX);
    assert!((-(u32::MAX as i64)..=(u32::MAX as i64)).contains(&wide_i64));
    let wide_i32 = rng.next_i32_in_range(u8::MAX);
    assert!((-(u8::MAX as i32)..=(u8::MAX as i32)).contains(&wide_i32));
}

#[test]
fn derive_event_seed_is_deterministic_nonzero_and_input_sensitive() {
    let zero_base = Xorshift64::derive_event_seed(0, 0, 0, 60);
    let default_base = Xorshift64::derive_event_seed(DEFAULT_XORSHIFT_SEED, 0, 0, 60);
    assert_eq!(zero_base, default_base);
    assert_ne!(zero_base, 0);

    let s_base = Xorshift64::derive_event_seed(101, 5, 2, 64);
    let s_other_seed = Xorshift64::derive_event_seed(102, 5, 2, 64);
    let s_other_idx = Xorshift64::derive_event_seed(101, 6, 2, 64);
    let s_other_ch = Xorshift64::derive_event_seed(101, 5, 3, 64);
    let s_other_pitch = Xorshift64::derive_event_seed(101, 5, 2, 65);
    assert_eq!(s_base, Xorshift64::derive_event_seed(101, 5, 2, 64));
    assert_ne!(s_base, s_other_seed);
    assert_ne!(s_base, s_other_idx);
    assert_ne!(s_base, s_other_ch);
    assert_ne!(s_base, s_other_pitch);
}

#[test]
fn deterministic_mode_matches_preview_across_apis_and_resets() -> Result<(), HumanizeError> {
    let cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    let input = [
        MidiEvent::note_on(0, 0, 36, 100, 120),
        MidiEvent::note_on(240, 0, 38, 92, 120),
        MidiEvent::note_off(360, 0, 38),
        MidiEvent::note_on(480, 1, 42, 75, 60),
        MidiEvent::note_on(960, 9, 46, 118, 240),
        MidiEvent::note_off(1200, 9, 46),
    ];

    let mut dsp_single = MidiHumanizeDsp::new(cfg)?;
    let mut single_out = [MidiEvent::note_off(0, 0, 0); 6];
    for (idx, ev) in input.iter().enumerate() {
        single_out[idx] = dsp_single.process_event(*ev);
        assert_eq!(
            single_out[idx],
            MidiHumanizeDsp::preview_event(&cfg, *ev, idx as u64)
        );
    }
    assert_eq!(dsp_single.events_processed(), 6);

    let mut dsp_batch = MidiHumanizeDsp::new(cfg)?;
    let mut in_place = input;
    let stats_a = dsp_batch.process_in_place(&mut in_place);
    assert_eq!(in_place, single_out);
    assert_eq!(stats_a.processed_events, 6);
    assert_eq!(stats_a.note_off_preserved, 2);

    dsp_batch.reset();
    assert_eq!(dsp_batch.events_processed(), 0);
    let mut out = [MidiEvent::note_off(0, 0, 0); 6];
    let stats_b = dsp_batch.process_into(&input, &mut out)?;
    assert_eq!(stats_b, stats_a);
    assert_eq!(out, single_out);
    Ok(())
}

#[test]
fn sequential_mode_is_reproducible_and_seed_sensitive() -> Result<(), HumanizeError> {
    let cfg_a = base_config(HumanizeMode::SequentialStream)?;
    let mut cfg_b = cfg_a;
    cfg_b.seed = cfg_a.seed.wrapping_add(1);

    let input = [
        MidiEvent::note_on(120, 0, 60, 80, 240),
        MidiEvent::note_on(360, 0, 64, 80, 240),
        MidiEvent::note_on(600, 0, 67, 80, 240),
        MidiEvent::note_on(840, 0, 72, 80, 240),
    ];

    let mut dsp_1 = MidiHumanizeDsp::new(cfg_a)?;
    let mut dsp_2 = MidiHumanizeDsp::new(cfg_a)?;
    let mut dsp_other = MidiHumanizeDsp::new(cfg_b)?;

    let mut out_1 = [MidiEvent::note_off(0, 0, 0); 4];
    let mut out_2 = [MidiEvent::note_off(0, 0, 0); 4];
    let mut out_other = [MidiEvent::note_off(0, 0, 0); 4];

    let stats_1 = dsp_1.process_into(&input, &mut out_1)?;
    let stats_2 = dsp_2.process_into(&input, &mut out_2)?;
    let _ = dsp_other.process_into(&input, &mut out_other)?;

    assert_eq!(stats_1, stats_2);
    assert_eq!(out_1, out_2);
    assert_eq!(dsp_1.rng_state(), dsp_2.rng_state());
    assert_ne!(out_1, out_other);

    let mut det_dsp = MidiHumanizeDsp::new(base_config(HumanizeMode::DeterministicPerEvent)?)?;
    let mut det_out = [MidiEvent::note_off(0, 0, 0); 4];
    let _ = det_dsp.process_into(&input, &mut det_out)?;
    assert_ne!(out_1, det_out);

    dsp_1.set_config(cfg_b)?;
    assert_eq!(dsp_1.events_processed(), 0);
    assert_eq!(dsp_1.rng_state(), cfg_b.seed);
    let mut out_reset = [MidiEvent::note_off(0, 0, 0); 4];
    let _ = dsp_1.process_into(&input, &mut out_reset)?;
    assert_eq!(out_reset, out_other);
    Ok(())
}

#[test]
fn time_and_velocity_ranges_clamp_strictly() -> Result<(), HumanizeError> {
    assert_eq!(
        TimeRange::new(100, 99),
        Err(HumanizeError::InvalidTimeRange { min: 100, max: 99 })
    );
    let single_time = TimeRange::new(-50, -50)?;
    assert_eq!(single_time.min(), -50);
    assert_eq!(single_time.max(), -50);
    assert_eq!(single_time.clamp(i64::MIN), -50);
    assert_eq!(single_time.clamp(i64::MAX), -50);
    assert!(single_time.contains(-50));
    assert!(!single_time.contains(-49));

    let tr = TimeRange::new(-200, 200)?;
    assert_eq!(tr.clamp_i128((i64::MIN as i128) - 10_000), -200);
    assert_eq!(tr.clamp_i128((i64::MAX as i128) + 10_000), 200);
    assert_eq!(tr.clamp_i128(0), 0);

    assert_eq!(
        VelocityRange::new(0, 127),
        Err(HumanizeError::InvalidVelocityRange { min: 0, max: 127 })
    );
    assert_eq!(
        VelocityRange::new(10, 128),
        Err(HumanizeError::InvalidVelocityRange { min: 10, max: 128 })
    );
    assert_eq!(
        VelocityRange::new(64, 63),
        Err(HumanizeError::InvalidVelocityRange { min: 64, max: 63 })
    );

    let vr = VelocityRange::new(24, 96)?;
    assert_eq!(vr.clamp(0), 0);
    assert_eq!(vr.clamp(1), 24);
    assert_eq!(vr.clamp(50), 50);
    assert_eq!(vr.clamp(127), 96);

    let cfg = HumanizeConfig {
        seed: 0x0102_0304_0506_0708,
        timing_jitter_max: MAX_TIMING_JITTER,
        micro_shift: 500,
        velocity_jitter_max: MIDI_VELOCITY_MAX,
        velocity_bias: MAX_VELOCITY_BIAS,
        intensity: 1.0_f32,
        swing_ratio: SWING_RATIO_MAX,
        grid_quantum: 480,
        time_range: TimeRange::new(100, 400)?,
        velocity_range: VelocityRange::new(30, 90)?,
        mode: HumanizeMode::DeterministicPerEvent,
    };
    let mut dsp = MidiHumanizeDsp::new(cfg)?;
    let mut events = [
        MidiEvent::note_on(120, 0, 60, 1, 100),
        MidiEvent::note_on(250, 0, 62, 64, 100),
        MidiEvent::note_on(390, 0, 64, 127, 100),
        MidiEvent::note_off(395, 0, 64),
    ];
    let stats = dsp.process_in_place(&mut events);
    assert_eq!(stats.processed_events, 4);
    assert_eq!(stats.note_off_preserved, 1);
    assert_eq!(events[3].velocity, 0);
    for ev in &events[..3] {
        assert!(cfg.time_range.contains(ev.timestamp));
        assert!((30..=90).contains(&ev.velocity));
    }
    assert!(cfg.time_range.contains(events[3].timestamp));
    assert!(stats.clamped_time_events >= 1);
    assert!(stats.clamped_velocity_events >= 1);
    Ok(())
}

#[test]
fn overflow_safe_micro_shift_and_swing_offset_behavior() -> Result<(), HumanizeError> {
    let full = TimeRange::new(i64::MIN, i64::MAX)?;
    let ev_hi = MidiEvent::note_on(i64::MAX - 5, 2, 72, 100, 480);
    let hi_shifted = shift_event_clamped(ev_hi, 1000, full);
    assert_eq!(hi_shifted.timestamp, i64::MAX);
    assert_eq!(hi_shifted.channel, 2);
    assert_eq!(hi_shifted.pitch, 72);
    assert_eq!(hi_shifted.velocity, 100);
    assert_eq!(hi_shifted.duration, 480);

    let ev_lo = MidiEvent::note_on(i64::MIN + 5, 3, 48, 80, 240);
    let lo_shifted = shift_event_clamped(ev_lo, -1000, full);
    assert_eq!(lo_shifted.timestamp, i64::MIN);

    let mut batch = [
        MidiEvent::note_on(i64::MIN + 2, 0, 60, 90, 100),
        MidiEvent::note_on(0, 0, 62, 90, 100),
        MidiEvent::note_on(i64::MAX - 2, 0, 64, 90, 100),
    ];
    assert_eq!(apply_micro_shift_in_place(&mut batch, 10, full), 1);
    assert_eq!(batch[0].timestamp, i64::MIN + 12);
    assert_eq!(batch[1].timestamp, 10);
    assert_eq!(batch[2].timestamp, i64::MAX);

    let mut cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    cfg.timing_jitter_max = 0;
    cfg.velocity_jitter_max = 0;
    cfg.velocity_bias = 0;
    cfg.micro_shift = 0;
    cfg.grid_quantum = 480;
    cfg.swing_ratio = 0.625_f32;
    cfg.intensity = 1.0_f32;
    let mut dsp = MidiHumanizeDsp::new(cfg)?;
    assert_eq!(dsp.compute_swing_offset(0), 0);
    assert_eq!(dsp.compute_swing_offset(480), 120);
    assert_eq!(dsp.compute_swing_offset(960), 0);
    assert_eq!(dsp.compute_swing_offset(-480), 120);

    cfg.intensity = 0.5_f32;
    dsp.set_config(cfg)?;
    assert_eq!(dsp.compute_swing_offset(480), 60);

    cfg.intensity = 0.0_f32;
    cfg.micro_shift = 15;
    dsp.set_config(cfg)?;
    let ev = MidiEvent::note_on(480, 0, 60, 88, 240);
    let processed = dsp.process_event(ev);
    assert_eq!(processed.timestamp, 495);
    assert_eq!(processed.velocity, 88);
    assert_eq!(processed.duration, 240);

    cfg.grid_quantum = 0;
    cfg.intensity = 1.0_f32;
    dsp.set_config(cfg)?;
    assert_eq!(dsp.compute_swing_offset(480), 0);
    Ok(())
}

#[test]
fn zero_allocation_realtime_boundaries_under_assert_no_alloc() -> Result<(), HumanizeError> {
    let input = [
        MidiEvent::note_on(0, 0, 36, 100, 120),
        MidiEvent::note_on(240, 0, 38, 90, 120),
        MidiEvent::note_off(360, 0, 38),
        MidiEvent::note_on(480, 1, 42, 70, 60),
        MidiEvent::note_on(720, 1, 42, 65, 60),
        MidiEvent::note_on(960, 0, 36, 110, 120),
        MidiEvent::note_on(1200, 2, 60, 85, 240),
        MidiEvent::note_on(1440, 2, 64, 80, 240),
        MidiEvent::note_on(1680, 2, 67, 75, 240),
        MidiEvent::note_off(1920, 2, 60),
        MidiEvent::note_off(1920, 2, 64),
        MidiEvent::note_off(1920, 2, 67),
        MidiEvent::note_on(2160, 9, 46, 95, 180),
        MidiEvent::note_on(2400, 9, 44, 60, 90),
        MidiEvent::note_on(2640, 0, 38, 105, 120),
        MidiEvent::note_off(2880, 0, 38),
    ];
    let mut scratch = input;
    let mut output = [MidiEvent::note_off(0, 0, 0); 16];

    for mode in [
        HumanizeMode::DeterministicPerEvent,
        HumanizeMode::SequentialStream,
    ] {
        let mut dsp = MidiHumanizeDsp::new(base_config(mode)?)?;
        let (in_place_stats, into_stats) =
            verify_no_alloc_stats(&mut dsp, &input, &mut scratch, &mut output)?;
        assert_eq!(in_place_stats.processed_events, 16);
        assert_eq!(into_stats.processed_events, 16);
        assert_eq!(in_place_stats.note_off_preserved, 5);
        assert_eq!(into_stats.note_off_preserved, 5);
    }

    let mut dsp_empty = MidiHumanizeDsp::new(base_config(HumanizeMode::DeterministicPerEvent)?)?;
    let mut empty_in_place: [MidiEvent; 0] = [];
    let empty_in: [MidiEvent; 0] = [];
    let mut empty_out: [MidiEvent; 0] = [];
    let mut empty_stats_a = HumanizeSampleStats::empty();
    let mut empty_stats_b = HumanizeSampleStats::empty();
    let mut empty_err: Option<HumanizeError> = None;

    assert_no_alloc(|| {
        empty_stats_a = dsp_empty.process_in_place(&mut empty_in_place);
        match dsp_empty.process_into(&empty_in, &mut empty_out) {
            Ok(stats) => empty_stats_b = stats,
            Err(err) => empty_err = Some(err),
        }
    });
    assert_eq!(empty_err, None);
    assert_eq!(empty_stats_a, HumanizeSampleStats::empty());
    assert_eq!(empty_stats_b, HumanizeSampleStats::empty());
    assert_eq!(dsp_empty.events_processed(), 0);
    Ok(())
}

#[test]
fn output_capacity_checks_preserve_state_and_trailing_slots() -> Result<(), HumanizeError> {
    let mut dsp = MidiHumanizeDsp::new(base_config(HumanizeMode::SequentialStream)?)?;
    let initial_state = dsp.rng_state();
    let input = [
        MidiEvent::note_on(100, 0, 60, 90, 120),
        MidiEvent::note_on(200, 0, 64, 90, 120),
        MidiEvent::note_on(300, 0, 67, 90, 120),
    ];
    let sentinel = MidiEvent::note_on(999, 7, 77, 77, 77);
    let mut too_small = [sentinel; 2];

    assert_eq!(
        dsp.process_into(&input, &mut too_small),
        Err(HumanizeError::InvalidOutputCapacity {
            required: 3,
            available: 2,
        })
    );
    assert_eq!(dsp.events_processed(), 0);
    assert_eq!(dsp.rng_state(), initial_state);
    assert_eq!(too_small, [sentinel; 2]);

    let mut oversized = [sentinel; 5];
    let stats = dsp.process_into(&input, &mut oversized)?;
    assert_eq!(stats.processed_events, 3);
    assert_eq!(oversized[3], sentinel);
    assert_eq!(oversized[4], sentinel);
    Ok(())
}

#[test]
fn extreme_input_sanitization_and_error_contracts() -> Result<(), HumanizeError> {
    let ok_max = MidiEvent::note_on(i64::MAX, MIDI_CHANNEL_MAX, MIDI_PITCH_MAX, 127, u64::MAX);
    assert_eq!(ok_max.validate(), Ok(ok_max));
    let bad_ch = MidiEvent::note_on(0, 16, 60, 80, 100);
    assert_eq!(
        bad_ch.validate(),
        Err(HumanizeError::InvalidChannel { channel: 16 })
    );
    let bad_ch_max = MidiEvent::note_on(0, u8::MAX, 60, 80, 100);
    assert_eq!(
        bad_ch_max.validate(),
        Err(HumanizeError::InvalidChannel { channel: u8::MAX })
    );
    let bad_pitch = MidiEvent::note_on(0, 0, 128, 80, 100);
    assert_eq!(
        bad_pitch.validate(),
        Err(HumanizeError::InvalidPitch { pitch: 128 })
    );
    let bad_pitch_max = MidiEvent::note_on(0, 0, u8::MAX, 80, 100);
    assert_eq!(
        bad_pitch_max.validate(),
        Err(HumanizeError::InvalidPitch { pitch: u8::MAX })
    );

    let mut cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    cfg.seed = 0;
    assert_eq!(MidiHumanizeDsp::new(cfg), Err(HumanizeError::InvalidSeed));

    cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    cfg.timing_jitter_max = MAX_TIMING_JITTER + 1;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidTimingJitter {
            value: MAX_TIMING_JITTER + 1
        })
    );
    cfg.timing_jitter_max = u32::MAX;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidTimingJitter { value: u32::MAX })
    );

    cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    cfg.velocity_jitter_max = MIDI_VELOCITY_MAX + 1;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidVelocityJitter {
            value: MIDI_VELOCITY_MAX + 1
        })
    );
    cfg.velocity_jitter_max = u8::MAX;
    assert_eq!(
        cfg.validate(),
        Err(HumanizeError::InvalidVelocityJitter { value: u8::MAX })
    );

    for bad_bias in [
        -MAX_VELOCITY_BIAS - 1,
        MAX_VELOCITY_BIAS + 1,
        i16::MIN,
        i16::MAX,
    ] {
        cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
        cfg.velocity_bias = bad_bias;
        assert_eq!(
            cfg.validate(),
            Err(HumanizeError::InvalidVelocityBias { value: bad_bias })
        );
    }

    for bad_intensity in [
        f32::NAN,
        -f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.001_f32,
        1.001_f32,
    ] {
        cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
        cfg.intensity = bad_intensity;
        assert_eq!(
            cfg.validate(),
            Err(HumanizeError::InvalidIntensity {
                bits: bad_intensity.to_bits()
            })
        );
    }

    cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
    cfg.intensity = -0.0_f32;
    assert_eq!(cfg.validate(), Ok(()));

    for bad_swing in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.0_f32,
        SWING_RATIO_MIN - 0.001_f32,
        SWING_RATIO_MAX + 0.001_f32,
    ] {
        cfg = base_config(HumanizeMode::DeterministicPerEvent)?;
        cfg.swing_ratio = bad_swing;
        assert_eq!(
            cfg.validate(),
            Err(HumanizeError::InvalidSwingRatio {
                bits: bad_swing.to_bits()
            })
        );
    }

    let extreme_cfg = HumanizeConfig {
        seed: u64::MAX,
        timing_jitter_max: MAX_TIMING_JITTER,
        micro_shift: i64::MAX,
        velocity_jitter_max: MIDI_VELOCITY_MAX,
        velocity_bias: MAX_VELOCITY_BIAS,
        intensity: 1.0_f32,
        swing_ratio: SWING_RATIO_MAX,
        grid_quantum: u64::MAX,
        time_range: TimeRange::new(i64::MIN, i64::MAX)?,
        velocity_range: VelocityRange::new(MIDI_VELOCITY_MIN, MIDI_VELOCITY_MAX)?,
        mode: HumanizeMode::DeterministicPerEvent,
    };
    let mut extreme_dsp = MidiHumanizeDsp::new(extreme_cfg)?;
    let extreme_note_on =
        extreme_dsp.process_event(MidiEvent::note_on(i64::MAX, 0, 60, 127, u64::MAX));
    assert!(extreme_note_on.velocity >= MIDI_VELOCITY_MIN);
    assert!(extreme_note_on.velocity <= MIDI_VELOCITY_MAX);
    let extreme_note_off = extreme_dsp.process_event(MidiEvent::note_off(i64::MIN, 0, 60));
    assert_eq!(extreme_note_off.velocity, 0);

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
        let dyn_err: &dyn Error = &err;
        assert!(dyn_err.source().is_none());
        assert!(!format!("{err}").is_empty());
    }
    Ok(())
}
