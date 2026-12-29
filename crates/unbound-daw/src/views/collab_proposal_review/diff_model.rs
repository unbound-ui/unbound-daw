use std::collections::BTreeMap;

use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_ui::math::Rect;

use crate::views::collab_proposal_review::types::{
    AcousticDeltaIndicator, AcousticTrend, AuditionSlot, DiffEntry, DiffEntryCategory,
    GhostDiffChangeKind, ParamCompareMetrics, ProposalCardSummary, ProposalOption,
    ProposalReviewLayoutRects, ProposalReviewSnapshot, ProposalReviewViewportMetrics,
    TrackDiffGroup,
};

pub fn summarize_proposal_card(track_groups: &[TrackDiffGroup]) -> ProposalCardSummary {
    let mut added_clips = 0usize;
    let mut edited_clips = 0usize;
    let mut note_changes = 0usize;
    let mut param_changes = 0usize;
    let mut total_diff_items = 0usize;

    for group in track_groups {
        for entry in &group.entries {
            total_diff_items += 1;
            match entry.category {
                DiffEntryCategory::NoteAndClip => {
                    if entry.title.contains("片段") {
                        match entry.change_kind {
                            GhostDiffChangeKind::Added => added_clips += 1,
                            GhostDiffChangeKind::Modified | GhostDiffChangeKind::Removed => {
                                edited_clips += 1;
                            }
                        }
                    } else {
                        note_changes += 1;
                    }
                }
                DiffEntryCategory::ToneAndMixParam => {
                    param_changes += 1;
                }
            }
        }
    }

    ProposalCardSummary {
        affected_tracks: track_groups.len(),
        added_clips,
        edited_clips,
        note_changes,
        param_changes,
        total_diff_items,
    }
}

fn friendly_param_name(path: &str) -> &'static str {
    if path.contains("gain") || path.contains("volume") {
        "轨音量"
    } else if path.contains("pan") {
        "声像位置"
    } else if path.contains("cutoff") || path.contains("bright") {
        "滤波器明亮度"
    } else if path.contains("reverb") || path.contains("send") {
        "空间混响深度"
    } else if path.contains("attack") || path.contains("release") {
        "音色包络响应"
    } else {
        "音色与混音参数"
    }
}

fn extract_norm_value(val: Option<&serde_json::Value>, fallback: f32) -> f32 {
    match val.and_then(serde_json::Value::as_f64) {
        Some(v) if v.is_finite() => {
            if (0.0..=1.0).contains(&v) {
                v as f32
            } else if (-1.0..=1.0).contains(&v) {
                ((v + 1.0) * 0.5) as f32
            } else if (-60.0..=12.0).contains(&v) {
                ((v + 60.0) / 72.0).clamp(0.0, 1.0) as f32
            } else {
                (v / 100.0).clamp(0.0, 1.0) as f32
            }
        }
        _ => fallback,
    }
}

fn format_param_value_label(val: Option<&serde_json::Value>, path: &str) -> String {
    match val.and_then(serde_json::Value::as_f64) {
        Some(v) if v.is_finite() => {
            if path.contains("gain") || path.contains("volume") {
                format!("{v:+.1} dB")
            } else if path.contains("pan") {
                if v.abs() < 0.02 {
                    "居中".to_string()
                } else if v < 0.0 {
                    format!("偏左 {:.0}%", v.abs() * 100.0)
                } else {
                    format!("偏右 {:.0}%", v * 100.0)
                }
            } else if (0.0..=1.0).contains(&v) {
                format!("{:.0}%", v * 100.0)
            } else {
                format!("{v:.1}")
            }
        }
        _ => "默认".to_string(),
    }
}

fn rebuild_group_counts(group: &mut TrackDiffGroup) {
    group.added_count = group
        .entries
        .iter()
        .filter(|e| e.change_kind == GhostDiffChangeKind::Added)
        .count();
    group.modified_count = group
        .entries
        .iter()
        .filter(|e| e.change_kind == GhostDiffChangeKind::Modified)
        .count();
    group.removed_count = group
        .entries
        .iter()
        .filter(|e| e.change_kind == GhostDiffChangeKind::Removed)
        .count();
}

fn ensure_track_group<'a>(
    groups: &'a mut BTreeMap<u64, TrackDiffGroup>,
    track_names: &BTreeMap<u64, String>,
    track_id: u64,
) -> &'a mut TrackDiffGroup {
    groups.entry(track_id).or_insert_with(|| {
        let name = track_names
            .get(&track_id)
            .cloned()
            .unwrap_or_else(|| format!("音轨 {track_id}"));
        TrackDiffGroup {
            track_id,
            track_name: name,
            added_count: 0,
            modified_count: 0,
            removed_count: 0,
            entries: Vec::new(),
        }
    })
}

pub fn build_proposal_from_diff_overlay(
    proposal_id: impl Into<String>,
    slot: AuditionSlot,
    title: impl Into<String>,
    musical_summary: impl Into<String>,
    acoustic_indicators: Vec<AcousticDeltaIndicator>,
    overlay: &DiffOverlaySnapshot,
    track_names: &BTreeMap<u64, String>,
) -> ProposalOption {
    let mut groups: BTreeMap<u64, TrackDiffGroup> = BTreeMap::new();

    for (idx, clip) in overlay.clip_overlays.iter().enumerate() {
        let tid = clip.track_id.get();
        let kind = GhostDiffChangeKind::from(clip.change);
        let group = ensure_track_group(&mut groups, track_names, tid);
        group.entries.push(DiffEntry {
            item_id: format!("clip-{tid}-{}-{idx}", clip.clip_id.get()),
            track_id: tid,
            category: DiffEntryCategory::NoteAndClip,
            change_kind: kind,
            title: format!("乐句片段 #{}", clip.clip_id.get()),
            detail: match kind {
                GhostDiffChangeKind::Added => "新增编曲片段并对齐小节网格".to_string(),
                GhostDiffChangeKind::Modified => "微调片段起止位置与长度".to_string(),
                GhostDiffChangeKind::Removed => "移除冗余过渡片段".to_string(),
            },
            param_compare: None,
        });
    }

    for (idx, note) in overlay.note_overlays.iter().enumerate() {
        let tid = note.track_id.get();
        let kind = GhostDiffChangeKind::from(note.change);
        let group = ensure_track_group(&mut groups, track_names, tid);
        group.entries.push(DiffEntry {
            item_id: format!("note-{tid}-{}-{idx}", note.note_id.get()),
            track_id: tid,
            category: DiffEntryCategory::NoteAndClip,
            change_kind: kind,
            title: format!("旋律音符 #{}", note.note_id.get()),
            detail: match kind {
                GhostDiffChangeKind::Added => "补充和声或节奏过渡音符".to_string(),
                GhostDiffChangeKind::Modified => "调整音符力度与演奏时值".to_string(),
                GhostDiffChangeKind::Removed => "清理冲突重叠音符".to_string(),
            },
            param_compare: None,
        });
    }

    for (idx, param) in overlay.param_overlays.iter().enumerate() {
        let tid = param.entity_id.parse::<u64>().unwrap_or(0);
        let kind = GhostDiffChangeKind::from(param.change);
        let group = ensure_track_group(&mut groups, track_names, tid);
        let label = friendly_param_name(&param.path);
        let before_norm = extract_norm_value(param.before.as_ref(), 0.45);
        let after_norm = extract_norm_value(param.after.as_ref(), 0.70);
        let before_label = format_param_value_label(param.before.as_ref(), &param.path);
        let after_label = format_param_value_label(param.after.as_ref(), &param.path);
        group.entries.push(DiffEntry {
            item_id: format!("param-{tid}-{idx}"),
            track_id: tid,
            category: DiffEntryCategory::ToneAndMixParam,
            change_kind: kind,
            title: label.to_string(),
            detail: format!("{label}由 {before_label} 调整为 {after_label}"),
            param_compare: Some(ParamCompareMetrics {
                before_norm,
                after_norm,
                before_label,
                after_label,
            }),
        });
    }

    let mut track_groups: Vec<TrackDiffGroup> = groups.into_values().collect();
    for group in &mut track_groups {
        rebuild_group_counts(group);
    }

    let mut card_summary = summarize_proposal_card(&track_groups);
    if card_summary.note_changes == 0 {
        card_summary.note_changes = overlay.summary.notes_added
            + overlay.summary.notes_updated
            + overlay.summary.notes_removed;
    }

    ProposalOption {
        proposal_id: proposal_id.into(),
        slot,
        title: title.into(),
        musical_summary: musical_summary.into(),
        acoustic_indicators,
        track_groups,
        card_summary,
    }
}

pub fn compute_review_layout_rects(
    metrics: ProposalReviewViewportMetrics,
    proposal_count: usize,
) -> ProposalReviewLayoutRects {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let gap = if metrics.narrow { 6.0 } else { 8.0 };
    let inner_w = (metrics.width_logical - pad * 2.0).max(240.0);
    let root = Rect::new(0.0, 0.0, metrics.width_logical, metrics.height_logical);

    let audition_h = if metrics.narrow { 52.0 } else { 44.0 };
    let audition_bar = Rect::new(pad, pad, inner_w, audition_h);

    let cards_top = audition_bar.origin.y + audition_bar.height() + gap;
    let visible_cards = proposal_count.min(3);
    let mut proposal_cards = Vec::with_capacity(visible_cards);
    let cards_bottom = if visible_cards == 0 {
        cards_top + 88.0
    } else if metrics.card_columns == 3 {
        let card_h = 112.0;
        let col_gap = 8.0;
        let card_w = ((inner_w - col_gap * 2.0) / 3.0).max(160.0);
        for idx in 0..visible_cards {
            let x = pad + idx as f32 * (card_w + col_gap);
            proposal_cards.push(Rect::new(x, cards_top, card_w, card_h));
        }
        cards_top + card_h
    } else {
        let card_h = 74.0;
        let mut cursor_y = cards_top;
        for _ in 0..visible_cards {
            proposal_cards.push(Rect::new(pad, cursor_y, inner_w, card_h));
            cursor_y += card_h + gap;
        }
        (cursor_y - gap).max(cards_top)
    };

    let footer_h = if metrics.narrow { 56.0 } else { 46.0 };
    let footer_y = (metrics.height_logical - pad - footer_h).max(cards_bottom + gap + 64.0);
    let diff_top = cards_bottom + gap;
    let diff_h = (footer_y - gap - diff_top).max(64.0);
    let diff_list = Rect::new(pad, diff_top, inner_w, diff_h);
    let footer_bar = Rect::new(pad, footer_y, inner_w, footer_h);

    ProposalReviewLayoutRects {
        root,
        audition_bar,
        proposal_cards,
        diff_list,
        footer_bar,
    }
}

fn make_group(track_id: u64, track_name: &str, entries: Vec<DiffEntry>) -> TrackDiffGroup {
    let mut group = TrackDiffGroup {
        track_id,
        track_name: track_name.to_string(),
        added_count: 0,
        modified_count: 0,
        removed_count: 0,
        entries,
    };
    rebuild_group_counts(&mut group);
    group
}

pub fn sample_single_proposal_snapshot() -> ProposalReviewSnapshot {
    let track_groups = vec![make_group(
        1,
        "主旋律合成器",
        vec![
            DiffEntry {
                item_id: "prop-a-clip-1".to_string(),
                track_id: 1,
                category: DiffEntryCategory::NoteAndClip,
                change_kind: GhostDiffChangeKind::Added,
                title: "副歌爬音片段".to_string(),
                detail: "在第 5 至 8 小节新增八分音符分解和弦片段".to_string(),
                param_compare: None,
            },
            DiffEntry {
                item_id: "prop-a-param-1".to_string(),
                track_id: 1,
                category: DiffEntryCategory::ToneAndMixParam,
                change_kind: GhostDiffChangeKind::Modified,
                title: "滤波器明亮度".to_string(),
                detail: "高频通透度提升，人声频段保持干净".to_string(),
                param_compare: Some(ParamCompareMetrics {
                    before_norm: 0.42,
                    after_norm: 0.68,
                    before_label: "42%".to_string(),
                    after_label: "68%".to_string(),
                }),
            },
        ],
    )];
    let card_summary = summarize_proposal_card(&track_groups);

    ProposalReviewSnapshot {
        rollback_token: Some("rb-single-001".to_string()),
        proposals: vec![ProposalOption {
            proposal_id: "proposal-a".to_string(),
            slot: AuditionSlot::ProposalA,
            title: "清晰明亮流行混音".to_string(),
            musical_summary: "增强副歌线条穿透力并适度打开高频空间".to_string(),
            acoustic_indicators: vec![
                AcousticDeltaIndicator {
                    label: "响度 +1.2 dB".to_string(),
                    trend: AcousticTrend::Up,
                },
                AcousticDeltaIndicator {
                    label: "明亮度提升".to_string(),
                    trend: AcousticTrend::Up,
                },
            ],
            track_groups,
            card_summary,
        }],
    }
}

pub fn sample_three_proposals_snapshot() -> ProposalReviewSnapshot {
    let groups_a = vec![
        make_group(
            1,
            "主旋律合成器",
            vec![
                DiffEntry {
                    item_id: "a-t1-clip-1".to_string(),
                    track_id: 1,
                    category: DiffEntryCategory::NoteAndClip,
                    change_kind: GhostDiffChangeKind::Added,
                    title: "副歌高八度叠奏片段".to_string(),
                    detail: "新增 1 个副歌主旋律叠奏片段，强化副歌推进感".to_string(),
                    param_compare: None,
                },
                DiffEntry {
                    item_id: "a-t1-param-1".to_string(),
                    track_id: 1,
                    category: DiffEntryCategory::ToneAndMixParam,
                    change_kind: GhostDiffChangeKind::Modified,
                    title: "滤波器明亮度".to_string(),
                    detail: "高频更通透，避免与铺底音色打架".to_string(),
                    param_compare: Some(ParamCompareMetrics {
                        before_norm: 0.45,
                        after_norm: 0.72,
                        before_label: "45%".to_string(),
                        after_label: "72%".to_string(),
                    }),
                },
            ],
        ),
        make_group(
            2,
            "节奏鼓组",
            vec![
                DiffEntry {
                    item_id: "a-t2-note-1".to_string(),
                    track_id: 2,
                    category: DiffEntryCategory::NoteAndClip,
                    change_kind: GhostDiffChangeKind::Modified,
                    title: "军鼓反拍力度".to_string(),
                    detail: "提升 2、4 拍军鼓瞬态层次".to_string(),
                    param_compare: None,
                },
                DiffEntry {
                    item_id: "a-t2-param-1".to_string(),
                    track_id: 2,
                    category: DiffEntryCategory::ToneAndMixParam,
                    change_kind: GhostDiffChangeKind::Modified,
                    title: "轨音量".to_string(),
                    detail: "鼓组整体抬升以贴合流行律动".to_string(),
                    param_compare: Some(ParamCompareMetrics {
                        before_norm: 0.60,
                        after_norm: 0.74,
                        before_label: "-3.0 dB".to_string(),
                        after_label: "-1.5 dB".to_string(),
                    }),
                },
            ],
        ),
    ];

    let groups_b = vec![
        make_group(
            1,
            "主旋律合成器",
            vec![DiffEntry {
                item_id: "b-t1-param-1".to_string(),
                track_id: 1,
                category: DiffEntryCategory::ToneAndMixParam,
                change_kind: GhostDiffChangeKind::Modified,
                title: "空间混响深度".to_string(),
                detail: "扩展大厅尾音，营造柔和宽广氛围".to_string(),
                param_compare: Some(ParamCompareMetrics {
                    before_norm: 0.28,
                    after_norm: 0.62,
                    before_label: "28%".to_string(),
                    after_label: "62%".to_string(),
                }),
            }],
        ),
        make_group(
            3,
            "温暖贝斯轨",
            vec![
                DiffEntry {
                    item_id: "b-t3-clip-1".to_string(),
                    track_id: 3,
                    category: DiffEntryCategory::NoteAndClip,
                    change_kind: GhostDiffChangeKind::Modified,
                    title: "低频长音片段".to_string(),
                    detail: "拉长换和弦衔接尾音，增强包裹感".to_string(),
                    param_compare: None,
                },
                DiffEntry {
                    item_id: "b-t3-param-1".to_string(),
                    track_id: 3,
                    category: DiffEntryCategory::ToneAndMixParam,
                    change_kind: GhostDiffChangeKind::Modified,
                    title: "声像位置".to_string(),
                    detail: "收拢至正中以稳固低频结像".to_string(),
                    param_compare: Some(ParamCompareMetrics {
                        before_norm: 0.58,
                        after_norm: 0.50,
                        before_label: "偏右 16%".to_string(),
                        after_label: "居中".to_string(),
                    }),
                },
            ],
        ),
    ];

    let groups_c = vec![make_group(
        2,
        "节奏鼓组",
        vec![
            DiffEntry {
                item_id: "c-t2-note-1".to_string(),
                track_id: 2,
                category: DiffEntryCategory::NoteAndClip,
                change_kind: GhostDiffChangeKind::Removed,
                title: "冗余踩镲碎拍".to_string(),
                detail: "去除过密十六分踩镲，留出呼吸空间".to_string(),
                param_compare: None,
            },
            DiffEntry {
                item_id: "c-t2-param-1".to_string(),
                track_id: 2,
                category: DiffEntryCategory::ToneAndMixParam,
                change_kind: GhostDiffChangeKind::Modified,
                title: "轨音量".to_string(),
                detail: "略微下压鼓组，突出原声乐器质感".to_string(),
                param_compare: Some(ParamCompareMetrics {
                    before_norm: 0.65,
                    after_norm: 0.52,
                    before_label: "-2.0 dB".to_string(),
                    after_label: "-3.6 dB".to_string(),
                }),
            },
        ],
    )];

    let summary_a = summarize_proposal_card(&groups_a);
    let summary_b = summarize_proposal_card(&groups_b);
    let summary_c = summarize_proposal_card(&groups_c);

    ProposalReviewSnapshot {
        rollback_token: Some("rb-abc-001".to_string()),
        proposals: vec![
            ProposalOption {
                proposal_id: "proposal-a".to_string(),
                slot: AuditionSlot::ProposalA,
                title: "明亮流行冲击感".to_string(),
                musical_summary: "突出副歌叠奏与鼓组瞬态，节奏更有推动力".to_string(),
                acoustic_indicators: vec![
                    AcousticDeltaIndicator {
                        label: "响度 +1.4 dB".to_string(),
                        trend: AcousticTrend::Up,
                    },
                    AcousticDeltaIndicator {
                        label: "明亮度提升".to_string(),
                        trend: AcousticTrend::Up,
                    },
                ],
                track_groups: groups_a,
                card_summary: summary_a,
            },
            ProposalOption {
                proposal_id: "proposal-b".to_string(),
                slot: AuditionSlot::ProposalB,
                title: "宽广电影氛围感".to_string(),
                musical_summary: "延展空间混响并稳固低频长音铺底".to_string(),
                acoustic_indicators: vec![
                    AcousticDeltaIndicator {
                        label: "响度 +0.3 dB".to_string(),
                        trend: AcousticTrend::Neutral,
                    },
                    AcousticDeltaIndicator {
                        label: "空间感增强".to_string(),
                        trend: AcousticTrend::Up,
                    },
                ],
                track_groups: groups_b,
                card_summary: summary_b,
            },
            ProposalOption {
                proposal_id: "proposal-c".to_string(),
                slot: AuditionSlot::ProposalC,
                title: "克制原声留白版".to_string(),
                musical_summary: "精简高频碎拍并保留自然动态起伏".to_string(),
                acoustic_indicators: vec![
                    AcousticDeltaIndicator {
                        label: "响度 -1.1 dB".to_string(),
                        trend: AcousticTrend::Down,
                    },
                    AcousticDeltaIndicator {
                        label: "动态更宽松".to_string(),
                        trend: AcousticTrend::Up,
                    },
                ],
                track_groups: groups_c,
                card_summary: summary_c,
            },
        ],
    }
}
