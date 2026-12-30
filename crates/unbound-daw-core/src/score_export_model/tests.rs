use super::{
    MAX_STAFF_SPACE_MM, MAX_TEMPO_BPM, MIN_STAFF_SPACE_MM, MIN_TEMPO_BPM, SCORE_EXPORT_MODEL_KEY,
    SCORE_EXPORT_MODEL_VERSION, ScoreClefKind, ScoreExportFormat, ScoreExportModelError,
    ScoreExportOptions, ScoreOrientation, ScorePaperSize, ScorePartSpec,
};

fn sample_part(part_id: &str, name: &str, clef: ScoreClefKind, channel: u8) -> ScorePartSpec {
    ScorePartSpec {
        part_id: String::from(part_id),
        display_name: String::from(name),
        short_name: String::from(name),
        clef,
        transpose_semitones: 0,
        midi_channel: channel,
        include_in_full_score: true,
        include_in_part_batch: true,
    }
}

fn valid_sample_options() -> ScoreExportOptions {
    let mut options = ScoreExportOptions::default_a4_portrait();
    options.parts.push(sample_part(
        "violin_1",
        "第一小提琴",
        ScoreClefKind::Treble,
        0,
    ));
    options
        .parts
        .push(sample_part("cello", "大提琴", ScoreClefKind::Bass, 1));
    options
}

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn default_constants_and_a4_portrait_fields() {
    assert_eq!(SCORE_EXPORT_MODEL_KEY, "score_export_model_v1");
    assert_eq!(SCORE_EXPORT_MODEL_VERSION, 1);

    let options = ScoreExportOptions::default_a4_portrait();
    assert_eq!(options.version, SCORE_EXPORT_MODEL_VERSION);
    assert_eq!(options.paper_size, ScorePaperSize::A4);
    assert_eq!(options.orientation, ScoreOrientation::Portrait);
    assert_eq!(options.format, ScoreExportFormat::Pdf14Vector);
    assert!(approx_eq(options.staff_space_mm, 1.75));
    assert!(options.show_measure_numbers);
    assert!(!options.hide_empty_staves);
    assert!(options.embed_part_names_every_system);
    assert_eq!(options.dpi_hint, 300);
    assert_eq!(options.metadata.title, "未命名总谱");
    assert_eq!(options.metadata.tempo_label, "中板");
    assert_eq!(options.metadata.quarter_bpm, 120);
    assert!(options.parts.is_empty());
    assert!(options.extra_options.is_empty());
}

#[test]
fn five_paper_sizes_portrait_dimensions() {
    let cases = [
        (ScorePaperSize::A4, (210.0_f32, 297.0_f32)),
        (ScorePaperSize::A3, (297.0_f32, 420.0_f32)),
        (ScorePaperSize::UsLetter, (215.9_f32, 279.4_f32)),
        (ScorePaperSize::Tabloid, (279.4_f32, 431.8_f32)),
        (ScorePaperSize::B4, (250.0_f32, 353.0_f32)),
    ];

    for (paper, (expected_w, expected_h)) in cases {
        let mut options = ScoreExportOptions::default_a4_portrait();
        options.paper_size = paper;
        options.orientation = ScoreOrientation::Portrait;
        let (actual_w, actual_h) = options.page_dimensions_mm();
        assert!(approx_eq(actual_w, expected_w));
        assert!(approx_eq(actual_h, expected_h));
    }
}

#[test]
fn five_paper_sizes_landscape_dimensions() {
    let cases = [
        (ScorePaperSize::A4, (297.0_f32, 210.0_f32)),
        (ScorePaperSize::A3, (420.0_f32, 297.0_f32)),
        (ScorePaperSize::UsLetter, (279.4_f32, 215.9_f32)),
        (ScorePaperSize::Tabloid, (431.8_f32, 279.4_f32)),
        (ScorePaperSize::B4, (353.0_f32, 250.0_f32)),
    ];

    for (paper, (expected_w, expected_h)) in cases {
        let mut options = ScoreExportOptions::default_a4_portrait();
        options.paper_size = paper;
        options.orientation = ScoreOrientation::Landscape;
        let (actual_w, actual_h) = options.page_dimensions_mm();
        assert!(approx_eq(actual_w, expected_w));
        assert!(approx_eq(actual_h, expected_h));
    }
}

#[test]
fn valid_options_pass_validation_and_compute_printable_area() {
    let options = valid_sample_options();
    assert_eq!(options.validate(), Ok(()));
    let (printable_w, printable_h) = options.printable_area_mm();
    assert!(approx_eq(printable_w, 174.0));
    assert!(approx_eq(printable_h, 265.0));
}

#[test]
fn json_round_trip_preserves_all_fields() -> Result<(), ScoreExportModelError> {
    let mut options = valid_sample_options();
    options.paper_size = ScorePaperSize::B4;
    options.orientation = ScoreOrientation::Landscape;
    options.format = ScoreExportFormat::MusicXml40;
    options.metadata.subtitle = String::from("第一乐章");
    options.metadata.composer = String::from("测试作曲");
    options.metadata.arranger = String::from("测试编配");
    options.metadata.copyright = String::from("版权所有");
    options
        .extra_options
        .insert(String::from("lyric_font"), String::from("serif"));
    options
        .parts
        .push(sample_part("viola", "中提琴", ScoreClefKind::Alto, 2));
    options
        .parts
        .push(sample_part("bassoon", "巴松", ScoreClefKind::Tenor, 3));
    options
        .parts
        .push(sample_part("drums", "打击乐", ScoreClefKind::Percussion, 9));

    let encoded = options.to_extra_fields_json()?;
    let decoded = ScoreExportOptions::from_extra_fields_json(&encoded)?;
    assert_eq!(decoded, options);
    Ok(())
}

#[test]
fn invalid_json_returns_chinese_serialization_error() {
    let result = ScoreExportOptions::from_extra_fields_json("{not valid json");
    let matched = match result {
        Err(ScoreExportModelError::SerializationFailed(message)) => {
            let display = ScoreExportModelError::SerializationFailed(message.clone()).to_string();
            !message.is_empty() && display.contains("导出配置序列化失败")
        }
        _ => false,
    };
    assert!(matched);
}

#[test]
fn negative_margins_fail_validation() {
    let mut options = valid_sample_options();
    options.margins.top_mm = -0.1;
    assert_eq!(
        options.validate(),
        Err(ScoreExportModelError::InvalidMargins)
    );

    let mut options_gutter = valid_sample_options();
    options_gutter.margins.binding_gutter_mm = -2.0;
    assert_eq!(
        options_gutter.validate(),
        Err(ScoreExportModelError::InvalidMargins)
    );
}

#[test]
fn overflowing_and_non_finite_margins_fail_validation() {
    let mut wide = valid_sample_options();
    wide.margins.left_mm = 120.0;
    wide.margins.right_mm = 86.0;
    wide.margins.binding_gutter_mm = 4.0;
    assert_eq!(wide.validate(), Err(ScoreExportModelError::InvalidMargins));

    let mut tall = valid_sample_options();
    tall.margins.top_mm = 150.0;
    tall.margins.bottom_mm = 147.0;
    assert_eq!(tall.validate(), Err(ScoreExportModelError::InvalidMargins));

    let mut nan_margin = valid_sample_options();
    nan_margin.margins.right_mm = f32::NAN;
    assert_eq!(
        nan_margin.validate(),
        Err(ScoreExportModelError::InvalidMargins)
    );
}

#[test]
fn invalid_staff_space_fails_validation() {
    let mut too_small = valid_sample_options();
    too_small.staff_space_mm = MIN_STAFF_SPACE_MM - 0.01;
    assert_eq!(
        too_small.validate(),
        Err(ScoreExportModelError::InvalidStaffSpace)
    );

    let mut too_large = valid_sample_options();
    too_large.staff_space_mm = MAX_STAFF_SPACE_MM + 0.01;
    assert_eq!(
        too_large.validate(),
        Err(ScoreExportModelError::InvalidStaffSpace)
    );

    let mut infinite = valid_sample_options();
    infinite.staff_space_mm = f32::INFINITY;
    assert_eq!(
        infinite.validate(),
        Err(ScoreExportModelError::InvalidStaffSpace)
    );
}

#[test]
fn staff_space_inclusive_bounds_pass_validation() {
    let mut min_ok = valid_sample_options();
    min_ok.staff_space_mm = MIN_STAFF_SPACE_MM;
    assert_eq!(min_ok.validate(), Ok(()));

    let mut max_ok = valid_sample_options();
    max_ok.staff_space_mm = MAX_STAFF_SPACE_MM;
    assert_eq!(max_ok.validate(), Ok(()));
}

#[test]
fn invalid_tempo_bpm_fails_and_bounds_pass() {
    let mut too_slow = valid_sample_options();
    too_slow.metadata.quarter_bpm = MIN_TEMPO_BPM - 1;
    assert_eq!(
        too_slow.validate(),
        Err(ScoreExportModelError::InvalidTempoBpm)
    );

    let mut too_fast = valid_sample_options();
    too_fast.metadata.quarter_bpm = MAX_TEMPO_BPM + 1;
    assert_eq!(
        too_fast.validate(),
        Err(ScoreExportModelError::InvalidTempoBpm)
    );

    let mut min_ok = valid_sample_options();
    min_ok.metadata.quarter_bpm = MIN_TEMPO_BPM;
    assert_eq!(min_ok.validate(), Ok(()));

    let mut max_ok = valid_sample_options();
    max_ok.metadata.quarter_bpm = MAX_TEMPO_BPM;
    assert_eq!(max_ok.validate(), Ok(()));
}

#[test]
fn empty_parts_list_fails_validation() {
    let options = ScoreExportOptions::default_a4_portrait();
    assert_eq!(
        options.validate(),
        Err(ScoreExportModelError::EmptyPartList)
    );
}

#[test]
fn duplicate_part_id_fails_validation() {
    let mut options = valid_sample_options();
    options.parts.push(sample_part(
        "violin_1",
        "第一小提琴副本",
        ScoreClefKind::Treble,
        4,
    ));
    assert_eq!(
        options.validate(),
        Err(ScoreExportModelError::DuplicatePartId(String::from(
            "violin_1"
        )))
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    assert_eq!(
        ScoreExportModelError::InvalidMargins.to_string(),
        "页面边距无效，必须大于或等于零且不超出纸张尺寸"
    );
    assert_eq!(
        ScoreExportModelError::InvalidStaffSpace.to_string(),
        "五线谱线距无效，允许范围为 0.8 毫米至 3.5 毫米"
    );
    assert_eq!(
        ScoreExportModelError::EmptyPartList.to_string(),
        "声部列表为空，无法生成导出配置"
    );
    assert_eq!(
        ScoreExportModelError::DuplicatePartId(String::from("p1")).to_string(),
        "存在重复的声部标识：p1"
    );
    assert_eq!(
        ScoreExportModelError::InvalidTempoBpm.to_string(),
        "曲速参数超出范围，允许范围为 20 至 320 BPM"
    );
}
