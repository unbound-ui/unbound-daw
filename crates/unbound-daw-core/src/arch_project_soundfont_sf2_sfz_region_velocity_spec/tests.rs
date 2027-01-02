use super::{
    CrossfadeCurve, CrossfadeSpan, KeyRange, LoopMode, LoopSpec, RegionBank, RegionError,
    SampleRegion, SoundfontFormat, VelocityRange, advance_loop_position, compute_crossfade_gain,
    compute_pitch_ratio, db_to_linear, parse_sfz_region,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_region(id: u32, key_lo: u8, key_hi: u8, vel_lo: u8, vel_hi: u8) -> SampleRegion {
    SampleRegion {
        id,
        name: format!("piano_layer_{id}"),
        format: SoundfontFormat::Sfz,
        sample_path: format!("samples/piano_{id}.wav"),
        sample_frames: 48_000,
        sample_rate_hz: 48_000,
        root_key: 60,
        key_range: KeyRange {
            low: key_lo,
            high: key_hi,
        },
        velocity_range: VelocityRange {
            low: vel_lo,
            high: vel_hi,
        },
        key_crossfade: None,
        velocity_crossfade: None,
        crossfade_curve: CrossfadeCurve::EqualPower,
        loop_spec: LoopSpec {
            mode: LoopMode::LoopSustain,
            start_frame: 12_000,
            end_frame: 36_000,
            crossfade_frames: 1_000,
            fine_tune_cents: 0,
        },
        gain_db: 0.0,
        pan: 0.0,
        coarse_tune_semitones: 0,
        fine_tune_cents: 0,
        group_id: Some(1),
        exclusive_class: None,
        round_robin_seq_length: 0,
        round_robin_seq_position: 0,
        tags: BTreeSet::new(),
    }
}

#[test]
fn test_key_and_velocity_range_validation() {
    assert!(KeyRange::new(48, 72).is_ok());
    assert_eq!(
        KeyRange::new(80, 70),
        Err(RegionError::InvalidKeyRange(80, 70))
    );
    assert_eq!(
        KeyRange::new(0, 128),
        Err(RegionError::InvalidKeyRange(0, 128))
    );
    assert!(VelocityRange::new(1, 127).is_ok());
    assert_eq!(
        VelocityRange::new(90, 40),
        Err(RegionError::InvalidVelocityRange(90, 40))
    );
}

#[test]
fn test_crossfade_span_curves() {
    let span = match CrossfadeSpan::new(20, 40, 80, 100) {
        Ok(s) => s,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(span.weight(10, CrossfadeCurve::Linear), 0.0);
    assert_eq!(span.weight(60, CrossfadeCurve::Linear), 1.0);
    assert_eq!(span.weight(110, CrossfadeCurve::Linear), 0.0);

    let lin = span.weight(30, CrossfadeCurve::Linear);
    assert!((lin - 0.5).abs() < 1e-6);

    let ep = span.weight(30, CrossfadeCurve::EqualPower);
    assert!(ep > lin);

    let gc = span.weight(30, CrossfadeCurve::GainCurve);
    assert!((gc - 0.25).abs() < 1e-6);
}

#[test]
fn test_crossfade_span_rejects_invalid_order() {
    assert!(matches!(
        CrossfadeSpan::new(40, 20, 80, 100),
        Err(RegionError::InvalidCrossfadeRange(_))
    ));
    assert!(matches!(
        CrossfadeSpan::new(20, 70, 60, 100),
        Err(RegionError::InvalidCrossfadeRange(_))
    ));
}

#[test]
fn test_region_bank_resolve_and_gaps() {
    let mut bank = RegionBank::new();
    let mut soft = make_region(1, 48, 72, 0, 70);
    soft.velocity_crossfade = CrossfadeSpan::new(0, 0, 50, 70).ok();
    let mut hard = make_region(2, 48, 72, 50, 127);
    hard.velocity_crossfade = CrossfadeSpan::new(50, 70, 127, 127).ok();
    hard.format = SoundfontFormat::Sf2;

    assert!(bank.insert(soft).is_ok());
    assert!(bank.insert(hard).is_ok());
    assert_eq!(bank.len(), 2);

    let mid = bank.resolve_note(60, 60, 0);
    assert_eq!(mid.len(), 2);
    assert!(mid[0].combined_weight > 0.0 && mid[1].combined_weight > 0.0);

    let gaps_v = bank.detect_velocity_gaps(60);
    assert!(gaps_v.is_empty());

    let gaps_k = bank.detect_key_gaps(40, 80);
    assert_eq!(gaps_k.len(), 2);
    assert_eq!(gaps_k[0], KeyRange { low: 40, high: 47 });
    assert_eq!(gaps_k[1], KeyRange { low: 73, high: 80 });

    let summary = bank.summary_by_format();
    assert_eq!(summary.get(&SoundfontFormat::Sfz), Some(&1));
    assert_eq!(summary.get(&SoundfontFormat::Sf2), Some(&1));
}

#[test]
fn test_round_robin_matching() {
    let mut bank = RegionBank::new();
    let mut r1 = make_region(10, 60, 60, 0, 127);
    r1.round_robin_seq_length = 2;
    r1.round_robin_seq_position = 1;
    let mut r2 = make_region(11, 60, 60, 0, 127);
    r2.round_robin_seq_length = 2;
    r2.round_robin_seq_position = 2;

    assert!(bank.insert(r1).is_ok());
    assert!(bank.insert(r2).is_ok());

    let hit0 = bank.resolve_note(60, 100, 0);
    assert_eq!(hit0.len(), 1);
    assert_eq!(hit0[0].region_id, 10);

    let hit1 = bank.resolve_note(60, 100, 1);
    assert_eq!(hit1.len(), 1);
    assert_eq!(hit1[0].region_id, 11);
}

#[test]
fn test_loop_advance_and_crossfade_gain() {
    let spec = LoopSpec {
        mode: LoopMode::LoopSustain,
        start_frame: 1000,
        end_frame: 2000,
        crossfade_frames: 100,
        fine_tune_cents: 0,
    };
    assert_eq!(
        advance_loop_position(1950, 100, &spec, 4000, false),
        Some(1050)
    );
    assert_eq!(
        advance_loop_position(1950, 100, &spec, 4000, true),
        Some(2050)
    );
    assert_eq!(advance_loop_position(3950, 100, &spec, 4000, true), None);

    let g_mid = compute_crossfade_gain(1500, &spec, CrossfadeCurve::Linear);
    assert_eq!(g_mid, 1.0);
    let g_tail = compute_crossfade_gain(1950, &spec, CrossfadeCurve::Linear);
    assert!((g_tail - 0.5).abs() < 1e-6);
}

#[test]
fn test_pitch_ratio_and_db_conversion() {
    let octave = compute_pitch_ratio(72, 60, 0, 0);
    assert!((octave - 2.0).abs() < 1e-6);

    let detuned = compute_pitch_ratio(60, 60, 0, 100);
    let semitone = compute_pitch_ratio(61, 60, 0, 0);
    assert!((detuned - semitone).abs() < 1e-6);

    assert_eq!(db_to_linear(-144.0), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 1e-3);
}

#[test]
fn test_parse_sfz_region_valid_and_errors() {
    let mut ops = BTreeMap::new();
    ops.insert(String::from("sample"), String::from("strings_c4.wav"));
    ops.insert(String::from("sample_frames"), String::from("96000"));
    ops.insert(String::from("sample_rate"), String::from("48000"));
    ops.insert(String::from("lokey"), String::from("48"));
    ops.insert(String::from("hikey"), String::from("72"));
    ops.insert(String::from("pitch_keycenter"), String::from("60"));
    ops.insert(String::from("lovel"), String::from("32"));
    ops.insert(String::from("hivel"), String::from("127"));
    ops.insert(String::from("xfin_lovel"), String::from("32"));
    ops.insert(String::from("xfin_hivel"), String::from("48"));
    ops.insert(String::from("xfout_lovel"), String::from("110"));
    ops.insert(String::from("xfout_hivel"), String::from("127"));
    ops.insert(String::from("loop_mode"), String::from("loop_continuous"));
    ops.insert(String::from("loop_start"), String::from("16000"));
    ops.insert(String::from("loop_end"), String::from("80000"));
    ops.insert(String::from("loop_crossfade"), String::from("2000"));
    ops.insert(String::from("volume"), String::from("-3.0"));
    ops.insert(String::from("pan"), String::from("25"));

    let region = match parse_sfz_region(1, SoundfontFormat::Sfz, &ops) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(region.name, "strings_c4.wav");
    assert_eq!(region.loop_spec.mode, LoopMode::LoopContinuous);
    assert!((region.pan - 0.25).abs() < 1e-6);

    let mut bad_ops = ops;
    bad_ops.insert(String::from("loop_end"), String::from("120000"));
    let err = parse_sfz_region(2, SoundfontFormat::Sfz, &bad_ops);
    assert!(matches!(err, Err(RegionError::InvalidLoopPoints(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("循环终点帧"));
    }
}

#[test]
fn test_duplicate_region_and_remove() {
    let mut bank = RegionBank::new();
    let r1 = make_region(7, 50, 60, 0, 127);
    let r2 = make_region(7, 61, 70, 0, 127);
    assert!(bank.insert(r1).is_ok());
    assert_eq!(bank.insert(r2), Err(RegionError::DuplicateRegionId(7)));
    assert!(bank.remove(7).is_some());
    assert!(bank.is_empty());
}
