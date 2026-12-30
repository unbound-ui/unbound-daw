pub mod actions;
pub mod inspect;

use serde_json::{Value, json};
use unbound_app::capability::{
    CAPABILITY_THEME_DIAGNOSTICS, CAPABILITY_THEME_GET, CAPABILITY_THEME_PATCH,
    CAPABILITY_THEME_RESET, register_theme_capabilities,
};
use unbound_app::control_plane::JobCapabilityProvider;
use unbound_app::{
    CapabilityError, CapabilityProvider, CapabilityRegistry, CapabilitySpec, CommandRisk,
    ControlCommandSpec, ExecutionMode, InvocationContext,
};
use unbound_ui::theme::ThemeKind;

use crate::views::layout::BottomDrawerTab;

pub use crate::control::actions::{
    ControlActionResult, execute_control_action, execute_workspace_control_action,
};
pub use crate::control::inspect::ControlInspectSummary;

pub(crate) fn sanitize_dbfs(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-120.0, 6.0)
    } else {
        -120.0
    }
}

pub fn drawer_tab_slug(tab: BottomDrawerTab) -> &'static str {
    match tab {
        BottomDrawerTab::PianoRoll => "piano_roll",
        BottomDrawerTab::Mixer => "mixer",
        BottomDrawerTab::Whitebox => "whitebox",
    }
}

pub fn parse_drawer_tab(raw: &str) -> Option<BottomDrawerTab> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "piano_roll" | "pianoroll" | "钢琴卷帘" => Some(BottomDrawerTab::PianoRoll),
        "mixer" | "混音台" => Some(BottomDrawerTab::Mixer),
        "whitebox" | "白盒参数" => Some(BottomDrawerTab::Whitebox),
        _ => None,
    }
}

pub fn theme_label(theme: ThemeKind) -> &'static str {
    match theme {
        ThemeKind::Light => "light",
        ThemeKind::Dark => "dark",
        ThemeKind::HighContrast => "high-contrast",
    }
}

pub fn is_theme_capability(method: &str) -> bool {
    matches!(
        method,
        CAPABILITY_THEME_GET
            | CAPABILITY_THEME_PATCH
            | CAPABILITY_THEME_DIAGNOSTICS
            | CAPABILITY_THEME_RESET
    )
}

fn readonly_cmd(name: &str, description: &str, params_schema: Value) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::ReadOnly,
        params_schema,
    }
}

fn mutating_cmd(name: &str, description: &str, params_schema: Value) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::Mutating,
        params_schema,
    }
}

fn destructive_cmd(name: &str, description: &str, params_schema: Value) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::Destructive,
        params_schema,
    }
}

fn empty_schema() -> Value {
    json!({ "type": "object", "properties": {} })
}

fn base_control_commands() -> Vec<ControlCommandSpec> {
    let mut cmds = vec![
        readonly_cmd(
            "daw.inspect",
            "读取当前工程与工作区控制面状态摘要",
            empty_schema(),
        ),
        mutating_cmd("daw.transport.play", "开始播放当前工程", empty_schema()),
        mutating_cmd("daw.transport.stop", "停止播放并归零播放头", empty_schema()),
        mutating_cmd(
            "daw.transport.seek",
            "定位播放头到指定音乐刻度",
            json!({ "type": "object", "required": ["tick"], "properties": { "tick": { "type": "integer", "minimum": 0 } } }),
        ),
        mutating_cmd(
            "daw.transport.loop",
            "设置或切换循环播放开关",
            json!({ "type": "object", "properties": { "enabled": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.transport.loop_region",
            "设置编曲循环区间起止刻度与开关",
            json!({ "type": "object", "properties": { "enabled": { "type": "boolean" }, "start_tick": { "type": "integer", "minimum": 0 }, "end_tick": { "type": "integer", "minimum": 1 } } }),
        ),
        mutating_cmd(
            "daw.transport.bpm",
            "设置工程速度 BPM",
            json!({ "type": "object", "required": ["bpm"], "properties": { "bpm": { "type": "number", "minimum": 20, "maximum": 400 } } }),
        ),
        mutating_cmd(
            "daw.mixer.set_gain",
            "调节混音台指定音轨推子增益（dB）",
            json!({ "type": "object", "required": ["track_id", "gain_db"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "gain_db": { "type": "number", "minimum": -60, "maximum": 6 } } }),
        ),
        mutating_cmd(
            "daw.mixer.set_pan",
            "调节混音台指定音轨声像位置",
            json!({ "type": "object", "required": ["track_id", "pan"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "pan": { "type": "number", "minimum": -1, "maximum": 1 } } }),
        ),
        mutating_cmd(
            "daw.mixer.set_send",
            "调节混音台指定音轨发送量或开关",
            json!({ "type": "object", "required": ["track_id", "send_id"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "send_id": { "type": "integer", "minimum": 1 }, "gain_db": { "type": "number", "minimum": -60, "maximum": 6 }, "toggle": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.synth.set_param",
            "修改当前轨道白盒合成器参数",
            json!({ "type": "object", "required": ["key", "value"], "properties": { "key": { "type": "string" }, "value": { "type": "number" } } }),
        ),
        mutating_cmd(
            "daw.fx.set_param",
            "平滑调节指定轨道效果器或音源节点参数",
            json!({ "type": "object", "required": ["track_id", "node_id", "key", "value"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "node_id": { "type": "integer", "minimum": 1 }, "key": { "type": "string" }, "value": { "type": "number" } } }),
        ),
        mutating_cmd(
            "daw.fx.set_bypass",
            "切换指定轨道效果器旁路状态",
            json!({ "type": "object", "required": ["track_id", "node_id", "bypass"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "node_id": { "type": "integer", "minimum": 1 }, "bypass": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.track.add",
            "在编曲时间轴新增一条音轨",
            json!({ "type": "object", "properties": { "name": { "type": "string" }, "color_index": { "type": "integer", "minimum": 0, "maximum": 11 } } }),
        ),
        destructive_cmd(
            "daw.track.remove",
            "删除指定音轨",
            json!({ "type": "object", "required": ["track_id"], "properties": { "track_id": { "type": "integer", "minimum": 1 } } }),
        ),
        readonly_cmd(
            "daw.track.select",
            "选中指定音轨索引",
            json!({ "type": "object", "required": ["track_index"], "properties": { "track_index": { "type": "integer", "minimum": 0 } } }),
        ),
        mutating_cmd(
            "daw.clip.split",
            "在指定刻度切分编曲片段",
            json!({ "type": "object", "required": ["track_id", "clip_id", "split_tick"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "split_tick": { "type": "integer", "minimum": 1 } } }),
        ),
        mutating_cmd(
            "daw.clip.duplicate",
            "复制编曲片段到目标刻度",
            json!({ "type": "object", "required": ["track_id", "clip_id", "target_start_tick"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "target_start_tick": { "type": "integer", "minimum": 0 } } }),
        ),
        mutating_cmd(
            "daw.clip.move",
            "移动或缩放编曲片段区间",
            json!({ "type": "object", "required": ["track_id", "clip_id", "start_tick", "duration_ticks"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "start_tick": { "type": "integer", "minimum": 0 }, "duration_ticks": { "type": "integer", "minimum": 1 } } }),
        ),
        mutating_cmd(
            "daw.note.add",
            "在钢琴卷帘中新增音符",
            json!({ "type": "object", "required": ["track_id", "clip_id", "start_offset", "duration", "pitch"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "start_offset": { "type": "integer", "minimum": 0 }, "duration": { "type": "integer", "minimum": 1 }, "pitch": { "type": "integer", "minimum": 0, "maximum": 127 }, "velocity": { "type": "integer", "minimum": 1, "maximum": 127 } } }),
        ),
        mutating_cmd(
            "daw.note.update",
            "更新钢琴卷帘音符位置、量化或力度",
            json!({ "type": "object", "required": ["track_id", "clip_id", "note_id"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "note_id": { "type": "integer", "minimum": 1 }, "start_offset": { "type": "integer", "minimum": 0 }, "duration": { "type": "integer", "minimum": 1 }, "pitch": { "type": "integer", "minimum": 0, "maximum": 127 }, "velocity": { "type": "integer", "minimum": 1, "maximum": 127 } } }),
        ),
        readonly_cmd(
            "daw.drawer.tab",
            "切换底部抽屉页签（钢琴卷帘/混音台/白盒参数/音色匹配/智能混音/分轨遥测/表达轨/弹性音频）",
            json!({ "type": "object", "required": ["tab"], "properties": { "tab": { "type": "string", "enum": ["piano_roll", "mixer", "whitebox", "sound_match", "automix", "stem_telemetry", "midi_expr", "timeline_elastic"] } } }),
        ),
        readonly_cmd("daw.drawer.toggle", "展开或折叠底部抽屉", empty_schema()),
        readonly_cmd(
            "daw.drawer.height",
            "调节底部抽屉像素高度",
            json!({ "type": "object", "required": ["height_px"], "properties": { "height_px": { "type": "number", "minimum": 160, "maximum": 560 } } }),
        ),
        mutating_cmd(
            "daw.collab.preview_begin",
            "开启智能协同预览会话用于变更对比与 A/B 试听",
            json!({ "type": "object", "properties": { "bpm": { "type": "number", "minimum": 20, "maximum": 400 }, "label": { "type": "string" } } }),
        ),
        readonly_cmd(
            "daw.collab.preview_slot",
            "实时切换 A/B 试听槽位（基线 A 或候选 B）",
            json!({ "type": "object", "required": ["slot"], "properties": { "slot": { "type": "string", "enum": ["baseline_a", "candidate_b"] } } }),
        ),
        mutating_cmd(
            "daw.collab.preview_commit",
            "确认并提交当前智能协同候选变更",
            empty_schema(),
        ),
        destructive_cmd(
            "daw.collab.preview_discard",
            "放弃当前智能协同预览会话",
            empty_schema(),
        ),
        destructive_cmd(
            "daw.collab.rollback",
            "一键回滚工程到指定历史版本",
            json!({ "type": "object", "properties": { "revision": { "type": "integer", "minimum": 0 } } }),
        ),
        readonly_cmd(
            "daw.collab.diff_ghost",
            "切换智能协同差异幽灵层显示开关",
            json!({ "type": "object", "properties": { "enabled": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.live.note_on",
            "触发实时试奏音符",
            json!({ "type": "object", "required": ["pitch"], "properties": { "track_index": { "type": "integer", "minimum": 0 }, "pitch": { "type": "integer", "minimum": 0, "maximum": 127 }, "velocity": { "type": "integer", "minimum": 1, "maximum": 127 } } }),
        ),
        mutating_cmd(
            "daw.live.note_off",
            "释放实时试奏音符",
            json!({ "type": "object", "required": ["pitch"], "properties": { "track_index": { "type": "integer", "minimum": 0 }, "pitch": { "type": "integer", "minimum": 0, "maximum": 127 } } }),
        ),
        mutating_cmd("daw.history.undo", "撤销最近一次工程变更", empty_schema()),
        mutating_cmd(
            "daw.history.redo",
            "重做最近一次撤销的工程变更",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.export.wav",
            "导出当前工程为立体声 WAV 文件",
            json!({ "type": "object", "properties": { "file_name": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.theme.set",
            "切换应用主题模式（深色、浅色或高对比度无障碍）",
            json!({ "type": "object", "required": ["theme"], "properties": { "theme": { "type": "string", "enum": ["dark", "light", "high-contrast"] } } }),
        ),
        mutating_cmd(
            "daw.theme.editor.open",
            "打开独立窗口主题编辑器",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.theme.editor.close",
            "关闭独立窗口主题编辑器",
            empty_schema(),
        ),
    ];
    cmds.extend(actions::extra_control_commands());
    cmds
}

fn control_execution_mode_for(name: &str) -> ExecutionMode {
    match name {
        "daw.export.wav" | "daw.m4.export.run" | "daw.delivery.run" | "daw.m8.delivery.export" => {
            ExecutionMode::AsyncJob
        }
        _ => ExecutionMode::Sync,
    }
}

pub struct DawControlCapabilityProvider;

impl CapabilityProvider for DawControlCapabilityProvider {
    fn provider_id(&self) -> &str {
        "unbound-daw-control"
    }

    fn specs(&self) -> Vec<CapabilitySpec> {
        let mut specs = Vec::new();
        for cmd in base_control_commands() {
            let mode = control_execution_mode_for(&cmd.name);
            if let Ok(spec) = CapabilitySpec::from_control_command(cmd) {
                specs.push(spec.with_group("daw").with_execution_mode(mode));
            }
        }
        specs
    }
}

pub fn daw_capability_registry() -> CapabilityRegistry {
    let mut registry = CapabilityRegistry::new();
    let _ = registry.register_provider(&DawControlCapabilityProvider);
    let _ = registry.register_provider(&JobCapabilityProvider);
    let _ = register_theme_capabilities(&mut registry);
    registry
}

pub fn daw_control_commands() -> Vec<ControlCommandSpec> {
    DawControlCapabilityProvider
        .specs()
        .into_iter()
        .map(|spec| spec.to_control_command_spec())
        .collect()
}

pub fn resolve_capability_expected_revision(
    params: &Value,
    ctx: &InvocationContext,
) -> Result<Option<u64>, CapabilityError> {
    let params_rev =
        match params.get("expected_revision") {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.as_u64().ok_or_else(|| {
                CapabilityError::invalid_input("expected_revision 必须是非负整数")
            })?),
        };
    let ctx_rev = ctx.expected_revision();
    match (params_rev, ctx_rev) {
        (Some(p), Some(c)) if p != c => Err(CapabilityError::invalid_input(format!(
            "params.expected_revision ({p}) 与 InvocationContext.expected_revision ({c}) 冲突"
        ))),
        (Some(p), _) => Ok(Some(p)),
        (None, Some(c)) => Ok(Some(c)),
        (None, None) => Ok(None),
    }
}
