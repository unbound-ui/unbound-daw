use crate::workspace_perspective::{ActiveStudioSlotId, CommercialPerspectiveId};

use super::{
    CommandPaletteEntry, CommandPaletteQueryPort, CommercialCommandPaletteIndex,
    MAX_RECENT_HISTORY, PaletteActionTarget,
};

#[test]
fn default_shortcut_table_has_zero_conflicts() {
    let index = CommercialCommandPaletteIndex::with_default_catalog();
    let report = index.audit_shortcut_conflicts();
    assert!(report.total_bindings >= 10);
    assert!(report.is_clean());
    assert!(report.conflicts.is_empty());
}

#[test]
fn pinyin_initials_match_control_room_vocal_and_mastering() {
    let index = CommercialCommandPaletteIndex::with_default_catalog();

    let kzs = index.search("kzs", 5);
    assert!(!kzs.is_empty());
    assert_eq!(
        kzs[0].target,
        PaletteActionTarget::OpenStudioSlot(ActiveStudioSlotId::ControlRoom)
    );

    let rs = index.search("rs", 5);
    assert!(rs.iter().any(|h| {
        h.target == PaletteActionTarget::OpenStudioSlot(ActiveStudioSlotId::VocalPitchHarmony)
    }));

    let mb = index.search("mb", 5);
    assert!(mb.iter().any(|h| {
        h.target == PaletteActionTarget::SwitchPerspective(CommercialPerspectiveId::Mastering)
    }));
}

#[test]
fn chinese_substring_query_is_deterministic() {
    let index = CommercialCommandPaletteIndex::with_default_catalog();
    let first = index.search("混音", 10);
    let second = index.search("混音", 10);
    assert_eq!(first, second);
    assert!(!first.is_empty());
    assert!(first.iter().any(|h| h.title_zh.contains("混音")));
}

#[test]
fn mru_history_is_bounded_to_sixteen_and_boosts_rank() {
    let mut index = CommercialCommandPaletteIndex::with_default_catalog();
    for slot in ActiveStudioSlotId::ALL.iter().take(24) {
        index.record_recent(&format!("studio.{}", slot.code()));
    }
    assert_eq!(index.recent_history().len(), MAX_RECENT_HISTORY);

    index.record_recent("studio.control_room");
    assert_eq!(index.recent_history()[0], "studio.control_room");

    let empty_hits = index.search("", 5);
    assert_eq!(empty_hits[0].action_id, "studio.control_room");
}

#[test]
fn conflict_auditor_detects_injected_duplicate_shortcut() {
    let mut index = CommercialCommandPaletteIndex::with_default_catalog();
    index.register_entry(CommandPaletteEntry {
        action_id: "custom.duplicate_f1".to_owned(),
        title_zh: "测试冲突命令".to_owned(),
        category_zh: "常用命令".to_owned(),
        shortcut_hint: "f1".to_owned(),
        pinyin_aliases: vec!["cs".to_owned()],
        target: PaletteActionTarget::InvokeBuiltinCommand("dup".to_owned()),
    });
    let report = index.audit_shortcut_conflicts();
    assert!(!report.is_clean());
    assert_eq!(report.conflicts.len(), 1);
    assert_eq!(report.conflicts[0].shortcut_normalized, "F1");
    assert_eq!(report.conflicts[0].action_ids.len(), 2);
}

#[test]
fn empty_and_unmatched_queries_behave_safely() {
    let index = CommercialCommandPaletteIndex::with_default_catalog();
    assert!(index.search("anything", 0).is_empty());
    assert!(index.search("不存在的关键词xyz999", 10).is_empty());
}
