use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OnboardingTrackKind {
    FirstSound5Min,
    ArrangementBasics,
    MixingAndBuses,
    ExportAndDelivery,
}

impl OnboardingTrackKind {
    pub const ALL: [Self; 4] = [
        Self::FirstSound5Min,
        Self::ArrangementBasics,
        Self::MixingAndBuses,
        Self::ExportAndDelivery,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FirstSound5Min => "五分钟听见第一声",
            Self::ArrangementBasics => "编曲基础与旋律",
            Self::MixingAndBuses => "混音器与总线路由",
            Self::ExportAndDelivery => "母带润色与导出交付",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStepSpec {
    pub step_id: String,
    pub track: OnboardingTrackKind,
    pub title_zh: String,
    pub instruction_zh: String,
    pub target_anchor_id: String,
    pub trigger_event_key: String,
    pub shortcut_hint: String,
}

fn step(
    step_id: &str,
    track: OnboardingTrackKind,
    title_zh: &str,
    instruction_zh: &str,
    target_anchor_id: &str,
    trigger_event_key: &str,
    shortcut_hint: &str,
) -> OnboardingStepSpec {
    OnboardingStepSpec {
        step_id: step_id.to_owned(),
        track,
        title_zh: title_zh.to_owned(),
        instruction_zh: instruction_zh.to_owned(),
        target_anchor_id: target_anchor_id.to_owned(),
        trigger_event_key: trigger_event_key.to_owned(),
        shortcut_hint: shortcut_hint.to_owned(),
    }
}

#[must_use]
pub fn default_onboarding_steps() -> Vec<OnboardingStepSpec> {
    vec![
        step(
            "first_sound_01_open_demo",
            OnboardingTrackKind::FirstSound5Min,
            "打开示范工程",
            "在启动台选择一套示范工程并载入多轨内容，准备即时试听。",
            "launchpad.demo_gallery",
            "demo_project_opened",
            "Ctrl+O",
        ),
        step(
            "first_sound_02_start_playback",
            OnboardingTrackKind::FirstSound5Min,
            "播放第一声",
            "点击走带控制栏的播放按钮或按下空格键，聆听示范曲的完整律动。",
            "transport.play_button",
            "transport_play_started",
            "Space",
        ),
        step(
            "first_sound_03_toggle_loop",
            OnboardingTrackKind::FirstSound5Min,
            "开启循环试听",
            "打开循环开关，锁定当前小节区间反复聆听细节。",
            "transport.loop_button",
            "transport_loop_toggled",
            "L",
        ),
        step(
            "first_sound_04_solo_track",
            OnboardingTrackKind::FirstSound5Min,
            "独奏一条轨道",
            "在轨道头上点击独奏按钮，单独听清底鼓、贝斯或主旋律的音色。",
            "arrangement.track_solo_button",
            "track_solo_enabled",
            "S",
        ),
        step(
            "first_sound_05_adjust_master_volume",
            OnboardingTrackKind::FirstSound5Min,
            "微调主输出电平",
            "拖动主控台推子并观察峰值表，保持清晰舒适的试听音量。",
            "mixer.master_fader",
            "master_fader_adjusted",
            "Ctrl+M",
        ),
        step(
            "arrangement_01_create_midi_track",
            OnboardingTrackKind::ArrangementBasics,
            "新建 MIDI 乐器轨",
            "在编曲视图新增一条虚拟乐器轨道，用来编写旋律或和弦。",
            "arrangement.add_track_button",
            "midi_track_created",
            "Ctrl+Shift+T",
        ),
        step(
            "arrangement_02_draw_clip",
            OnboardingTrackKind::ArrangementBasics,
            "创建空白 MIDI 片段",
            "在时间轴第 1 至第 5 小节双击或绘制一个空白片段。",
            "arrangement.timeline_grid",
            "midi_clip_created",
            "Alt+D",
        ),
        step(
            "arrangement_03_draw_first_note",
            OnboardingTrackKind::ArrangementBasics,
            "绘制第一个旋律音符",
            "打开钢琴卷帘窗并在网格上点击绘制第一个音符。",
            "piano_roll.note_canvas",
            "piano_roll_note_added",
            "B",
        ),
        step(
            "arrangement_04_quantize_notes",
            OnboardingTrackKind::ArrangementBasics,
            "量化音符节奏",
            "选中刚绘制的音符并执行量化，使其精确吸附到节拍网格。",
            "piano_roll.quantize_button",
            "notes_quantized",
            "Q",
        ),
        step(
            "arrangement_05_duplicate_clip",
            OnboardingTrackKind::ArrangementBasics,
            "复制片段扩展段落",
            "选中片段并向右复制一份，快速把乐句延展成 8 小节。",
            "arrangement.selected_clip",
            "clip_duplicated",
            "Ctrl+D",
        ),
        step(
            "mixing_01_open_mixer",
            OnboardingTrackKind::MixingAndBuses,
            "打开混音器面板",
            "切换到混音器视图，统一审视所有分轨与总线的电平分布。",
            "workspace.mixer_tab",
            "mixer_view_opened",
            "F3",
        ),
        step(
            "mixing_02_balance_faders",
            OnboardingTrackKind::MixingAndBuses,
            "平衡轨道推子",
            "调节鼓组与旋律轨道的推子高度，建立清晰的音量层次。",
            "mixer.channel_fader",
            "channel_fader_adjusted",
            "Up/Down",
        ),
        step(
            "mixing_03_create_fx_bus",
            OnboardingTrackKind::MixingAndBuses,
            "创建混响效果总线",
            "新增一条共享返回总线，让多条轨道共用同一空间感。",
            "mixer.add_bus_button",
            "fx_bus_created",
            "Ctrl+Shift+B",
        ),
        step(
            "mixing_04_route_send",
            OnboardingTrackKind::MixingAndBuses,
            "发送轨道到总线",
            "提升旋律轨的发送旋钮，把部分信号送入混响总线。",
            "mixer.send_knob",
            "bus_send_routed",
            "Alt+S",
        ),
        step(
            "mixing_05_insert_effect",
            OnboardingTrackKind::MixingAndBuses,
            "添加插入效果器",
            "在总线或轨道的插入槽中挂载均衡器或压缩器，进一步塑形。",
            "mixer.insert_slot",
            "insert_effect_added",
            "F6",
        ),
        step(
            "export_01_set_export_range",
            OnboardingTrackKind::ExportAndDelivery,
            "框选导出时间范围",
            "拖动循环定位点覆盖整首乐曲，确保起止留有合理余量。",
            "arrangement.loop_brace",
            "export_range_configured",
            "Ctrl+L",
        ),
        step(
            "export_02_check_master_peak",
            OnboardingTrackKind::ExportAndDelivery,
            "检查主总线峰值余量",
            "在主控表头确认峰值未触及削波区，预留安全动态余量。",
            "mixer.master_meter",
            "master_headroom_checked",
            "F4",
        ),
        step(
            "export_03_open_export_dialog",
            OnboardingTrackKind::ExportAndDelivery,
            "打开音频导出面板",
            "进入导出设置界面，准备选择目标格式与采样率。",
            "file.export_audio_action",
            "export_dialog_opened",
            "Ctrl+Shift+E",
        ),
        step(
            "export_04_choose_delivery_format",
            OnboardingTrackKind::ExportAndDelivery,
            "确认交付格式与位深",
            "选择无损 WAV 或发行规格，核对立体声输出与响度选项。",
            "export.format_selector",
            "export_format_selected",
            "Tab",
        ),
        step(
            "export_05_render_audio_file",
            OnboardingTrackKind::ExportAndDelivery,
            "完成离线渲染导出",
            "启动离线渲染生成最终音频文件，并保存当前工程版本。",
            "export.start_render_button",
            "audio_export_completed",
            "Enter",
        ),
    ]
}

#[must_use]
pub fn steps_for_track(
    catalog: &[OnboardingStepSpec],
    track: OnboardingTrackKind,
) -> Vec<&OnboardingStepSpec> {
    catalog.iter().filter(|item| item.track == track).collect()
}
