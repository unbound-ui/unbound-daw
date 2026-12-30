use std::collections::BTreeSet;

use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::{PresetCatalog, PresetKind, PresetSummary};

use crate::views::command_palette::copy::{
    COPY_CMD_OPEN_ASSET_RELOCATOR, COPY_CMD_OPEN_ASSET_RELOCATOR_DESC, COPY_CMD_OPEN_CHEATSHEET,
    COPY_CMD_OPEN_CHEATSHEET_DESC, COPY_CMD_OPEN_COLLAB_REVIEW, COPY_CMD_OPEN_COLLAB_REVIEW_DESC,
    COPY_CMD_OPEN_HARDWARE_PREFS, COPY_CMD_OPEN_HARDWARE_PREFS_DESC, COPY_CMD_OPEN_MASTERING_RACK,
    COPY_CMD_OPEN_MASTERING_RACK_DESC, COPY_CMD_OPEN_PALETTE, COPY_CMD_OPEN_PALETTE_DESC,
    COPY_CMD_OPEN_PERF_EXPORT, COPY_CMD_OPEN_PERF_EXPORT_DESC, COPY_CMD_OPEN_PRESET_BROWSER,
    COPY_CMD_OPEN_PRESET_BROWSER_DESC, COPY_CMD_OPEN_PROJECT_ARCHIVE,
    COPY_CMD_OPEN_PROJECT_ARCHIVE_DESC, COPY_CMD_OPEN_SAMPLER_MATRIX,
    COPY_CMD_OPEN_SAMPLER_MATRIX_DESC, COPY_CMD_OPEN_STREAMING_DELIVERY,
    COPY_CMD_OPEN_STREAMING_DELIVERY_DESC, COPY_CMD_TOGGLE_BOTTOM_DRAWER,
    COPY_CMD_TOGGLE_BOTTOM_DRAWER_DESC, COPY_CMD_TOGGLE_RIGHT_INSPECTOR,
    COPY_CMD_TOGGLE_RIGHT_INSPECTOR_DESC, COPY_CMD_TOGGLE_TEMPO_TRACK,
    COPY_CMD_TOGGLE_TEMPO_TRACK_DESC, COPY_CMD_TOGGLE_THEME, COPY_CMD_TOGGLE_THEME_DESC,
    COPY_PRESET_KIND_DRUM, COPY_PRESET_KIND_MASTERING, COPY_PRESET_KIND_SYNTH,
    COPY_SUBTITLE_EDITING, COPY_SUBTITLE_PROJECT, COPY_SUBTITLE_TRACK_JUMP,
    COPY_SUBTITLE_TRACK_MUTE, COPY_SUBTITLE_TRACK_SOLO, COPY_SUBTITLE_TRANSPORT,
    COPY_SUBTITLE_VIEW, COPY_TRACK_STATE_ACTIVE, COPY_TRACK_STATE_MUTED, COPY_TRACK_STATE_SOLO,
    format_preset_load_title, format_preset_subtitle, format_track_jump_title,
    format_track_mute_title, format_track_solo_title,
};
use crate::views::command_palette::types::{
    CheatsheetCategory, CheatsheetEntry, CommandCategory, CommandEntry, CommandPaletteTarget,
};
use crate::views::shortcuts::{DEFAULT_DAW_SHORTCUTS, ShortcutCommand};

pub fn build_command_registry(
    project: Option<&Project>,
    presets: &[PresetSummary],
) -> Vec<CommandEntry> {
    let mut entries = build_global_commands();
    if let Some(proj) = project {
        entries.extend(build_track_commands(proj));
    }
    entries.extend(build_preset_commands(presets));
    entries
}

pub fn build_default_command_registry() -> Vec<CommandEntry> {
    let presets = default_builtin_presets();
    build_command_registry(None, &presets)
}

pub fn default_builtin_presets() -> Vec<PresetSummary> {
    PresetCatalog::with_builtins()
        .map(|catalog| catalog.list_all())
        .unwrap_or_default()
}

pub fn build_cheatsheet_entries() -> Vec<CheatsheetEntry> {
    let mut items: Vec<CheatsheetEntry> = Vec::with_capacity(DEFAULT_DAW_SHORTCUTS.len() + 2);

    for (idx, binding) in DEFAULT_DAW_SHORTCUTS.iter().enumerate() {
        let category = classify_cheatsheet_category(binding.command);
        let mut keywords = shortcut_keywords(binding.command);
        keywords.push(binding.key_hint.to_string());
        items.push(CheatsheetEntry {
            id: format!("shortcut_default_{idx}"),
            label: binding.label.to_string(),
            key_hint: binding.key_hint.to_string(),
            category,
            keywords,
        });
    }

    items.push(CheatsheetEntry {
        id: "shortcut_m5_command_palette".to_string(),
        label: COPY_CMD_OPEN_PALETTE.to_string(),
        key_hint: "Ctrl+K".to_string(),
        category: CheatsheetCategory::ViewWorkspace,
        keywords: vec![
            "command".to_string(),
            "palette".to_string(),
            "search".to_string(),
            "Ctrl+K".to_string(),
            "命令面板".to_string(),
            "搜索".to_string(),
        ],
    });

    items.push(CheatsheetEntry {
        id: "shortcut_m5_cheatsheet".to_string(),
        label: COPY_CMD_OPEN_CHEATSHEET.to_string(),
        key_hint: "F1 / ?".to_string(),
        category: CheatsheetCategory::ViewWorkspace,
        keywords: vec![
            "shortcut".to_string(),
            "cheatsheet".to_string(),
            "help".to_string(),
            "F1".to_string(),
            "快捷键".to_string(),
            "速查".to_string(),
        ],
    });

    items
}

fn build_global_commands() -> Vec<CommandEntry> {
    let mut entries: Vec<CommandEntry> = Vec::new();
    let mut seen_commands: BTreeSet<String> = BTreeSet::new();

    for binding in DEFAULT_DAW_SHORTCUTS {
        let id = shortcut_command_id(binding.command).to_string();
        if !seen_commands.insert(id.clone()) {
            continue;
        }
        let category = classify_command_category(binding.command);
        let subtitle = shortcut_subtitle(category).to_string();
        let mut keywords = shortcut_keywords(binding.command);
        keywords.push(binding.key_hint.to_string());
        let recommended = matches!(
            binding.command,
            ShortcutCommand::TogglePlayStop
                | ShortcutCommand::ToggleRecord
                | ShortcutCommand::SaveProjectDialog
                | ShortcutCommand::ExportWavDialog
                | ShortcutCommand::Undo
        );
        entries.push(CommandEntry {
            id,
            title: binding.label.to_string(),
            subtitle,
            category,
            keywords,
            shortcut_hint: Some(binding.key_hint.to_string()),
            target: CommandPaletteTarget::Shortcut(binding.command),
            recommended,
        });
    }

    entries.extend([
        CommandEntry {
            id: "cmd_open_cheatsheet".to_string(),
            title: COPY_CMD_OPEN_CHEATSHEET.to_string(),
            subtitle: COPY_CMD_OPEN_CHEATSHEET_DESC.to_string(),
            category: CommandCategory::Help,
            keywords: vec![
                "shortcut".to_string(),
                "cheatsheet".to_string(),
                "keys".to_string(),
                "help".to_string(),
                "快捷键".to_string(),
                "速查".to_string(),
                "F1".to_string(),
            ],
            shortcut_hint: Some("F1 / ?".to_string()),
            target: CommandPaletteTarget::OpenShortcutCheatsheet,
            recommended: true,
        },
        CommandEntry {
            id: "cmd_toggle_theme".to_string(),
            title: COPY_CMD_TOGGLE_THEME.to_string(),
            subtitle: COPY_CMD_TOGGLE_THEME_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "theme".to_string(),
                "dark".to_string(),
                "light".to_string(),
                "主题".to_string(),
                "深色".to_string(),
                "浅色".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleTheme,
            recommended: true,
        },
        CommandEntry {
            id: "cmd_toggle_bottom_drawer".to_string(),
            title: COPY_CMD_TOGGLE_BOTTOM_DRAWER.to_string(),
            subtitle: COPY_CMD_TOGGLE_BOTTOM_DRAWER_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "drawer".to_string(),
                "bottom".to_string(),
                "panel".to_string(),
                "抽屉".to_string(),
                "底部".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleBottomDrawer,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_toggle_right_inspector".to_string(),
            title: COPY_CMD_TOGGLE_RIGHT_INSPECTOR.to_string(),
            subtitle: COPY_CMD_TOGGLE_RIGHT_INSPECTOR_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "inspector".to_string(),
                "meter".to_string(),
                "right".to_string(),
                "检查栏".to_string(),
                "电平".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleRightInspector,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_toggle_tempo_track".to_string(),
            title: COPY_CMD_TOGGLE_TEMPO_TRACK.to_string(),
            subtitle: COPY_CMD_TOGGLE_TEMPO_TRACK_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "tempo".to_string(),
                "BPM".to_string(),
                "速度".to_string(),
                "曲速".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleTempoTrack,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_preset_browser".to_string(),
            title: COPY_CMD_OPEN_PRESET_BROWSER.to_string(),
            subtitle: COPY_CMD_OPEN_PRESET_BROWSER_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "preset".to_string(),
                "browser".to_string(),
                "library".to_string(),
                "预设".to_string(),
                "音色库".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenPresetBrowser,
            recommended: true,
        },
        CommandEntry {
            id: "cmd_open_mastering_rack".to_string(),
            title: COPY_CMD_OPEN_MASTERING_RACK.to_string(),
            subtitle: COPY_CMD_OPEN_MASTERING_RACK_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "mastering".to_string(),
                "rack".to_string(),
                "eq".to_string(),
                "母带".to_string(),
                "均衡".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenMasteringRack,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_sampler_matrix".to_string(),
            title: COPY_CMD_OPEN_SAMPLER_MATRIX.to_string(),
            subtitle: COPY_CMD_OPEN_SAMPLER_MATRIX_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "sampler".to_string(),
                "drum".to_string(),
                "pad".to_string(),
                "鼓组".to_string(),
                "采样".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenSamplerMatrix,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_perf_export".to_string(),
            title: COPY_CMD_OPEN_PERF_EXPORT.to_string(),
            subtitle: COPY_CMD_OPEN_PERF_EXPORT_DESC.to_string(),
            category: CommandCategory::ProjectExport,
            keywords: vec![
                "export".to_string(),
                "performance".to_string(),
                "render".to_string(),
                "导出".to_string(),
                "性能".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenPerfExportHud,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_hardware_prefs".to_string(),
            title: COPY_CMD_OPEN_HARDWARE_PREFS.to_string(),
            subtitle: COPY_CMD_OPEN_HARDWARE_PREFS_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "hardware".to_string(),
                "audio".to_string(),
                "device".to_string(),
                "midi".to_string(),
                "buffer".to_string(),
                "硬件".to_string(),
                "音频设备".to_string(),
                "采样率".to_string(),
                "偏好设置".to_string(),
            ],
            shortcut_hint: Some("Ctrl+,".to_string()),
            target: CommandPaletteTarget::OpenHardwarePrefs,
            recommended: true,
        },
        CommandEntry {
            id: "cmd_open_project_archive".to_string(),
            title: COPY_CMD_OPEN_PROJECT_ARCHIVE.to_string(),
            subtitle: COPY_CMD_OPEN_PROJECT_ARCHIVE_DESC.to_string(),
            category: CommandCategory::ProjectExport,
            keywords: vec![
                "archive".to_string(),
                "bundle".to_string(),
                "collect".to_string(),
                "metadata".to_string(),
                "归档".to_string(),
                "打包".to_string(),
                "工程信息".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenProjectArchive,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_asset_relocator".to_string(),
            title: COPY_CMD_OPEN_ASSET_RELOCATOR.to_string(),
            subtitle: COPY_CMD_OPEN_ASSET_RELOCATOR_DESC.to_string(),
            category: CommandCategory::ProjectExport,
            keywords: vec![
                "relocate".to_string(),
                "missing".to_string(),
                "asset".to_string(),
                "缺失素材".to_string(),
                "重定位".to_string(),
                "修复引用".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenAssetRelocator,
            recommended: false,
        },
        CommandEntry {
            id: "cmd_open_streaming_delivery".to_string(),
            title: COPY_CMD_OPEN_STREAMING_DELIVERY.to_string(),
            subtitle: COPY_CMD_OPEN_STREAMING_DELIVERY_DESC.to_string(),
            category: CommandCategory::ProjectExport,
            keywords: vec![
                "delivery".to_string(),
                "streaming".to_string(),
                "lufs".to_string(),
                "master".to_string(),
                "stems".to_string(),
                "流媒体".to_string(),
                "成品交付".to_string(),
                "分轨导出".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenStreamingDelivery,
            recommended: true,
        },
        CommandEntry {
            id: "cmd_open_collab_proposal_review".to_string(),
            title: COPY_CMD_OPEN_COLLAB_REVIEW.to_string(),
            subtitle: COPY_CMD_OPEN_COLLAB_REVIEW_DESC.to_string(),
            category: CommandCategory::ViewWorkspace,
            keywords: vec![
                "collab".to_string(),
                "proposal".to_string(),
                "review".to_string(),
                "diff".to_string(),
                "audition".to_string(),
                "方案审阅".to_string(),
                "协同".to_string(),
                "对比试听".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::OpenCollabProposalReview,
            recommended: false,
        },
    ]);

    let _ = COPY_CMD_OPEN_PALETTE_DESC;
    entries
}

fn build_track_commands(project: &Project) -> Vec<CommandEntry> {
    let mut entries = Vec::with_capacity(project.tracks.len() * 3);
    for (&track_id, track) in &project.tracks {
        let name = track.name.as_str();
        let state_label = if track.solo {
            COPY_TRACK_STATE_SOLO
        } else if track.mute {
            COPY_TRACK_STATE_MUTED
        } else {
            COPY_TRACK_STATE_ACTIVE
        };

        entries.push(CommandEntry {
            id: format!("track_select_{}", track_id.get()),
            title: format_track_jump_title(name),
            subtitle: format!("{COPY_SUBTITLE_TRACK_JUMP} · {state_label}"),
            category: CommandCategory::Tracks,
            keywords: vec![
                name.to_string(),
                "track".to_string(),
                "jump".to_string(),
                "轨道".to_string(),
                "跳转".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::SelectTrack { track_id },
            recommended: false,
        });

        entries.push(CommandEntry {
            id: format!("track_mute_{}", track_id.get()),
            title: format_track_mute_title(name, track.mute),
            subtitle: COPY_SUBTITLE_TRACK_MUTE.to_string(),
            category: CommandCategory::Tracks,
            keywords: vec![
                name.to_string(),
                "mute".to_string(),
                "静音".to_string(),
                "轨道".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleTrackMute { track_id },
            recommended: false,
        });

        entries.push(CommandEntry {
            id: format!("track_solo_{}", track_id.get()),
            title: format_track_solo_title(name, track.solo),
            subtitle: COPY_SUBTITLE_TRACK_SOLO.to_string(),
            category: CommandCategory::Tracks,
            keywords: vec![
                name.to_string(),
                "solo".to_string(),
                "独奏".to_string(),
                "轨道".to_string(),
            ],
            shortcut_hint: None,
            target: CommandPaletteTarget::ToggleTrackSolo { track_id },
            recommended: false,
        });
    }
    entries
}

fn build_preset_commands(presets: &[PresetSummary]) -> Vec<CommandEntry> {
    let mut entries = Vec::with_capacity(presets.len());
    for preset in presets {
        let kind_label = preset_kind_label(preset.kind);
        let mut keywords: Vec<String> = vec![
            preset.id.as_str().to_string(),
            preset.name.as_str().to_string(),
            kind_label.to_string(),
            preset.author.as_str().to_string(),
            "preset".to_string(),
            "预设".to_string(),
        ];
        for tag in &preset.tags {
            keywords.push(tag.as_str().to_string());
        }

        entries.push(CommandEntry {
            id: format!("preset_load_{}", preset.id.as_str()),
            title: format_preset_load_title(preset.name.as_str()),
            subtitle: format_preset_subtitle(kind_label, preset.author.as_str()),
            category: CommandCategory::Presets,
            keywords,
            shortcut_hint: None,
            target: CommandPaletteTarget::LoadPreset {
                preset_id: preset.id.as_str().to_string(),
            },
            recommended: false,
        });
    }
    entries
}

fn preset_kind_label(kind: PresetKind) -> &'static str {
    match kind {
        PresetKind::SynthPatch => COPY_PRESET_KIND_SYNTH,
        PresetKind::DrumSamplerKit => COPY_PRESET_KIND_DRUM,
        PresetKind::MasteringChain => COPY_PRESET_KIND_MASTERING,
    }
}

fn shortcut_command_id(command: ShortcutCommand) -> &'static str {
    match command {
        ShortcutCommand::TogglePlayStop => "cmd_toggle_play_stop",
        ShortcutCommand::ToggleWorkspaceViewMode => "cmd_toggle_workspace_view_mode",
        ShortcutCommand::StopTransport => "cmd_stop_transport",
        ShortcutCommand::ToggleRecord => "cmd_toggle_record",
        ShortcutCommand::ToggleLoop => "cmd_toggle_loop",
        ShortcutCommand::ToggleAutomationOverlay => "cmd_toggle_automation_overlay",
        ShortcutCommand::ToggleSnapToGrid => "cmd_toggle_snap_to_grid",
        ShortcutCommand::SplitAtPlayhead => "cmd_split_at_playhead",
        ShortcutCommand::DuplicateClip => "cmd_duplicate_clip",
        ShortcutCommand::OpenCommandPalette => "cmd_open_command_palette",
        ShortcutCommand::OpenShortcutCheatsheet => "cmd_open_shortcut_cheatsheet",
        ShortcutCommand::ZoomReset => "cmd_zoom_reset",
        ShortcutCommand::RenameSelection => "cmd_rename_selection",
        ShortcutCommand::Undo => "cmd_undo",
        ShortcutCommand::Redo => "cmd_redo",
        ShortcutCommand::ZoomInTimeline => "cmd_zoom_in_timeline",
        ShortcutCommand::ZoomOutTimeline => "cmd_zoom_out_timeline",
        ShortcutCommand::SelectDrawerTab(0) => "cmd_drawer_piano_roll",
        ShortcutCommand::SelectDrawerTab(1) => "cmd_drawer_mixer",
        ShortcutCommand::SelectDrawerTab(2) => "cmd_drawer_whitebox",
        ShortcutCommand::SelectDrawerTab(_) => "cmd_drawer_sound_match",
        ShortcutCommand::DeleteSelection => "cmd_delete_selection",
        ShortcutCommand::OpenProjectDialog => "cmd_open_project",
        ShortcutCommand::SaveProjectDialog => "cmd_save_project",
        ShortcutCommand::ImportMidiDialog => "cmd_import_midi",
        ShortcutCommand::ImportAudioDialog => "cmd_import_audio",
        ShortcutCommand::ExportWavDialog => "cmd_export_wav",
        ShortcutCommand::CancelActiveEdit => "cmd_cancel_active_edit",
    }
}

fn classify_command_category(command: ShortcutCommand) -> CommandCategory {
    match command {
        ShortcutCommand::TogglePlayStop
        | ShortcutCommand::StopTransport
        | ShortcutCommand::ToggleRecord
        | ShortcutCommand::ToggleLoop => CommandCategory::Transport,
        ShortcutCommand::Undo
        | ShortcutCommand::Redo
        | ShortcutCommand::ToggleSnapToGrid
        | ShortcutCommand::SplitAtPlayhead
        | ShortcutCommand::DuplicateClip
        | ShortcutCommand::RenameSelection
        | ShortcutCommand::DeleteSelection
        | ShortcutCommand::CancelActiveEdit => CommandCategory::Editing,
        ShortcutCommand::ToggleAutomationOverlay
        | ShortcutCommand::ToggleWorkspaceViewMode
        | ShortcutCommand::ZoomInTimeline
        | ShortcutCommand::ZoomOutTimeline
        | ShortcutCommand::ZoomReset
        | ShortcutCommand::OpenCommandPalette
        | ShortcutCommand::SelectDrawerTab(_) => CommandCategory::ViewWorkspace,
        ShortcutCommand::OpenShortcutCheatsheet => CommandCategory::Help,
        ShortcutCommand::OpenProjectDialog
        | ShortcutCommand::SaveProjectDialog
        | ShortcutCommand::ImportMidiDialog
        | ShortcutCommand::ImportAudioDialog
        | ShortcutCommand::ExportWavDialog => CommandCategory::ProjectExport,
    }
}

fn classify_cheatsheet_category(command: ShortcutCommand) -> CheatsheetCategory {
    match command {
        ShortcutCommand::TogglePlayStop
        | ShortcutCommand::StopTransport
        | ShortcutCommand::ToggleRecord
        | ShortcutCommand::ToggleLoop => CheatsheetCategory::TransportRecording,
        ShortcutCommand::Undo
        | ShortcutCommand::Redo
        | ShortcutCommand::ToggleSnapToGrid
        | ShortcutCommand::SplitAtPlayhead
        | ShortcutCommand::DuplicateClip
        | ShortcutCommand::RenameSelection
        | ShortcutCommand::DeleteSelection
        | ShortcutCommand::CancelActiveEdit => CheatsheetCategory::ArrangeEditing,
        ShortcutCommand::ToggleAutomationOverlay
        | ShortcutCommand::ToggleWorkspaceViewMode
        | ShortcutCommand::ZoomInTimeline
        | ShortcutCommand::ZoomOutTimeline
        | ShortcutCommand::ZoomReset
        | ShortcutCommand::OpenCommandPalette
        | ShortcutCommand::OpenShortcutCheatsheet
        | ShortcutCommand::SelectDrawerTab(_) => CheatsheetCategory::ViewWorkspace,
        ShortcutCommand::OpenProjectDialog
        | ShortcutCommand::SaveProjectDialog
        | ShortcutCommand::ImportMidiDialog
        | ShortcutCommand::ImportAudioDialog
        | ShortcutCommand::ExportWavDialog => CheatsheetCategory::ProjectExport,
    }
}

fn shortcut_subtitle(category: CommandCategory) -> &'static str {
    match category {
        CommandCategory::Transport => COPY_SUBTITLE_TRANSPORT,
        CommandCategory::Editing => COPY_SUBTITLE_EDITING,
        CommandCategory::ViewWorkspace => COPY_SUBTITLE_VIEW,
        CommandCategory::ProjectExport => COPY_SUBTITLE_PROJECT,
        CommandCategory::Tracks => COPY_SUBTITLE_TRACK_JUMP,
        CommandCategory::Presets => COPY_CMD_OPEN_PRESET_BROWSER_DESC,
        CommandCategory::Help => COPY_CMD_OPEN_CHEATSHEET_DESC,
    }
}

fn shortcut_keywords(command: ShortcutCommand) -> Vec<String> {
    let raw: &[&str] = match command {
        ShortcutCommand::TogglePlayStop => &["play", "pause", "transport", "播放", "暂停"],
        ShortcutCommand::ToggleWorkspaceViewMode => {
            &["tab", "session", "arrangement", "编曲", "演奏"]
        }
        ShortcutCommand::StopTransport => &["stop", "transport", "停止"],
        ShortcutCommand::ToggleRecord => &["record", "rec", "录谱", "录音"],
        ShortcutCommand::ToggleLoop => &["loop", "cycle", "循环"],
        ShortcutCommand::ToggleAutomationOverlay => &["automation", "curve", "自动化", "曲线"],
        ShortcutCommand::ToggleSnapToGrid => &["snap", "grid", "网格", "吸附"],
        ShortcutCommand::SplitAtPlayhead => &["split", "cut", "clip", "切分", "片段"],
        ShortcutCommand::DuplicateClip => &["duplicate", "copy", "clip", "复制", "片段"],
        ShortcutCommand::OpenCommandPalette => &["palette", "command", "search", "命令", "搜索"],
        ShortcutCommand::OpenShortcutCheatsheet => &["cheatsheet", "shortcut", "help", "快捷键"],
        ShortcutCommand::ZoomReset => &["zoom", "reset", "fit", "缩放", "重置"],
        ShortcutCommand::RenameSelection => &["rename", "name", "重命名"],
        ShortcutCommand::Undo => &["undo", "撤销"],
        ShortcutCommand::Redo => &["redo", "重做"],
        ShortcutCommand::ZoomInTimeline => &["zoom", "in", "timeline", "放大", "时间轴"],
        ShortcutCommand::ZoomOutTimeline => &["zoom", "out", "timeline", "缩小", "时间轴"],
        ShortcutCommand::SelectDrawerTab(0) => &["piano", "roll", "MIDI", "钢琴卷帘"],
        ShortcutCommand::SelectDrawerTab(1) => &["mixer", "console", "混音台"],
        ShortcutCommand::SelectDrawerTab(2) => &["synth", "whitebox", "白盒", "参数"],
        ShortcutCommand::SelectDrawerTab(_) => &["match", "sound", "音色匹配"],
        ShortcutCommand::DeleteSelection => &["delete", "remove", "删除"],
        ShortcutCommand::OpenProjectDialog => &["open", "project", "打开", "工程"],
        ShortcutCommand::SaveProjectDialog => &["save", "project", "保存", "工程"],
        ShortcutCommand::ImportMidiDialog => &["import", "MIDI", "导入", "乐谱"],
        ShortcutCommand::ImportAudioDialog => &["import", "audio", "WAV", "导入", "音频"],
        ShortcutCommand::ExportWavDialog => &["export", "WAV", "render", "导出", "音频"],
        ShortcutCommand::CancelActiveEdit => &["cancel", "escape", "取消"],
    };
    raw.iter().map(|s| (*s).to_string()).collect()
}
