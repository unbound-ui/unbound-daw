use super::{
    SmpteFrameRate, SmpteTimecode, TimecodeError, frame_to_sample_position,
    sample_position_to_frame, wrap_frame_24h,
};

#[test]
fn frame_rate_metadata_matches_spec() {
    let cases = [
        (
            SmpteFrameRate::Fps23976,
            24,
            (24_000, 1_001),
            false,
            0,
            ':',
            "23.976fps",
            2_073_600,
        ),
        (
            SmpteFrameRate::Fps24,
            24,
            (24, 1),
            false,
            0,
            ':',
            "24fps",
            2_073_600,
        ),
        (
            SmpteFrameRate::Fps25,
            25,
            (25, 1),
            false,
            0,
            ':',
            "25fps",
            2_160_000,
        ),
        (
            SmpteFrameRate::Fps2997Ndf,
            30,
            (30_000, 1_001),
            false,
            0,
            ':',
            "29.97NDF",
            2_592_000,
        ),
        (
            SmpteFrameRate::Fps2997Df,
            30,
            (30_000, 1_001),
            true,
            2,
            ';',
            "29.97DF",
            2_589_408,
        ),
        (
            SmpteFrameRate::Fps30,
            30,
            (30, 1),
            false,
            0,
            ':',
            "30fps",
            2_592_000,
        ),
        (
            SmpteFrameRate::Fps5994Df,
            60,
            (60_000, 1_001),
            true,
            4,
            ';',
            "59.94DF",
            5_178_816,
        ),
        (
            SmpteFrameRate::Fps60,
            60,
            (60, 1),
            false,
            0,
            ':',
            "60fps",
            5_184_000,
        ),
    ];

    for (rate, nominal, ratio, is_df, drop_n, sep, label, fpd) in cases {
        assert_eq!(rate.nominal_fps(), nominal);
        assert_eq!(rate.exact_rate_ratio(), ratio);
        assert_eq!(rate.is_drop_frame(), is_df);
        assert_eq!(rate.drop_frames_per_minute(), drop_n);
        assert_eq!(rate.separator(), sep);
        assert_eq!(rate.display_name(), label);
        assert_eq!(rate.frames_per_day(), fpd);
    }
}

#[test]
fn parse_and_format_ndf_and_df() {
    let ndf = SmpteTimecode::parse_tc("01:23:45:12", SmpteFrameRate::Fps2997Ndf);
    assert!(ndf.is_ok());
    if let Ok(tc) = ndf {
        assert_eq!(tc.format_tc(), "01:23:45:12");
        assert_eq!(tc.to_string(), "01:23:45:12");
    }

    let df = SmpteTimecode::parse_tc("01:23:45;12", SmpteFrameRate::Fps2997Df);
    assert!(df.is_ok());
    if let Ok(tc) = df {
        assert_eq!(tc.format_tc(), "01:23:45;12");
        assert_eq!(tc.to_string(), "01:23:45;12");
    }

    let err_df_colon = SmpteTimecode::parse_tc("00:01:00:02", SmpteFrameRate::Fps2997Df);
    assert_eq!(
        err_df_colon,
        Err(TimecodeError::SeparatorMismatch {
            expected: ';',
            found: ':'
        })
    );

    let err_ndf_semi = SmpteTimecode::parse_tc("00:01:00;02", SmpteFrameRate::Fps2997Ndf);
    assert_eq!(
        err_ndf_semi,
        Err(TimecodeError::SeparatorMismatch {
            expected: ':',
            found: ';'
        })
    );
}

#[test]
fn drop_frame_2997_skips_00_01_except_every_10_minutes() {
    let rate = SmpteFrameRate::Fps2997Df;

    let before_drop = SmpteTimecode::parse_tc("00:00:59;29", rate);
    let after_drop = SmpteTimecode::parse_tc("00:01:00;02", rate);
    assert!(before_drop.is_ok());
    assert!(after_drop.is_ok());
    if let (Ok(b), Ok(a)) = (before_drop, after_drop) {
        assert_eq!(b.to_frame_number(), 1_799);
        assert_eq!(a.to_frame_number(), 1_800);
        assert_eq!(SmpteTimecode::from_frame_number(1_800, rate), Ok(a));
    }

    assert_eq!(
        SmpteTimecode::parse_tc("00:01:00;00", rate),
        Err(TimecodeError::DroppedFrameNotAllowed {
            minutes: 1,
            frames: 0
        })
    );
    assert_eq!(
        SmpteTimecode::parse_tc("00:01:00;01", rate),
        Err(TimecodeError::DroppedFrameNotAllowed {
            minutes: 1,
            frames: 1
        })
    );

    let ten_min_before = SmpteTimecode::parse_tc("00:09:59;29", rate);
    let ten_min_zero = SmpteTimecode::parse_tc("00:10:00;00", rate);
    assert!(ten_min_before.is_ok());
    assert!(ten_min_zero.is_ok());
    if let (Ok(b), Ok(z)) = (ten_min_before, ten_min_zero) {
        assert_eq!(b.to_frame_number(), 17_981);
        assert_eq!(z.to_frame_number(), 17_982);
        assert_eq!(SmpteTimecode::from_frame_number(17_982, rate), Ok(z));
    }

    let one_hour = SmpteTimecode::parse_tc("01:00:00;00", rate);
    assert!(one_hour.is_ok());
    if let Ok(h) = one_hour {
        assert_eq!(h.to_frame_number(), 107_892);
        assert_eq!(SmpteTimecode::from_frame_number(107_892, rate), Ok(h));
    }
}

#[test]
fn drop_frame_5994_bijection_and_boundaries() {
    let rate = SmpteFrameRate::Fps5994Df;

    assert_eq!(
        SmpteTimecode::parse_tc("00:01:00;00", rate),
        Err(TimecodeError::DroppedFrameNotAllowed {
            minutes: 1,
            frames: 0
        })
    );
    assert_eq!(
        SmpteTimecode::parse_tc("00:01:00;03", rate),
        Err(TimecodeError::DroppedFrameNotAllowed {
            minutes: 1,
            frames: 3
        })
    );

    let after = SmpteTimecode::parse_tc("00:01:00;04", rate);
    assert!(after.is_ok());
    if let Ok(tc) = after {
        assert_eq!(tc.to_frame_number(), 3_600);
        assert_eq!(SmpteTimecode::from_frame_number(3_600, rate), Ok(tc));
    }

    let ten_min = SmpteTimecode::parse_tc("00:10:00;00", rate);
    assert!(ten_min.is_ok());
    if let Ok(tc) = ten_min {
        assert_eq!(tc.to_frame_number(), 35_964);
        assert_eq!(SmpteTimecode::from_frame_number(35_964, rate), Ok(tc));
    }

    for frame in 0..40_000u64 {
        let tc = SmpteTimecode::from_frame_number(frame, rate);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            assert_eq!(v.to_frame_number(), frame);
        }
    }
}

#[test]
fn wrap_around_24_hours_all_rates() {
    let rates = [
        SmpteFrameRate::Fps23976,
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps2997Ndf,
        SmpteFrameRate::Fps2997Df,
        SmpteFrameRate::Fps30,
        SmpteFrameRate::Fps5994Df,
        SmpteFrameRate::Fps60,
    ];

    for rate in rates {
        let fpd = rate.frames_per_day();
        assert_eq!(wrap_frame_24h(fpd, rate), 0);
        assert_eq!(wrap_frame_24h(fpd + 17, rate), 17);

        let zero = SmpteTimecode::from_frame_number(0, rate);
        let last = SmpteTimecode::from_frame_number(fpd - 1, rate);
        assert!(zero.is_ok());
        assert!(last.is_ok());
        if let (Ok(z), Ok(l)) = (zero, last) {
            assert_eq!(l.add_frames_wrapped(1), Ok(z));
            assert_eq!(z.add_frames_wrapped(-1), Ok(l));
            assert_eq!(l.to_frame_number(), fpd - 1);
            assert_eq!(z.to_frame_number(), 0);
        }
    }
}

#[test]
fn exhaustive_2997_df_minute_boundaries_bijection() {
    let rate = SmpteFrameRate::Fps2997Df;
    for total_min in 0..1440u64 {
        let h = (total_min / 60) as u8;
        let m = (total_min % 60) as u8;
        let start_f = if m % 10 == 0 { 0 } else { 2 };
        let tc = SmpteTimecode::new(h, m, 0, start_f, rate);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            let f = v.to_frame_number();
            assert_eq!(SmpteTimecode::from_frame_number(f, rate), Ok(v));
        }
        let end_tc = SmpteTimecode::new(h, m, 59, 29, rate);
        assert!(end_tc.is_ok());
        if let Ok(v) = end_tc {
            let f = v.to_frame_number();
            assert_eq!(SmpteTimecode::from_frame_number(f, rate), Ok(v));
        }
    }
}

#[test]
fn sample_position_round_trip_and_errors() {
    let sample_rates = [44_100u32, 48_000, 96_000];
    let rates = [
        SmpteFrameRate::Fps23976,
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps2997Ndf,
        SmpteFrameRate::Fps2997Df,
        SmpteFrameRate::Fps30,
        SmpteFrameRate::Fps5994Df,
        SmpteFrameRate::Fps60,
    ];

    for sr in sample_rates {
        for rate in rates {
            for frame in [0u64, 1, 29, 30, 1_799, 1_800, 17_982, 107_892] {
                let sample = frame_to_sample_position(frame, sr, rate);
                assert!(sample.is_ok());
                if let Ok(pos) = sample {
                    let recovered = sample_position_to_frame(pos, sr, rate);
                    assert_eq!(recovered, Ok(frame));
                }
            }
        }
    }

    let tc = SmpteTimecode::from_frame_number(107_892, SmpteFrameRate::Fps2997Df);
    assert!(tc.is_ok());
    if let Ok(v) = tc {
        let pos = v.to_sample_position(48_000);
        assert!(pos.is_ok());
        if let Ok(s) = pos {
            assert_eq!(
                SmpteTimecode::from_sample_position(s, 48_000, SmpteFrameRate::Fps2997Df),
                Ok(v)
            );
        }
    }

    assert_eq!(
        frame_to_sample_position(10, 0, SmpteFrameRate::Fps24),
        Err(TimecodeError::InvalidSampleRate { sample_rate: 0 })
    );
    assert_eq!(
        sample_position_to_frame(10, 0, SmpteFrameRate::Fps24),
        Err(TimecodeError::InvalidSampleRate { sample_rate: 0 })
    );
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let cases = [
        (
            "1:23:45:00",
            SmpteFrameRate::Fps24,
            TimecodeError::InvalidFormat,
        ),
        (
            "01-23-45:00",
            SmpteFrameRate::Fps24,
            TimecodeError::InvalidFormat,
        ),
        (
            "01:23:45.00",
            SmpteFrameRate::Fps24,
            TimecodeError::InvalidFormat,
        ),
        (
            "ab:23:45:00",
            SmpteFrameRate::Fps24,
            TimecodeError::InvalidFieldNumber { field: "小时" },
        ),
        (
            "24:00:00:00",
            SmpteFrameRate::Fps24,
            TimecodeError::OutOfRange {
                field: "小时",
                value: 24,
                max: 23,
            },
        ),
        (
            "00:60:00:00",
            SmpteFrameRate::Fps24,
            TimecodeError::OutOfRange {
                field: "分钟",
                value: 60,
                max: 59,
            },
        ),
        (
            "00:00:60:00",
            SmpteFrameRate::Fps24,
            TimecodeError::OutOfRange {
                field: "秒",
                value: 60,
                max: 59,
            },
        ),
        (
            "00:00:00:24",
            SmpteFrameRate::Fps24,
            TimecodeError::OutOfRange {
                field: "帧",
                value: 24,
                max: 23,
            },
        ),
    ];

    for (raw, rate, expected) in cases {
        let err = SmpteTimecode::parse_tc(raw, rate);
        assert_eq!(err, Err(expected));
        if let Err(e) = err {
            let msg = e.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
    }

    let overflow_msg = TimecodeError::Overflow.to_string();
    assert!(overflow_msg.contains("溢出"));
}
