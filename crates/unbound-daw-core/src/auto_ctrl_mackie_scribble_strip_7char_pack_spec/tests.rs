use super::{
    AbbrevEngine, AbbrevPolicy, AbbrevStrategy, DeltaPlanner, McuDeviceId, ScribblePackError,
    ScribbleScreen, StripCell, StripRow, SysExFrame, TextAlign, apply_frames_to_screen,
    build_report, builtin_audio_dictionary, estimate_transmission_ms,
};

#[test]
fn exact_fit_and_alignment_variants() {
    let engine = AbbrevEngine::default();
    let label = engine.pack_text("Kick").ok();
    assert!(label.is_some());
    let Some(label) = label else {
        return;
    };
    assert_eq!(label.strategy, AbbrevStrategy::Exact);
    assert_eq!(label.text, "Kick   ");
    assert_eq!(label.trimmed(), "Kick");
    assert!(!label.truncated);

    let right_engine = AbbrevEngine::new(AbbrevPolicy::new(TextAlign::Right)).ok();
    assert!(right_engine.is_some());
    let Some(right_engine) = right_engine else {
        return;
    };
    let right_label = right_engine.pack_text("Snr").ok();
    assert!(right_label.is_some());
    if let Some(lbl) = right_label {
        assert_eq!(lbl.text, "    Snr");
    }

    let center_engine = AbbrevEngine::new(AbbrevPolicy::new(TextAlign::Center)).ok();
    assert!(center_engine.is_some());
    let Some(center_engine) = center_engine else {
        return;
    };
    let center_label = center_engine.pack_text("Vox").ok();
    assert!(center_label.is_some());
    if let Some(lbl) = center_label {
        assert_eq!(lbl.text, "  Vox  ");
    }
}

#[test]
fn dictionary_and_custom_abbreviation() {
    let dict = builtin_audio_dictionary();
    assert_eq!(dict.get("compressor").map(String::as_str), Some("Cmp"));
    assert_eq!(dict.get("guitar").map(String::as_str), Some("Gtr"));

    let mut policy = AbbrevPolicy::default();
    assert!(policy.register_custom("tambourine", "Tamb").is_ok());
    assert!(policy.register_custom("", "X").is_err());
    assert!(policy.register_custom("longkey", "12345678").is_err());

    let engine = AbbrevEngine::new(policy).ok();
    assert!(engine.is_some());
    let Some(engine) = engine else {
        return;
    };

    let vocal = engine.pack_text("Lead Vocals").ok();
    assert!(vocal.is_some());
    if let Some(lbl) = vocal {
        assert_eq!(lbl.strategy, AbbrevStrategy::Dictionary);
        assert_eq!(lbl.trimmed(), "Ld Vox");
    }

    let custom = engine.pack_text("Tambourine").ok();
    assert!(custom.is_some());
    if let Some(lbl) = custom {
        assert_eq!(lbl.strategy, AbbrevStrategy::Dictionary);
        assert_eq!(lbl.trimmed(), "Tamb");
    }
}

#[test]
fn vowel_stripping_and_trailing_digit_preservation() {
    let engine = AbbrevEngine::default();

    let stripped = engine.pack_text("Harmonicz").ok();
    assert!(stripped.is_some());
    if let Some(lbl) = stripped {
        assert_eq!(lbl.strategy, AbbrevStrategy::VowelStripped);
        assert_eq!(lbl.text.len(), 7);
        assert_eq!(lbl.trimmed(), "Hrmncz");
    }

    let numbered = engine.pack_text("Synthesizer12").ok();
    assert!(numbered.is_some());
    if let Some(lbl) = numbered {
        assert_eq!(lbl.strategy, AbbrevStrategy::DigitPreserved);
        assert_eq!(lbl.text.len(), 7);
        assert!(lbl.text.ends_with("12"));
        assert!(lbl.truncated);
    }

    let db_lbl = engine.pack_db_value(-12.5).ok();
    assert!(db_lbl.is_some());
    if let Some(lbl) = db_lbl {
        assert_eq!(lbl.trimmed(), "-12.5dB");
    }

    let pan_lbl = engine.pack_pan_value(-0.5).ok();
    assert!(pan_lbl.is_some());
    if let Some(lbl) = pan_lbl {
        assert_eq!(lbl.trimmed(), "L50");
    }
}

#[test]
fn control_char_and_unicode_sanitization() {
    let engine = AbbrevEngine::default();
    let err = engine.pack_text("Kick\x07").err();
    assert!(matches!(
        err,
        Some(ScribblePackError::NonAsciiControlChar { .. })
    ));

    let unicode = engine.pack_text("鼓1").ok();
    assert!(unicode.is_some());
    if let Some(lbl) = unicode {
        assert_eq!(lbl.trimmed(), "?1");
    }
}

#[test]
fn sysex_encode_decode_roundtrip_and_validation() {
    let frame = SysExFrame::new(McuDeviceId::MackieControl, 14, b"Ld Vox ".to_vec()).ok();
    assert!(frame.is_some());
    let Some(frame) = frame else {
        return;
    };
    let encoded = frame.encode().ok();
    assert!(encoded.is_some());
    let Some(encoded) = encoded else {
        return;
    };
    assert_eq!(encoded.len(), frame.wire_size());
    assert_eq!(encoded[0], 0xF0);
    assert_eq!(encoded[encoded.len() - 1], 0xF7);

    let decoded = SysExFrame::decode(&encoded).ok();
    assert!(decoded.is_some());
    assert_eq!(decoded, Some(frame));

    assert_eq!(
        SysExFrame::decode(&[]).err(),
        Some(ScribblePackError::EmptySysExFrame)
    );
    let mut bad = encoded;
    bad[0] = 0xF1;
    assert_eq!(
        SysExFrame::decode(&bad).err(),
        Some(ScribblePackError::InvalidSysExBoundary)
    );
    assert!(SysExFrame::new(McuDeviceId::Custom(0x80), 0, vec![b'A']).is_err());
    assert!(SysExFrame::new(McuDeviceId::MackieControl, 110, vec![b'A'; 5]).is_err());
}

#[test]
fn delta_coalescing_apply_and_report() {
    let engine = AbbrevEngine::default();
    let prev = ScribbleScreen::new_blank();
    let mut next = prev.clone();

    let lbl_kick = engine.pack_text("Kick Drum").ok();
    let lbl_snr = engine.pack_text("Snare").ok();
    let lbl_db = engine.pack_db_value(-3.5).ok();
    let (Some(lbl_kick), Some(lbl_snr), Some(lbl_db)) = (lbl_kick, lbl_snr, lbl_db) else {
        return;
    };

    let updated = next.apply_batch_updates(&[
        (0, StripRow::Top, lbl_kick.clone()),
        (1, StripRow::Top, lbl_snr),
        (0, StripRow::Bottom, lbl_db),
    ]);
    assert_eq!(updated, Ok(3));

    let dup_err = next.apply_batch_updates(&[
        (0, StripRow::Top, lbl_kick.clone()),
        (0, StripRow::Top, lbl_kick),
    ]);
    assert_eq!(
        dup_err.err(),
        Some(ScribblePackError::DuplicateChannelUpdate { channel: 0, row: 0 })
    );

    let planner = DeltaPlanner::new(McuDeviceId::MackieControl);
    let plan = planner.plan_delta(&prev, &next, None).ok();
    assert!(plan.is_some());
    let Some(plan) = plan else {
        return;
    };
    assert_eq!(plan.changed_cells, 3);
    assert!(plan.merged_gaps >= 1);
    assert!(plan.total_wire_bytes < 120);

    let mut applied = prev;
    let written = apply_frames_to_screen(&mut applied, &plan.frames);
    assert!(written.is_ok());
    assert_eq!(applied.full_bytes(), next.full_bytes());

    let report = build_report(&plan);
    assert_eq!(report.channel_count, 8);
    assert_eq!(report.full_refresh_wire_bytes, 120);
    assert!(report.bandwidth_saved_bytes > 0);
    assert!(report.bandwidth_saved_pct > 50.0);
    assert!(estimate_transmission_ms(report.total_wire_bytes) > 0.0);
}

#[test]
fn budget_priority_and_full_refresh() {
    let engine = AbbrevEngine::default();
    let prev = ScribbleScreen::new_blank();
    let mut next = prev.clone();

    let l0 = engine.pack_text("Bass").ok();
    let l7 = engine.pack_text("Master").ok();
    let (Some(l0), Some(l7)) = (l0, l7) else {
        return;
    };
    assert!(next.set_label(0, StripRow::Top, &l0).is_ok());
    assert!(next.set_label(7, StripRow::Top, &l7).is_ok());

    let mut planner = DeltaPlanner::new(McuDeviceId::MackieExtender);
    planner.priority_channels.insert(7);

    let plan = planner.plan_delta(&prev, &next, Some(15)).ok();
    assert!(plan.is_some());
    let Some(plan) = plan else {
        return;
    };
    assert_eq!(plan.frames.len(), 1);
    assert_eq!(plan.deferred_runs.len(), 1);
    assert_eq!(plan.frames[0].offset, 49);

    let too_tight = planner.plan_delta(&prev, &next, Some(5));
    assert!(matches!(
        too_tight.err(),
        Some(ScribblePackError::BandwidthBudgetExceeded { .. })
    ));

    let full = planner.plan_full_refresh(&next).ok();
    assert!(full.is_some());
    if let Some(frame) = full {
        assert_eq!(frame.wire_size(), 120);
    }

    let cell = StripCell::from_bytes(*b"1234567").ok();
    assert!(cell.is_some());
    if let Some(c) = cell {
        assert_eq!(c.to_ascii_string(), "1234567");
    }
    assert!(StripCell::from_bytes([0x80; 7]).is_err());
    assert!(next.get_cell(8, StripRow::Top).is_err());
    assert!(StripRow::from_index(2).is_err());
}

#[test]
fn error_messages_are_chinese_and_no_diff_is_empty() {
    let screen = ScribbleScreen::new_blank();
    let planner = DeltaPlanner::default();
    let plan = planner.plan_delta(&screen, &screen, None).ok();
    assert!(plan.is_some());
    if let Some(p) = plan {
        assert_eq!(p.frames.len(), 0);
        assert_eq!(p.changed_bytes, 0);
        assert_eq!(p.total_wire_bytes, 0);
    }

    let msg = format!(
        "{}",
        ScribblePackError::InvalidChannelIndex { index: 9, count: 8 }
    );
    assert!(msg.contains("通道索引越界"));
}
