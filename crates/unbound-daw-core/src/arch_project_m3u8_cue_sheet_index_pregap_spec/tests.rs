use super::{
    CueFileFormat, CueIndex, CueIndexKind, CuePregapSource, CueSheet, CueSpecError, CueTrackMode,
    MsfTimecode,
};
use std::collections::BTreeMap;

fn must_ok<T, E: core::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            loop {}
        }
    }
}

fn must_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Ok(_) => {
            assert!(false, "预期返回错误但实际成功");
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn msf_parse_format_and_conversions() {
    let t = must_ok(MsfTimecode::parse("03:45:37"));
    assert_eq!(t.minutes, 3);
    assert_eq!(t.seconds, 45);
    assert_eq!(t.frames, 37);
    assert_eq!(t.format_cue(), "03:45:37");
    let total = must_ok(t.to_total_frames());
    assert_eq!(total, (3 * 60 + 45) * 75 + 37);
    let back = must_ok(MsfTimecode::from_total_frames(total));
    assert_eq!(back, t);
    let samples = must_ok(MsfTimecode::new(0, 1, 0).and_then(|v| v.to_samples(44_100)));
    assert_eq!(samples, 44_100);
    let millis = must_ok(MsfTimecode::new(0, 1, 0).and_then(|v| v.to_millis()));
    assert_eq!(millis, 1_000);
}

#[test]
fn msf_boundary_and_invalid_values() {
    let min_val = must_ok(MsfTimecode::parse("00:00:00"));
    assert_eq!(must_ok(min_val.to_total_frames()), 0);
    let extended = must_ok(MsfTimecode::parse("120:59:74"));
    assert_eq!(extended.minutes, 120);
    assert_eq!(extended.seconds, 59);
    assert_eq!(extended.frames, 74);
    let _ = must_err(MsfTimecode::parse("00:60:00"));
    let _ = must_err(MsfTimecode::parse("00:00:75"));
    let _ = must_err(MsfTimecode::parse("0:00:00"));
    let _ = must_err(MsfTimecode::parse("00:00"));
    let _ = must_err(MsfTimecode::new(0, 1, 0).and_then(|v| v.to_samples(0)));
}

#[test]
fn msf_arithmetic_add_and_sub() {
    let start = must_ok(MsfTimecode::parse("01:59:70"));
    let shifted = must_ok(start.checked_add_frames(10));
    assert_eq!(shifted.format_cue(), "02:00:05");
    let diff = must_ok(shifted.checked_sub(start));
    assert_eq!(diff.format_cue(), "00:00:10");
    assert_eq!(must_ok(shifted.checked_sub_frames(start)), 10);
    let err = must_err(start.checked_sub(shifted));
    assert!(matches!(err, CueSpecError::MsfUnderflow { .. }));
}

#[test]
fn parse_cue_sheet_with_index00_index01_and_pregap() {
    let raw = concat!(
        "\u{feff}REM GENRE \"Ambient\"\r\n",
        "CATALOG 0123456789012\r\n",
        "PERFORMER \"Artist A\"\r\n",
        "TITLE \"Album X\"\r\n",
        "FILE \"disc one.wav\" WAVE\r\n",
        "  TRACK 01 AUDIO\r\n",
        "    TITLE \"Opening\"\r\n",
        "    ISRC USRC17607839\r\n",
        "    FLAGS DCP PRE\r\n",
        "    INDEX 00 00:00:00\r\n",
        "    INDEX 01 00:02:00\r\n",
        "  TRACK 02 AUDIO\r\n",
        "    TITLE \"Second\"\r\n",
        "    PREGAP 00:01:00\r\n",
        "    INDEX 00 03:00:00\r\n",
        "    INDEX 01 03:02:00\r\n",
        "    INDEX 02 03:30:00\r\n",
        "    POSTGAP 00:00:50\r\n",
    );

    let sheet = must_ok(CueSheet::parse(raw));
    assert_eq!(sheet.files.len(), 1);
    assert_eq!(sheet.files[0].path, "disc one.wav");
    assert_eq!(sheet.files[0].format, CueFileFormat::Wave);
    assert_eq!(sheet.tracks.len(), 2);

    let t1 = must_ok(sheet.tracks.get(&1).ok_or("缺少音轨 1"));
    assert_eq!(t1.mode, CueTrackMode::Audio);
    assert!(t1.flags.contains("DCP"));
    assert!(t1.flags.contains("PRE"));
    let t1_pregap = must_ok(t1.pregap_spec());
    assert_eq!(t1_pregap.source, CuePregapSource::Index00Span);
    assert_eq!(t1_pregap.effective_gap_frames, 150);
    assert!(t1_pregap.has_hidden_track_one_audio(1));

    let t2 = must_ok(sheet.tracks.get(&2).ok_or("缺少音轨 2"));
    let t2_pregap = must_ok(t2.pregap_spec());
    assert_eq!(t2_pregap.source, CuePregapSource::Combined);
    assert_eq!(t2_pregap.directive_frames, 75);
    assert_eq!(t2_pregap.index00_span_frames, 150);
    assert_eq!(t2_pregap.effective_gap_frames, 225);
    let idx02 = must_ok(t2.indices.get(&2).ok_or("缺少索引 02"));
    assert_eq!(idx02.kind(), CueIndexKind::SubIndex(2));
}

#[test]
fn track_segments_compute_exact_boundaries() {
    let raw = concat!(
        "FILE \"album.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 00:00:00\n",
        "  TRACK 02 AUDIO\n",
        "    INDEX 00 01:00:00\n",
        "    INDEX 01 01:02:00\n",
    );
    let sheet = must_ok(CueSheet::parse(raw));
    let mut file_ends = BTreeMap::new();
    file_ends.insert(0, 10 * 60 * 75);

    let segments = must_ok(sheet.track_segments(&file_ends));
    assert_eq!(segments.len(), 2);

    assert_eq!(segments[0].track_number, 1);
    assert_eq!(segments[0].audio_start.format_cue(), "00:00:00");
    assert_eq!(
        segments[0].audio_end.map(MsfTimecode::format_cue),
        Some(String::from("01:00:00"))
    );
    assert_eq!(segments[0].audio_frames, Some(4500));

    assert_eq!(segments[1].track_number, 2);
    assert_eq!(
        segments[1].pregap_start.map(MsfTimecode::format_cue),
        Some(String::from("01:00:00"))
    );
    assert_eq!(segments[1].audio_start.format_cue(), "01:02:00");
    assert_eq!(segments[1].pregap_frames, 150);
    assert_eq!(segments[1].audio_frames, Some(10 * 60 * 75 - 4650));
}

#[test]
fn roundtrip_serialization_preserves_semantics() {
    let raw = concat!(
        "REM DATE 2027\n",
        "TITLE \"Roundtrip\"\n",
        "FILE \"audio.flac\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    TITLE \"First\"\n",
        "    INDEX 01 00:00:00\n",
    );
    let parsed = must_ok(CueSheet::parse(raw));
    let formatted = must_ok(parsed.to_cue_text());
    let reparsed = must_ok(CueSheet::parse(&formatted));
    assert_eq!(parsed, reparsed);
}

#[test]
fn reject_invalid_cue_structures_with_chinese_errors() {
    let err_empty = must_err(CueSheet::parse("   \r\n  "));
    assert!(err_empty.to_string().contains("空"));

    let missing_idx01 = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 00 00:00:00\n",
    );
    let err_idx01 = must_err(CueSheet::parse(missing_idx01));
    assert!(matches!(
        err_idx01,
        CueSpecError::MissingIndex01 { track: 1 }
    ));
    assert!(err_idx01.to_string().contains("INDEX 01"));

    let bad_order = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 00 00:02:00\n",
        "    INDEX 01 00:02:00\n",
    );
    let err_order = must_err(CueSheet::parse(bad_order));
    assert!(matches!(err_order, CueSpecError::NonMonotonicIndex { .. }));

    let regressed = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 02:00:00\n",
        "  TRACK 02 AUDIO\n",
        "    INDEX 01 01:00:00\n",
    );
    let err_reg = must_err(CueSheet::parse(regressed));
    assert!(matches!(
        err_reg,
        CueSpecError::TrackPositionRegression { .. }
    ));

    let bad_idx_num = must_err(CueIndex::from_number(100, MsfTimecode::zero()));
    assert!(matches!(
        bad_idx_num,
        CueSpecError::InvalidIndexNumber { value: 100 }
    ));
}
