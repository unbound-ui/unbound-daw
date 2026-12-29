use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::{PresetCatalog, PresetKind};
use unbound_ui::theme::ThemeKind;

use crate::views::command_palette::copy::shortcut_category_label;
use crate::views::command_palette::fuzzy::{
    compute_title_highlights, parse_prefix, score_entry_fast,
};
use crate::views::command_palette::types::{
    CommandCategory, CommandEntry, CommandMatch, CommandPaletteTarget, ShortcutCategory,
    ShortcutCheatsheetItem,
};
use crate::views::shortcuts::{DEFAULT_DAW_SHORTCUTS, ShortcutCommand};

#[derive(Debug, Clone, Default)]
pub struct CommandRegistry {
    entries: Vec<CommandEntry>,
}

impl CommandRegistry {
    pub fn new(entries: Vec<CommandEntry>) -> Self {
        Self { entries }
    }

    pub fn from_sources(project: Option<&Project>, catalog: Option<&PresetCatalog>) -> Self {
        let mut entries = Vec::with_capacity(64);
        push_global_commands(&mut entries);
        if let Some(proj) = project {
            push_project_tracks(&mut entries, proj);
        }
        if let Some(cat) = catalog {
            push_presets(&mut entries, cat);
        }
        push_shortcut_entries(&mut entries);
        Self { entries }
    }

    pub fn with_builtins(project: Option<&Project>) -> Self {
        let catalog = PresetCatalog::with_builtins().ok();
        Self::from_sources(project, catalog.as_ref())
    }

    pub fn entries(&self) -> &[CommandEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&CommandEntry> {
        self.entries.get(index)
    }

    pub fn search(
        &self,
        raw_query: &str,
        mru_ids: &[String],
        max_results: usize,
    ) -> Vec<CommandMatch> {
        let (prefix, stripped) = parse_prefix(raw_query);
        let query_lower = stripped.to_lowercase();
        let tokens: Vec<&str> = query_lower
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .collect();
        let is_empty = tokens.is_empty();
        let mut matches = Vec::with_capacity(max_results.min(self.entries.len()));

        for (idx, entry) in self.entries.iter().enumerate() {
            if !prefix.matches_category(entry.category) {
                continue;
            }
            let mru_rank = if mru_ids.is_empty() {
                None
            } else {
                mru_ids.iter().position(|id| id == &entry.id)
            };
            if is_empty && mru_rank.is_none() && !entry.recommended {
                continue;
            }
            if let Some(score) = score_entry_fast(
                &entry.title_lower,
                &entry.subtitle_lower,
                &entry.keywords_lower,
                &tokens,
                entry.recommended,
                mru_rank,
            ) {
                matches.push(CommandMatch {
                    entry_index: idx,
                    score,
                    title_highlights: Vec::new(),
                    matched_via_mru: mru_rank.is_some(),
                });
            }
        }

        if is_empty && matches.is_empty() {
            for (idx, entry) in self.entries.iter().enumerate() {
                if !prefix.matches_category(entry.category) {
                    continue;
                }
                matches.push(CommandMatch {
                    entry_index: idx,
                    score: 0,
                    title_highlights: Vec::new(),
                    matched_via_mru: false,
                });
                if matches.len() >= max_results {
                    break;
                }
            }
        }

        let cmp = |a: &CommandMatch, b: &CommandMatch| {
            b.score
                .cmp(&a.score)
                .then_with(|| {
                    self.entries[a.entry_index]
                        .category
                        .cmp(&self.entries[b.entry_index].category)
                })
                .then_with(|| {
                    self.entries[a.entry_index]
                        .title
                        .cmp(&self.entries[b.entry_index].title)
                })
        };
        if matches.len() > max_results && max_results > 0 {
            matches.select_nth_unstable_by(max_results, cmp);
            matches.truncate(max_results);
        } else if max_results == 0 {
            matches.clear();
        }
        matches.sort_unstable_by(cmp);
        if !is_empty {
            for item in &mut matches {
                let entry = &self.entries[item.entry_index];
                item.title_highlights =
                    compute_title_highlights(&entry.title, &entry.title_lower, &tokens);
            }
        }
        matches
    }
}

type GlobalCommandSpec = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
    CommandPaletteTarget,
    bool,
);

fn push_global_commands(out: &mut Vec<CommandEntry>) {
    let specs: &[GlobalCommandSpec] = &[
        (
            "cmd.transport.play",
            "播放或暂停",
            "走带控制 · 切换当前播放状态",
            Some("空格"),
            "play pause transport bofang zanting",
            CommandPaletteTarget::TogglePlay,
            true,
        ),
        (
            "cmd.transport.stop",
            "停止并回到起点",
            "走带控制 · 停止走带并将游标归零",
            None,
            "stop reset transport tingzhi",
            CommandPaletteTarget::Stop,
            false,
        ),
        (
            "cmd.transport.loop",
            "开关循环区间",
            "走带控制 · 启用或关闭小节循环",
            Some("L"),
            "loop cycle repeat xunhuan",
            CommandPaletteTarget::ToggleLoop,
            true,
        ),
        (
            "cmd.transport.record",
            "开始或停止录谱",
            "走带控制 · 切换实时录音状态",
            Some("R"),
            "record rec arm luyin lupu",
            CommandPaletteTarget::ToggleRecord,
            false,
        ),
        (
            "cmd.edit.undo",
            "撤销上一步操作",
            "编曲与剪辑 · 回退最近编辑",
            Some("Ctrl+Z"),
            "undo revert chexiao",
            CommandPaletteTarget::Undo,
            true,
        ),
        (
            "cmd.edit.redo",
            "重做已撤销操作",
            "编曲与剪辑 · 恢复最近撤销编辑",
            Some("Ctrl+Shift+Z"),
            "redo chongzuo",
            CommandPaletteTarget::Redo,
            false,
        ),
        (
            "cmd.edit.automation",
            "显隐自动化曲线",
            "编曲与剪辑 · 切换包络叠加显示",
            Some("A"),
            "automation envelope curve zidonghua",
            CommandPaletteTarget::ToggleAutomationOverlay,
            false,
        ),
        (
            "cmd.edit.snap",
            "开关网格吸附",
            "编曲与剪辑 · 对齐拍号网格",
            Some("S"),
            "snap grid quantize xifu wangge",
            CommandPaletteTarget::ToggleSnapToGrid,
            false,
        ),
        (
            "cmd.view.zoom_in",
            "放大时间轴",
            "视图与工作区 · 提高时间轴缩放倍率",
            Some("Ctrl++"),
            "zoom in timeline fangda",
            CommandPaletteTarget::ZoomInTimeline,
            false,
        ),
        (
            "cmd.view.zoom_out",
            "缩小时间轴",
            "视图与工作区 · 降低时间轴缩放倍率",
            Some("Ctrl+-"),
            "zoom out timeline suoxiao",
            CommandPaletteTarget::ZoomOutTimeline,
            false,
        ),
        (
            "cmd.view.piano_roll",
            "切换到钢琴卷帘",
            "视图与工作区 · 打开底部音符编辑器",
            Some("1"),
            "piano roll midi editor gangqin",
            CommandPaletteTarget::SelectDrawerTab(0),
            true,
        ),
        (
            "cmd.view.mixer",
            "切换到混音台",
            "视图与工作区 · 打开多轨推子与声像",
            Some("2"),
            "mixer console fader hunyin",
            CommandPaletteTarget::SelectDrawerTab(1),
            true,
        ),
        (
            "cmd.view.whitebox",
            "切换到白盒参数",
            "视图与工作区 · 打开合成器参数面板",
            Some("3"),
            "synth parameters whitebox hechengqi",
            CommandPaletteTarget::SelectDrawerTab(2),
            false,
        ),
        (
            "cmd.view.sound_match",
            "切换到音色匹配",
            "视图与工作区 · 从音频反推音色参数",
            Some("4"),
            "audio patch match yinse pipei",
            CommandPaletteTarget::SelectDrawerTab(3),
            false,
        ),
        (
            "cmd.theme.dark",
            "切换为深色主题",
            "视图与工作区 · 低眩光专业暗色界面",
            None,
            "theme dark night shense zhuti",
            CommandPaletteTarget::ToggleTheme(ThemeKind::Dark),
            false,
        ),
        (
            "cmd.theme.light",
            "切换为浅色主题",
            "视图与工作区 · 高对比明亮工作界面",
            None,
            "theme light day qianse zhuti",
            CommandPaletteTarget::ToggleTheme(ThemeKind::Light),
            false,
        ),
        (
            "cmd.project.open",
            "打开工程",
            "工程与导出 · 从本地加载工程文件",
            Some("Ctrl+O"),
            "open project load dakai gongcheng",
            CommandPaletteTarget::OpenProject,
            false,
        ),
        (
            "cmd.project.save",
            "保存工程",
            "工程与导出 · 写入当前工程快照",
            Some("Ctrl+S"),
            "save project baocun gongcheng",
            CommandPaletteTarget::SaveProject,
            true,
        ),
        (
            "cmd.project.import_midi",
            "导入 MIDI 乐谱",
            "工程与导出 · 将外部乐谱添加到时间轴",
            Some("Ctrl+Shift+M"),
            "import midi daoru yuepu",
            CommandPaletteTarget::ImportMidi,
            false,
        ),
        (
            "cmd.project.import_audio",
            "导入音频素材",
            "工程与导出 · 将 WAV 音频导入当前工程",
            Some("Ctrl+Shift+I"),
            "import audio wav daoru yinpin",
            CommandPaletteTarget::ImportAudio,
            false,
        ),
        (
            "cmd.project.export_wav",
            "导出 WAV 音频",
            "工程与导出 · 渲染并导出主混音成品",
            Some("Ctrl+E"),
            "export wav mixdown bounce daochu",
            CommandPaletteTarget::ExportWav,
            true,
        ),
    ];

    for &(id, title, subtitle, hint, keywords, ref target, recommended) in specs {
        out.push(
            CommandEntry::new(
                id,
                title,
                subtitle,
                CommandCategory::Command,
                hint.map(str::to_string),
                keywords,
                target.clone(),
            )
            .with_recommended(recommended),
        );
    }
}

fn push_project_tracks(out: &mut Vec<CommandEntry>, project: &Project) {
    for (&track_id, track) in &project.tracks {
        let name = track.name.as_str();
        let raw_id = track_id.get();
        let state_label = match (track.mute, track.solo) {
            (true, true) => "已静音 · 已独奏",
            (true, false) => "已静音",
            (false, true) => "已独奏",
            (false, false) => "正常发声",
        };
        out.push(CommandEntry::new(
            format!("track.jump.{raw_id}"),
            format!("跳转到轨道：{name}"),
            format!("轨道控制 · {state_label}"),
            CommandCategory::Track,
            None,
            format!("track jump select {name} tiaozhuan guidao"),
            CommandPaletteTarget::JumpToTrack(track_id),
        ));
        out.push(CommandEntry::new(
            format!("track.mute.{raw_id}"),
            format!(
                "{}轨道：{name}",
                if track.mute { "取消静音" } else { "静音" }
            ),
            format!("轨道控制 · 当前音量 {:+.1} dB", track.gain_db.get()),
            CommandCategory::Track,
            None,
            format!("track mute {name} jingyin guidao"),
            CommandPaletteTarget::ToggleTrackMute(track_id),
        ));
        out.push(CommandEntry::new(
            format!("track.solo.{raw_id}"),
            format!(
                "{}轨道：{name}",
                if track.solo { "取消独奏" } else { "独奏" }
            ),
            format!("轨道控制 · {state_label}"),
            CommandCategory::Track,
            None,
            format!("track solo {name} duzou guidao"),
            CommandPaletteTarget::ToggleTrackSolo(track_id),
        ));
    }
}

fn push_presets(out: &mut Vec<CommandEntry>, catalog: &PresetCatalog) {
    for preset in catalog.list_all() {
        let kind_label = match preset.kind {
            PresetKind::SynthPatch => "合成音色",
            PresetKind::DrumSamplerKit => "鼓组采样",
            PresetKind::MasteringChain => "母带链路",
        };
        let tags = preset
            .tags
            .iter()
            .map(|t| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        out.push(CommandEntry::new(
            format!("preset.{}", preset.id.as_str()),
            format!("载入预设：{}", preset.name.as_str()),
            format!("{kind_label} · {}", preset.category.as_str()),
            CommandCategory::Preset,
            None,
            format!(
                "preset {} {} {} {tags} yushe zairu",
                preset.id.as_str(),
                preset.name.as_str(),
                preset.category.as_str()
            ),
            CommandPaletteTarget::LoadPreset(preset.id.as_str().to_string()),
        ));
    }
}

fn push_shortcut_entries(out: &mut Vec<CommandEntry>) {
    out.push(
        CommandEntry::new(
            "shortcut.open_cheatsheet",
            "打开快捷键速查",
            "键盘帮助 · 按四大分类浏览与筛选全部键位",
            CommandCategory::Shortcut,
            Some("F1".to_string()),
            "shortcut cheatsheet help keymap kuaijiejian sucha",
            CommandPaletteTarget::OpenShortcutsCheatsheet,
        )
        .with_recommended(true),
    );

    for category in ShortcutCategory::ALL {
        let label = shortcut_category_label(category);
        out.push(CommandEntry::new(
            format!("shortcut.cat.{category:?}"),
            format!("查看快捷键：{label}"),
            "键盘帮助 · 直达对应速查分类",
            CommandCategory::Shortcut,
            None,
            format!("shortcut help {label} kuaijiejian sucha"),
            CommandPaletteTarget::ShowShortcutsCategory(category),
        ));
    }
}

pub fn split_key_caps(hint: &str) -> Vec<String> {
    let trimmed = hint.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Some(prefix) = trimmed.strip_suffix("++") {
        let mut caps: Vec<String> = prefix
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        caps.push("+".to_string());
        return caps;
    }
    if trimmed == "+" {
        return vec!["+".to_string()];
    }
    trimmed
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn classify_shortcut_command(command: ShortcutCommand) -> ShortcutCategory {
    match command {
        ShortcutCommand::TogglePlayStop
        | ShortcutCommand::StopTransport
        | ShortcutCommand::ToggleRecord
        | ShortcutCommand::ToggleLoop => ShortcutCategory::TransportAndRecord,
        ShortcutCommand::ToggleAutomationOverlay
        | ShortcutCommand::ToggleSnapToGrid
        | ShortcutCommand::Undo
        | ShortcutCommand::Redo
        | ShortcutCommand::DeleteSelection
        | ShortcutCommand::CancelActiveEdit => ShortcutCategory::ArrangementAndEdit,
        ShortcutCommand::ZoomInTimeline
        | ShortcutCommand::ZoomOutTimeline
        | ShortcutCommand::SelectDrawerTab(_) => ShortcutCategory::ViewAndWorkspace,
        ShortcutCommand::OpenProjectDialog
        | ShortcutCommand::SaveProjectDialog
        | ShortcutCommand::ImportMidiDialog
        | ShortcutCommand::ImportAudioDialog
        | ShortcutCommand::ExportWavDialog => ShortcutCategory::ProjectAndExport,
    }
}

pub fn build_cheatsheet_items() -> Vec<ShortcutCheatsheetItem> {
    let mut items = Vec::with_capacity(DEFAULT_DAW_SHORTCUTS.len() + 4);
    for binding in DEFAULT_DAW_SHORTCUTS {
        let label = binding.label.to_string();
        let key_hint = binding.key_hint.to_string();
        items.push(ShortcutCheatsheetItem {
            label_lower: label.to_lowercase(),
            key_hint_lower: key_hint.to_lowercase(),
            label,
            key_caps: split_key_caps(&key_hint),
            key_hint,
            category: classify_shortcut_command(binding.command),
        });
    }

    let extra: &[(&str, &str, ShortcutCategory)] = &[
        (
            "打开全局命令面板",
            "Ctrl+K",
            ShortcutCategory::ViewAndWorkspace,
        ),
        ("打开快捷键速查", "F1", ShortcutCategory::ViewAndWorkspace),
        (
            "命令面板快速打开（备用）",
            "?",
            ShortcutCategory::ViewAndWorkspace,
        ),
        (
            "切换命令面板分组筛选",
            "Ctrl+Shift+P",
            ShortcutCategory::ViewAndWorkspace,
        ),
    ];

    for &(label, key_hint, category) in extra {
        items.push(ShortcutCheatsheetItem {
            label: label.to_string(),
            key_hint: key_hint.to_string(),
            key_caps: split_key_caps(key_hint),
            category,
            label_lower: label.to_lowercase(),
            key_hint_lower: key_hint.to_lowercase(),
        });
    }

    items
}
