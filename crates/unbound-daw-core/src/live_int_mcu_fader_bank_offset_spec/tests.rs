use super::*;

fn sample_tracks(count: usize) -> Vec<McuTrackChannel> {
    let mut tracks = Vec::with_capacity(count);
    for idx in 0..count {
        let id = (idx + 1) as u32;
        let name = format!("TRK{id:02}");
        let track = match McuTrackChannel::new(id, name, 0.0, 0.0, false, false, false) {
            Ok(t) => t,
            Err(err) => {
                assert!(false, "初始化测试轨道失败：{err}");
                return Vec::new();
            }
        };
        tracks.push(track);
    }
    tracks
}

#[test]
fn pitch_bend_codec_round_trip_and_errors() {
    assert_eq!(mcu_strip_count(), 8);
    assert_eq!(mcu_pitch_bend_max(), 0x3FFF);
    assert_eq!(mcu_pitch_bend_unity(), 0x3000);
    assert_eq!(mcu_scribble_cols(), 56);

    for channel in 0..=8u8 {
        for value in [0u16, 1, 127, 128, 0x2000, 0x3000, 0x3FFF] {
            let encoded = encode_pitch_bend(channel, value);
            assert!(encoded.is_ok());
            if let Ok(bytes) = encoded {
                let decoded = decode_pitch_bend(bytes);
                assert_eq!(decoded, Ok((channel, value)));
            }
        }
    }

    let bad_ch = encode_pitch_bend(9, 0);
    assert!(bad_ch.is_err());
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("通道号无效"));
    }

    let bad_val = encode_pitch_bend(0, 0x4000);
    assert!(bad_val.is_err());
    if let Err(err) = bad_val {
        assert!(err.to_string().contains("超出范围"));
    }

    let bad_status = decode_pitch_bend([0xE9, 0x00, 0x00]);
    assert!(bad_status.is_err());

    let bad_lsb = decode_pitch_bend([0xE0, 0x80, 0x00]);
    assert!(bad_lsb.is_err());

    let bad_msb = decode_pitch_bend([0xE0, 0x00, 0x81]);
    assert!(bad_msb.is_err());
}

#[test]
fn fader_db_mapping_unity_and_endpoints() {
    assert_eq!(fader_db_to_pitch_bend(-72.0), Ok(0));
    assert_eq!(fader_db_to_pitch_bend(-120.0), Ok(0));
    assert_eq!(fader_db_to_pitch_bend(0.0), Ok(0x3000));
    assert_eq!(fader_db_to_pitch_bend(12.0), Ok(0x3FFF));
    assert_eq!(fader_db_to_pitch_bend(24.0), Ok(0x3FFF));

    assert!(fader_db_to_pitch_bend(f64::NAN).is_err());
    assert!(fader_db_to_pitch_bend(f64::INFINITY).is_err());

    let unity_db = pitch_bend_to_fader_db(0x3000);
    assert!(unity_db.is_ok());
    if let Ok(db) = unity_db {
        assert!(db.abs() < 1e-9);
    }

    let min_db = pitch_bend_to_fader_db(0);
    assert!(min_db.is_ok());
    if let Ok(db) = min_db {
        assert!((db + 72.0).abs() < 1e-9);
    }

    let max_db = pitch_bend_to_fader_db(0x3FFF);
    assert!(max_db.is_ok());
    if let Ok(db) = max_db {
        assert!((db - 12.0).abs() < 1e-9);
    }

    let norm = normalize_pitch_bend(0x3FFF);
    assert!(norm.is_ok());
    if let Ok(n) = norm {
        assert!((n - 1.0).abs() < 1e-9);
    }

    assert!(pitch_bend_to_fader_db(0x4000).is_err());
    assert!(normalize_pitch_bend(0x4000).is_err());
}

#[test]
fn bank_offset_shifting_and_clamping() {
    let tracks = sample_tracks(19);
    let state_res = McuBankState::new(tracks);
    assert!(state_res.is_ok());
    let mut state = match state_res {
        Ok(s) => s,
        Err(_) => return,
    };

    assert_eq!(state.track_count(), 19);
    assert_eq!(state.offset(), 0);
    assert_eq!(state.max_offset(), 11);
    state.clear_dirty_flags();

    let left_noop = state.shift(McuBankMode::BankByEight, false);
    assert!(!left_noop.changed);
    assert_eq!(left_noop.new_offset, 0);
    assert!(state.dirty_strips().is_empty());

    let right_bank = state.shift(McuBankMode::BankByEight, true);
    assert!(right_bank.changed);
    assert_eq!(right_bank.previous_offset, 0);
    assert_eq!(right_bank.new_offset, 8);
    assert_eq!(state.dirty_strips().len(), 8);

    let right_clamped = state.shift(McuBankMode::BankByEight, true);
    assert!(right_clamped.changed);
    assert_eq!(right_clamped.new_offset, 11);

    let right_noop = state.shift(McuBankMode::ChannelByOne, true);
    assert!(!right_noop.changed);
    assert_eq!(right_noop.new_offset, 11);

    let left_one = state.shift(McuBankMode::ChannelByOne, false);
    assert!(left_one.changed);
    assert_eq!(left_one.new_offset, 10);

    let jump = state.jump_to_track(18);
    assert!(jump.is_ok());
    if let Ok(res) = jump {
        assert_eq!(res.new_offset, 11);
    }

    let missing = state.jump_to_track(999);
    assert!(missing.is_err());
    if let Err(err) = missing {
        assert!(err.to_string().contains("未找到轨道编号"));
    }
}

#[test]
fn strip_to_track_and_fader_update_marks_dirty() {
    let tracks = sample_tracks(10);
    let state_res = McuBankState::new(tracks);
    assert!(state_res.is_ok());
    let mut state = match state_res {
        Ok(s) => s,
        Err(_) => return,
    };

    state.clear_dirty_flags();
    let updated = state.update_track_fader_from_pitch_bend(2, 0x3FFF);
    assert_eq!(updated, Ok(Some(3)));
    assert!(state.dirty_strips().contains(&2));
    assert!(state.dirty_lcd_rows().contains(&1));

    let strip_track = state.strip_to_track(2);
    assert!(strip_track.is_ok());
    if let Ok(Some(t)) = strip_track {
        assert!((t.gain_db - 12.0).abs() < 1e-9);
    }

    assert!(state.strip_to_track(8).is_err());

    let clamped = state.jump_to_offset(8);
    assert_eq!(clamped.new_offset, 2);
    let visible_full = state.visible_tracks();
    assert_eq!(visible_full.len(), 8);
    assert!(visible_full.iter().all(|entry| entry.is_some()));

    let small_state_res = McuBankState::new(sample_tracks(2));
    assert!(small_state_res.is_ok());
    if let Ok(small_state) = small_state_res {
        let visible_small = small_state.visible_tracks();
        assert_eq!(visible_small.len(), 8);
        assert!(visible_small[0].is_some());
        assert!(visible_small[1].is_some());
        assert!(visible_small[2].is_none());
    }
}

#[test]
fn scribble_strip_sanitization_and_sysex_round_trip() {
    let cell = sanitize_ascii_cell("KickDrumLongName");
    assert_eq!(&cell, b"KickDr ");

    let unicode_cell = sanitize_ascii_cell("鼓组1");
    assert_eq!(&unicode_cell, b"??1    ");

    assert_eq!(format_db_short(-72.0), "-inf");
    assert_eq!(format_db_short(0.0), "0.0dB");
    assert_eq!(format_db_short(-6.0), "-6.0");
    assert_eq!(format_db_short(3.5), "+3.5");

    let encoded = encode_lcd_sysex_frame(1, 7, b"Kick");
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = decode_lcd_sysex_frame(&bytes);
        assert!(decoded.is_ok());
        if let Ok(frame) = decoded {
            assert_eq!(frame.row, 1);
            assert_eq!(frame.col_offset, 7);
            assert_eq!(frame.payload, b"Kick".to_vec());
        }
    }

    assert!(encode_lcd_sysex_frame(2, 0, b"A").is_err());
    assert!(encode_lcd_sysex_frame(0, 55, b"AB").is_err());
    assert!(decode_lcd_sysex_frame(&[0xF0, 0xF7]).is_err());
    assert!(decode_lcd_sysex_frame(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 0x00, 0x41]).is_err());
}

#[test]
fn scribble_lcd_minimal_diff_and_fingerprint() {
    let tracks = sample_tracks(4);
    let state_res = McuBankState::new(tracks);
    assert!(state_res.is_ok());
    let mut state = match state_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let snap_before = state.snapshot_lcd();
    let hash_before = state.fingerprint_fnv1a64();
    let no_diff = state.diff_lcd_updates(&snap_before);
    assert!(no_diff.is_empty());

    let renamed = state.update_track_name(2, "SNARE");
    assert_eq!(renamed, Ok(Some(1)));

    let updates = state.diff_lcd_updates(&snap_before);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].row, 0);
    assert_eq!(updates[0].col_offset, 7);
    assert_eq!(updates[0].payload, b"SNARE".to_vec());

    let hash_after = state.fingerprint_fnv1a64();
    assert_ne!(hash_before, hash_after);
}

#[test]
fn duplicate_track_id_and_invalid_fields_rejected() {
    let t1 = McuTrackChannel::new(1, "A", 0.0, 0.0, false, false, false);
    let t2 = McuTrackChannel::new(1, "B", 0.0, 0.0, false, false, false);
    assert!(t1.is_ok() && t2.is_ok());
    if let (Ok(a), Ok(b)) = (t1, t2) {
        let dup = McuBankState::new(vec![a, b]);
        assert!(dup.is_err());
        if let Err(err) = dup {
            assert!(err.to_string().contains("重复"));
        }
    }

    let bad_pan = McuTrackChannel::new(2, "C", 0.0, 1.5, false, false, false);
    assert!(bad_pan.is_err());
    if let Err(err) = bad_pan {
        assert!(err.to_string().contains("声像"));
    }

    let bad_db = McuTrackChannel::new(3, "D", f64::NAN, 0.0, false, false, false);
    assert!(bad_db.is_err());
}
