#[path = "../src/hotkey_chord_resolver/mod.rs"]
mod hotkey_chord_resolver;

use std::collections::BTreeMap;

use hotkey_chord_resolver::{
    BindingTarget, ChordConflict, ConflictKind, DEFAULT_CHORD_TIMEOUT_MS, GLOBAL_SCOPE,
    HOTKEY_CHORD_SCHEMA_VERSION, HOTKEY_CHORD_STORAGE_KEY, HotkeyBinding, HotkeyChordError,
    HotkeyChordResolver, KeyChord, KeyStroke, MAX_BINDINGS, MAX_CHORD_LEN, ModifierFlags,
    ResolveResult, detect_conflicts, normalize_key, normalize_scope,
};

fn build_binding(
    id: &str,
    scope: &str,
    priority: i32,
    chord_text: &str,
    target: BindingTarget,
    enabled: bool,
) -> Result<HotkeyBinding, HotkeyChordError> {
    Ok(HotkeyBinding {
        id: id.to_string(),
        scope: scope.to_string(),
        priority,
        chord: KeyChord::parse(chord_text)?,
        target,
        enabled,
    })
}

fn contains_han(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn modifier_flags_bitmask_and_alias_normalization() -> Result<(), HotkeyChordError> {
    assert_eq!(ModifierFlags::NONE.bits(), 0);
    assert!(ModifierFlags::NONE.is_empty());
    assert_eq!(ModifierFlags::ALL_MASK, 0b0000_1111);

    let truncated = ModifierFlags::from_bits_truncate(0b1111_0101);
    assert_eq!(truncated.bits(), 0b0000_0101);
    assert!(truncated.contains(ModifierFlags::CTRL));
    assert!(truncated.contains(ModifierFlags::ALT));
    assert!(!truncated.contains(ModifierFlags::SHIFT));
    assert!(!truncated.contains(ModifierFlags::META));

    let combined = ModifierFlags::META
        .union(ModifierFlags::ALT)
        .union(ModifierFlags::SHIFT)
        .union(ModifierFlags::CTRL);
    assert_eq!(combined.normalized().bits(), ModifierFlags::ALL_MASK);
    assert_eq!(
        combined.canonical_parts(),
        vec!["Ctrl", "Shift", "Alt", "Meta"]
    );

    assert_eq!(
        ModifierFlags::from_bits(0b0001_0000),
        Err(HotkeyChordError::InvalidModifierBits(0x10))
    );
    assert_eq!(
        ModifierFlags::from_bits(0b1000_0001),
        Err(HotkeyChordError::InvalidModifierBits(0x81))
    );

    assert_eq!(ModifierFlags::parse_token("ctrl"), Some(ModifierFlags::CTRL));
    assert_eq!(
        ModifierFlags::parse_token(" Control "),
        Some(ModifierFlags::CTRL)
    );
    assert_eq!(
        ModifierFlags::parse_token("SHIFT"),
        Some(ModifierFlags::SHIFT)
    );
    assert_eq!(ModifierFlags::parse_token("alt"), Some(ModifierFlags::ALT));
    assert_eq!(
        ModifierFlags::parse_token("Option"),
        Some(ModifierFlags::ALT)
    );
    assert_eq!(ModifierFlags::parse_token("opt"), Some(ModifierFlags::ALT));
    assert_eq!(ModifierFlags::parse_token("meta"), Some(ModifierFlags::META));
    assert_eq!(ModifierFlags::parse_token("cmd"), Some(ModifierFlags::META));
    assert_eq!(
        ModifierFlags::parse_token("Command"),
        Some(ModifierFlags::META)
    );
    assert_eq!(
        ModifierFlags::parse_token("super"),
        Some(ModifierFlags::META)
    );
    assert_eq!(ModifierFlags::parse_token("WIN"), Some(ModifierFlags::META));
    assert_eq!(ModifierFlags::parse_token("hyper"), None);
    assert_eq!(ModifierFlags::parse_token(""), None);

    Ok(())
}

#[test]
fn key_and_stroke_normalization_across_aliases_and_order() -> Result<(), HotkeyChordError> {
    assert_eq!(normalize_scope("  Piano_Roll ")?, "piano_roll");
    assert_eq!(normalize_scope("GLOBAL")?, GLOBAL_SCOPE);
    assert_eq!(normalize_scope("   "), Err(HotkeyChordError::EmptyScope));

    let alias_pairs = [
        ("esc", "escape"),
        ("ESC", "escape"),
        ("ret", "enter"),
        ("Return", "enter"),
        ("spc", "space"),
        ("Spacebar", "space"),
        ("del", "delete"),
        ("bs", "backspace"),
        ("left", "arrowleft"),
        ("right", "arrowright"),
        ("up", "arrowup"),
        ("down", "arrowdown"),
        ("pgup", "pageup"),
        ("pgdn", "pagedown"),
        ("plus", "+"),
        ("  F12 ", "f12"),
    ];
    for (raw, expected) in alias_pairs {
        assert_eq!(normalize_key(raw)?, expected);
    }

    assert_eq!(normalize_key(" \t "), Err(HotkeyChordError::EmptyKey));
    assert_eq!(
        normalize_key("a\u{0007}b"),
        Err(HotkeyChordError::InvalidKeyCharacter("a\u{0007}b".to_string()))
    );

    let left = KeyStroke::parse("win + opt + shift + control + pgdn")?;
    let right = KeyStroke::parse("Ctrl+Shift+Alt+Cmd+PageDown")?;
    assert_eq!(left, right);
    assert_eq!(left.canonical_string(), "Ctrl+Shift+Alt+Meta+pagedown");

    let plus_stroke = KeyStroke::parse("Control+plus")?;
    assert_eq!(plus_stroke.key, "+");
    assert_eq!(plus_stroke.canonical_string(), "Ctrl++");

    assert_eq!(KeyStroke::parse("   "), Err(HotkeyChordError::EmptyKey));
    assert_eq!(KeyStroke::parse("Ctrl+"), Err(HotkeyChordError::EmptyKey));
    assert_eq!(KeyStroke::parse("+S"), Err(HotkeyChordError::EmptyKey));
    assert_eq!(
        KeyStroke::parse("hyper+K"),
        Err(HotkeyChordError::UnknownModifier("hyper".to_string()))
    );

    let chord = KeyChord::parse("option+k  COMMAND+ret  ctrl+s")?;
    assert_eq!(chord.canonical_string(), "Alt+K Meta+enter Ctrl+S");
    assert_eq!(chord.strokes.len(), 3);
    assert_eq!(KeyChord::parse("   "), Err(HotkeyChordError::EmptyChordText));
    assert_eq!(
        KeyChord::new(Vec::new()),
        Err(HotkeyChordError::InvalidChordLength {
            actual: 0,
            max: MAX_CHORD_LEN,
        })
    );
    assert_eq!(
        KeyChord::parse("a b c d e"),
        Err(HotkeyChordError::InvalidChordLength {
            actual: 5,
            max: MAX_CHORD_LEN,
        })
    );

    Ok(())
}

#[test]
fn target_and_binding_normalization_validation() -> Result<(), HotkeyChordError> {
    let cmd = BindingTarget::Command("  edit.undo  ".to_string()).normalized()?;
    assert_eq!(cmd, BindingTarget::Command("edit.undo".to_string()));
    let mac = BindingTarget::Macro("  batch.bounce  ".to_string()).normalized()?;
    assert_eq!(mac, BindingTarget::Macro("batch.bounce".to_string()));
    assert_eq!(
        BindingTarget::Command("   ".to_string()).normalized(),
        Err(HotkeyChordError::EmptyTargetId)
    );
    assert_eq!(
        BindingTarget::Macro("\t".to_string()).normalized(),
        Err(HotkeyChordError::EmptyTargetId)
    );

    let empty_id = build_binding(
        "  ",
        "global",
        0,
        "Ctrl+A",
        BindingTarget::Command("edit.select_all".to_string()),
        true,
    )?;
    assert_eq!(empty_id.normalized(), Err(HotkeyChordError::EmptyBindingId));

    let raw = build_binding(
        "  bind_1  ",
        "  MIXER  ",
        7,
        "command+shift+spc",
        BindingTarget::Macro("  mixer.mute_all ".to_string()),
        true,
    )?;
    let normalized = raw.normalized()?;
    assert_eq!(normalized.id, "bind_1");
    assert_eq!(normalized.scope, "mixer");
    assert_eq!(normalized.priority, 7);
    assert_eq!(normalized.chord.canonical_string(), "Shift+Meta+space");
    assert_eq!(
        normalized.target,
        BindingTarget::Macro("mixer.mute_all".to_string())
    );

    Ok(())
}

#[test]
fn scope_and_priority_conflict_detection_matrix() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::new();
    resolver.insert_binding(build_binding(
        "z_exact",
        "ARRANGE",
        5,
        "Ctrl+D",
        BindingTarget::Command("clip.duplicate".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "a_exact",
        "arrange",
        10,
        "control+d",
        BindingTarget::Command("track.duplicate".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "a_long_chord",
        "global",
        1,
        "Ctrl+K Ctrl+U",
        BindingTarget::Command("edit.uncomment".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "z_short_chord",
        "GLOBAL",
        2,
        "control+k",
        BindingTarget::Command("edit.chord_menu".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "mixer_same_chord",
        "mixer",
        1,
        "Ctrl+D",
        BindingTarget::Command("mixer.duplicate_strip".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "mixer_longer_global_prefix",
        "mixer",
        1,
        "Ctrl+K Ctrl+U Ctrl+X",
        BindingTarget::Macro("mixer.macro".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "disabled_exact",
        "arrange",
        99,
        "Ctrl+D",
        BindingTarget::Command("noop".to_string()),
        false,
    )?)?;
    resolver.insert_binding(build_binding(
        "disabled_prefix",
        "arrange",
        99,
        "Ctrl+D Ctrl+Z",
        BindingTarget::Command("noop".to_string()),
        false,
    )?)?;

    let expected = vec![
        ChordConflict {
            kind: ConflictKind::Exact,
            scope: "arrange".to_string(),
            lhs_id: "a_exact".to_string(),
            rhs_id: "z_exact".to_string(),
        },
        ChordConflict {
            kind: ConflictKind::PrefixShadow,
            scope: "global".to_string(),
            lhs_id: "z_short_chord".to_string(),
            rhs_id: "a_long_chord".to_string(),
        },
    ];
    assert_eq!(resolver.detect_conflicts(), expected);
    assert_eq!(detect_conflicts(resolver.bindings()), expected);

    let mut clean_map = BTreeMap::new();
    clean_map.insert(
        "p1".to_string(),
        build_binding(
            "p1",
            "piano_roll",
            0,
            "Ctrl+K",
            BindingTarget::Command("piano.a".to_string()),
            true,
        )?
        .normalized()?,
    );
    clean_map.insert(
        "p2".to_string(),
        build_binding(
            "p2",
            "arrange",
            0,
            "Ctrl+K Ctrl+C",
            BindingTarget::Command("arrange.b".to_string()),
            true,
        )?
        .normalized()?,
    );
    assert!(detect_conflicts(&clean_map).is_empty());

    Ok(())
}

#[test]
fn scope_priority_and_exact_vs_prefix_arbitration() -> Result<(), HotkeyChordError> {
    let mut resolver = HotkeyChordResolver::with_timeout_ms(600)?;
    resolver.insert_binding(build_binding(
        "global_exact_high",
        "global",
        50,
        "Ctrl+K",
        BindingTarget::Command("global.k".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "piano_prefix_low",
        "piano_roll",
        1,
        "Ctrl+K Ctrl+N",
        BindingTarget::Command("piano.new_note".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "piano_prefix_tie_b",
        "piano_roll",
        1,
        "Ctrl+K Ctrl+M",
        BindingTarget::Command("piano.mute_note".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "piano_prefix_top",
        "piano_roll",
        10,
        "Ctrl+K Ctrl+Q",
        BindingTarget::Command("piano.quantize".to_string()),
        true,
    )?)?;

    let first = resolver.feed_stroke("PIANO_ROLL", KeyStroke::parse("control+k")?, 100)?;
    assert_eq!(
        first,
        ResolveResult::PendingPrefix {
            candidates: vec![
                "piano_prefix_top".to_string(),
                "piano_prefix_low".to_string(),
                "piano_prefix_tie_b".to_string(),
            ],
        }
    );
    assert_eq!(resolver.pending_buffer().len(), 1);

    let second = resolver.feed_stroke("piano_roll", KeyStroke::parse("ctrl+q")?, 700)?;
    assert_eq!(
        second,
        ResolveResult::Matched {
            binding_id: "piano_prefix_top".to_string(),
            target: BindingTarget::Command("piano.quantize".to_string()),
        }
    );
    assert!(resolver.pending_buffer().is_empty());

    resolver.insert_binding(build_binding(
        "mixer_exact_low",
        "mixer",
        0,
        "Ctrl+K",
        BindingTarget::Command("mixer.k".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "global_prefix_huge",
        "global",
        999,
        "Ctrl+K Ctrl+Z",
        BindingTarget::Command("global.kz".to_string()),
        true,
    )?)?;
    let mixer_hit = resolver.feed_stroke("mixer", KeyStroke::parse("Ctrl+K")?, 800)?;
    assert_eq!(
        mixer_hit,
        ResolveResult::Matched {
            binding_id: "mixer_exact_low".to_string(),
            target: BindingTarget::Command("mixer.k".to_string()),
        }
    );

    resolver.insert_binding(build_binding(
        "arrange_exact_tie",
        "arrange",
        20,
        "Ctrl+T",
        BindingTarget::Command("arrange.t".to_string()),
        true,
    )?)?;
    resolver.insert_binding(build_binding(
        "arrange_prefix_tie",
        "arrange",
        20,
        "Ctrl+T Ctrl+R",
        BindingTarget::Command("arrange.tr".to_string()),
        true,
    )?)?;
    let tie_result = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+T")?, 900)?;
    assert_eq!(
        tie_result,
        ResolveResult::PendingPrefix {
            candidates: vec!["arrange_prefix_tie".to_string()],
        }
    );

    let timed_out = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+R")?, 1501)?;
    assert_eq!(timed_out, ResolveResult::TimedOut);
    assert!(resolver.pending_buffer().is_empty());

    resolver.insert_binding(build_binding(
        "arrange_exact_wins",
        "arrange",
        25,
        "Ctrl+T",
        BindingTarget::Command("arrange.t_high".to_string()),
        true,
    )?)?;
    let exact_wins = resolver.feed_stroke("arrange", KeyStroke::parse("Ctrl+T")?, 1600)?;
    assert_eq!(
        exact_wins,
        ResolveResult::Matched {
            binding_id: "arrange_exact_wins".to_string(),
            target: BindingTarget::Command("arrange.t_high".to_string()),
        }
    );

    Ok(())
}

#[test]
fn resolver_state_machine_limits_and_crud() -> Result<(), HotkeyChordError> {
    let default_resolver = HotkeyChordResolver::default();
    assert_eq!(default_resolver.schema_version, HOTKEY_CHORD_SCHEMA_VERSION);
    assert_eq!(default_resolver.timeout_ms, DEFAULT_CHORD_TIMEOUT_MS);
    assert!(default_resolver.is_empty());
    assert_eq!(default_resolver.len(), 0);

    assert_eq!(
        HotkeyChordResolver::with_timeout_ms(0),
        Err(HotkeyChordError::InvalidTimeoutMs)
    );
    assert_eq!(
        HotkeyChordResolver::from_parts(0, BTreeMap::new()),
        Err(HotkeyChordError::InvalidTimeoutMs)
    );

    let mut resolver = HotkeyChordResolver::new();
    for idx in 0..MAX_BINDINGS {
        let binding = HotkeyBinding {
            id: format!("id_{idx:04}"),
            scope: GLOBAL_SCOPE.to_string(),
            priority: 0,
            chord: KeyChord::new(vec![KeyStroke::new(
                format!("k{idx}"),
                ModifierFlags::NONE,
            )?])?,
            target: BindingTarget::Command(format!("cmd.{idx}")),
            enabled: true,
        };
        resolver.insert_binding(binding)?;
    }
    assert_eq!(resolver.len(), MAX_BINDINGS);
    assert!(!resolver.is_empty());

    let replace_existing = build_binding(
        "  id_0000  ",
        "GLOBAL",
        5,
        "Ctrl+A",
        BindingTarget::Command("cmd.replaced".to_string()),
        true,
    )?;
    resolver.insert_binding(replace_existing)?;
    assert_eq!(resolver.len(), MAX_BINDINGS);
    assert_eq!(
        resolver.get_binding(" id_0000 ").map(|b| b.priority),
        Some(5)
    );

    let overflow = build_binding(
        "id_overflow",
        "global",
        0,
        "Ctrl+Z",
        BindingTarget::Command("cmd.overflow".to_string()),
        true,
    )?;
    assert_eq!(
        resolver.insert_binding(overflow),
        Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS })
    );

    assert!(resolver.remove_binding(" id_0000 "));
    assert!(!resolver.remove_binding("id_0000"));
    assert_eq!(resolver.len(), MAX_BINDINGS - 1);

    let mut overflow_map = BTreeMap::new();
    for idx in 0..=MAX_BINDINGS {
        let id = format!("m_{idx:04}");
        let binding = build_binding(
            &id,
            "global",
            0,
            "Ctrl+A",
            BindingTarget::Command("noop".to_string()),
            true,
        )?
        .normalized()?;
        overflow_map.insert(id, binding);
    }
    assert_eq!(
        HotkeyChordResolver::from_parts(500, overflow_map),
        Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS })
    );

    let mut seq_resolver = HotkeyChordResolver::new();
    seq_resolver.insert_binding(build_binding(
        "four_step",
        "global",
        0,
        "Ctrl+A Ctrl+B Ctrl+C Ctrl+D",
        BindingTarget::Command("four.step".to_string()),
        true,
    )?)?;
    assert!(matches!(
        seq_resolver.feed_stroke("global", KeyStroke::parse("Ctrl+A")?, 10)?,
        ResolveResult::PendingPrefix { .. }
    ));
    seq_resolver.reset_buffer();
    assert!(seq_resolver.pending_buffer().is_empty());
    assert_eq!(
        seq_resolver.feed_stroke("global", KeyStroke::parse("Ctrl+X")?, 20)?,
        ResolveResult::NoMatch
    );

    let short = KeyChord::parse("Ctrl+A")?;
    let long = KeyChord::parse("Ctrl+A Ctrl+B")?;
    assert!(short.is_strict_prefix_of(&long));
    assert!(!short.is_strict_prefix_of(&short));
    assert!(!long.is_strict_prefix_of(&short));
    assert!(!long.matches_prefix(&[]));
    assert!(long.matches_prefix(&short.strokes));
    assert!(!long.matches_prefix(&long.strokes));

    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_validation_errors() -> Result<(), HotkeyChordError> {
    let mut first = HotkeyChordResolver::with_timeout_ms(850)?;
    first.insert_binding(build_binding(
        "cmd_z",
        "global",
        10,
        "Ctrl+Z",
        BindingTarget::Command("edit.undo".to_string()),
        true,
    )?)?;
    first.insert_binding(build_binding(
        "macro_a",
        "mixer",
        25,
        "Alt+M Ctrl+Shift+Return",
        BindingTarget::Macro("mixer.render".to_string()),
        false,
    )?)?;

    let mut second = HotkeyChordResolver::with_timeout_ms(850)?;
    second.insert_binding(build_binding(
        "  macro_a ",
        " MIXER ",
        25,
        "opt+m shift+control+enter",
        BindingTarget::Macro(" mixer.render ".to_string()),
        false,
    )?)?;
    second.insert_binding(build_binding(
        "cmd_z",
        "GLOBAL",
        10,
        "control+z",
        BindingTarget::Command("edit.undo".to_string()),
        true,
    )?)?;

    let _ = second.feed_stroke("mixer", KeyStroke::parse("Alt+M")?, 100)?;
    let j1 = first.to_json()?;
    let j2 = second.to_json()?;
    assert_eq!(j1, j2);
    assert!(j1.contains("\"schema_version\": 1"));
    assert!(j1.contains(HOTKEY_CHORD_STORAGE_KEY));

    let restored = HotkeyChordResolver::from_json(&j1)?;
    assert_eq!(restored.schema_version, HOTKEY_CHORD_SCHEMA_VERSION);
    assert_eq!(restored.timeout_ms, 850);
    assert!(restored.pending_buffer().is_empty());
    assert_eq!(restored.len(), 2);
    assert_eq!(restored.to_json()?, j1);

    let wrong_version = j1.replace("\"schema_version\": 1", "\"schema_version\": 2");
    assert_eq!(
        HotkeyChordResolver::from_json(&wrong_version),
        Err(HotkeyChordError::SchemaVersionMismatch {
            expected: HOTKEY_CHORD_SCHEMA_VERSION,
            actual: 2,
        })
    );

    let wrong_key = j1.replace(HOTKEY_CHORD_STORAGE_KEY, "invalid_storage_key");
    assert_eq!(
        HotkeyChordResolver::from_json(&wrong_key),
        Err(HotkeyChordError::StorageKeyMismatch {
            expected: HOTKEY_CHORD_STORAGE_KEY.to_string(),
            actual: "invalid_storage_key".to_string(),
        })
    );

    let zero_timeout = j1.replace("\"timeout_ms\": 850", "\"timeout_ms\": 0");
    assert_eq!(
        HotkeyChordResolver::from_json(&zero_timeout),
        Err(HotkeyChordError::InvalidTimeoutMs)
    );

    let duplicate_json = format!(
        r#"{{"schema_version":{HOTKEY_CHORD_SCHEMA_VERSION},"storage_key":"{HOTKEY_CHORD_STORAGE_KEY}","timeout_ms":500,"bindings":[{{"id":"dup","scope":"global","priority":0,"chord":{{"strokes":[{{"key":"a","modifiers":0}}]}},"target":{{"Command":"cmd.one"}},"enabled":true}},{{"id":" dup ","scope":"global","priority":1,"chord":{{"strokes":[{{"key":"b","modifiers":0}}]}},"target":{{"Command":"cmd.two"}},"enabled":true}}]}}"#
    );
    assert_eq!(
        HotkeyChordResolver::from_json(&duplicate_json),
        Err(HotkeyChordError::DuplicateBindingId("dup".to_string()))
    );

    let malformed = HotkeyChordResolver::from_json("{invalid-json");
    assert!(matches!(malformed, Err(HotkeyChordError::Serialization(_))));

    Ok(())
}

#[test]
fn all_error_variants_render_simplified_chinese_messages() {
    let cases = [
        (
            HotkeyChordError::EmptyBindingId,
            "快捷键绑定编号不能为空",
        ),
        (HotkeyChordError::EmptyScope, "快捷键作用域不能为空"),
        (HotkeyChordError::EmptyKey, "按键名称不能为空"),
        (
            HotkeyChordError::InvalidKeyCharacter("x".to_string()),
            "非法控制字符：x",
        ),
        (HotkeyChordError::InvalidModifierBits(0x81), "0x81"),
        (
            HotkeyChordError::UnknownModifier("hyper".to_string()),
            "无法解析修饰键令牌：hyper",
        ),
        (HotkeyChordError::EmptyChordText, "按键和弦字符串不能为空"),
        (
            HotkeyChordError::InvalidChordLength { actual: 5, max: 4 },
            "实际 5，允许范围 1..=4",
        ),
        (HotkeyChordError::EmptyTargetId, "绑定目标编号不能为空"),
        (
            HotkeyChordError::TooManyBindings { max: 1024 },
            "已达上限 1024",
        ),
        (
            HotkeyChordError::DuplicateBindingId("dup_id".to_string()),
            "重复的快捷键绑定编号：dup_id",
        ),
        (HotkeyChordError::InvalidTimeoutMs, "必须大于 0 毫秒"),
        (
            HotkeyChordError::SchemaVersionMismatch {
                expected: 1,
                actual: 9,
            },
            "期望 1，实际 9",
        ),
        (
            HotkeyChordError::StorageKeyMismatch {
                expected: "a".to_string(),
                actual: "b".to_string(),
            },
            "期望 a，实际 b",
        ),
        (
            HotkeyChordError::Serialization("语法错误".to_string()),
            "JSON 序列化或反序列化失败：语法错误",
        ),
    ];

    for (err, expected_fragment) in cases {
        let message = err.to_string();
        assert!(contains_han(&message));
        assert!(message.contains(expected_fragment));
    }
}
