#[path = "../src/score_export_model/mod.rs"]
mod score_export_model;

use score_export_model::{
    MAX_STAFF_SPACE_MM, MAX_TEMPO_BPM, MIN_STAFF_SPACE_MM, MIN_TEMPO_BPM, SCORE_EXPORT_MODEL_KEY,
    SCORE_EXPORT_MODEL_VERSION, ScoreClefKind, ScoreExportFormat, ScoreExportModelError,
    ScoreExportOptions, ScoreOrientation, ScorePageMarginsMm, ScorePaperSize, ScorePartSpec,
};

fn build_part(part_id: &str, name: &str, clef: ScoreClefKind, midi_channel: u8) -> ScorePartSpec {
    ScorePartSpec {
        part_id: String::from(part_id),
        display_name: String::from(name),
        short_name: String::from(name),
        clef,
        transpose_semitones: 0,
        midi_channel,
        include_in_full_score: true,
        include_in_part_batch: true,
    }
}

fn build_valid_options() -> ScoreExportOptions {
    let mut options = ScoreExportOptions::default_a4_portrait();
    options
        .parts
        .push(build_part("flute_1", "长笛一", ScoreClefKind::Treble, 0));
    options
        .parts
        .push(build_part("cello_1", "大提琴", ScoreClefKind::Bass, 1));
    options
}

fn within_tolerance(actual: f32, target: f32) -> bool {
    actual.is_finite() && target.is_finite() && (actual - target).abs() < 0.01
}

#[test]
fn integration_defaults_and_constants() {
    assert_eq!(SCORE_EXPORT_MODEL_KEY, "score_export_model_v1");
    assert_eq!(SCORE_EXPORT_MODEL_VERSION, 1);

    let options = ScoreExportOptions::default_a4_portrait();
    assert_eq!(options.version, SCORE_EXPORT_MODEL_VERSION);
    assert_eq!(options.paper_size, ScorePaperSize::A4);
    assert_eq!(options.orientation, ScoreOrientation::Portrait);
    assert_eq!(options.format, ScoreExportFormat::Pdf14Vector);
    assert!(within_tolerance(options.staff_space_mm, 1.75));
    assert_eq!(options.dpi_hint, 300);
    assert!(options.show_measure_numbers);
    assert!(!options.hide_empty_staves);
    assert!(options.embed_part_names_every_system);
    assert_eq!(options.metadata.title, "未命名总谱");
    assert_eq!(options.metadata.tempo_label, "中板");
    assert_eq!(options.metadata.quarter_bpm, 120);
    assert!(options.parts.is_empty());
    assert!(options.extra_options.is_empty());
}

#[test]
fn integration_all_five_paper_sizes_portrait_and_landscape() {
    let cases = [
        (ScorePaperSize::A4, (210.0_f32, 297.0_f32)),
        (ScorePaperSize::A3, (297.0_f32, 420.0_f32)),
        (ScorePaperSize::UsLetter, (215.9_f32, 279.4_f32)),
        (ScorePaperSize::Tabloid, (279.4_f32, 431.8_f32)),
        (ScorePaperSize::B4, (250.0_f32, 353.0_f32)),
    ];

    for (paper, (portrait_w, portrait_h)) in cases {
        let mut portrait = build_valid_options();
        portrait.paper_size = paper;
        portrait.orientation = ScoreOrientation::Portrait;
        let (pw, ph) = portrait.page_dimensions_mm();
        assert!(within_tolerance(pw, portrait_w));
        assert!(within_tolerance(ph, portrait_h));
        assert_eq!(portrait.validate(), Ok(()));

        let (printable_pw, printable_ph) = portrait.printable_area_mm();
        assert!(within_tolerance(
            printable_pw,
            portrait_w - portrait.margins.horizontal_total_mm()
        ));
        assert!(within_tolerance(
            printable_ph,
            portrait_h - portrait.margins.vertical_total_mm()
        ));

        let mut landscape = build_valid_options();
        landscape.paper_size = paper;
        landscape.orientation = ScoreOrientation::Landscape;
        let (lw, lh) = landscape.page_dimensions_mm();
        assert!(within_tolerance(lw, portrait_h));
        assert!(within_tolerance(lh, portrait_w));
        assert_eq!(landscape.validate(), Ok(()));

        let (printable_lw, printable_lh) = landscape.printable_area_mm();
        assert!(within_tolerance(
            printable_lw,
            portrait_h - landscape.margins.horizontal_total_mm()
        ));
        assert!(within_tolerance(
            printable_lh,
            portrait_w - landscape.margins.vertical_total_mm()
        ));
    }
}

#[test]
fn integration_json_round_trip_all_formats_and_clefs() -> Result<(), ScoreExportModelError> {
    let formats = [
        ScoreExportFormat::MusicXml40,
        ScoreExportFormat::Pdf14Vector,
        ScoreExportFormat::SvgMultiPage,
    ];

    for format in formats {
        let mut options = build_valid_options();
        options.paper_size = ScorePaperSize::Tabloid;
        options.orientation = ScoreOrientation::Landscape;
        options.format = format;
        options.staff_space_mm = 2.25;
        options.show_measure_numbers = false;
        options.hide_empty_staves = true;
        options.embed_part_names_every_system = false;
        options.dpi_hint = 600;
        options.metadata.title = String::from("交响诗测试谱");
        options.metadata.subtitle = String::from("第二乐章");
        options.metadata.composer = String::from("作曲家");
        options.metadata.arranger = String::from("编曲者");
        options.metadata.copyright = String::from("版权保留");
        options.metadata.tempo_label = String::from("急板");
        options.metadata.quarter_bpm = 168;
        options
            .parts
            .push(build_part("viola_1", "中提琴", ScoreClefKind::Alto, 2));
        options
            .parts
            .push(build_part("trombone_1", "长号", ScoreClefKind::Tenor, 3));
        options.parts.push(build_part(
            "timpani_1",
            "定音鼓",
            ScoreClefKind::Percussion,
            9,
        ));
        options
            .extra_options
            .insert(String::from("font_family"), String::from("Bravura"));
        options
            .extra_options
            .insert(String::from("page_number_style"), String::from("arabic"));

        let encoded = options.to_extra_fields_json()?;
        let decoded = ScoreExportOptions::from_extra_fields_json(&encoded)?;
        assert_eq!(decoded, options);
        assert_eq!(decoded.validate(), Ok(()));
    }

    Ok(())
}

#[test]
fn integration_invalid_json_returns_chinese_error() {
    let invalid_inputs = ["", "{", "[]", "{\"version\": \"bad\"}"];
    for raw in invalid_inputs {
        let result = ScoreExportOptions::from_extra_fields_json(raw);
        let is_valid_error = match result {
            Err(err @ ScoreExportModelError::SerializationFailed(_)) => {
                let message = err.to_string();
                message.starts_with("导出配置序列化失败：") && message.len() > "导出配置序列化失败：".len()
            }
            _ => false,
        };
        assert!(is_valid_error);
    }
}

#[test]
fn integration_invalid_margins_cases() {
    let bad_margins = [
        ScorePageMarginsMm {
            top_mm: -0.01,
            bottom_mm: 10.0,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: -1.0,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: 10.0,
            left_mm: -5.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: 10.0,
            left_mm: 10.0,
            right_mm: -0.5,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: 10.0,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: -3.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: 10.0,
            left_mm: 100.0,
            right_mm: 100.0,
            binding_gutter_mm: 10.0,
        },
        ScorePageMarginsMm {
            top_mm: 148.5,
            bottom_mm: 148.5,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: f32::NAN,
            bottom_mm: 10.0,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: f32::INFINITY,
            left_mm: 10.0,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
        ScorePageMarginsMm {
            top_mm: 10.0,
            bottom_mm: 10.0,
            left_mm: f32::NEG_INFINITY,
            right_mm: 10.0,
            binding_gutter_mm: 0.0,
        },
    ];

    for margins in bad_margins {
        let mut options = build_valid_options();
        options.paper_size = ScorePaperSize::A4;
        options.orientation = ScoreOrientation::Portrait;
        options.margins = margins;
        assert_eq!(
            options.validate(),
            Err(ScoreExportModelError::InvalidMargins)
        );
    }

    let mut zero_margins = build_valid_options();
    zero_margins.margins = ScorePageMarginsMm {
        top_mm: 0.0,
        bottom_mm: 0.0,
        left_mm: 0.0,
        right_mm: 0.0,
        binding_gutter_mm: 0.0,
    };
    assert_eq!(zero_margins.validate(), Ok(()));
}

#[test]
fn integration_invalid_staff_space_and_bounds() {
    let invalid_values = [
        0.0_f32,
        -1.5_f32,
        MIN_STAFF_SPACE_MM - 0.001,
        MAX_STAFF_SPACE_MM + 0.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];

    for value in invalid_values {
        let mut options = build_valid_options();
        options.staff_space_mm = value;
        assert_eq!(
            options.validate(),
            Err(ScoreExportModelError::InvalidStaffSpace)
        );
    }

    for valid_value in [MIN_STAFF_SPACE_MM, 1.75_f32, MAX_STAFF_SPACE_MM] {
        let mut options = build_valid_options();
        options.staff_space_mm = valid_value;
        assert_eq!(options.validate(), Ok(()));
    }
}

#[test]
fn integration_invalid_tempo_bpm_and_bounds() {
    let invalid_bpms = [0_u16, 1, MIN_TEMPO_BPM - 1, MAX_TEMPO_BPM + 1, u16::MAX];
    for bpm in invalid_bpms {
        let mut options = build_valid_options();
        options.metadata.quarter_bpm = bpm;
        assert_eq!(
            options.validate(),
            Err(ScoreExportModelError::InvalidTempoBpm)
        );
    }

    for valid_bpm in [MIN_TEMPO_BPM, 120_u16, MAX_TEMPO_BPM] {
        let mut options = build_valid_options();
        options.metadata.quarter_bpm = valid_bpm;
        assert_eq!(options.validate(), Ok(()));
    }
}

#[test]
fn integration_empty_and_duplicate_part_ids() {
    let empty_options = ScoreExportOptions::default_a4_portrait();
    assert_eq!(
        empty_options.validate(),
        Err(ScoreExportModelError::EmptyPartList)
    );

    let mut duplicate_options = build_valid_options();
    duplicate_options
        .parts
        .push(build_part("oboe_1", "双簧管", ScoreClefKind::Treble, 2));
    duplicate_options.parts.push(build_part(
        "flute_1",
        "长笛一重复",
        ScoreClefKind::Treble,
        3,
    ));
    assert_eq!(
        duplicate_options.validate(),
        Err(ScoreExportModelError::DuplicatePartId(String::from(
            "flute_1"
        )))
    );
}

#[test]
fn integration_simplified_chinese_error_messages() {
    let cases = [
        (
            ScoreExportModelError::InvalidMargins,
            "页面边距无效，必须大于或等于零且不超出纸张尺寸",
        ),
        (
            ScoreExportModelError::InvalidStaffSpace,
            "五线谱线距无效，允许范围为 0.8 毫米至 3.5 毫米",
        ),
        (
            ScoreExportModelError::EmptyPartList,
            "声部列表为空，无法生成导出配置",
        ),
        (
            ScoreExportModelError::DuplicatePartId(String::from("horn_1")),
            "存在重复的声部标识：horn_1",
        ),
        (
            ScoreExportModelError::InvalidTempoBpm,
            "曲速参数超出范围，允许范围为 20 至 320 BPM",
        ),
        (
            ScoreExportModelError::SerializationFailed(String::from("格式错误")),
            "导出配置序列化失败：格式错误",
        ),
    ];

    for (err, target_message) in cases {
        assert_eq!(err.to_string(), target_message);
    }
}
