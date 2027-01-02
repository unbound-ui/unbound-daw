use std::collections::BTreeSet;

use super::{
    BindingSource, ChordMatcherState, ChordResolution, ChordSpecError, CommandId, ConflictKind,
    ConflictSeverity, ConflictSummary, ContextId, ContextNode, ContextRegistry, KeyChord, KeyCode,
    KeyStroke, KeybindingEntry, KeybindingTable, ModifierKey, ModifierMask, PrefixPolicy,
    ScopeLayer,
};

fn build_registry() -> ContextRegistry {
    let mut reg = ContextRegistry::new();
    let global_id = ContextId::new("global").ok();
    let ws_id = ContextId::new("workspace").ok();
    let mixer_id = ContextId::new("panel.mixer").ok();
    let piano_id = ContextId::new("editor.piano_roll").ok();
    let modal_id = ContextId::new("modal.export").ok();
    let input_id = ContextId::new("input.rename").ok();

    if let Some(id) = global_id.clone()
        && let Ok(node) = ContextNode::new(id, "全局", None, ScopeLayer::Global, false)
    {
        let _ = reg.register(node);
    }
    if let (Some(id), Some(parent)) = (ws_id.clone(), global_id.clone())
        && let Ok(node) = ContextNode::new(id, "工作区", Some(parent), ScopeLayer::Workspace, false)
    {
        let _ = reg.register(node);
    }
    if let (Some(id), Some(parent)) = (mixer_id.clone(), ws_id.clone())
        && let Ok(node) = ContextNode::new(id, "混音台", Some(parent), ScopeLayer::Panel, false)
    {
        let _ = reg.register(node);
    }
    if let (Some(id), Some(parent)) = (piano_id.clone(), ws_id)
        && let Ok(node) = ContextNode::new(id, "钢琴卷帘", Some(parent), ScopeLayer::Editor, false)
    {
        let _ = reg.register(node);
    }
    if let (Some(id), Some(parent)) = (modal_id, global_id)
        && let Ok(node) = ContextNode::new(id, "导出对话框", Some(parent), ScopeLayer::Modal, false)
    {
        let _ = reg.register(node);
    }
    if let (Some(id), Some(parent)) = (input_id, piano_id)
        && let Ok(node) = ContextNode::new(
            id,
            "音符重命名输入框",
            Some(parent),
            ScopeLayer::TextInput,
            true,
        )
    {
        let _ = reg.register(node);
    }
    reg
}

fn ctrl(ch: char) -> KeyStroke {
    let key = KeyCode::try_letter(ch).ok().unwrap_or(KeyCode::Space);
    KeyStroke::new(ModifierMask::none().with(ModifierKey::Ctrl), key)
        .ok()
        .unwrap_or_else(|| {
            KeyStroke::new(ModifierMask::none(), KeyCode::Space)
                .ok()
                .unwrap_or_else(|| unreachable_fallback())
        })
}

fn unreachable_fallback() -> KeyStroke {
    loop {
        if let Ok(stroke) = KeyStroke::new(ModifierMask::none(), KeyCode::Space) {
            return stroke;
        }
    }
}

fn plain(key: KeyCode) -> KeyStroke {
    KeyStroke::new(ModifierMask::none(), key)
        .ok()
        .unwrap_or_else(unreachable_fallback)
}

fn cid(raw: &str) -> ContextId {
    ContextId::new(raw).ok().unwrap_or_else(|| {
        ContextId::new("fallback")
            .ok()
            .unwrap_or_else(|| unreachable_cid())
    })
}

fn unreachable_cid() -> ContextId {
    loop {
        if let Ok(id) = ContextId::new("global") {
            return id;
        }
    }
}

fn cmd(raw: &str) -> CommandId {
    CommandId::new(raw).ok().unwrap_or_else(|| {
        loop {
            if let Ok(id) = CommandId::new("cmd.default") {
                return id;
            }
        }
    })
}

fn make_entry(
    id: &str,
    command: &str,
    strokes: Vec<KeyStroke>,
    context: &str,
    source: BindingSource,
    priority: i32,
) -> KeybindingEntry {
    let chord = KeyChord::from_strokes(strokes)
        .ok()
        .unwrap_or_else(|| KeyChord::single(plain(KeyCode::Space)));
    KeybindingEntry::new(id, cmd(command), chord, cid(context), source, priority)
        .ok()
        .unwrap_or_else(|| KeybindingEntry {
            binding_id: id.to_owned(),
            command_id: cmd(command),
            chord: KeyChord::single(plain(KeyCode::Space)),
            context_id: cid(context),
            source,
            priority,
            enabled: true,
            when_tags: BTreeSet::new(),
        })
}

#[test]
fn modifier_mask_and_keycode_validation() {
    let mask = ModifierMask::none()
        .with(ModifierKey::Ctrl)
        .with(ModifierKey::Shift);
    assert!(mask.contains(ModifierKey::Ctrl));
    assert!(mask.contains(ModifierKey::Shift));
    assert!(!mask.contains(ModifierKey::Alt));
    assert!(mask.has_command_modifier());
    assert_eq!(mask.to_string(), "Ctrl+Shift");
    assert_eq!(mask.without(ModifierKey::Ctrl).to_string(), "Shift");

    assert_eq!(KeyCode::try_letter('k'), Ok(KeyCode::Letter('K')));
    assert!(KeyCode::try_letter('1').is_err());
    assert_eq!(KeyCode::try_digit(9), Ok(KeyCode::Digit(9)));
    assert!(KeyCode::try_digit(10).is_err());
    assert_eq!(KeyCode::try_function(12), Ok(KeyCode::Function(12)));
    assert!(KeyCode::try_function(0).is_err());
    assert!(KeyCode::try_function(25).is_err());
}

#[test]
fn chord_length_and_prefix_rules() {
    assert!(KeyChord::from_strokes(Vec::new()).is_err());
    let five = vec![ctrl('K'); 5];
    assert!(matches!(
        KeyChord::from_strokes(five),
        Err(ChordSpecError::InvalidChordLength { length: 5, max: 4 })
    ));

    let short = KeyChord::from_strokes(vec![ctrl('K')]);
    let long = KeyChord::from_strokes(vec![ctrl('K'), ctrl('C')]);
    assert!(short.is_ok());
    assert!(long.is_ok());
    if let (Ok(s), Ok(l)) = (short, long) {
        assert!(s.is_strict_prefix_of(&l));
        assert!(!l.is_strict_prefix_of(&s));
        assert_eq!(l.canonical_id(), "Ctrl+K Ctrl+C");
    }
}

#[test]
fn context_registry_validates_hierarchy() {
    let mut reg = ContextRegistry::new();
    let global = ContextNode::new(cid("global"), "全局", None, ScopeLayer::Global, false);
    assert!(global.is_ok());
    if let Ok(node) = global {
        assert!(reg.register(node).is_ok());
    }
    let dup = ContextNode::new(cid("global"), "重复", None, ScopeLayer::Global, false);
    if let Ok(node) = dup {
        assert!(matches!(
            reg.register(node),
            Err(ChordSpecError::DuplicateContext { .. })
        ));
    }
    let missing_parent = ContextNode::new(
        cid("panel.a"),
        "面板",
        Some(cid("ghost")),
        ScopeLayer::Panel,
        false,
    );
    if let Ok(node) = missing_parent {
        assert!(matches!(
            reg.register(node),
            Err(ChordSpecError::MissingParentContext { .. })
        ));
    }
    let self_cycle = ContextNode::new(
        cid("self"),
        "自循环",
        Some(cid("self")),
        ScopeLayer::Panel,
        false,
    );
    if let Ok(node) = self_cycle {
        assert!(matches!(
            reg.register(node),
            Err(ChordSpecError::ContextCycle { .. })
        ));
    }
    let editor = ContextNode::new(
        cid("editor"),
        "编辑器",
        Some(cid("global")),
        ScopeLayer::Editor,
        false,
    );
    if let Ok(node) = editor {
        assert!(reg.register(node).is_ok());
    }
    let inverted = ContextNode::new(
        cid("panel.bad"),
        "层级倒置",
        Some(cid("editor")),
        ScopeLayer::Panel,
        false,
    );
    if let Ok(node) = inverted {
        assert!(matches!(
            reg.register(node),
            Err(ChordSpecError::InvalidLayerHierarchy { .. })
        ));
    }
}

#[test]
fn context_lineage_and_distance() {
    let reg = build_registry();
    let chain = reg.ancestry_chain(&cid("editor.piano_roll"));
    assert!(chain.is_ok());
    if let Ok(list) = chain {
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], cid("editor.piano_roll"));
        assert_eq!(list[1], cid("workspace"));
        assert_eq!(list[2], cid("global"));
    }
    assert_eq!(
        reg.distance_to_ancestor(&cid("editor.piano_roll"), &cid("global")),
        Ok(Some(2))
    );
    assert_eq!(
        reg.shares_lineage(&cid("panel.mixer"), &cid("editor.piano_roll")),
        Ok(false)
    );
    assert_eq!(
        reg.shares_lineage(&cid("input.rename"), &cid("workspace")),
        Ok(true)
    );
}

#[test]
fn resolve_precedence_and_text_input_guard() {
    let mut table = KeybindingTable::new(build_registry());
    let _ = table.add_binding(make_entry(
        "b_global",
        "cmd.global_save",
        vec![ctrl('S')],
        "global",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "b_piano",
        "cmd.piano_save_midi",
        vec![ctrl('S')],
        "editor.piano_roll",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "b_piano_user",
        "cmd.piano_export_user",
        vec![ctrl('S')],
        "editor.piano_roll",
        BindingSource::User,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "b_plain_a",
        "cmd.select_all_notes",
        vec![plain(KeyCode::Letter('A'))],
        "global",
        BindingSource::Default,
        0,
    ));

    let tags = BTreeSet::new();
    let res = table.resolve(&[ctrl('S')], &cid("editor.piano_roll"), &tags);
    assert_eq!(
        res,
        Ok(ChordResolution::Matched {
            binding_id: "b_piano_user".to_owned(),
            command_id: cmd("cmd.piano_export_user"),
            context_id: cid("editor.piano_roll"),
            source: BindingSource::User,
            priority: 0,
        })
    );

    let blocked = table.resolve(&[plain(KeyCode::Letter('A'))], &cid("input.rename"), &tags);
    assert_eq!(blocked, Ok(ChordResolution::BlockedByTextInput));

    let allowed_cmd = table.resolve(&[ctrl('S')], &cid("input.rename"), &tags);
    assert!(matches!(allowed_cmd, Ok(ChordResolution::Matched { .. })));
}

#[test]
fn resolve_ambiguous_and_when_tags() {
    let mut table = KeybindingTable::new(build_registry());
    let _ = table.add_binding(make_entry(
        "b1",
        "cmd.one",
        vec![ctrl('D')],
        "workspace",
        BindingSource::Default,
        10,
    ));
    let _ = table.add_binding(make_entry(
        "b2",
        "cmd.two",
        vec![ctrl('D')],
        "workspace",
        BindingSource::Default,
        10,
    ));
    let _ = table.add_binding(
        make_entry(
            "b3_tag",
            "cmd.tagged",
            vec![ctrl('D')],
            "workspace",
            BindingSource::Default,
            10,
        )
        .with_when_tags(vec!["has_selection".to_owned()]),
    );

    let empty = BTreeSet::new();
    let amb = table.resolve(&[ctrl('D')], &cid("workspace"), &empty);
    assert_eq!(
        amb,
        Ok(ChordResolution::Ambiguous {
            binding_ids: vec!["b1".to_owned(), "b2".to_owned()],
            command_ids: vec![cmd("cmd.one"), cmd("cmd.two")],
        })
    );

    let mut active = BTreeSet::new();
    active.insert("has_selection".to_owned());
    let tagged = table.resolve(&[ctrl('D')], &cid("workspace"), &active);
    assert!(matches!(
        tagged,
        Ok(ChordResolution::Matched { ref binding_id, .. }) if binding_id == "b3_tag"
    ));
}

#[test]
fn prefix_policy_and_matcher_timeout() {
    let mut table = KeybindingTable::new(build_registry());
    let _ = table.add_binding(make_entry(
        "b_short",
        "cmd.short",
        vec![ctrl('K')],
        "global",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "b_long",
        "cmd.long",
        vec![ctrl('K'), ctrl('M')],
        "global",
        BindingSource::Default,
        0,
    ));
    let tags = BTreeSet::new();

    let wait = table.resolve_with_policy(
        &[ctrl('K')],
        &cid("global"),
        &tags,
        PrefixPolicy::WaitForChord,
    );
    assert_eq!(
        wait,
        Ok(ChordResolution::PendingPrefix {
            candidates: vec!["b_long".to_owned()],
            matched_depth: 1,
        })
    );

    let prefer = table.resolve_with_policy(
        &[ctrl('K')],
        &cid("global"),
        &tags,
        PrefixPolicy::PreferExactMatch,
    );
    assert!(matches!(
        prefer,
        Ok(ChordResolution::Matched { ref binding_id, .. }) if binding_id == "b_short"
    ));

    let mut matcher = ChordMatcherState::new(500);
    let step1 = matcher.feed(ctrl('K'), 1000, &table, &cid("global"), &tags);
    assert!(matches!(step1, Ok(ChordResolution::PendingPrefix { .. })));
    assert_eq!(matcher.buffer().len(), 1);

    let step2 = matcher.feed(ctrl('M'), 1200, &table, &cid("global"), &tags);
    assert!(matches!(
        step2,
        Ok(ChordResolution::Matched { ref binding_id, .. }) if binding_id == "b_long"
    ));
    assert!(matcher.buffer().is_empty());

    let step3 = matcher.feed(ctrl('K'), 2000, &table, &cid("global"), &tags);
    assert!(matches!(step3, Ok(ChordResolution::PendingPrefix { .. })));
    let step4 = matcher.feed(ctrl('M'), 2600, &table, &cid("global"), &tags);
    assert_eq!(step4, Ok(ChordResolution::Unmatched));
    assert!(matcher.buffer().is_empty());
}

#[test]
fn detect_conflicts_all_kinds_and_summary() {
    let mut table = KeybindingTable::new(build_registry());
    let _ = table.add_binding(make_entry(
        "c_dup_1",
        "cmd.a",
        vec![ctrl('Q')],
        "workspace",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "c_dup_2",
        "cmd.b",
        vec![ctrl('Q')],
        "workspace",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "c_prefix_1",
        "cmd.p1",
        vec![ctrl('R')],
        "global",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "c_prefix_2",
        "cmd.p2",
        vec![ctrl('R'), ctrl('T')],
        "workspace",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(make_entry(
        "c_shadow_child",
        "cmd.child",
        vec![ctrl('Q')],
        "panel.mixer",
        BindingSource::Default,
        0,
    ));
    let _ = table.add_binding(
        make_entry(
            "c_tag_base",
            "cmd.base",
            vec![ctrl('E')],
            "panel.mixer",
            BindingSource::Default,
            0,
        )
        .with_when_tags(vec!["playing".to_owned()]),
    );
    let _ = table.add_binding(
        make_entry(
            "c_tag_sub",
            "cmd.sub",
            vec![ctrl('E')],
            "panel.mixer",
            BindingSource::Default,
            0,
        )
        .with_when_tags(vec!["playing".to_owned(), "looping".to_owned()]),
    );
    let _ = table.add_binding(
        make_entry(
            "c_disabled",
            "cmd.disabled",
            vec![ctrl('Q')],
            "workspace",
            BindingSource::Default,
            0,
        )
        .with_enabled(false),
    );

    let conflicts = table.detect_conflicts();
    assert!(conflicts.iter().any(|c| {
        c.kind == ConflictKind::ExactDuplicate && c.severity == ConflictSeverity::Error
    }));
    assert!(
        conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::PrefixShadow)
    );
    assert!(
        conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::AncestorShadow)
    );
    assert!(
        conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::ConditionOverlap)
    );

    let summary = ConflictSummary::from_records(&conflicts);
    assert!(summary.has_blocking_conflicts());
    assert_eq!(summary.errors, 1);

    let for_disabled = table.detect_conflicts_for_binding("c_disabled");
    assert_eq!(for_disabled, Ok(Vec::new()));

    let _ = table.set_enabled("c_dup_2", false);
    let after_disable = table.detect_conflicts();
    let summary_after = ConflictSummary::from_records(&after_disable);
    assert!(!summary_after.has_blocking_conflicts());
}

#[test]
fn effective_bindings_and_error_messages_are_chinese() {
    let mut table = KeybindingTable::new(build_registry());
    let _ = table.add_binding(make_entry(
        "e_global",
        "cmd.g",
        vec![ctrl('G')],
        "global",
        BindingSource::User,
        100,
    ));
    let _ = table.add_binding(make_entry(
        "e_ws",
        "cmd.w",
        vec![ctrl('W')],
        "workspace",
        BindingSource::Default,
        0,
    ));
    let tags = BTreeSet::new();
    let eff = table.effective_bindings_for_context(&cid("workspace"), &tags);
    assert!(eff.is_ok());
    if let Ok(list) = eff {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].binding_id, "e_ws");
        assert_eq!(list[1].binding_id, "e_global");
    }

    let err = ChordSpecError::EmptySequence;
    assert_eq!(err.to_string(), "按键序列不能为空");
    assert!(table.remove_binding("e_ws"));
    assert!(!table.remove_binding("missing"));
}
