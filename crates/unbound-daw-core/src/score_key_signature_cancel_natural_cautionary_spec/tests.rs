use super::*;

#[test]
fn test_key_signature_bounds_and_chinese_errors() {
    assert!(KeySignature::new(-7).is_ok());
    assert!(KeySignature::new(0).is_ok());
    assert!(KeySignature::new(7).is_ok());
    let err_low = KeySignature::new(-8);
    assert!(err_low.is_err());
    if let Err(e) = err_low {
        assert!(e.to_string().contains("超出有效范围"));
    }
    let err_high = KeySignature::new(8);
    assert!(err_high.is_err());
    if let Err(e) = err_high {
        assert!(e.to_string().contains("8"));
    }
}

#[test]
fn test_spacing_validation_chinese_errors() {
    let mut cfg = KeySignatureSpacingConfig::standard();
    assert!(cfg.validate().is_ok());
    cfg.accidental_advance_sp = 0.0;
    if let Err(e) = cfg.validate() {
        assert!(e.to_string().contains("间距参数无效"));
    } else {
        assert!(false);
    }

    let mut cfg2 = KeySignatureSpacingConfig::standard();
    cfg2.courtesy_scale = 0.4;
    if let Err(e) = cfg2.validate() {
        assert!(e.to_string().contains("缩放比例"));
    } else {
        assert!(false);
    }
}

#[test]
fn test_sharp_to_flat_cancels_all_sharps_in_order() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(4)?;
    let to = KeySignature::new(-3)?;
    let ctx = KeyChangeContext::inline(12);
    let spacing = KeySignatureSpacingConfig::standard();
    let report = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Treble,
        KeyChangeStyle::PartialCancelThenNew,
        &ctx,
        &spacing,
    )?;

    let seq = &report.placement.next_system_sequence;
    assert_eq!(seq.naturals.len(), 4);
    assert_eq!(
        seq.naturals.iter().map(|g| g.letter).collect::<Vec<_>>(),
        vec![
            LetterPitch::F,
            LetterPitch::C,
            LetterPitch::G,
            LetterPitch::D,
        ]
    );
    assert_eq!(seq.new_accidentals.len(), 3);
    assert_eq!(
        seq.new_accidentals
            .iter()
            .map(|g| g.letter)
            .collect::<Vec<_>>(),
        vec![LetterPitch::B, LetterPitch::E, LetterPitch::A]
    );
    assert!(seq.natural_to_new_gap_sp > 0.0);
    assert_eq!(seq.glyph_count(), 7);
    assert!(!report.placement.show_end_of_system_cautionary);
    Ok(())
}

#[test]
fn test_flat_to_open_cancels_all_flats_in_order() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(-5)?;
    let to = KeySignature::open();
    let ctx = KeyChangeContext::inline(20);
    let spacing = KeySignatureSpacingConfig::standard();
    let report = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Bass,
        KeyChangeStyle::TraditionalCancelThenNew,
        &ctx,
        &spacing,
    )?;

    let seq = &report.placement.next_system_sequence;
    assert_eq!(seq.naturals.len(), 5);
    assert!(seq.new_accidentals.is_empty());
    assert_eq!(seq.natural_to_new_gap_sp, 0.0);
    assert_eq!(
        seq.naturals.iter().map(|g| g.letter).collect::<Vec<_>>(),
        vec![
            LetterPitch::B,
            LetterPitch::E,
            LetterPitch::A,
            LetterPitch::D,
            LetterPitch::G,
        ]
    );
    Ok(())
}

#[test]
fn test_same_kind_decrease_partial_vs_traditional() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(5)?;
    let to = KeySignature::new(2)?;
    let ctx = KeyChangeContext::inline(8);
    let spacing = KeySignatureSpacingConfig::standard();

    let partial = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Treble,
        KeyChangeStyle::PartialCancelThenNew,
        &ctx,
        &spacing,
    )?;
    assert_eq!(partial.placement.next_system_sequence.naturals.len(), 3);
    assert_eq!(
        partial
            .placement
            .next_system_sequence
            .naturals
            .iter()
            .map(|g| g.letter)
            .collect::<Vec<_>>(),
        vec![LetterPitch::G, LetterPitch::D, LetterPitch::A]
    );

    let traditional = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Treble,
        KeyChangeStyle::TraditionalCancelThenNew,
        &ctx,
        &spacing,
    )?;
    assert_eq!(traditional.placement.next_system_sequence.naturals.len(), 5);
    assert_eq!(
        traditional
            .placement
            .next_system_sequence
            .new_accidentals
            .len(),
        2
    );
    Ok(())
}

#[test]
fn test_cross_line_cautionary_and_next_system_key() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(2)?;
    let to = KeySignature::new(-2)?;
    let ctx = KeyChangeContext::cross_line(16);
    let spacing = KeySignatureSpacingConfig::standard();

    let report = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Alto,
        KeyChangeStyle::PartialCancelThenNew,
        &ctx,
        &spacing,
    )?;

    assert!(report.is_cross_line);
    assert!(report.placement.show_end_of_system_cautionary);
    assert!(report.placement.show_start_of_next_system_key);
    assert_eq!(report.placement.cautionary_barline, BarlineKind::Double);

    let end_seq = match &report.placement.end_of_system_sequence {
        Some(s) => s,
        None => {
            assert!(false);
            return Ok(());
        }
    };
    assert_eq!(end_seq.naturals.len(), 2);
    assert_eq!(end_seq.new_accidentals.len(), 2);
    assert!(report.placement.end_of_system_reserved_sp > 0.0);

    let next_seq = &report.placement.next_system_sequence;
    assert!(next_seq.naturals.is_empty());
    assert_eq!(next_seq.new_accidentals.len(), 2);
    assert!(report.placement.next_system_reserved_sp > 0.0);
    Ok(())
}

#[test]
fn test_cross_line_suppressed_at_final_barline() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(1)?;
    let to = KeySignature::new(-1)?;
    let mut ctx = KeyChangeContext::cross_line(32);
    ctx.barline_before = BarlineKind::Final;
    let spacing = KeySignatureSpacingConfig::standard();

    let report = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Tenor,
        KeyChangeStyle::PartialCancelThenNew,
        &ctx,
        &spacing,
    )?;

    assert!(!report.placement.show_end_of_system_cautionary);
    assert!(report.placement.end_of_system_sequence.is_none());
    assert!(
        report
            .diagnostics
            .iter()
            .any(|msg| msg.contains("终止小节线"))
    );
    Ok(())
}

#[test]
fn test_width_limit_error_in_chinese() -> Result<(), KeySignatureSpecError> {
    let from = KeySignature::new(7)?;
    let to = KeySignature::new(-7)?;
    let mut ctx = KeyChangeContext::cross_line(10);
    ctx.max_reserved_width_sp = Some(3.0);
    let spacing = KeySignatureSpacingConfig::standard();

    let res = plan_key_signature_change(
        from,
        to,
        KeyClefKind::Treble,
        KeyChangeStyle::PartialCancelThenNew,
        &ctx,
        &spacing,
    );
    assert!(res.is_err());
    if let Err(e) = res {
        assert!(e.to_string().contains("超出系统可用上限"));
    }
    Ok(())
}

#[test]
fn test_registry_lookup_and_duplicate_rejection() -> Result<(), KeySignatureSpecError> {
    let spacing = KeySignatureSpacingConfig::standard();
    let r1 = plan_key_signature_change(
        KeySignature::open(),
        KeySignature::new(3)?,
        KeyClefKind::Treble,
        KeyChangeStyle::PartialCancelThenNew,
        &KeyChangeContext::inline(4),
        &spacing,
    )?;
    let r2 = plan_key_signature_change(
        KeySignature::new(3)?,
        KeySignature::new(-2)?,
        KeyClefKind::Treble,
        KeyChangeStyle::PartialCancelThenNew,
        &KeyChangeContext::cross_line(12),
        &spacing,
    )?;

    let mut reg = KeyChangeRegistry::new();
    assert!(reg.is_empty());
    reg.register(r1.clone())?;
    reg.register(r2)?;
    assert_eq!(reg.len(), 2);
    assert_eq!(
        reg.effective_key_at(1, KeySignature::open()),
        KeySignature::open()
    );
    assert_eq!(
        reg.effective_key_at(4, KeySignature::open()),
        KeySignature::new(3)?
    );
    assert_eq!(
        reg.effective_key_at(11, KeySignature::open()),
        KeySignature::new(3)?
    );
    assert_eq!(
        reg.effective_key_at(15, KeySignature::open()),
        KeySignature::new(-2)?
    );

    let dup = reg.register(r1);
    assert!(dup.is_err());
    if let Err(e) = dup {
        assert!(e.to_string().contains("禁止重复注册"));
    }
    Ok(())
}
