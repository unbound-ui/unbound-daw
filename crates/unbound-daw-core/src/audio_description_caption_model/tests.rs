use super::{
    AD_CAPTION_EXTRA_FIELD_KEY, AD_CAPTION_SCHEMA_VERSION, AdCaptionModelError,
    AudioDescriptionCaptionProject, CaptionCompliancePolicy, CaptionCueEntry, CaptionExportFormat,
    CaptionTrackKind, CueComplianceIssueKind, CueSemanticTag, DEFAULT_MAX_CPS,
    DEFAULT_MAX_CUE_DURATION_MS, DEFAULT_MIN_CUE_DURATION_MS, DEFAULT_MIN_GAP_MS, MAX_CAPTION_CUES,
    MAX_SPEAKER_ROLES, compute_cue_cps, format_srt_timestamp, format_webvtt_timestamp,
};

fn sample_cue(
    cue_id: u64,
    track_kind: CaptionTrackKind,
    semantic_tag: CueSemanticTag,
    speaker_id: &str,
    start_ms: u64,
    end_ms: u64,
    text: &str,
) -> CaptionCueEntry {
    CaptionCueEntry {
        cue_id,
        track_kind,
        semantic_tag,
        speaker_id: speaker_id.to_string(),
        start_ms,
        end_ms,
        text: text.to_string(),
        ad_ducking_db: -6.0,
        locked: false,
    }
}

#[test]
fn canonical_json_roundtrip_and_fnv1a_digest_are_deterministic() -> Result<(), AdCaptionModelError>
{
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.register_speaker("narrator", "旁白")?;
    project.register_speaker("lead", "主角")?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "narrator",
        0,
        2000,
        "灯光缓缓亮起，舞台中央出现一架钢琴。",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::SoundEffect,
        "lead",
        2200,
        4200,
        "[琴声渐强]",
    ))?;
    project.muted_tags.insert(CueSemanticTag::SilenceCue);

    let json_a = project.to_canonical_json()?;
    let digest_a = project.fnv1a_64_digest()?;
    let restored = AudioDescriptionCaptionProject::from_canonical_json(&json_a)?;
    let json_b = restored.to_canonical_json()?;
    let digest_b = restored.fnv1a_64_digest()?;

    assert_eq!(project, restored);
    assert_eq!(json_a, json_b);
    assert_eq!(digest_a, digest_b);
    assert_eq!(AD_CAPTION_SCHEMA_VERSION, 1);
    assert_eq!(
        AD_CAPTION_EXTRA_FIELD_KEY,
        "audio_description_caption_model_v1"
    );
    Ok(())
}

#[test]
fn compute_cue_cps_mixed_cjk_and_ascii_accuracy() {
    let cps_zh = compute_cue_cps("你好世界", 1000);
    assert!((cps_zh - 4.0).abs() <= 1e-4);

    let cps_mixed = compute_cue_cps("你好AB 12", 2000);
    assert!((cps_mixed - 3.5).abs() <= 1e-4);

    let cps_english = compute_cue_cps("  Hello world  ", 2500);
    assert!((cps_english - 4.4).abs() <= 1e-4);

    assert_eq!(compute_cue_cps("任意文本", 0), 0.0);
}

#[test]
fn compliance_detects_exceeds_max_cps() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 24.0)?;
    project.register_speaker("s1", "旁白")?;
    let long_text = "这是一段非常非常长的测试字幕内容用于触发阅读速度超限告警检查";
    project.upsert_cue(sample_cue(
        10,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "s1",
        0,
        1000,
        long_text,
    ))?;

    let report = project.evaluate_compliance()?;
    assert_eq!(report.total_cues, 1);
    assert_eq!(report.compliant_cues, 0);
    assert!(report.peak_cps > DEFAULT_MAX_CPS);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.cue_id == 10 && issue.kind == CueComplianceIssueKind::ExceedsMaxCps)
    );
    Ok(())
}

#[test]
fn compliance_detects_duration_too_short_and_too_long() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 24.0)?;
    project.register_speaker("s1", "旁白")?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "s1",
        0,
        500,
        "短句",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "s1",
        1000,
        9000,
        "持续时间超过上限的描述句。",
    ))?;

    let report = project.evaluate_compliance()?;
    assert_eq!(report.total_cues, 2);
    assert_eq!(report.compliant_cues, 0);
    assert!(report.issues.iter().any(|issue| {
        issue.cue_id == 1
            && issue.kind == CueComplianceIssueKind::DurationTooShort
            && (issue.limit_value - DEFAULT_MIN_CUE_DURATION_MS as f32).abs() <= 1e-4
    }));
    assert!(report.issues.iter().any(|issue| {
        issue.cue_id == 2
            && issue.kind == CueComplianceIssueKind::DurationTooLong
            && (issue.limit_value - DEFAULT_MAX_CUE_DURATION_MS as f32).abs() <= 1e-4
    }));
    Ok(())
}

#[test]
fn compliance_detects_insufficient_gap_and_overlap() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.register_speaker("s1", "说话人甲")?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "s1",
        0,
        1000,
        "第一句台词。",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "s1",
        1050,
        2050,
        "第二句台词。",
    ))?;
    project.upsert_cue(sample_cue(
        3,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "s1",
        1950,
        3000,
        "第三句重叠台词。",
    ))?;

    let report = project.evaluate_compliance()?;
    assert!(report.issues.iter().any(|issue| {
        issue.cue_id == 1
            && issue.kind == CueComplianceIssueKind::InsufficientGap
            && (issue.measured_value - 50.0).abs() <= 1e-4
            && (issue.limit_value - DEFAULT_MIN_GAP_MS as f32).abs() <= 1e-4
    }));
    assert!(report.issues.iter().any(|issue| {
        issue.cue_id == 2
            && issue.kind == CueComplianceIssueKind::OverlapWithNextCue
            && (issue.measured_value - 100.0).abs() <= 1e-4
    }));
    Ok(())
}

#[test]
fn compliance_detects_empty_text_and_missing_sdh_speaker() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 30.0)?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "",
        0,
        1200,
        "   ",
    ))?;

    let report = project.evaluate_compliance()?;
    assert_eq!(report.compliant_cues, 0);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.cue_id == 1 && issue.kind == CueComplianceIssueKind::EmptyCueText)
    );
    assert!(report.issues.iter().any(|issue| {
        issue.cue_id == 1 && issue.kind == CueComplianceIssueKind::MissingSpeakerLabel
    }));
    Ok(())
}

#[test]
fn compliance_allows_same_track_overlap_when_policy_enabled() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.policy.allow_same_track_overlap = true;
    project.register_speaker("s1", "甲")?;
    project.register_speaker("s2", "乙")?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "s1",
        0,
        1500,
        "你好。",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "s2",
        1000,
        2500,
        "我也好。",
    ))?;

    let report = project.evaluate_compliance()?;
    assert_eq!(report.total_cues, 2);
    assert_eq!(report.compliant_cues, 2);
    assert!(report.issues.is_empty());
    Ok(())
}

#[test]
fn export_webvtt_header_and_timestamp_format() -> Result<(), AdCaptionModelError> {
    assert_eq!(format_webvtt_timestamp(3_723_456), "01:02:03.456");
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.register_speaker("ad", "口述")?;
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "ad",
        1_250,
        3_500,
        "门缓缓推开。",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::SoundEffect,
        "sfx",
        2_000,
        3_000,
        "[门轴吱呀声]",
    ))?;

    let vtt = project.export_text(
        CaptionTrackKind::AudioDescription,
        CaptionExportFormat::WebVtt,
    )?;
    assert!(vtt.starts_with("WEBVTT\n\n"));
    assert!(vtt.contains("00:00:01.250 --> 00:00:03.500\n口述: 门缓缓推开。\n\n"));
    assert!(!vtt.contains("门轴吱呀声"));
    Ok(())
}

#[test]
fn export_srt_sequence_and_comma_timestamp_format() -> Result<(), AdCaptionModelError> {
    assert_eq!(format_srt_timestamp(3_723_456), "01:02:03,456");
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.register_speaker("sp", "主角")?;
    project.upsert_cue(sample_cue(
        20,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "sp",
        4_000,
        5_500,
        "第二句。",
    ))?;
    project.upsert_cue(sample_cue(
        10,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "sp",
        500,
        2_000,
        "第一句。",
    ))?;

    let srt = project.export_text(CaptionTrackKind::SdhCaption, CaptionExportFormat::SubRipSrt)?;
    let expected = "1\n00:00:00,500 --> 00:00:02,000\n主角: 第一句。\n\n2\n00:00:04,000 --> 00:00:05,500\n主角: 第二句。\n\n";
    assert_eq!(srt, expected);
    Ok(())
}

#[test]
fn export_skips_muted_semantic_tags() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.muted_tags.insert(CueSemanticTag::MusicMood);
    project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::MusicMood,
        "music",
        0,
        2000,
        "[低沉的大提琴]",
    ))?;
    project.upsert_cue(sample_cue(
        2,
        CaptionTrackKind::SdhCaption,
        CueSemanticTag::Dialogue,
        "lead",
        2500,
        4000,
        "我们出发。",
    ))?;

    let vtt = project.export_text(CaptionTrackKind::SdhCaption, CaptionExportFormat::WebVtt)?;
    assert!(!vtt.contains("低沉的大提琴"));
    assert!(vtt.contains("lead: 我们出发。"));
    Ok(())
}

#[test]
fn reject_too_many_cues_beyond_max() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    for id in 0..MAX_CAPTION_CUES {
        let start = (id as u64) * 1000;
        project.upsert_cue(sample_cue(
            id as u64,
            CaptionTrackKind::DialogueTranscript,
            CueSemanticTag::Dialogue,
            "s1",
            start,
            start + 900,
            "ok",
        ))?;
    }
    let overflow = project.upsert_cue(sample_cue(
        MAX_CAPTION_CUES as u64,
        CaptionTrackKind::DialogueTranscript,
        CueSemanticTag::Dialogue,
        "s1",
        5_000_000,
        5_001_000,
        "overflow",
    ));
    assert_eq!(
        overflow,
        Err(AdCaptionModelError::TooManyCues {
            count: MAX_CAPTION_CUES + 1,
            max: MAX_CAPTION_CUES,
        })
    );
    Ok(())
}

#[test]
fn reject_invalid_time_span_and_ducking_db() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    let bad_span = project.upsert_cue(sample_cue(
        1,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "ad",
        2000,
        2000,
        "等长无效区间",
    ));
    assert_eq!(
        bad_span,
        Err(AdCaptionModelError::InvalidTimeSpan {
            start_ms: 2000,
            end_ms: 2000,
        })
    );

    let mut low_duck = sample_cue(
        2,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "ad",
        0,
        1000,
        "闪避过低",
    );
    low_duck.ad_ducking_db = -30.5;
    assert_eq!(
        project.upsert_cue(low_duck),
        Err(AdCaptionModelError::InvalidDuckingDb)
    );

    let mut high_duck = sample_cue(
        3,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "ad",
        0,
        1000,
        "闪避为正",
    );
    high_duck.ad_ducking_db = 0.5;
    assert_eq!(
        project.upsert_cue(high_duck),
        Err(AdCaptionModelError::InvalidDuckingDb)
    );
    Ok(())
}

#[test]
fn reject_too_many_speakers_and_allow_update() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    for idx in 0..MAX_SPEAKER_ROLES {
        project.register_speaker(format!("s{idx}"), format!("角色{idx}"))?;
    }
    project.register_speaker("s0", "更新后的角色0")?;
    assert_eq!(
        project.register_speaker("overflow", "超限角色"),
        Err(AdCaptionModelError::TooManySpeakers {
            count: MAX_SPEAKER_ROLES + 1,
            max: MAX_SPEAKER_ROLES,
        })
    );
    Ok(())
}

#[test]
fn reject_empty_language_and_invalid_frame_rate() {
    assert_eq!(
        AudioDescriptionCaptionProject::new("   ", 25.0),
        Err(AdCaptionModelError::EmptyLanguageTag)
    );
    assert_eq!(
        AudioDescriptionCaptionProject::new("zh-CN", 0.0),
        Err(AdCaptionModelError::InvalidFrameRate)
    );
    assert_eq!(
        AudioDescriptionCaptionProject::new("zh-CN", f32::NAN),
        Err(AdCaptionModelError::InvalidFrameRate)
    );
    assert_eq!(
        AudioDescriptionCaptionProject::new("zh-CN", 300.0),
        Err(AdCaptionModelError::InvalidFrameRate)
    );
}

#[test]
fn reject_invalid_policy_bounds_and_unsupported_schema() -> Result<(), AdCaptionModelError> {
    let mut policy = CaptionCompliancePolicy::broadcast_default();
    policy.min_duration_ms = 5000;
    policy.max_duration_ms = 1000;
    assert_eq!(
        policy.validate(),
        Err(AdCaptionModelError::InvalidPolicyBounds)
    );

    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    project.schema_version = 99;
    let raw = serde_json::to_string(&project)
        .map_err(|err| AdCaptionModelError::CodecFailure(err.to_string()))?;
    assert_eq!(
        AudioDescriptionCaptionProject::from_canonical_json(&raw),
        Err(AdCaptionModelError::UnsupportedSchemaVersion {
            expected: AD_CAPTION_SCHEMA_VERSION,
            actual: 99,
        })
    );
    Ok(())
}

#[test]
fn remove_cue_returns_entry_or_not_found() -> Result<(), AdCaptionModelError> {
    let mut project = AudioDescriptionCaptionProject::new("zh-CN", 25.0)?;
    let cue = sample_cue(
        42,
        CaptionTrackKind::AudioDescription,
        CueSemanticTag::AudioDescriptionNarration,
        "ad",
        100,
        1500,
        "测试删除",
    );
    project.upsert_cue(cue.clone())?;
    assert_eq!(project.remove_cue(42)?, cue);
    assert_eq!(
        project.remove_cue(42),
        Err(AdCaptionModelError::CueNotFound(42))
    );
    Ok(())
}
