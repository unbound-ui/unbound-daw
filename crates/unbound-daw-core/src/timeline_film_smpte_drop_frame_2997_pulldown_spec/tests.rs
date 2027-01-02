use super::*;

#[test]
fn roundtrip_all_supported_rates_key_points() {
    for rate in FrameRate::all_supported() {
        let per_day = rate.frames_per_day();
        let samples = [
            0_u64,
            1,
            u64::from(rate.nominal_fps()),
            rate.frames_per_ten_minutes() - 1,
            rate.frames_per_ten_minutes(),
            rate.frames_per_hour() - 1,
            rate.frames_per_hour(),
            per_day - 1,
        ];
        for frame in samples {
            let tc = frame_to_timecode(frame, rate, MidnightWrapMode::RejectOverflow);
            assert!(tc.is_ok());
            if let Ok(tc_val) = tc {
                let back = timecode_to_frame(&tc_val);
                assert_eq!(back, Ok(frame));
                let formatted = tc_val.format_timecode();
                let parsed = parse_timecode(&formatted, rate);
                assert_eq!(parsed, Ok(tc_val));
            }
        }
    }
}

#[test]
fn drop_frame_2997_skips_00_and_01_except_ten_minutes() {
    let before_drop =
        frame_to_timecode(1799, FrameRate::Fps2997Df, MidnightWrapMode::RejectOverflow);
    assert_eq!(
        before_drop.map(|t| t.format_timecode()),
        Ok("00:00:59;29".to_string())
    );
    let after_drop =
        frame_to_timecode(1800, FrameRate::Fps2997Df, MidnightWrapMode::RejectOverflow);
    assert_eq!(
        after_drop.map(|t| t.format_timecode()),
        Ok("00:01:00;02".to_string())
    );

    assert_eq!(
        SmpteTimecode::new(0, 1, 0, 0, FrameRate::Fps2997Df),
        Err(TimecodeError::DroppedFrameIllegal {
            minutes: 1,
            frame: 0,
            drop_count: 2,
        })
    );
    assert_eq!(
        SmpteTimecode::new(0, 1, 0, 1, FrameRate::Fps2997Df),
        Err(TimecodeError::DroppedFrameIllegal {
            minutes: 1,
            frame: 1,
            drop_count: 2,
        })
    );

    let ten_min = SmpteTimecode::new(0, 10, 0, 0, FrameRate::Fps2997Df);
    assert!(ten_min.is_ok());
    if let Ok(tc) = ten_min {
        assert_eq!(timecode_to_frame(&tc), Ok(17_982));
    }

    let one_hour = SmpteTimecode::new(1, 0, 0, 0, FrameRate::Fps2997Df);
    assert!(one_hour.is_ok());
    if let Ok(tc) = one_hour {
        assert_eq!(timecode_to_frame(&tc), Ok(107_892));
    }
}

#[test]
fn drop_frame_5994_skips_00_to_03_except_ten_minutes() {
    let before = frame_to_timecode(3599, FrameRate::Fps5994Df, MidnightWrapMode::RejectOverflow);
    assert_eq!(
        before.map(|t| t.format_timecode()),
        Ok("00:00:59;59".to_string())
    );
    let after = frame_to_timecode(3600, FrameRate::Fps5994Df, MidnightWrapMode::RejectOverflow);
    assert_eq!(
        after.map(|t| t.format_timecode()),
        Ok("00:01:00;04".to_string())
    );
    for illegal in 0_u8..4 {
        let res = SmpteTimecode::new(0, 2, 0, illegal, FrameRate::Fps5994Df);
        assert!(matches!(
            res,
            Err(TimecodeError::DroppedFrameIllegal { .. })
        ));
    }
    let ten_min = SmpteTimecode::new(0, 10, 0, 0, FrameRate::Fps5994Df);
    assert!(ten_min.is_ok());
    if let Ok(tc) = ten_min {
        assert_eq!(timecode_to_frame(&tc), Ok(35_964));
    }
}

#[test]
fn parse_validates_separator_and_chinese_errors() {
    let wrong_sep = parse_timecode("00:00:10:05", FrameRate::Fps2997Df);
    assert!(matches!(
        wrong_sep,
        Err(TimecodeError::InvalidSeparator {
            expected: ';',
            actual: ':'
        })
    ));
    if let Err(err) = wrong_sep {
        let text = err.to_string();
        assert!(text.contains("分隔符"));
    }

    let wrong_ndf = parse_timecode("00:00:10;05", FrameRate::Fps2997Ndf);
    assert!(matches!(
        wrong_ndf,
        Err(TimecodeError::InvalidSeparator {
            expected: ':',
            actual: ';'
        })
    ));

    let bad_len = parse_timecode("00:00:10", FrameRate::Fps24);
    assert!(matches!(bad_len, Err(TimecodeError::InvalidFormat(_))));
}

#[test]
fn pulldown_3_2_cadence_and_reverse_mapping() {
    let m0 = film_frame_to_video_position(0, PulldownCadence::Normal2323);
    assert_eq!(
        m0.map(|m| (m.start_video_frame, m.field_count, m.phase)),
        Ok((0, 2, PulldownPhase::A))
    );
    let m1 = film_frame_to_video_position(1, PulldownCadence::Normal2323);
    assert_eq!(
        m1.map(|m| (m.start_video_frame, m.field_count, m.phase)),
        Ok((1, 3, PulldownPhase::B))
    );
    let m2 = film_frame_to_video_position(2, PulldownCadence::Normal2323);
    assert_eq!(
        m2.map(|m| (m.start_video_frame, m.field_count, m.phase)),
        Ok((2, 2, PulldownPhase::C))
    );
    let m3 = film_frame_to_video_position(3, PulldownCadence::Normal2323);
    assert_eq!(
        m3.map(|m| (m.start_video_frame, m.field_count, m.phase)),
        Ok((3, 3, PulldownPhase::D))
    );
    let m4 = film_frame_to_video_position(4, PulldownCadence::Normal2323);
    assert_eq!(
        m4.map(|m| (m.start_video_frame, m.field_count, m.phase)),
        Ok((5, 2, PulldownPhase::A))
    );

    let splits_normal = collect_split_video_positions(PulldownCadence::Normal2323);
    assert_eq!(splits_normal, BTreeSet::from([2, 3]));

    let splits_adv = collect_split_video_positions(PulldownCadence::Advanced2332);
    assert_eq!(splits_adv, BTreeSet::from([2]));

    let film_tc = SmpteTimecode::new(0, 0, 1, 0, FrameRate::Fps23976);
    assert!(film_tc.is_ok());
    if let Ok(tc) = film_tc {
        let video = timecode_23976_to_2997df(
            &tc,
            PulldownCadence::Normal2323,
            MidnightWrapMode::RejectOverflow,
        );
        assert_eq!(
            video.map(|v| v.format_timecode()),
            Ok("00:00:01;00".to_string())
        );
    }

    let video_tc = SmpteTimecode::new(0, 0, 0, 2, FrameRate::Fps2997Df);
    assert!(video_tc.is_ok());
    if let Ok(tc) = video_tc {
        let rev = timecode_2997df_to_23976(&tc, PulldownCadence::Normal2323);
        assert_eq!(
            rev.map(|r| (
                r.upper_field_film_frame,
                r.lower_field_film_frame,
                r.is_split_frame
            )),
            Ok((1, 2, true))
        );
    }
}

#[test]
fn pull_up_and_pull_down_sample_drift_compensation() {
    let up = PullAudioConfig::new(48_000, PullMode::PullUp);
    assert!(up.is_ok());
    let down = PullAudioConfig::new(48_000, PullMode::PullDown);
    assert!(down.is_ok());

    if let (Ok(up_cfg), Ok(down_cfg)) = (up, down) {
        assert_eq!(up_cfg.nominal_pulled_rate_hz(), 48_048);
        assert_eq!(down_cfg.nominal_pulled_rate_hz(), 47_952);

        let report_up = sample_drift_after_seconds(3600.0, up_cfg);
        assert!(report_up.is_ok());
        if let Ok(rep) = report_up {
            assert!((rep.drift_samples - 172_800.0).abs() < 1e-3);
            assert!((rep.drift_milliseconds - 3_600.0).abs() < 1e-3);
        }

        let report_down = sample_drift_after_seconds(3600.0, down_cfg);
        assert!(report_down.is_ok());
        if let Ok(rep) = report_down {
            assert!(rep.drift_samples < 0.0);
            assert!((rep.drift_milliseconds + 3_596.4036).abs() < 1e-2);
        }

        let comp_up = compensated_sample_count(48_000, PullMode::PullUp);
        assert_eq!(comp_up, Ok(48_048));
        let comp_down = compensated_sample_count(48_000, PullMode::PullDown);
        assert_eq!(comp_down, Ok(47_952));

        let s = frame_to_samples(1_000, FrameRate::Fps23976, down_cfg);
        assert!(s.is_ok());
        if let Ok(samples) = s {
            let f = samples_to_frame(samples, FrameRate::Fps23976, down_cfg);
            assert_eq!(f, Ok(1_000));
        }
    }

    assert_eq!(
        PullAudioConfig::new(0, PullMode::PullUp),
        Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn midnight_24h_wrap_and_shortest_arc_diff() {
    let last_frame = SmpteTimecode::new(23, 59, 59, 29, FrameRate::Fps2997Df);
    assert!(last_frame.is_ok());
    if let Ok(tc) = last_frame {
        let wrapped = add_frames(&tc, 1, MidnightWrapMode::Wrap24Hour);
        assert_eq!(
            wrapped.map(|t| t.format_timecode()),
            Ok("00:00:00;00".to_string())
        );
        let overflow = add_frames(&tc, 1, MidnightWrapMode::RejectOverflow);
        assert!(matches!(
            overflow,
            Err(TimecodeError::MidnightOverflow { .. })
        ));
    }

    let start = SmpteTimecode::new(0, 0, 0, 0, FrameRate::Fps2997Df);
    assert!(start.is_ok());
    if let (Ok(s), Ok(last)) = (start, last_frame) {
        let under = add_frames(&s, -1, MidnightWrapMode::RejectOverflow);
        assert!(matches!(
            under,
            Err(TimecodeError::NegativeTimelineUnderflow { .. })
        ));
        let back_wrap = add_frames(&s, -1, MidnightWrapMode::Wrap24Hour);
        assert_eq!(back_wrap, Ok(last));

        let arc = diff_frames(&last, &s, true);
        assert_eq!(arc, Ok(1));
        let raw_diff = diff_frames(&last, &s, false);
        assert_eq!(
            raw_diff,
            Ok(-(FrameRate::Fps2997Df.frames_per_day() as i64 - 1))
        );
    }
}

#[test]
fn reference_table_and_fingerprint_are_deterministic() {
    let table = build_rate_spec_table();
    assert_eq!(table.len(), 8);
    assert_eq!(
        table
            .get("29.97DF")
            .map(|r| (r.frames_per_hour, r.frames_per_day, r.separator)),
        Some((107_892, 2_589_408, ';'))
    );
    assert_eq!(
        table
            .get("59.94DF")
            .map(|r| (r.frames_per_hour, r.frames_per_day, r.separator)),
        Some((215_784, 5_178_816, ';'))
    );

    let fp1 = spec_fingerprint(
        FrameRate::Fps2997Df,
        PulldownCadence::Normal2323,
        PullMode::PullDown,
    );
    let fp2 = spec_fingerprint(
        FrameRate::Fps2997Df,
        PulldownCadence::Normal2323,
        PullMode::PullDown,
    );
    assert_eq!(fp1, fp2);
    assert!(fp1.starts_with("smpte-df-v1:"));
}
