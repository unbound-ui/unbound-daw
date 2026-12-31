use std::collections::BTreeMap;

use super::{
    AccentLevel, ClickCueTimeline, ClickSection, ClickSubdivision, ClickTimelineError,
    CuePromptEvent, CuePromptKind,
};

fn make_section(
    id: &str,
    label_zh: &str,
    start_bar: u32,
    bar_count: u32,
    bpm: f64,
    time_sig_num: u8,
    time_sig_den: u8,
    subdivision: ClickSubdivision,
    accent_pattern: Vec<AccentLevel>,
    drop_click_bars: Vec<u32>,
) -> ClickSection {
    ClickSection {
        section_id: id.to_string(),
        label_zh: label_zh.to_string(),
        start_bar,
        bar_count,
        bpm,
        time_sig_num,
        time_sig_den,
        subdivision,
        accent_pattern,
        drop_click_bars,
        count_in_bars: 1,
    }
}

fn make_cue(
    cue_id: &str,
    bar: u32,
    beat: f64,
    pre_roll_beats: u8,
    kind: CuePromptKind,
    text_zh: &str,
) -> CuePromptEvent {
    CuePromptEvent {
        cue_id: cue_id.to_string(),
        bar,
        beat,
        pre_roll_beats,
        kind,
        text_zh: text_zh.to_string(),
        voice_clip_id: None,
        duck_backing_db: -6.0,
    }
}

fn build_mixed_meter_timeline() -> ClickCueTimeline {
    let mut sections = BTreeMap::new();
    sections.insert(
        1,
        make_section(
            "sec_intro",
            "前奏",
            1,
            4,
            120.0,
            4,
            4,
            ClickSubdivision::Quarter,
            vec![
                AccentLevel::Downbeat,
                AccentLevel::Normal,
                AccentLevel::Primary,
                AccentLevel::Normal,
            ],
            vec![4],
        ),
    );
    sections.insert(
        5,
        make_section(
            "sec_bridge",
            "桥段",
            5,
            4,
            138.0,
            7,
            8,
            ClickSubdivision::Eighth,
            vec![
                AccentLevel::Downbeat,
                AccentLevel::Ghost,
                AccentLevel::Primary,
                AccentLevel::Ghost,
                AccentLevel::Primary,
                AccentLevel::Ghost,
                AccentLevel::Ghost,
            ],
            vec![7],
        ),
    );
    sections.insert(
        9,
        make_section(
            "sec_outro",
            "尾奏",
            9,
            6,
            96.0,
            6,
            8,
            ClickSubdivision::Triplet,
            vec![
                AccentLevel::Downbeat,
                AccentLevel::Normal,
                AccentLevel::Normal,
                AccentLevel::Primary,
                AccentLevel::Normal,
                AccentLevel::Normal,
            ],
            vec![],
        ),
    );

    let mut cues = BTreeMap::new();
    cues.insert(
        "cue_1".to_string(),
        make_cue(
            "cue_1",
            1,
            1.0,
            4,
            CuePromptKind::CountInOneTwoThreeFour,
            "预备拍 一二三四",
        ),
    );
    cues.insert(
        "cue_2".to_string(),
        make_cue(
            "cue_2",
            4,
            3.0,
            2,
            CuePromptKind::TransitionWarning,
            "进入七八拍桥段",
        ),
    );
    cues.insert(
        "cue_3".to_string(),
        make_cue(
            "cue_3",
            9,
            1.0,
            1,
            CuePromptKind::SectionIntro,
            "六八拍尾奏",
        ),
    );
    cues.insert(
        "cue_4".to_string(),
        make_cue("cue_4", 14, 4.0, 0, CuePromptKind::EndingHold, "尾音延留"),
    );

    ClickCueTimeline {
        song_id: "song_live_01".to_string(),
        song_title_zh: "现场变拍曲目".to_string(),
        sections,
        cues,
    }
}

#[test]
fn validates_mixed_meter_and_total_bars() {
    let timeline = build_mixed_meter_timeline();
    assert_eq!(timeline.validate(), Ok(()));
    assert_eq!(timeline.total_bars(), 14);

    let s1 = timeline.section_at_bar(1);
    assert_eq!(s1.map(|s| (s.time_sig_num, s.time_sig_den)), Some((4, 4)));
    let s2 = timeline.section_at_bar(5);
    assert_eq!(s2.map(|s| (s.time_sig_num, s.time_sig_den)), Some((7, 8)));
    let s3 = timeline.section_at_bar(12);
    assert_eq!(s3.map(|s| (s.time_sig_num, s.time_sig_den)), Some((6, 8)));
    assert_eq!(timeline.section_at_bar(0), None);
    assert_eq!(timeline.section_at_bar(15), None);
}

#[test]
fn enforces_bpm_bounds() {
    let mut timeline = build_mixed_meter_timeline();
    if let Some(sec) = timeline.sections.get_mut(&1) {
        sec.bpm = 20.0;
    }
    assert_eq!(timeline.validate(), Ok(()));

    if let Some(sec) = timeline.sections.get_mut(&1) {
        sec.bpm = 300.0;
    }
    assert_eq!(timeline.validate(), Ok(()));

    if let Some(sec) = timeline.sections.get_mut(&1) {
        sec.bpm = 19.99;
    }
    assert_eq!(timeline.validate(), Err(ClickTimelineError::InvalidBpm));

    if let Some(sec) = timeline.sections.get_mut(&1) {
        sec.bpm = 300.01;
    }
    assert_eq!(timeline.validate(), Err(ClickTimelineError::InvalidBpm));

    if let Some(sec) = timeline.sections.get_mut(&1) {
        sec.bpm = f64::NAN;
    }
    assert_eq!(timeline.validate(), Err(ClickTimelineError::InvalidBpm));
}

#[test]
fn rejects_invalid_time_signature() {
    let mut timeline = build_mixed_meter_timeline();
    if let Some(sec) = timeline.sections.get_mut(&5) {
        sec.time_sig_den = 6;
    }
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::InvalidTimeSignature)
    );

    if let Some(sec) = timeline.sections.get_mut(&5) {
        sec.time_sig_den = 8;
        sec.time_sig_num = 0;
    }
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::InvalidTimeSignature)
    );
}

#[test]
fn drop_click_bars_take_effect_precisely() {
    let timeline = build_mixed_meter_timeline();
    assert!(!timeline.is_drop_click_at_bar(3));
    assert!(timeline.is_drop_click_at_bar(4));
    assert!(!timeline.is_drop_click_at_bar(5));
    assert!(!timeline.is_drop_click_at_bar(6));
    assert!(timeline.is_drop_click_at_bar(7));
    assert!(!timeline.is_drop_click_at_bar(8));
    assert!(!timeline.is_drop_click_at_bar(99));
}

#[test]
fn rejects_overlapping_sections() {
    let mut timeline = build_mixed_meter_timeline();
    timeline.sections.insert(
        4,
        make_section(
            "sec_overlap",
            "重叠段",
            4,
            2,
            120.0,
            4,
            4,
            ClickSubdivision::Quarter,
            vec![AccentLevel::Downbeat],
            vec![],
        ),
    );
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::OverlappingSection { bar: 4 })
    );
}

#[test]
fn rejects_empty_accent_pattern() {
    let mut timeline = build_mixed_meter_timeline();
    if let Some(sec) = timeline.sections.get_mut(&9) {
        sec.accent_pattern.clear();
    }
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::EmptyAccentPattern)
    );
}

#[test]
fn rejects_out_of_range_cue() {
    let mut timeline = build_mixed_meter_timeline();
    timeline.cues.insert(
        "cue_bad_bar".to_string(),
        make_cue(
            "cue_bad_bar",
            20,
            1.0,
            0,
            CuePromptKind::CustomVoice,
            "越界提示",
        ),
    );
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::CueOutOfRange {
            cue_id: "cue_bad_bar".to_string(),
        })
    );

    timeline.cues.remove("cue_bad_bar");
    timeline.cues.insert(
        "cue_bad_beat".to_string(),
        make_cue(
            "cue_bad_beat",
            1,
            5.0,
            0,
            CuePromptKind::CustomVoice,
            "拍号越界",
        ),
    );
    assert_eq!(
        timeline.validate(),
        Err(ClickTimelineError::CueOutOfRange {
            cue_id: "cue_bad_beat".to_string(),
        })
    );
}

#[test]
fn queries_cues_in_bar_range_sorted() {
    let timeline = build_mixed_meter_timeline();
    let mid = timeline.cues_in_bar_range(1, 9);
    let ids: Vec<&str> = mid.iter().map(|c| c.cue_id.as_str()).collect();
    assert_eq!(ids, vec!["cue_1", "cue_2", "cue_3"]);

    let empty = timeline.cues_in_bar_range(5, 8);
    assert!(empty.is_empty());

    let inverted = timeline.cues_in_bar_range(10, 2);
    assert!(inverted.is_empty());

    let single = timeline.cues_in_bar_range(14, 14);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].cue_id, "cue_4");
}

#[test]
fn empty_timeline_reports_zero_bars_and_validates() {
    let timeline = ClickCueTimeline::default();
    assert_eq!(timeline.total_bars(), 0);
    assert_eq!(timeline.validate(), Ok(()));
    assert_eq!(timeline.section_at_bar(1), None);
    assert!(timeline.cues_in_bar_range(0, 10).is_empty());
}
