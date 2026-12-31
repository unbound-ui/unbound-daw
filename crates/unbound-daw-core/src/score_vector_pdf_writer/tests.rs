use super::*;

#[test]
fn constants_and_units_match_engraving_baseline() {
    assert_eq!(SCORE_VECTOR_PDF_WRITER_KEY, "score_vector_pdf_writer_v1");
    assert!((MM_PER_STAFF_SPACE - 1.75).abs() < 1e-6);
    assert!((sp_to_mm(4.0, MM_PER_STAFF_SPACE) - 7.0).abs() < 1e-6);
    assert!((sp_to_pt(4.0, MM_PER_STAFF_SPACE) - mm_to_pt(7.0)).abs() < 1e-4);
    assert!((NOTEHEAD_WIDTH_SP - 1.18).abs() < 1e-6);
    assert!((MIN_BEAM_SLOPE + 0.25).abs() < 1e-6);
    assert!((MAX_BEAM_SLOPE - 0.25).abs() < 1e-6);
    assert!((STEM_MIN_LENGTH_SP - 2.5).abs() < 1e-6);
    assert!((BEAM_THICKNESS_SP - 0.5).abs() < 1e-6);
}

#[test]
fn elliptical_noteheads_build_closed_cubic_bezier_contours() -> Result<(), ScorePdfWriterError> {
    let center = PointSp::new(10.0, 2.5);

    let solid = build_elliptical_notehead(center, NoteheadKind::Solid)?;
    assert_eq!(solid.len(), 1);
    assert!(solid[0].closed);
    assert_eq!(solid[0].segments.len(), 4);
    let end_solid = solid[0].segments[3].p3;
    assert!((end_solid.x - solid[0].start.x).abs() < 1e-4);
    assert!((end_solid.y - solid[0].start.y).abs() < 1e-4);
    let bbox_solid = solid[0].segments[0].bounding_box();
    assert!(bbox_solid.width > 0.0 && bbox_solid.height > 0.0);

    let half = build_elliptical_notehead(center, NoteheadKind::Half)?;
    assert_eq!(half.len(), 2);
    assert!(half[0].closed && half[1].closed);

    let whole = build_elliptical_notehead(center, NoteheadKind::Whole)?;
    assert_eq!(whole.len(), 2);
    let whole_span = whole[0].segments[0].p0.x - whole[0].segments[2].p0.x;
    assert!((whole_span - WHOLE_NOTEHEAD_WIDTH_SP).abs() < 1e-4);

    let invalid = build_elliptical_notehead(PointSp::new(f32::NAN, 0.0), NoteheadKind::Solid);
    assert_eq!(invalid, Err(ScorePdfWriterError::InvalidCoordinate));
    Ok(())
}

#[test]
fn beam_slope_clamps_to_quarter_and_forces_horizontal_on_repeat_or_zigzag()
-> Result<(), ScorePdfWriterError> {
    let steep = [
        BeamAnchor {
            x_sp: 0.0,
            y_sp: 0.0,
        },
        BeamAnchor {
            x_sp: 2.0,
            y_sp: 4.0,
        },
        BeamAnchor {
            x_sp: 4.0,
            y_sp: 8.0,
        },
    ];
    let beam_steep = compute_beam_geometry(&steep, true, 2)?;
    assert!(!beam_steep.forced_horizontal);
    assert!(beam_steep.raw_slope > MAX_BEAM_SLOPE);
    assert!((beam_steep.clamped_slope - MAX_BEAM_SLOPE).abs() < 1e-5);
    assert_eq!(beam_steep.beam_level_count, 2);
    for anchor in &steep {
        let stem_len = anchor.y_sp - beam_steep.y_at(anchor.x_sp);
        assert!(stem_len + 1e-4 >= STEM_MIN_LENGTH_SP);
    }

    let descending = [
        BeamAnchor {
            x_sp: 0.0,
            y_sp: 8.0,
        },
        BeamAnchor {
            x_sp: 4.0,
            y_sp: 0.0,
        },
    ];
    let beam_desc = compute_beam_geometry(&descending, false, 1)?;
    assert!((beam_desc.clamped_slope - MIN_BEAM_SLOPE).abs() < 1e-5);
    for anchor in &descending {
        let stem_len = beam_desc.y_at(anchor.x_sp) - anchor.y_sp;
        assert!(stem_len + 1e-4 >= STEM_MIN_LENGTH_SP);
    }

    let repeated = [
        BeamAnchor {
            x_sp: 1.0,
            y_sp: 3.0,
        },
        BeamAnchor {
            x_sp: 3.0,
            y_sp: 3.0,
        },
        BeamAnchor {
            x_sp: 5.0,
            y_sp: 3.0,
        },
    ];
    let beam_rep = compute_beam_geometry(&repeated, true, 1)?;
    assert!(beam_rep.forced_horizontal);
    assert!(beam_rep.clamped_slope.abs() < 1e-6);

    let zigzag = [
        BeamAnchor {
            x_sp: 0.0,
            y_sp: 2.0,
        },
        BeamAnchor {
            x_sp: 2.0,
            y_sp: 0.0,
        },
        BeamAnchor {
            x_sp: 4.0,
            y_sp: 2.0,
        },
    ];
    let beam_zig = compute_beam_geometry(&zigzag, false, 1)?;
    assert!(beam_zig.forced_horizontal);
    assert!(beam_zig.clamped_slope.abs() < 1e-6);

    assert_eq!(
        compute_beam_geometry(
            &[BeamAnchor {
                x_sp: 0.0,
                y_sp: 0.0
            }],
            true,
            1
        ),
        Err(ScorePdfWriterError::InvalidBeamInput)
    );
    Ok(())
}

#[test]
fn tie_and_slur_curves_respect_height_collision_lift_and_system_break()
-> Result<(), ScorePdfWriterError> {
    let h_short = compute_curve_arc_height_sp(0.5);
    assert!((h_short - TIE_MIN_HEIGHT_SP).abs() < 1e-5);
    let h_long = compute_curve_arc_height_sp(40.0);
    assert!((h_long - TIE_MAX_HEIGHT_SP).abs() < 1e-5);

    let spec = TieSlurSpec {
        kind: TieSlurKind::Tie,
        start: PointSp::new(2.0, 2.0),
        end: PointSp::new(8.0, 2.0),
        stem_up: true,
        has_dot_at_start: true,
        direction_override: None,
    };
    let clean = build_tie_slur_curve(spec, &[])?;
    assert_eq!(clean.direction, CurveDirection::Below);
    assert_eq!(clean.lift_rounds, 0);
    assert!(!clean.flipped);
    assert!(clean.outer.p0.x > 2.0 + TIE_ENDPOINT_CLEARANCE_SP);

    let obstacle = [RectSp::new(4.2, 2.4, 1.6, 0.7)];
    let avoided = build_tie_slur_curve(spec, &obstacle)?;
    assert!(avoided.lift_rounds >= 1 || avoided.flipped);
    assert!(avoided.arc_height_sp >= clean.arc_height_sp);

    let (first, second) = split_cross_system_curve(
        TieSlurKind::Slur,
        PointSp::new(50.0, 2.0),
        54.0,
        6.0,
        PointSp::new(10.0, 2.0),
        false,
    )?;
    assert_eq!(first.direction, CurveDirection::Above);
    assert_eq!(second.direction, CurveDirection::Above);
    assert!(first.outer.p3.x > 54.0);
    assert!(second.outer.p0.x < 6.0);
    Ok(())
}

#[test]
fn pdf_config_validates_and_applies_symmetric_binding_gutter() -> Result<(), ScorePdfWriterError> {
    let cfg = PdfPageConfig::a4_default("Test Score");
    cfg.validate()?;
    assert!(
        (cfg.content_origin_x_mm(0) - (cfg.margin_left_mm + cfg.binding_gutter_mm)).abs() < 1e-5
    );
    assert!((cfg.content_origin_x_mm(1) - cfg.margin_left_mm).abs() < 1e-5);

    let mut bad_dim = cfg.clone();
    bad_dim.page_width_mm = 0.0;
    assert_eq!(
        bad_dim.validate(),
        Err(ScorePdfWriterError::InvalidPageDimensions)
    );
    assert!(format!("{}", ScorePdfWriterError::InvalidPageDimensions).contains("页面"));

    let mut bad_sp = cfg.clone();
    bad_sp.staff_space_mm = 0.2;
    assert_eq!(
        bad_sp.validate(),
        Err(ScorePdfWriterError::InvalidStaffSpace)
    );

    let mut bad_margin = cfg;
    bad_margin.margin_left_mm = 200.0;
    assert_eq!(
        bad_margin.validate(),
        Err(ScorePdfWriterError::InvalidMargins)
    );
    Ok(())
}

fn build_sample_document() -> Result<PdfScoreDocument, ScorePdfWriterError> {
    let beam = compute_beam_geometry(
        &[
            BeamAnchor {
                x_sp: 10.0,
                y_sp: 3.0,
            },
            BeamAnchor {
                x_sp: 14.0,
                y_sp: 2.0,
            },
            BeamAnchor {
                x_sp: 18.0,
                y_sp: 1.0,
            },
        ],
        true,
        2,
    )?;
    let tie = build_tie_slur_curve(
        TieSlurSpec {
            kind: TieSlurKind::Tie,
            start: PointSp::new(22.0, 2.0),
            end: PointSp::new(28.0, 2.0),
            stem_up: false,
            has_dot_at_start: false,
            direction_override: None,
        },
        &[],
    )?;

    let page_1 = PdfPageContent {
        staves: vec![PdfStaff {
            x_start_sp: 0.0,
            x_end_sp: 90.0,
            y_top_sp: 8.0,
        }],
        barlines: vec![
            PdfBarline {
                x_sp: 0.0,
                y_top_sp: 8.0,
                y_bottom_sp: 12.0,
                thickness_sp: BARLINE_THICKNESS_SP,
            },
            PdfBarline {
                x_sp: 45.0,
                y_top_sp: 8.0,
                y_bottom_sp: 12.0,
                thickness_sp: BARLINE_THICKNESS_SP,
            },
            PdfBarline {
                x_sp: 90.0,
                y_top_sp: 8.0,
                y_bottom_sp: 12.0,
                thickness_sp: BARLINE_THICKNESS_SP,
            },
        ],
        ledger_lines: vec![PdfLedgerLine {
            center_x_sp: 10.0,
            y_sp: 13.0,
        }],
        noteheads: vec![
            PdfNotehead {
                center: PointSp::new(10.0, 11.0),
                kind: NoteheadKind::Solid,
            },
            PdfNotehead {
                center: PointSp::new(14.0, 10.0),
                kind: NoteheadKind::Solid,
            },
            PdfNotehead {
                center: PointSp::new(18.0, 9.0),
                kind: NoteheadKind::Solid,
            },
            PdfNotehead {
                center: PointSp::new(22.0, 10.0),
                kind: NoteheadKind::Half,
            },
            PdfNotehead {
                center: PointSp::new(28.0, 10.0),
                kind: NoteheadKind::Whole,
            },
        ],
        stems: vec![
            PdfStem {
                x_sp: 10.55,
                y_start_sp: 11.0,
                y_end_sp: 7.5,
            },
            PdfStem {
                x_sp: 14.55,
                y_start_sp: 10.0,
                y_end_sp: 6.5,
            },
            PdfStem {
                x_sp: 18.55,
                y_start_sp: 9.0,
                y_end_sp: 5.5,
            },
        ],
        dots: vec![PdfDot {
            center: PointSp::new(23.2, 9.5),
        }],
        beams: vec![beam],
        curves: vec![tie],
        labels: vec![PdfTextLabel {
            pos: PointSp::new(0.5, 6.5),
            font_size_pt: 8.0,
            text: String::from("1"),
        }],
    };

    let page_2 = PdfPageContent {
        staves: vec![PdfStaff {
            x_start_sp: 0.0,
            x_end_sp: 90.0,
            y_top_sp: 8.0,
        }],
        noteheads: vec![PdfNotehead {
            center: PointSp::new(12.0, 10.0),
            kind: NoteheadKind::Whole,
        }],
        ..PdfPageContent::default()
    };

    Ok(PdfScoreDocument {
        config: PdfPageConfig::a4_default("Unbound DAW (Vector Test)"),
        pages: vec![page_1, page_2],
    })
}

#[test]
fn pdf_14_export_is_deterministic_with_exact_xref_and_rejects_corruption()
-> Result<(), ScorePdfWriterError> {
    let doc = build_sample_document()?;
    let bytes_a = encode_score_pdf_14(&doc)?;
    let bytes_b = encode_score_pdf_14(&doc)?;
    assert_eq!(bytes_a, bytes_b);

    let report = validate_pdf_14_bytes(&bytes_a)?;
    assert_eq!(report.page_count, 2);
    assert_eq!(report.object_count, 8);
    assert!(report.has_elliptical_bezier);
    assert!(report.xref_offset > 0);

    let empty_doc = PdfScoreDocument {
        config: doc.config.clone(),
        pages: Vec::new(),
    };
    assert_eq!(
        encode_score_pdf_14(&empty_doc),
        Err(ScorePdfWriterError::EmptyDocument)
    );

    let bad_page = render_page_stream(&doc.config, &doc.pages[0], 2, 2);
    assert_eq!(
        bad_page,
        Err(ScorePdfWriterError::InvalidPageIndex {
            page_index: 2,
            page_count: 2
        })
    );

    let mut corrupted = bytes_a.clone();
    if let Some(pos) = String::from_utf8_lossy(&corrupted).rfind("xref\n") {
        corrupted[pos] = b'X';
    }
    assert!(matches!(
        validate_pdf_14_bytes(&corrupted),
        Err(ScorePdfWriterError::PdfValidationFailed(_))
    ));
    Ok(())
}
