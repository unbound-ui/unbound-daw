use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| err.to_string())
}

#[test]
fn grid_coord_and_bit_index_roundtrip() -> Result<(), String> {
    for row in 0..8u8 {
        for col in 0..8u8 {
            let coord = must_ok(GridCoord::new(row, col))?;
            let idx = coord.bit_index();
            let decoded = must_ok(GridCoord::from_bit_index(idx))?;
            assert_eq!(coord, decoded);
        }
    }
    assert!(GridCoord::new(8, 0).is_err());
    assert!(GridCoord::new(0, 8).is_err());
    assert!(GridCoord::from_bit_index(64).is_err());
    Ok(())
}

#[test]
fn midi_layout_note_mapping_roundtrip() -> Result<(), String> {
    for mode in [MidiLayoutMode::Programmer, MidiLayoutMode::LiveSession] {
        for row in 0..8u8 {
            for col in 0..8u8 {
                let coord = must_ok(GridCoord::new(row, col))?;
                let note = must_ok(mode.coord_to_note(coord))?;
                assert!(note <= 127);
                let back = must_ok(mode.note_to_coord(note))?;
                assert_eq!(coord, back);
            }
        }
    }
    assert!(MidiLayoutMode::Programmer.note_to_coord(5).is_err());
    assert!(MidiLayoutMode::Programmer.note_to_coord(19).is_err());
    assert!(MidiLayoutMode::Programmer.note_to_coord(128).is_err());
    assert!(MidiLayoutMode::LiveSession.note_to_coord(12).is_err());
    Ok(())
}

#[test]
fn viewport_mapping_and_clamped_scrolling() -> Result<(), String> {
    let dims = must_ok(MatrixDimensions::new(24, 16))?;
    let mut viewport = ViewportBox::default();
    assert_eq!(viewport.width, 8);
    assert_eq!(viewport.height, 8);

    let r1 = viewport.scroll(ScrollRequest::new(ScrollDirection::Right, 10), dims);
    assert_eq!(r1.viewport.origin_track, 10);
    assert_eq!(r1.moved_tracks, 10);
    assert!(!r1.clamped);
    assert_eq!(r1.dirty_mask.count(), 64);

    let r2 = viewport.scroll(ScrollRequest::new(ScrollDirection::Right, 20), dims);
    assert_eq!(r2.viewport.origin_track, 16);
    assert!(r2.clamped);
    assert_eq!(r2.moved_tracks, 6);

    let r3 = viewport.scroll(ScrollRequest::new(ScrollDirection::Down, 50), dims);
    assert_eq!(r3.viewport.origin_scene, 8);
    assert!(r3.clamped);

    let r4 = viewport.scroll(ScrollRequest::new(ScrollDirection::Left, 30), dims);
    assert_eq!(r4.viewport.origin_track, 0);
    assert!(r4.clamped);

    let corner = must_ok(GridCoord::new(2, 3))?;
    let mcoord = must_ok(viewport.physical_to_matrix(corner))?;
    assert_eq!(mcoord, MatrixCoord::new(3, 10));
    assert_eq!(viewport.matrix_to_physical(mcoord), Some(corner));
    assert_eq!(viewport.matrix_to_physical(MatrixCoord::new(20, 10)), None);
    Ok(())
}

#[test]
fn viewport_small_project_clamping_and_errors() -> Result<(), String> {
    assert!(MatrixDimensions::new(0, 8).is_err());
    assert!(MatrixDimensions::new(8, 0).is_err());
    assert!(ViewportBox::new(0, 0, 0, 8).is_err());
    assert!(ViewportBox::new(0, 0, 9, 8).is_err());

    let dims = must_ok(MatrixDimensions::new(4, 3))?;
    let mut viewport = must_ok(ViewportBox::new(5, 5, 8, 8))?;
    let clamped = viewport.clamp_to_matrix(dims);
    assert!(clamped);
    assert_eq!(viewport.origin_track, 0);
    assert_eq!(viewport.origin_scene, 0);
    Ok(())
}

#[test]
fn dirty_mask_bitwise_operations() -> Result<(), String> {
    let c0 = must_ok(GridCoord::new(0, 0))?;
    let c1 = must_ok(GridCoord::new(3, 5))?;
    let c2 = must_ok(GridCoord::new(7, 7))?;

    let mut m1 = DirtyMask::empty();
    assert!(m1.is_empty());
    m1.set(c0);
    m1.set(c1);
    assert_eq!(m1.count(), 2);
    assert!(m1.contains(c0));
    assert!(!m1.contains(c2));

    let mut m2 = DirtyMask::empty();
    m2.set(c1);
    m2.set(c2);

    assert_eq!(m1.union(m2).count(), 3);
    assert_eq!(m1.intersect(m2).count(), 1);
    assert!(m1.intersect(m2).contains(c1));
    assert_eq!(m1.difference(m2).count(), 1);
    assert!(m1.difference(m2).contains(c0));

    m1.clear(c0);
    assert_eq!(m1.coords(), vec![c1]);
    assert_eq!(DirtyMask::full().count(), 64);
    Ok(())
}

#[test]
fn palette_validation_override_and_nearest_lookup() -> Result<(), String> {
    let mut palette = LedPalette::launchpad_standard();
    assert_eq!(palette.len(), 128);
    assert!(
        palette
            .resolve_rgb(LedTargetColor::Palette { index: 128 })
            .is_err()
    );
    assert!(PaletteEntry::new(10, 128, 0, 0).is_err());
    assert!(PaletteEntry::new(10, 0, 128, 0).is_err());
    assert!(PaletteEntry::new(10, 0, 0, 128).is_err());

    let custom = must_ok(PaletteEntry::new(42, 10, 90, 120))?;
    must_ok(palette.override_entry(custom))?;
    let rgb = must_ok(palette.resolve_rgb(LedTargetColor::Palette { index: 42 }))?;
    assert_eq!(rgb, (10, 90, 120));
    assert_eq!(palette.nearest_index((11, 89, 121)), 42);
    assert_eq!(palette.nearest_index((0, 0, 0)), 0);
    assert_eq!(palette.nearest_index((0, 127, 0)), 21);
    Ok(())
}

#[test]
fn beat_synced_phase_and_dual_color_breathing() -> Result<(), String> {
    let palette = LedPalette::launchpad_standard();
    let coord = must_ok(GridCoord::new(1, 2))?;
    let state = ClipCellState::Playing { color_index: 45 };

    let t0 = must_ok(TransportPhase::new(0.0, 120.0, true, 0))?;
    let t_mid = must_ok(TransportPhase::new(0.5, 120.0, true, 250))?;
    let t_wrap = must_ok(TransportPhase::new(1.0, 120.0, true, 500))?;

    let f0 = must_ok(ResolvedCellFrame::evaluate(
        coord,
        state,
        &palette,
        t0,
        LedOutputMode::RgbSysEx,
    ))?;
    let f_mid = must_ok(ResolvedCellFrame::evaluate(
        coord,
        state,
        &palette,
        t_mid,
        LedOutputMode::RgbSysEx,
    ))?;
    let f_wrap = must_ok(ResolvedCellFrame::evaluate(
        coord,
        state,
        &palette,
        t_wrap,
        LedOutputMode::RgbSysEx,
    ))?;

    assert_eq!(f0.mode, LedAnimationMode::DualColorBreath);
    assert_eq!(f0.rendered_rgb, (0, 0, 127));
    assert_eq!(f_mid.rendered_rgb, (0, 127, 0));
    assert_eq!(f_wrap.rendered_rgb, (0, 0, 127));

    assert_eq!(evaluate_wave_milli(LedAnimationMode::Static, 0.7), 1000);
    assert_eq!(evaluate_wave_milli(LedAnimationMode::Flash, 0.2), 1000);
    assert_eq!(evaluate_wave_milli(LedAnimationMode::Flash, 0.8), 0);
    assert!(TransportPhase::new(0.0, 10.0, true, 0).is_err());
    assert!(TransportPhase::new(0.0, 500.0, true, 0).is_err());
    Ok(())
}

#[test]
fn frame_rate_limiter_throttles_and_rejects_regression() -> Result<(), String> {
    assert!(FrameRateLimiter::new(0).is_err());
    assert!(FrameRateLimiter::new(61).is_err());

    let mut limiter = must_ok(FrameRateLimiter::new(20))?;
    assert_eq!(limiter.min_interval_ms(), 50);
    assert!(must_ok(limiter.allow_emit(100, false))?);
    assert!(!must_ok(limiter.allow_emit(120, false))?);
    assert!(!must_ok(limiter.allow_emit(149, false))?);
    assert_eq!(limiter.throttled_frames(), 2);
    assert!(must_ok(limiter.allow_emit(150, false))?);
    assert!(must_ok(limiter.allow_emit(151, true))?);
    assert!(limiter.allow_emit(140, false).is_err());
    Ok(())
}

#[test]
fn midi_packet_wire_roundtrip_and_validation() -> Result<(), String> {
    let note_pkt = MidiMessagePacket::NoteLed {
        channel: 2,
        note: 44,
        palette_index: 21,
    };
    let wire = must_ok(note_pkt.to_wire_bytes())?;
    assert_eq!(wire.len(), note_pkt.wire_byte_len());
    assert_eq!(
        must_ok(MidiMessagePacket::from_wire_bytes(&wire))?,
        note_pkt
    );

    let header = MidiSysexHeader::default();
    let rgb_pkt = MidiMessagePacket::RgbSysExChunk {
        header,
        entries: vec![
            RgbSysExEntry {
                note: 11,
                r: 127,
                g: 0,
                b: 0,
            },
            RgbSysExEntry {
                note: 12,
                r: 0,
                g: 127,
                b: 64,
            },
        ],
    };
    let rgb_wire = must_ok(rgb_pkt.to_wire_bytes())?;
    assert_eq!(rgb_wire.len(), rgb_pkt.wire_byte_len());
    assert_eq!(
        must_ok(MidiMessagePacket::from_wire_bytes(&rgb_wire))?,
        rgb_pkt
    );

    let pal_pkt = MidiMessagePacket::PaletteSysExChunk {
        header,
        entries: vec![
            PaletteSysExEntry { note: 21, index: 5 },
            PaletteSysExEntry {
                note: 22,
                index: 21,
            },
        ],
    };
    let pal_wire = must_ok(pal_pkt.to_wire_bytes())?;
    assert_eq!(pal_wire.len(), pal_pkt.wire_byte_len());
    assert_eq!(
        must_ok(MidiMessagePacket::from_wire_bytes(&pal_wire))?,
        pal_pkt
    );

    let bad_rgb = MidiMessagePacket::RgbSysExChunk {
        header,
        entries: vec![RgbSysExEntry {
            note: 11,
            r: 128,
            g: 0,
            b: 0,
        }],
    };
    assert!(bad_rgb.to_wire_bytes().is_err());
    assert!(MidiMessagePacket::from_wire_bytes(&[]).is_err());
    assert!(MidiMessagePacket::from_wire_bytes(&[0xF0, 0x00, 0x20]).is_err());
    Ok(())
}

#[test]
fn bandwidth_budget_validation_and_token_refill() -> Result<(), String> {
    let mut bad = BandwidthBudgetConfig::default();
    bad.max_bytes_per_frame = 4;
    assert!(bad.validate().is_err());

    let mut bad_reserve = BandwidthBudgetConfig::default();
    bad_reserve.reserve_control_bytes = bad_reserve.max_bytes_per_frame;
    assert!(bad_reserve.validate().is_err());

    let cfg = BandwidthBudgetConfig::conservative_usb1();
    let mut bucket = must_ok(TokenBucketBudget::new(cfg))?;
    must_ok(bucket.refill(0))?;
    assert_eq!(bucket.frame_allowance(), 40);
    bucket.record_emission(40, 12);
    assert_eq!(bucket.available_bytes(), 152);
    assert_eq!(bucket.total_sent_bytes(), 40);
    assert_eq!(bucket.total_deferred_cells(), 12);
    must_ok(bucket.refill(100))?;
    assert_eq!(bucket.available_bytes(), 192);
    assert_eq!(bucket.utilization_bps(20), 5000);
    assert!(bucket.refill(90).is_err());
    Ok(())
}

#[test]
fn scheduler_incremental_diff_and_priority_deferral() -> Result<(), String> {
    let dims = must_ok(MatrixDimensions::new(16, 16))?;
    let cfg = BandwidthBudgetConfig::conservative_usb1();
    let mut scheduler = must_ok(FeedbackScheduler::new(
        dims,
        MidiLayoutMode::Programmer,
        LedOutputMode::RgbSysEx,
        20,
        cfg,
    ))?;

    let mut states = BTreeMap::new();
    let rec_coord = MatrixCoord::new(2, 2);
    let play_coord = MatrixCoord::new(0, 0);
    let stop_coord = MatrixCoord::new(1, 0);
    states.insert(rec_coord, ClipCellState::Recording { color_index: 5 });
    states.insert(play_coord, ClipCellState::Playing { color_index: 21 });
    states.insert(stop_coord, ClipCellState::Stopped { color_index: 45 });

    let t1 = must_ok(TransportPhase::new(0.0, 120.0, true, 0))?;
    let plan1 = must_ok(scheduler.plan_frame(&states, t1, false))?;
    assert!(!plan1.dropped_for_throttle);
    assert_eq!(plan1.dirty_mask.count(), 64);
    assert!(plan1.total_bytes <= cfg.effective_frame_limit());
    assert!(!plan1.deferred_mask.is_empty());

    let rec_phys = must_ok(GridCoord::new(2, 2))?;
    assert!(plan1.updated_mask.contains(rec_phys));

    let t_throttled = must_ok(TransportPhase::new(0.05, 120.0, true, 20))?;
    let plan_throttled = must_ok(scheduler.plan_frame(&states, t_throttled, false))?;
    assert!(plan_throttled.dropped_for_throttle);
    assert!(plan_throttled.packets.is_empty());

    let t2 = must_ok(TransportPhase::new(0.1, 120.0, true, 60))?;
    let plan2 = must_ok(scheduler.plan_frame(&states, t2, false))?;
    assert!(!plan2.dropped_for_throttle);
    assert!(plan2.total_bytes <= cfg.effective_frame_limit());
    assert!(plan2.dirty_mask.count() >= plan1.deferred_mask.count());

    let active_notes = must_ok(scheduler.collect_active_notes(plan2.updated_mask))?;
    assert_eq!(active_notes.len(), plan2.updated_mask.count());
    Ok(())
}

#[test]
fn scheduler_palette_note_mode_and_scroll_full_sync() -> Result<(), String> {
    let dims = must_ok(MatrixDimensions::new(16, 16))?;
    let mut cfg = BandwidthBudgetConfig::high_throughput_rgb();
    cfg.prefer_bulk_sysex = false;
    let mut scheduler = must_ok(FeedbackScheduler::new(
        dims,
        MidiLayoutMode::LiveSession,
        LedOutputMode::PaletteIndex,
        30,
        cfg,
    ))?;
    must_ok(scheduler.set_midi_channel(1))?;
    assert!(scheduler.set_midi_channel(16).is_err());

    let mut states = BTreeMap::new();
    states.insert(
        MatrixCoord::new(0, 0),
        ClipCellState::QueuedRecord { color_index: 5 },
    );
    states.insert(
        MatrixCoord::new(9, 0),
        ClipCellState::Stopped { color_index: 33 },
    );

    let t0 = must_ok(TransportPhase::new(0.0, 120.0, true, 0))?;
    let p0 = must_ok(scheduler.plan_frame(&states, t0, false))?;
    assert_eq!(p0.updated_mask.count(), 64);
    assert!(p0.deferred_mask.is_empty());
    assert_eq!(p0.total_bytes, 64 * 3);

    let t1 = must_ok(TransportPhase::new(0.0, 120.0, true, 100))?;
    let p1 = must_ok(scheduler.plan_frame(&states, t1, false))?;
    assert_eq!(p1.dirty_mask.count(), 0);
    assert!(p1.packets.is_empty());

    let scroll = scheduler.scroll(ScrollRequest::new(ScrollDirection::Right, 2));
    assert_eq!(scroll.moved_tracks, 2);

    let t2 = must_ok(TransportPhase::new(0.0, 120.0, true, 200))?;
    let p2 = must_ok(scheduler.plan_frame(&states, t2, false))?;
    assert_eq!(p2.dirty_mask.count(), 64);
    let report = scheduler.telemetry();
    assert_eq!(report.viewport.origin_track, 2);
    assert_eq!(report.full_sync_count, 2);
    assert_eq!(report.tracked_cells, 64);
    Ok(())
}

#[test]
fn scheduler_error_messages_are_chinese_and_non_empty() -> Result<(), String> {
    let errors = [
        LedSpecError::OutOfGridBounds { row: 9, col: 1 },
        LedSpecError::InvalidViewportDimension {
            width: 0,
            height: 8,
        },
        LedSpecError::EmptyProjectMatrix {
            tracks: 0,
            scenes: 0,
        },
        LedSpecError::InvalidMidiNote { note: 128 },
        LedSpecError::InvalidMidiChannel { channel: 16 },
        LedSpecError::InvalidPaletteIndex { index: 200 },
        LedSpecError::InvalidRgbComponent {
            channel_name: "R",
            value: 255,
        },
        LedSpecError::InvalidTargetFps { fps: 0 },
        LedSpecError::InvalidBpm { bpm_millis: 10000 },
        LedSpecError::EmptySysexChunk,
        LedSpecError::MidiPacketDataOverflow { byte: 0x80 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
    Ok(())
}
