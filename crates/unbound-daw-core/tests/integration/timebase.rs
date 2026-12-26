use unbound_daw_core::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRate, Tick, TickDelta, TickDuration, TickRange, TimeSignature, Timebase, TimebaseError,
};

#[test]
fn timebase_constants_and_validation_reject_invalid_inputs() {
    assert_eq!(PPQ, 960);
    assert_eq!(TickDuration::new(0), Err(TimebaseError::ZeroTickDuration));
    assert_eq!(SampleRate::new(0), Err(TimebaseError::ZeroSampleRate));
    assert_eq!(
        BpmMilli::new(MIN_BPM_MILLI - 1),
        Err(TimebaseError::InvalidBpmMilli(MIN_BPM_MILLI - 1))
    );
    assert_eq!(
        BpmMilli::new(MAX_BPM_MILLI + 1),
        Err(TimebaseError::InvalidBpmMilli(MAX_BPM_MILLI + 1))
    );
    assert!(BpmMilli::new(MIN_BPM_MILLI).is_ok());
    assert!(BpmMilli::new(MAX_BPM_MILLI).is_ok());
    assert_eq!(
        TimeSignature::new(0, BeatUnit::Quarter),
        Err(TimebaseError::ZeroTimeSignatureNumerator)
    );
    assert_eq!(
        TickRange::new(Tick::new(100), Tick::new(100)),
        Err(TimebaseError::InvalidTickRange {
            start: Tick::new(100),
            end: Tick::new(100),
        })
    );
    assert!(serde_json::from_str::<BpmMilli>("19999").is_err());
    assert!(serde_json::from_str::<BpmMilli>("400001").is_err());
    assert!(serde_json::from_str::<TickDuration>("0").is_err());
    assert!(serde_json::from_str::<SampleRate>("0").is_err());
}

#[test]
fn timebase_exact_conversion_and_roundtrip_without_drift() {
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid signature");
    let tb = Timebase::new(bpm, sig);
    let sr = SampleRate::new(48_000).expect("valid sample rate");

    let one_beat = tb
        .tick_to_sample(Tick::new(PPQ), sr, RoundingMode::Floor)
        .expect("exact sample");
    assert_eq!(one_beat, SampleFrame::new(24_000));

    let back = tb
        .sample_to_tick(one_beat, sr, RoundingMode::Floor)
        .expect("exact tick");
    assert_eq!(back, Tick::new(PPQ));

    let long_bars = 10_000_u64;
    let long_tick = Tick::new(long_bars * sig.ticks_per_bar());
    let long_sample = tb
        .tick_to_sample(long_tick, sr, RoundingMode::Nearest)
        .expect("long project no overflow");
    assert_eq!(long_sample, SampleFrame::new(long_bars * 4 * 24_000));
    assert_eq!(
        tb.sample_to_tick(long_sample, sr, RoundingMode::Nearest)
            .expect("roundtrip"),
        long_tick
    );
}

#[test]
fn timebase_rounding_modes_diverge_on_fractional_results() {
    let bpm = BpmMilli::new(128_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid signature");
    let tb = Timebase::new(bpm, sig);
    let sr = SampleRate::new(44_100).expect("valid sample rate");

    let tick = Tick::new(1);
    let floor = tb
        .tick_to_sample(tick, sr, RoundingMode::Floor)
        .expect("floor");
    let nearest = tb
        .tick_to_sample(tick, sr, RoundingMode::Nearest)
        .expect("nearest");
    let ceil = tb
        .tick_to_sample(tick, sr, RoundingMode::Ceil)
        .expect("ceil");
    assert_eq!(floor, SampleFrame::new(21));
    assert_eq!(nearest, SampleFrame::new(22));
    assert_eq!(ceil, SampleFrame::new(22));

    let tick_half_down = Tick::new(3);
    let floor_3 = tb
        .tick_to_sample(tick_half_down, sr, RoundingMode::Floor)
        .expect("floor");
    let nearest_3 = tb
        .tick_to_sample(tick_half_down, sr, RoundingMode::Nearest)
        .expect("nearest");
    let ceil_3 = tb
        .tick_to_sample(tick_half_down, sr, RoundingMode::Ceil)
        .expect("ceil");
    assert_eq!(floor_3, SampleFrame::new(64));
    assert_eq!(nearest_3, SampleFrame::new(65));
    assert_eq!(ceil_3, SampleFrame::new(65));
}

#[test]
fn timebase_adjacent_half_open_ranges_have_zero_gap_or_overlap() {
    let bpm = BpmMilli::new(127_333).expect("valid bpm");
    let sig = TimeSignature::new(7, BeatUnit::Eighth).expect("valid signature");
    let tb = Timebase::new(bpm, sig);
    let sr = SampleRate::new(44_100).expect("valid sample rate");

    for rounding in [
        RoundingMode::Floor,
        RoundingMode::Nearest,
        RoundingMode::Ceil,
    ] {
        let mut prev_end = SampleFrame::ZERO;
        for idx in 0..256_u64 {
            let start = Tick::new(idx * 337);
            let end = Tick::new((idx + 1) * 337);
            let range = TickRange::new(start, end).expect("valid range");
            let samples = tb
                .tick_range_to_sample_range(range, sr, rounding)
                .expect("sample range");
            assert_eq!(samples.start(), prev_end);
            assert!(samples.end() >= samples.start());
            prev_end = samples.end();
        }
    }
}

#[test]
fn timebase_bar_beat_tick_and_delta_operations() {
    let sig = TimeSignature::new(3, BeatUnit::Quarter).expect("3/4");
    assert_eq!(sig.ticks_per_beat(), 960);
    assert_eq!(sig.ticks_per_bar(), 2_880);

    let tick = Tick::new(2_880 * 2 + 960 + 120);
    let pos = sig.tick_to_bar_beat_tick(tick);
    assert_eq!(
        pos,
        BarBeatTick {
            bar: 3,
            beat: 2,
            tick: 120,
        }
    );
    assert_eq!(sig.bar_beat_tick_to_tick(pos), Ok(tick));
    assert!(
        sig.bar_beat_tick_to_tick(BarBeatTick {
            bar: 1,
            beat: 4,
            tick: 0,
        })
        .is_err()
    );

    let shifted = tick.checked_add_delta(TickDelta::new(-120)).expect("shift");
    assert_eq!(shifted, Tick::new(2_880 * 2 + 960));
    assert_eq!(Tick::new(10).checked_add_delta(TickDelta::new(-11)), None);
}
