use std::collections::BTreeMap;

use serde_json::json;

use crate::film_timecode::{
    ALL_FILM_FRAME_RATES, FILM_SCORING_EXTENSION_KEY, FILM_SCORING_SCHEMA_VERSION, FilmFrameRate,
    FilmScoringSettings, FilmTimecodeError, SmpteTimecode, SubframeMode, TimecodeRulerTickKind,
    apply_frame_offset, apply_subframe_offset, decode_film_scoring_json, encode_film_scoring_json,
    generate_timecode_ruler_ticks, load_film_scoring_settings, parse_smpte_timecode,
    remove_film_scoring_settings, sample_frame_to_tc, save_film_scoring_settings,
    tc_to_sample_frame, tc_to_seconds_rational, tc_to_total_frames, tc_to_total_subframes,
    total_frames_to_tc, total_subframes_to_tc,
};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BpmMilli, SampleFrame, SampleRate, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("Film Scoring Test").expect("non-empty project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let timebase = Timebase::new(
        bpm,
        TimeSignature::new(4, crate::timebase::BeatUnit::Quarter).expect("valid ts"),
    );
    Project::new(name, timebase)
}

#[test]
fn all_nine_frame_rates_metadata_and_bounds() {
    let rates = FilmFrameRate::all();
    assert_eq!(rates.len(), 9);
    assert_eq!(rates, ALL_FILM_FRAME_RATES);
    for rate in rates {
        assert!(rate.rate_numerator() > 0);
        assert!(rate.rate_denominator() > 0);
        assert!(rate.nominal_fps() >= 24);
        assert!(rate.frames_per_day() > 0);
        assert!(!rate.label().is_empty());
        assert_eq!(format!("{rate}"), rate.label());
    }
    assert!(FilmFrameRate::Fps29_97Drop.is_drop_frame());
    assert!(!FilmFrameRate::Fps29_97NonDrop.is_drop_frame());
    assert_eq!(FilmFrameRate::Fps29_97Drop.frames_per_day(), 2_589_408);
    assert_eq!(FilmFrameRate::Fps30.frames_per_day(), 2_592_000);
    assert_eq!(FilmFrameRate::Fps24.frames_per_day(), 2_073_600);
    assert_eq!(FilmFrameRate::Fps25.frames_per_day(), 2_160_000);
    assert_eq!(FilmFrameRate::Fps50.frames_per_day(), 4_320_000);
    assert_eq!(FilmFrameRate::Fps60.frames_per_day(), 5_184_000);
}

#[test]
fn exact_roundtrip_all_nine_rates_and_both_subframe_modes_across_24h() {
    let sample_rates = [44_100_u32, 48_000, 96_000, 192_000];
    let modes = [SubframeMode::Bit80, SubframeMode::Hundred];

    for rate in FilmFrameRate::all() {
        let total_day_frames = rate.frames_per_day();
        let probe_frames: [u64; 14] = [
            0,
            1,
            2,
            u64::from(rate.nominal_fps()) - 1,
            u64::from(rate.nominal_fps()),
            1_797,
            1_798,
            1_799,
            1_800,
            17_981,
            17_982,
            107_892,
            total_day_frames / 2,
            total_day_frames - 1,
        ];

        for mode in modes {
            let max_sf = mode.subframes_per_frame() - 1;
            let probe_subframes = [0_u8, 1, mode.subframes_per_frame() / 2, max_sf];

            for &frame_idx in &probe_frames {
                let base_tc = total_frames_to_tc(frame_idx, rate, mode).expect("valid frame");
                assert_eq!(
                    tc_to_total_frames(base_tc).expect("roundtrip frame"),
                    frame_idx
                );

                for &sf in &probe_subframes {
                    let tc = SmpteTimecode::new(
                        base_tc.hours,
                        base_tc.minutes,
                        base_tc.seconds,
                        base_tc.frames,
                        sf,
                        rate,
                        mode,
                    )
                    .expect("valid tc");

                    let total_sf = tc_to_total_subframes(tc).expect("to total subframes");
                    let back_tc =
                        total_subframes_to_tc(total_sf, rate, mode).expect("from total subframes");
                    assert_eq!(back_tc, tc);

                    for &sr_hz in &sample_rates {
                        let sr = SampleRate::new(sr_hz).expect("valid sr");
                        let sample = tc_to_sample_frame(tc, sr).expect("tc to sample");
                        let back_from_sample =
                            sample_frame_to_tc(sample, sr, rate, mode).expect("sample to tc");
                        assert_eq!(
                            back_from_sample, tc,
                            "drift detected at rate={rate}, mode={mode:?}, sr={sr_hz}, tc={tc}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn drop_frame_29_97_transition_rules_and_rejection() {
    let rate = FilmFrameRate::Fps29_97Drop;
    let mode = SubframeMode::Bit80;

    let before_1m = SmpteTimecode::new(0, 0, 59, 29, 0, rate, mode).expect("00:00:59;29");
    let f_before_1m = tc_to_total_frames(before_1m).expect("frame idx");
    assert_eq!(f_before_1m, 1_799);

    let at_1m = total_frames_to_tc(1_800, rate, mode).expect("next frame");
    assert_eq!(at_1m.hours, 0);
    assert_eq!(at_1m.minutes, 1);
    assert_eq!(at_1m.seconds, 0);
    assert_eq!(at_1m.frames, 2);
    assert_eq!(at_1m.format_hmsf(), "00:01:00;02");

    let before_10m = SmpteTimecode::new(0, 9, 59, 29, 0, rate, mode).expect("00:09:59;29");
    assert_eq!(tc_to_total_frames(before_10m).expect("idx"), 17_981);

    let at_10m = total_frames_to_tc(17_982, rate, mode).expect("10m mark");
    assert_eq!(at_10m.hours, 0);
    assert_eq!(at_10m.minutes, 10);
    assert_eq!(at_10m.seconds, 0);
    assert_eq!(at_10m.frames, 0);
    assert_eq!(at_10m.format_hmsf(), "00:10:00;00");

    let at_10m_f1 = total_frames_to_tc(17_983, rate, mode).expect("10m + 1");
    assert_eq!(at_10m_f1.format_hmsf(), "00:10:00;01");

    let at_10m_f2 = total_frames_to_tc(17_984, rate, mode).expect("10m + 2");
    assert_eq!(at_10m_f2.format_hmsf(), "00:10:00;02");

    let before_11m = SmpteTimecode::new(0, 10, 59, 29, 0, rate, mode).expect("00:10:59;29");
    let f_before_11m = tc_to_total_frames(before_11m).expect("idx");
    let at_11m = total_frames_to_tc(f_before_11m + 1, rate, mode).expect("11m mark");
    assert_eq!(at_11m.format_hmsf(), "00:11:00;02");

    let last_frame = total_frames_to_tc(rate.frames_per_day() - 1, rate, mode).expect("end of day");
    assert_eq!(last_frame.format_hmsf(), "23:59:59;29");
    assert_eq!(
        tc_to_total_frames(last_frame).expect("back"),
        rate.frames_per_day() - 1
    );

    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 0, 0, rate, mode),
        Err(FilmTimecodeError::DroppedFrame { .. })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 1, 0, rate, mode),
        Err(FilmTimecodeError::DroppedFrame { .. })
    ));
    assert!(matches!(
        SmpteTimecode::new(1, 23, 0, 0, 0, rate, mode),
        Err(FilmTimecodeError::DroppedFrame { .. })
    ));
    assert!(SmpteTimecode::new(1, 20, 0, 0, 0, rate, mode).is_ok());
    assert!(SmpteTimecode::new(1, 20, 0, 1, 0, rate, mode).is_ok());
}

#[test]
fn drop_frame_29_97_exhaustive_first_hour_bijection() {
    let rate = FilmFrameRate::Fps29_97Drop;
    let mode = SubframeMode::Bit80;
    let one_hour_frames: u64 = 107_892;
    for frame in 0..one_hour_frames {
        let tc = total_frames_to_tc(frame, rate, mode).expect("valid df frame");
        let back = tc_to_total_frames(tc).expect("valid inverse");
        assert_eq!(back, frame);
    }
}

#[test]
fn frame_and_subframe_offsets_and_rational_seconds() {
    let rate = FilmFrameRate::Fps29_97Drop;
    let mode = SubframeMode::Bit80;
    let tc = SmpteTimecode::new(0, 0, 59, 29, 37, rate, mode).expect("valid");
    let plus_one = apply_frame_offset(tc, 1).expect("offset +1");
    assert_eq!(plus_one.format_with_subframes(), "00:01:00;02.37");
    let back = apply_frame_offset(plus_one, -1).expect("offset -1");
    assert_eq!(back, tc);

    let sub_shifted = apply_subframe_offset(tc, 80).expect("subframe +80");
    assert_eq!(sub_shifted, plus_one);
    let sub_back = apply_subframe_offset(sub_shifted, -80).expect("subframe -80");
    assert_eq!(sub_back, tc);

    assert!(matches!(
        apply_frame_offset(SmpteTimecode::zero(rate, mode), -1),
        Err(FilmTimecodeError::OffsetOutOfRange { .. })
    ));

    let tc_24 = SmpteTimecode::new(0, 0, 1, 0, 0, FilmFrameRate::Fps24, SubframeMode::Hundred)
        .expect("1s at 24fps");
    assert_eq!(tc_to_seconds_rational(tc_24).expect("seconds"), (1, 1));

    let tc_23976 = SmpteTimecode::new(0, 0, 1, 0, 0, FilmFrameRate::Fps23_976, SubframeMode::Bit80)
        .expect("24 frames at 23.976");
    assert_eq!(
        tc_to_seconds_rational(tc_23976).expect("seconds"),
        (1_001, 1_000)
    );
}

#[test]
fn parse_and_format_smpte_timecode() {
    let df_tc = parse_smpte_timecode(
        "01:02:03;04.55",
        FilmFrameRate::Fps29_97Drop,
        SubframeMode::Bit80,
    )
    .expect("parse df");
    assert_eq!(df_tc.format_with_subframes(), "01:02:03;04.55");
    assert_eq!(df_tc.format_hmsf(), "01:02:03;04");

    let ndf_tc = parse_smpte_timecode("01:02:03:04", FilmFrameRate::Fps24, SubframeMode::Hundred)
        .expect("parse ndf");
    assert_eq!(ndf_tc.format_with_subframes(), "01:02:03:04.00");

    assert!(matches!(
        parse_smpte_timecode(
            "01:02:03:04",
            FilmFrameRate::Fps29_97Drop,
            SubframeMode::Bit80
        ),
        Err(FilmTimecodeError::ParseError { .. })
    ));
    assert!(matches!(
        parse_smpte_timecode(
            "00:01:00;00",
            FilmFrameRate::Fps29_97Drop,
            SubframeMode::Bit80
        ),
        Err(FilmTimecodeError::DroppedFrame { .. })
    ));
}

#[test]
fn ruler_ticks_deterministic_across_zooms_and_rates() {
    let zoom_spans: [(u64, u64); 5] = [(0, 0), (0, 48), (100, 1_500), (0, 36_000), (0, 1_000_000)];

    for rate in FilmFrameRate::all() {
        for &(start, end) in &zoom_spans {
            if end >= rate.frames_per_day() {
                continue;
            }
            let ticks_a = generate_timecode_ruler_ticks(start, end, 1280.0, rate, 120)
                .expect("generate ticks a");
            let ticks_b = generate_timecode_ruler_ticks(start, end, 1280.0, rate, 120)
                .expect("generate ticks b");
            assert_eq!(ticks_a, ticks_b);
            assert!(ticks_a.len() <= 120);
            assert!(!ticks_a.is_empty());

            let mut prev_frame: Option<u64> = None;
            for tick in &ticks_a {
                assert!(tick.frame >= start && tick.frame <= end);
                assert!(tick.x_px >= 0.0 && tick.x_px <= 1280.0);
                assert_eq!(
                    tc_to_total_frames(tick.timecode).expect("tick tc roundtrip"),
                    tick.frame
                );
                if let Some(prev) = prev_frame {
                    assert!(tick.frame > prev);
                }
                prev_frame = Some(tick.frame);
                match tick.kind {
                    TimecodeRulerTickKind::Major => assert!(tick.label.is_some()),
                    TimecodeRulerTickKind::Minor => assert!(tick.label.is_none()),
                }
            }
        }
    }

    assert!(matches!(
        generate_timecode_ruler_ticks(100, 50, 800.0, FilmFrameRate::Fps24, 64),
        Err(FilmTimecodeError::InvalidViewRange { .. })
    ));
    assert!(matches!(
        generate_timecode_ruler_ticks(0, 100, 0.0, FilmFrameRate::Fps24, 64),
        Err(FilmTimecodeError::InvalidRulerWidth { .. })
    ));
    assert!(matches!(
        generate_timecode_ruler_ticks(0, 100, f32::NAN, FilmFrameRate::Fps24, 64),
        Err(FilmTimecodeError::InvalidRulerWidth { .. })
    ));
    assert!(matches!(
        generate_timecode_ruler_ticks(0, 100, 800.0, FilmFrameRate::Fps24, 0),
        Err(FilmTimecodeError::InvalidMaxTicks { .. })
    ));
}

#[test]
fn project_extra_fields_persistence_roundtrip_determinism_and_schema_validation() {
    let mut project = make_test_project();
    assert_eq!(
        load_film_scoring_settings(&project).expect("empty load"),
        None
    );

    let start_tc = SmpteTimecode::new(1, 0, 0, 0, 0, FilmFrameRate::Fps23_976, SubframeMode::Bit80)
        .expect("01:00:00:00");
    let mut settings = FilmScoringSettings::new(
        FilmFrameRate::Fps23_976,
        SubframeMode::Bit80,
        start_tc,
        -24,
        true,
    )
    .expect("valid settings");
    let mut ext = BTreeMap::new();
    ext.insert("zeta".to_string(), json!(2));
    ext.insert("alpha".to_string(), json!({"b": 1, "a": 2}));
    settings.extensions = ext;

    save_film_scoring_settings(&mut project, &settings).expect("save settings");
    assert!(
        project
            .extra_fields
            .contains_key(FILM_SCORING_EXTENSION_KEY)
    );

    let loaded = load_film_scoring_settings(&project)
        .expect("load settings")
        .expect("present");
    assert_eq!(loaded, settings);
    assert_eq!(loaded.schema_version, FILM_SCORING_SCHEMA_VERSION);

    let json_a = encode_film_scoring_json(&settings).expect("encode a");
    let json_b = encode_film_scoring_json(&loaded).expect("encode b");
    assert_eq!(json_a, json_b);
    assert_eq!(decode_film_scoring_json(&json_a).expect("decode"), settings);

    project.extra_fields.insert(
        FILM_SCORING_EXTENSION_KEY.to_string(),
        json!({ "schema_version": 99 }),
    );
    assert!(matches!(
        load_film_scoring_settings(&project),
        Err(FilmTimecodeError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));

    project.extra_fields.insert(
        FILM_SCORING_EXTENSION_KEY.to_string(),
        json!({ "frame_rate": "fps24" }),
    );
    assert!(matches!(
        load_film_scoring_settings(&project),
        Err(FilmTimecodeError::MissingSchemaVersion)
    ));

    let mismatched_tc = SmpteTimecode::zero(FilmFrameRate::Fps25, SubframeMode::Bit80);
    assert!(matches!(
        FilmScoringSettings::new(
            FilmFrameRate::Fps24,
            SubframeMode::Bit80,
            mismatched_tc,
            0,
            false
        ),
        Err(FilmTimecodeError::FrameRateMismatch { .. })
    ));

    assert!(remove_film_scoring_settings(&mut project));
    assert!(!remove_film_scoring_settings(&mut project));
    assert_eq!(load_film_scoring_settings(&project).expect("removed"), None);
}

#[test]
fn sample_frame_out_of_range_returns_error() {
    let sr = SampleRate::new(48_000).expect("48k");
    let huge = SampleFrame::new(48_000_u64 * 86_400 * 2);
    assert!(matches!(
        sample_frame_to_tc(huge, sr, FilmFrameRate::Fps24, SubframeMode::Bit80),
        Err(FilmTimecodeError::SubframeOutOfRange { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("film_timecode");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 7);
}
