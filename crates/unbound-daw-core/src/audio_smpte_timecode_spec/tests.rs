use super::{RoundingMode, SmpteError, SmpteFrameRate, SmpteTimecode};

#[test]
fn frame_rate_metadata_covers_all_seven_rates() {
    let rates = SmpteFrameRate::all();
    assert_eq!(rates.len(), 7);
    assert_eq!(SmpteFrameRate::Fps24.nominal_fps(), 24);
    assert_eq!(SmpteFrameRate::Fps24.rational_fps(), (24, 1));
    assert!(!SmpteFrameRate::Fps24.is_drop_frame());
    assert_eq!(SmpteFrameRate::Fps24.frame_separator(), ':');
    assert_eq!(SmpteFrameRate::Fps24.label(), "24fps");
    assert_eq!(SmpteFrameRate::Fps24.default_subframes(), 80);
    assert_eq!(SmpteFrameRate::Fps24.post_production_subframes(), 100);

    assert_eq!(SmpteFrameRate::Fps25.nominal_fps(), 25);
    assert_eq!(SmpteFrameRate::Fps25.rational_fps(), (25, 1));
    assert_eq!(SmpteFrameRate::Fps25.label(), "25fps");

    assert_eq!(SmpteFrameRate::Fps2997Drop.nominal_fps(), 30);
    assert_eq!(SmpteFrameRate::Fps2997Drop.rational_fps(), (30_000, 1_001));
    assert!(SmpteFrameRate::Fps2997Drop.is_drop_frame());
    assert_eq!(SmpteFrameRate::Fps2997Drop.frame_separator(), ';');
    assert_eq!(SmpteFrameRate::Fps2997Drop.label(), "29.97DF");
    assert_eq!(SmpteFrameRate::Fps2997Drop.max_frames_per_day(), 2_589_408);
    assert_eq!(SmpteTimecode::drop_frame_hour_frames(), 107_892);

    assert_eq!(SmpteFrameRate::Fps2997NonDrop.nominal_fps(), 30);
    assert_eq!(
        SmpteFrameRate::Fps2997NonDrop.rational_fps(),
        (30_000, 1_001)
    );
    assert!(!SmpteFrameRate::Fps2997NonDrop.is_drop_frame());
    assert_eq!(SmpteFrameRate::Fps2997NonDrop.label(), "29.97NDF");
    assert_eq!(
        SmpteFrameRate::Fps2997NonDrop.max_frames_per_day(),
        2_592_000
    );

    assert_eq!(SmpteFrameRate::Fps30.label(), "30fps");
    assert_eq!(SmpteFrameRate::Fps50.nominal_fps(), 50);
    assert_eq!(SmpteFrameRate::Fps50.label(), "50fps");
    assert_eq!(SmpteFrameRate::Fps60.nominal_fps(), 60);
    assert_eq!(SmpteFrameRate::Fps60.label(), "60fps");
}

#[test]
fn drop_frame_exact_boundaries_and_ten_minute_rule() {
    let rate = SmpteFrameRate::Fps2997Drop;
    let pairs = [
        (0, 0, 0, 0, 0),
        (1_799, 0, 0, 59, 29),
        (1_800, 0, 1, 0, 2),
        (17_981, 0, 9, 59, 29),
        (17_982, 0, 10, 0, 0),
        (17_983, 0, 10, 0, 1),
        (17_984, 0, 10, 0, 2),
        (107_891, 0, 59, 59, 29),
        (107_892, 1, 0, 0, 0),
        (2_589_407, 23, 59, 59, 29),
    ];

    for (index, hh, mm, ss, ff) in pairs {
        let tc = match SmpteTimecode::new(hh, mm, ss, ff, rate) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外失败：{e}");
                return;
            }
        };
        assert_eq!(tc.to_frame_index(), index);
        assert_eq!(tc.hours(), hh);
        assert_eq!(tc.minutes(), mm);
        assert_eq!(tc.seconds(), ss);
        assert_eq!(tc.frames(), ff);
        assert_eq!(tc.subframes(), 0);
        assert_eq!(tc.subframes_per_frame(), 80);
        assert_eq!(tc.rate(), rate);

        let decoded = match SmpteTimecode::from_frame_index(index, rate, 80) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "解码失败：{e}");
                return;
            }
        };
        assert_eq!(decoded, tc);
    }

    let dropped_err = SmpteTimecode::new(0, 1, 0, 0, rate);
    assert_eq!(
        dropped_err,
        Err(SmpteError::DroppedFrameLabel {
            minutes: 1,
            frames: 0
        })
    );
    let dropped_err_two = SmpteTimecode::new(0, 1, 0, 1, rate);
    assert_eq!(
        dropped_err_two,
        Err(SmpteError::DroppedFrameLabel {
            minutes: 1,
            frames: 1
        })
    );
    assert!(SmpteTimecode::new(0, 10, 0, 0, rate).is_ok());
    assert!(SmpteTimecode::new(0, 10, 0, 1, rate).is_ok());
}

#[test]
fn non_drop_rates_round_trip_without_drift() {
    for rate in SmpteFrameRate::all() {
        let max_idx = rate.max_frames_per_day() - 1;
        for index in [0, 1, 23, 24, 29, 30, 59, 1_800, 107_892, max_idx] {
            let tc = match SmpteTimecode::from_frame_index(index, rate, 100) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "索引解码失败：{e}");
                    return;
                }
            };
            assert_eq!(tc.to_frame_index(), index);
        }
    }
}

#[test]
fn sample_frame_round_trip_and_rounding_modes() {
    let sample_rates = [44_100_u32, 48_000, 96_000, 192_000];
    for rate in SmpteFrameRate::all() {
        for sr in sample_rates {
            let tc = match SmpteTimecode::with_subframes(1, 23, 45, 12, 37, 100, rate) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "构造失败：{e}");
                    return;
                }
            };
            let drift = match tc.sample_round_trip_drift(sr) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "漂移计算失败：{e}");
                    return;
                }
            };
            assert_eq!(drift, 0);

            let sample_floor = match tc.to_sample_frame_with_rounding(sr, RoundingMode::Floor) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "向下取整失败：{e}");
                    return;
                }
            };
            let sample_ceil = match tc.to_sample_frame_with_rounding(sr, RoundingMode::Ceil) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "向上取整失败：{e}");
                    return;
                }
            };
            assert!(sample_ceil >= sample_floor);
            assert!(sample_ceil - sample_floor <= 1);
        }
    }

    let exact_tc = match SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps25) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let samples = match exact_tc.to_sample_frame(48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "采样转换失败：{e}");
            return;
        }
    };
    assert_eq!(samples, 2_880_000);
    let back = match SmpteTimecode::from_sample_frame_with_rounding(
        samples,
        48_000,
        SmpteFrameRate::Fps25,
        80,
        RoundingMode::NearestHalfUp,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "反向转换失败：{e}");
            return;
        }
    };
    assert_eq!(back, exact_tc);
}

#[test]
fn subframe_arithmetic_and_difference_checks() {
    let rate = SmpteFrameRate::Fps2997Drop;
    let start = match SmpteTimecode::with_subframes(0, 0, 59, 29, 75, 80, rate) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let after_frame = match start.add_frames(1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "加帧失败：{e}");
            return;
        }
    };
    assert_eq!(after_frame.minutes(), 1);
    assert_eq!(after_frame.seconds(), 0);
    assert_eq!(after_frame.frames(), 2);
    assert_eq!(after_frame.subframes(), 75);

    let back_frame = match after_frame.sub_frames(1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "减帧失败：{e}");
            return;
        }
    };
    assert_eq!(back_frame, start);

    let after_sub = match start.add_subframes(10) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "加子帧失败：{e}");
            return;
        }
    };
    assert_eq!(after_sub.frames(), 2);
    assert_eq!(after_sub.subframes(), 5);

    let back_sub = match after_sub.sub_subframes(10) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "减子帧失败：{e}");
            return;
        }
    };
    assert_eq!(back_sub, start);

    let df_diff = after_frame.diff_frames(start);
    assert_eq!(df_diff, Ok(1));
    let sub_diff = after_sub.diff_subframes(start);
    assert_eq!(sub_diff, Ok(10));

    let other_rate = match SmpteTimecode::new(0, 0, 0, 0, SmpteFrameRate::Fps30) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    assert_eq!(
        start.diff_frames(other_rate),
        Err(SmpteError::FrameRateMismatch {
            left: SmpteFrameRate::Fps2997Drop,
            right: SmpteFrameRate::Fps30
        })
    );
    assert_eq!(
        start.diff_subframes(other_rate),
        Err(SmpteError::FrameRateMismatch {
            left: SmpteFrameRate::Fps2997Drop,
            right: SmpteFrameRate::Fps30
        })
    );

    let other_res = match SmpteTimecode::with_subframes(0, 0, 59, 29, 0, 100, rate) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    assert_eq!(
        start.diff_subframes(other_res),
        Err(SmpteError::SubframeResolutionMismatch {
            left: 80,
            right: 100
        })
    );
}

#[test]
fn parse_format_and_display_rules() {
    let df = match SmpteTimecode::parse("01:02:03;04.25", SmpteFrameRate::Fps2997Drop, 100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "解析失败：{e}");
            return;
        }
    };
    assert_eq!(df.format_compact(), "01:02:03;04");
    assert_eq!(df.format_with_subframes(), "01:02:03;04.25");
    assert_eq!(format!("{df}"), "01:02:03;04.25");

    let ndf = match SmpteTimecode::parse("01:02:03:04", SmpteFrameRate::Fps24, 80) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "解析失败：{e}");
            return;
        }
    };
    assert_eq!(format!("{ndf}"), "01:02:03:04");

    assert_eq!(
        SmpteTimecode::parse("01:02:03:04", SmpteFrameRate::Fps2997Drop, 80),
        Err(SmpteError::SeparatorMismatch {
            expected: ';',
            found: ':'
        })
    );
    assert_eq!(
        SmpteTimecode::parse("01:02:03;04", SmpteFrameRate::Fps24, 80),
        Err(SmpteError::SeparatorMismatch {
            expected: ':',
            found: ';'
        })
    );
    assert_eq!(
        SmpteTimecode::parse("01:02:03", SmpteFrameRate::Fps24, 80),
        Err(SmpteError::InvalidFormat)
    );
    assert_eq!(
        SmpteTimecode::parse("01:02:03:04.abc", SmpteFrameRate::Fps24, 80),
        Err(SmpteError::InvalidFormat)
    );
    assert_eq!(
        SmpteTimecode::parse("01:02:03:04.", SmpteFrameRate::Fps24, 80),
        Err(SmpteError::InvalidFormat)
    );

    let hi_res = match SmpteTimecode::with_subframes(0, 0, 0, 0, 7, 1_000, SmpteFrameRate::Fps30) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    assert_eq!(hi_res.format_with_subframes(), "00:00:00:00.007");
    let low_res = match SmpteTimecode::with_subframes(0, 0, 0, 0, 3, 10, SmpteFrameRate::Fps30) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    assert_eq!(low_res.format_with_subframes(), "00:00:00:00.3");
}

#[test]
fn validation_errors_are_chinese_and_cover_bounds() {
    let errors = [
        SmpteTimecode::new(24, 0, 0, 0, SmpteFrameRate::Fps24),
        SmpteTimecode::new(0, 60, 0, 0, SmpteFrameRate::Fps24),
        SmpteTimecode::new(0, 0, 60, 0, SmpteFrameRate::Fps24),
        SmpteTimecode::new(0, 0, 0, 24, SmpteFrameRate::Fps24),
        SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Drop),
        SmpteTimecode::with_subframes(0, 0, 0, 0, 0, 0, SmpteFrameRate::Fps24),
        SmpteTimecode::with_subframes(0, 0, 0, 0, 80, 80, SmpteFrameRate::Fps24),
        SmpteTimecode::from_frame_index(2_589_408, SmpteFrameRate::Fps2997Drop, 80),
        SmpteTimecode::from_subframe_index(2_589_408 * 80, SmpteFrameRate::Fps2997Drop, 80),
        SmpteTimecode::from_sample_frame(0, 4_000, SmpteFrameRate::Fps24, 80),
        SmpteTimecode::new(0, 0, 0, 0, SmpteFrameRate::Fps24).and_then(|tc| tc.sub_frames(1)),
        SmpteTimecode::parse("bad", SmpteFrameRate::Fps24, 80),
        SmpteTimecode::parse("00:00:00;00", SmpteFrameRate::Fps24, 80),
    ];

    for res in errors {
        let err = match res {
            Ok(_) => {
                assert!(false, "预期返回错误但成功");
                return;
            }
            Err(e) => e,
        };
        let msg = format!("{err}");
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    assert_eq!(
        format!("{}", SmpteError::ArithmeticOverflow),
        "换算过程中发生整数溢出或下溢"
    );
    assert!(
        format!(
            "{}",
            SmpteError::SubframeResolutionMismatch {
                left: 80,
                right: 100
            }
        )
        .contains("分辨率")
    );
    assert!(
        format!(
            "{}",
            SmpteError::FrameRateMismatch {
                left: SmpteFrameRate::Fps24,
                right: SmpteFrameRate::Fps25
            }
        )
        .contains("帧率不一致")
    );
}
