use super::{CatalogCode, CueSheet, CueSheetErrorKind, CueTimecode, IsrcCode};

#[test]
fn roundtrip_cue_sheet_with_cdtext_and_pregap() {
    let raw = concat!(
        "CATALOG 0123456789012\n",
        "PERFORMER \"测试艺人\"\n",
        "TITLE \"测试专辑 \\\"典藏版\\\"\"\n",
        "FILE \"album master.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    TITLE \"序曲\"\n",
        "    PERFORMER \"测试艺人\"\n",
        "    ISRC CNAB12500001\n",
        "    PREGAP 00:02:00\n",
        "    INDEX 01 00:00:00\n",
        "  TRACK 02 AUDIO\n",
        "    TITLE \"第二乐章\"\n",
        "    PERFORMER \"特邀嘉宾\"\n",
        "    ISRC usrc17607839\n",
        "    INDEX 00 03:45:10\n",
        "    INDEX 01 03:47:10\n",
    );

    let parsed = match CueSheet::parse(raw) {
        Ok(sheet) => sheet,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(parsed.total_tracks(), 2);
    assert_eq!(
        parsed.catalog.as_ref().map(CatalogCode::as_str),
        Some("0123456789012")
    );
    assert_eq!(parsed.title.as_deref(), Some("测试专辑 \"典藏版\""));
    let second = &parsed.files[0].tracks[1];
    assert_eq!(
        second.isrc.as_ref().map(IsrcCode::as_str),
        Some("USRC17607839")
    );
    assert_eq!(second.index_00(), CueTimecode::new(3, 45, 10).ok());
    assert_eq!(second.index_01(), CueTimecode::new(3, 47, 10).ok());

    let formatted = parsed.format_cue();
    let reparsed = match CueSheet::parse(&formatted) {
        Ok(sheet) => sheet,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(parsed, reparsed);
}

#[test]
fn timecode_cd_frame_and_sample_conversion_exact() {
    let tc = match CueTimecode::parse("01:02:03") {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(tc.format_cd(), "01:02:03");
    let frames = match tc.to_total_frames() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(frames, 62 * 75 + 3);
    assert_eq!(CueTimecode::from_total_frames(frames), Ok(tc));

    let samples_cd = match tc.to_sample_position(44_100) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(samples_cd, frames * 588);
    assert_eq!(
        CueTimecode::from_sample_position(samples_cd, 44_100),
        Ok(tc)
    );

    let samples_48k = match tc.to_sample_position(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(samples_48k, frames * 640);
    assert_eq!(
        CueTimecode::from_sample_position(samples_48k, 48_000),
        Ok(tc)
    );
}

#[test]
fn timecode_rejects_out_of_range_and_bad_format() {
    assert_eq!(
        CueTimecode::parse("01:60:00").err().map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeRange)
    );
    assert_eq!(
        CueTimecode::parse("01:00:75").err().map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeRange)
    );
    assert_eq!(
        CueTimecode::parse("1:00:00").err().map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeFormat)
    );
    assert_eq!(
        CueTimecode::parse("00:10").err().map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeFormat)
    );
    let tc = match CueTimecode::new(0, 1, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        tc.to_sample_position(0).err().map(|e| e.kind),
        Some(CueSheetErrorKind::UnsupportedSampleRate)
    );
}

#[test]
fn timecode_checked_arithmetic() {
    let a = match CueTimecode::new(2, 59, 70) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let b = match CueTimecode::new(0, 0, 10) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(a.checked_add(&b), CueTimecode::new(3, 0, 5));
    assert_eq!(
        b.checked_sub(&a).err().map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeRange)
    );
}

#[test]
fn isrc_validation_and_slices() {
    let isrc = match IsrcCode::parse("usrc17607839") {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(isrc.as_str(), "USRC17607839");
    assert_eq!(isrc.country(), "US");
    assert_eq!(isrc.registrant(), "RC1");
    assert_eq!(isrc.year(), "76");
    assert_eq!(isrc.designation(), "07839");

    assert_eq!(
        IsrcCode::parse("12RC17607839").err().map(|e| e.kind),
        Some(CueSheetErrorKind::InvalidIsrc)
    );
    assert_eq!(
        IsrcCode::parse("USRC1760783").err().map(|e| e.kind),
        Some(CueSheetErrorKind::InvalidIsrc)
    );
    assert_eq!(
        IsrcCode::parse("USRC1AB07839").err().map(|e| e.kind),
        Some(CueSheetErrorKind::InvalidIsrc)
    );
}

#[test]
fn track_monotonicity_and_overlap_checks() {
    let non_monotonic = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 02 AUDIO\n",
        "    INDEX 01 00:00:00\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 01:00:00\n",
    );
    assert_eq!(
        CueSheet::parse(non_monotonic).err().map(|e| e.kind),
        Some(CueSheetErrorKind::TrackNotMonotonic)
    );

    let overlap = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 02:00:00\n",
        "  TRACK 02 AUDIO\n",
        "    INDEX 01 01:30:00\n",
    );
    assert_eq!(
        CueSheet::parse(overlap).err().map(|e| e.kind),
        Some(CueSheetErrorKind::TrackOverlap)
    );

    let missing_index_01 = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 00 00:00:00\n",
    );
    assert_eq!(
        CueSheet::parse(missing_index_01).err().map(|e| e.kind),
        Some(CueSheetErrorKind::MissingIndex01)
    );

    let bad_index_order = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 00:10:00\n",
        "    INDEX 00 00:05:00\n",
    );
    assert_eq!(
        CueSheet::parse(bad_index_order).err().map(|e| e.kind),
        Some(CueSheetErrorKind::IndexNotMonotonic)
    );
}

#[test]
fn validate_with_durations_and_error_classification() {
    let raw = concat!(
        "FILE \"a.wav\" WAVE\n",
        "  TRACK 01 AUDIO\n",
        "    INDEX 01 00:00:00\n",
        "  TRACK 02 AUDIO\n",
        "    INDEX 01 05:00:00\n",
    );
    let sheet = match CueSheet::parse(raw) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let short_dur = CueTimecode::new(4, 59, 74).ok();
    assert_eq!(
        sheet
            .validate_with_durations(&[short_dur])
            .err()
            .map(|e| e.kind),
        Some(CueSheetErrorKind::TimecodeRange)
    );
    let ok_dur = CueTimecode::new(6, 0, 0).ok();
    assert!(sheet.validate_with_durations(&[ok_dur]).is_ok());

    assert_eq!(
        CueSheet::parse("   \n\t\n").err().map(|e| e.kind),
        Some(CueSheetErrorKind::EmptyInput)
    );
    assert_eq!(
        CatalogCode::parse("12345").err().map(|e| e.kind),
        Some(CueSheetErrorKind::InvalidCatalog)
    );
}
