use super::*;

fn sample_https_url(path: &str) -> String {
    format!("{}example.com/{path}", ["https:", "", ""].join("/"))
}

fn base_doc(total_seconds: u64) -> TimelineDocument {
    let sr = 44_100u32;
    TimelineDocument {
        title: "母带工程测试".to_string(),
        performer: Some("测试乐队".to_string()),
        sample_rate_hz: sr,
        total_frames: total_seconds * u64::from(sr),
        markers: Vec::new(),
        regions: Vec::new(),
    }
}

#[test]
fn validates_proper_nesting_hierarchy() {
    let mut doc = base_doc(120);
    let sr = u64::from(doc.sample_rate_hz);
    doc.regions.push(TimelineRegion {
        id: RegionId("r-root".to_string()),
        label: "第一乐章".to_string(),
        kind: RegionKind::Section,
        start_frame: 0,
        end_frame: 60 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    doc.regions.push(TimelineRegion {
        id: RegionId("r-child".to_string()),
        label: "引子".to_string(),
        kind: RegionKind::CdTrack,
        start_frame: 0,
        end_frame: 20 * sr,
        parent_id: Some(RegionId("r-root".to_string())),
        pregap_frames: 0,
        isrc: Some("CNAB12345678".to_string()),
        url: None,
        silent_chapter: false,
    });
    let summary = validate_timeline(&doc);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.max_depth_used, 2);
        assert_eq!(s.root_ids, vec![RegionId("r-root".to_string())]);
        assert_eq!(s.depths.get(&RegionId("r-child".to_string())), Some(&2));
    }
}

#[test]
fn rejects_partial_region_overlap() {
    let mut doc = base_doc(60);
    let sr = u64::from(doc.sample_rate_hz);
    doc.regions.push(TimelineRegion {
        id: RegionId("r1".to_string()),
        label: "区间一".to_string(),
        kind: RegionKind::Section,
        start_frame: 0,
        end_frame: 20 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    doc.regions.push(TimelineRegion {
        id: RegionId("r2".to_string()),
        label: "区间二".to_string(),
        kind: RegionKind::Section,
        start_frame: 10 * sr,
        end_frame: 30 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    let err = validate_timeline(&doc);
    assert!(matches!(
        err,
        Err(ValidationError::PartialRegionOverlap { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("非包含式部分交叉重叠"));
    }
}

#[test]
fn rejects_cycle_and_orphan_parent() {
    let mut orphan = base_doc(30);
    let sr = u64::from(orphan.sample_rate_hz);
    orphan.regions.push(TimelineRegion {
        id: RegionId("r1".to_string()),
        label: "孤儿".to_string(),
        kind: RegionKind::Section,
        start_frame: 0,
        end_frame: 10 * sr,
        parent_id: Some(RegionId("missing".to_string())),
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    assert!(matches!(
        validate_timeline(&orphan),
        Err(ValidationError::MissingParentRegion { .. })
    ));

    let mut cycle = base_doc(30);
    cycle.regions.push(TimelineRegion {
        id: RegionId("a".to_string()),
        label: "甲".to_string(),
        kind: RegionKind::Section,
        start_frame: 0,
        end_frame: 20 * sr,
        parent_id: Some(RegionId("b".to_string())),
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    cycle.regions.push(TimelineRegion {
        id: RegionId("b".to_string()),
        label: "乙".to_string(),
        kind: RegionKind::Section,
        start_frame: 0,
        end_frame: 20 * sr,
        parent_id: Some(RegionId("a".to_string())),
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    assert!(matches!(
        validate_timeline(&cycle),
        Err(ValidationError::RegionCycleDetected { .. })
    ));
}

#[test]
fn rejects_excessive_nesting_depth() {
    let mut doc = base_doc(60);
    let sr = u64::from(doc.sample_rate_hz);
    for idx in 0..9usize {
        let parent_id = if idx == 0 {
            None
        } else {
            Some(RegionId(format!("lvl-{}", idx - 1)))
        };
        doc.regions.push(TimelineRegion {
            id: RegionId(format!("lvl-{idx}")),
            label: format!("层级 {idx}"),
            kind: RegionKind::Section,
            start_frame: 0,
            end_frame: 30 * sr,
            parent_id,
            pregap_frames: 0,
            isrc: None,
            url: None,
            silent_chapter: false,
        });
    }
    assert!(matches!(
        validate_timeline(&doc),
        Err(ValidationError::NestingDepthExceeded { depth: 9, .. })
    ));
}

#[test]
fn exports_cd_cue_sheet_with_pregap_and_isrc() {
    let mut doc = base_doc(120);
    let sr = u64::from(doc.sample_rate_hz);
    doc.regions.push(TimelineRegion {
        id: RegionId("t1".to_string()),
        label: "序曲".to_string(),
        kind: RegionKind::CdTrack,
        start_frame: 0,
        end_frame: 45 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: Some("cnab12345678".to_string()),
        url: None,
        silent_chapter: false,
    });
    doc.regions.push(TimelineRegion {
        id: RegionId("t2".to_string()),
        label: "终章".to_string(),
        kind: RegionKind::CdTrack,
        start_frame: 45 * sr,
        end_frame: 120 * sr,
        parent_id: None,
        pregap_frames: 2 * sr,
        isrc: None,
        url: None,
        silent_chapter: false,
    });

    let cue = build_export_manifest(&doc, ExportTarget::CdCueSheet);
    assert!(cue.is_ok());
    if let Ok(text) = cue {
        assert!(text.contains("TRACK 01 AUDIO"));
        assert!(text.contains("ISRC CNAB12345678"));
        assert!(text.contains("INDEX 00 00:43:00"));
        assert!(text.contains("INDEX 01 00:45:00"));
    }
}

#[test]
fn rejects_short_cd_track_and_invalid_isrc() {
    let mut short_doc = base_doc(20);
    let sr = u64::from(short_doc.sample_rate_hz);
    short_doc.regions.push(TimelineRegion {
        id: RegionId("t-short".to_string()),
        label: "过短音轨".to_string(),
        kind: RegionKind::CdTrack,
        start_frame: 0,
        end_frame: 3 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: false,
    });
    assert!(matches!(
        build_cd_manifest(&short_doc),
        Err(ValidationError::CdTrackTooShort { .. })
    ));

    let mut bad_isrc = base_doc(20);
    bad_isrc.regions.push(TimelineRegion {
        id: RegionId("t-bad".to_string()),
        label: "无效编码".to_string(),
        kind: RegionKind::CdTrack,
        start_frame: 0,
        end_frame: 10 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: Some("BAD-ISRC".to_string()),
        url: None,
        silent_chapter: false,
    });
    assert!(matches!(
        build_cd_manifest(&bad_isrc),
        Err(ValidationError::InvalidIsrc { .. })
    ));
}

#[test]
fn rejects_cd_track_count_over_99() {
    let mut doc = base_doc(500);
    let sr = u64::from(doc.sample_rate_hz);
    for idx in 0..100u64 {
        doc.regions.push(TimelineRegion {
            id: RegionId(format!("t-{idx:03}")),
            label: format!("曲目 {idx}"),
            kind: RegionKind::CdTrack,
            start_frame: idx * 4 * sr,
            end_frame: (idx + 1) * 4 * sr,
            parent_id: None,
            pregap_frames: 0,
            isrc: None,
            url: None,
            silent_chapter: false,
        });
    }
    assert!(matches!(
        build_cd_manifest(&doc),
        Err(ValidationError::CdTrackLimitExceeded { count: 100, .. })
    ));
}

#[test]
fn exports_podcast_chapter_manifest_and_validates_urls() {
    let mut doc = base_doc(180);
    let sr = u64::from(doc.sample_rate_hz);
    doc.regions.push(TimelineRegion {
        id: RegionId("ch1".to_string()),
        label: "开场白".to_string(),
        kind: RegionKind::PodcastChapter,
        start_frame: 0,
        end_frame: 60 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: Some(sample_https_url("intro")),
        silent_chapter: false,
    });
    doc.regions.push(TimelineRegion {
        id: RegionId("ad1".to_string()),
        label: "口播广告".to_string(),
        kind: RegionKind::PodcastAdBreak,
        start_frame: 60 * sr,
        end_frame: 90 * sr,
        parent_id: None,
        pregap_frames: 0,
        isrc: None,
        url: None,
        silent_chapter: true,
    });
    let manifest = build_export_manifest(&doc, ExportTarget::PodcastChapters);
    assert!(manifest.is_ok());
    if let Ok(text) = manifest {
        assert!(text.contains("01. [00:00:00.000 -> 00:01:00.000] 开场白 (显示)"));
        assert!(text.contains("02. [00:01:00.000 -> 00:01:30.000] 口播广告 (隐藏)"));
    }

    doc.regions[0].url = Some("ftp:bad".to_string());
    assert!(matches!(
        build_podcast_manifest(&doc),
        Err(ValidationError::InvalidUrl { .. })
    ));
}
