use super::{
    BeatDivision, BeatFeedbackClock, GridGeometry, PadGridProtocolError, PadGridState,
    PadLightMode, PaletteTable, PulseWaveform, RgbColor8, SysexFrame, SysexPacketKind,
    VendorSysexProfile,
};

#[test]
fn grid_geometry_mapping_and_bounds() {
    let bottom_left = GridGeometry::new(8, 8, 36, true).ok();
    assert!(bottom_left.is_some());
    if let Some(geom) = bottom_left {
        assert_eq!(geom.total_pads(), 64);
        assert_eq!(geom.pad_index(7, 0), Ok(0));
        assert_eq!(geom.pad_index(0, 0), Ok(56));
        assert_eq!(geom.midi_note(7, 0), Ok(36));
        let err = geom.pad_index(8, 0);
        assert_eq!(
            err,
            Err(PadGridProtocolError::InvalidGridCoordinate {
                row: 8,
                col: 0,
                rows: 8,
                cols: 8
            })
        );
        if let Err(e) = err {
            assert!(e.to_string().contains("打击垫坐标越界"));
        }
    }

    let invalid = GridGeometry::new(0, 8, 0, false);
    assert_eq!(
        invalid,
        Err(PadGridProtocolError::InvalidGridDimensions { rows: 0, cols: 8 })
    );
}

#[test]
fn rgb_bit_depth_conversions_and_luminance() {
    let pure = RgbColor8::new(255, 128, 64);
    assert_eq!(pure.to_seven_bit(), [127, 64, 32]);
    assert_eq!(pure.to_six_bit(), [63, 32, 16]);
    assert_eq!(
        RgbColor8::from_seven_bit(127, 64, 32),
        Ok(RgbColor8::new(255, 129, 64))
    );
    assert_eq!(
        RgbColor8::from_six_bit(63, 32, 16),
        Ok(RgbColor8::new(255, 130, 65))
    );
    assert_eq!(
        RgbColor8::from_seven_bit(128, 0, 0),
        Err(PadGridProtocolError::InvalidRgbComponent {
            channel: "r",
            value: 128,
            max_value: 127
        })
    );
    assert_eq!(RgbColor8::new(255, 255, 255).luminance(), 255);
    assert_eq!(RgbColor8::off().scale_brightness(128), RgbColor8::off());
}

#[test]
fn palette_table_lifecycle_and_nearest_lookup() {
    let mut table = PaletteTable::new(VendorSysexProfile::LaunchpadMk3);
    assert!(table.is_empty());
    assert_eq!(
        table.register(0, "主色红", RgbColor8::new(255, 0, 0), true),
        Ok(())
    );
    assert_eq!(
        table.register(1, "主色绿", RgbColor8::new(0, 255, 0), false),
        Ok(())
    );
    assert_eq!(
        table.register(0, "重复槽位", RgbColor8::new(0, 0, 255), false),
        Err(PadGridProtocolError::DuplicatePaletteSlot { slot: 0 })
    );
    assert_eq!(
        table.update_color(0, RgbColor8::new(100, 0, 0)),
        Err(PadGridProtocolError::LockedPaletteSlot { slot: 0 })
    );
    assert_eq!(table.update_color(1, RgbColor8::new(0, 200, 0)), Ok(()));
    assert_eq!(table.resolve_color(1), Ok(RgbColor8::new(0, 200, 0)));
    assert_eq!(table.nearest_slot(RgbColor8::new(240, 10, 10)), Some(0));
    assert_eq!(table.nearest_slot(RgbColor8::new(10, 210, 5)), Some(1));
    assert_eq!(
        table.remove(0),
        Err(PadGridProtocolError::LockedPaletteSlot { slot: 0 })
    );
    assert!(table.remove(1).is_ok());
    assert_eq!(table.len(), 1);
}

#[test]
fn sysex_frame_roundtrip_and_error_checks() {
    let profile = VendorSysexProfile::Push2;
    let color = RgbColor8::new(200, 100, 50);
    let frame_res = SysexFrame::set_palette_entry(profile, 7, color);
    assert!(frame_res.is_ok());
    if let Ok(frame) = frame_res {
        let encoded_res = frame.encode_bytes(64);
        assert!(encoded_res.is_ok());
        if let Ok(encoded) = encoded_res {
            assert_eq!(encoded[0], 0xF0);
            assert_eq!(encoded[encoded.len() - 1], 0xF7);
            let decoded = SysexFrame::decode_bytes(&encoded);
            assert_eq!(decoded, Ok(frame.clone()));

            let mut bad_cs = encoded.clone();
            let cs_idx = bad_cs.len() - 2;
            bad_cs[cs_idx] ^= 0x01;
            assert!(matches!(
                SysexFrame::decode_bytes(&bad_cs),
                Err(PadGridProtocolError::InvalidChecksum { .. })
            ));

            let mut bad_head = encoded.clone();
            bad_head[0] = 0xF1;
            assert_eq!(
                SysexFrame::decode_bytes(&bad_head),
                Err(PadGridProtocolError::InvalidSysexHeader)
            );
        }
        assert!(matches!(
            frame.encode_bytes(4),
            Err(PadGridProtocolError::FrameBufferOverflow { .. })
        ));
    }

    let bad_len = SysexFrame::new(profile, SysexPacketKind::ClearAll, vec![1]);
    assert_eq!(
        bad_len,
        Err(PadGridProtocolError::InvalidSysexPayloadLength {
            actual: 1,
            expected: 0
        })
    );
}

#[test]
fn pulse_waveform_and_beat_clock_behavior() {
    assert_eq!(PulseWaveform::Square.evaluate_permille(100), 255);
    assert_eq!(PulseWaveform::Square.evaluate_permille(700), 0);
    assert_eq!(PulseWaveform::Triangle.evaluate_permille(0), 0);
    assert!(PulseWaveform::Triangle.evaluate_permille(499) >= 254);
    assert!(PulseWaveform::SineApprox.evaluate_permille(250) >= 250);
    assert_eq!(PulseWaveform::from_opcode(2), Ok(PulseWaveform::Square));

    let clock_res = BeatFeedbackClock::new(1200, 4, 480);
    assert!(clock_res.is_ok());
    if let Ok(mut clock) = clock_res {
        assert!(!clock.is_downbeat());
        clock.set_running(true);
        assert!(clock.is_downbeat());
        clock.advance_ticks(480);
        assert_eq!(clock.beat_index_in_bar(), 1);
        assert!(!clock.is_downbeat());
        clock.advance_ticks(480 * 3);
        assert_eq!(clock.bar_index(), 1);
        assert!(clock.is_downbeat());
    }

    assert_eq!(BeatDivision::Quarter.duration_ms(1200, 4), Ok(500));
    assert_eq!(BeatDivision::Eighth.duration_ms(1200, 4), Ok(250));
    assert_eq!(
        BeatDivision::Quarter.duration_ms(100, 4),
        Err(PadGridProtocolError::InvalidBpm { bpm_tenths: 100 })
    );
}

#[test]
fn pad_grid_state_delta_flush_and_palette_sync() {
    let geom_res = GridGeometry::new(4, 4, 36, true);
    assert!(geom_res.is_ok());
    let clock_res = BeatFeedbackClock::new(1200, 4, 480);
    assert!(clock_res.is_ok());
    if let (Ok(geom), Ok(mut clock)) = (geom_res, clock_res) {
        let mut palette = PaletteTable::new(VendorSysexProfile::GenericSevenBit);
        assert_eq!(
            palette.register(0, "底色", RgbColor8::new(0, 120, 255), false),
            Ok(())
        );
        assert_eq!(
            palette.register(1, "重拍", RgbColor8::new(255, 255, 255), true),
            Ok(())
        );

        let mut grid = PadGridState::new(geom, VendorSysexProfile::GenericSevenBit);
        let sync = grid.encode_palette_sync(&palette);
        assert!(sync.is_ok());
        if let Ok(sync_frames) = sync {
            assert_eq!(sync_frames.len(), 2);
        }

        clock.set_running(true);
        assert!(
            grid.set_pad_mode(
                3,
                0,
                PadLightMode::BeatSync {
                    palette_slot: 0,
                    accent_slot: 1,
                    downbeat_flash: true
                },
                &palette
            )
            .is_ok()
        );
        assert_eq!(grid.dirty_count(), 1);
        let first_flush = grid.flush_delta_frames(&palette, &clock, 0);
        assert!(first_flush.is_ok());
        if let Ok(frames) = first_flush {
            assert_eq!(frames.len(), 1);
            assert_eq!(frames[0].kind, SysexPacketKind::SetPadRgb);
            assert_eq!(frames[0].payload[0], 0);
        }
        assert_eq!(grid.dirty_count(), 0);
        let second_flush = grid.flush_delta_frames(&palette, &clock, 0);
        assert_eq!(second_flush, Ok(vec![]));

        assert!(
            grid.set_pad_mode(
                0,
                0,
                PadLightMode::Pulse {
                    palette_slot: 0,
                    period_ms: 1000,
                    min_brightness: 32,
                    max_brightness: 255,
                    waveform: PulseWaveform::Triangle
                },
                &palette
            )
            .is_ok()
        );
        let pulse_flush = grid.flush_delta_frames(&palette, &clock, 250);
        assert!(pulse_flush.is_ok());
        if let Ok(frames) = pulse_flush {
            assert_eq!(frames.len(), 1);
        }
    }
}
