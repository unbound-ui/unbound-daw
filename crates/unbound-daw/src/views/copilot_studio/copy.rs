use crate::views::copilot_studio::types::{
    AccompStyle, AuditionSlot, BassPocketMode, ChangeTargetKind, ChordProgressionPreset,
    ConfirmationStage, CopilotStudioTab, HarmonyTexture, MixDoctorCategory, MusicalKeyRoot,
    MusicalScaleMode, PromptPreset, RiskLevel, TimeSignaturePreset,
};

pub const COPY_PANEL_TITLE: &str = "音乐副驾驶工作台";
pub const COPY_PANEL_SUBTITLE: &str = "先预演差异、再分步确认、随时一键回滚，全流程白盒透明可控";
pub const COPY_THEME_DARK: &str = "深色棚景";
pub const COPY_THEME_LIGHT: &str = "浅色棚景";

pub const COPY_TAB_WORKSPACE: &str = "综合预演台";
pub const COPY_TAB_MIX_DOCTOR: &str = "混音医生诊断";
pub const COPY_TAB_SYMBOLIC_ACCOMP: &str = "符号伴奏工坊";

pub const COPY_AUDITION_BAR_LABEL: &str = "四槽位盲听对比";
pub const COPY_SLOT_BASELINE: &str = "原曲基线";
pub const COPY_SLOT_A: &str = "方案一";
pub const COPY_SLOT_B: &str = "方案二";
pub const COPY_SLOT_C: &str = "方案三";
pub const COPY_SLOT_EMPTY_TAG: &str = "未生成";

pub const COPY_PROMPT_SECTION_TITLE: &str = "制作指令输入";
pub const COPY_PROMPT_PLACEHOLDER: &str = "输入混音、编曲或伴奏指令，例如：清理底鼓与贝斯低频冲突";
pub const COPY_BTN_RUN_DRY_RUN: &str = "生成差异预演";
pub const COPY_BTN_CLEAR_PROMPT: &str = "清空指令";
pub const COPY_PROMPT_EMPTY_HINT: &str = "请先输入音乐制作指令或点击下方快捷意图";

pub const COPY_PRESET_LOW_END: &str = "清理低频浑浊";
pub const COPY_PRESET_VOCAL_BALANCE: &str = "平衡人声与伴奏";
pub const COPY_PRESET_POP_ENSEMBLE: &str = "生成流行三轨伴奏";
pub const COPY_PRESET_MASTERING_CHECK: &str = "母带响度安全体检";

pub const COPY_DIFF_SECTION_TITLE: &str = "预演差异卡片与受影响音轨";
pub const COPY_DIFF_EMPTY_TITLE: &str = "当前暂无待审查的预演差异";
pub const COPY_DIFF_EMPTY_HINT: &str = "可输入指令、勾选混音医生处方或生成符号伴奏以开启预演对比";
pub const COPY_RISK_LABEL_PREFIX: &str = "风险等级";
pub const COPY_RISK_LOW: &str = "低风险 · 可安全微调";
pub const COPY_RISK_MODERATE: &str = "中等风险 · 建议先试听";
pub const COPY_RISK_HIGH: &str = "高风险 · 涉及结构或大幅改动";
pub const COPY_RISK_BLOCKED: &str = "安全拦截 · 存在声学风险已锁定";

pub const COPY_GATE_CLEAR: &str = "声学门禁通过：无削波过载与相位异常";
pub const COPY_GATE_SOFT_PREFIX: &str = "声学提示：";
pub const COPY_GATE_HARD_PREFIX: &str = "安全拦截：";
pub const COPY_BTN_ACK_WARNING_OFF: &str = "☐ 我已试听并确认接受声学提醒";
pub const COPY_BTN_ACK_WARNING_ON: &str = "☑ 已确认接受声学提醒";

pub const COPY_CHANGE_SELECTED_MARK: &str = "☑";
pub const COPY_CHANGE_UNSELECTED_MARK: &str = "☐";
pub const COPY_TRACK_TOGGLE_BTN: &str = "整轨切换";
pub const COPY_DEPENDENCY_TAG: &str = "前置依赖";

pub const COPY_MIX_DOCTOR_TITLE: &str = "混音医生诊断建议";
pub const COPY_MIX_DOCTOR_SUBTITLE: &str = "白盒频谱、响度、声像与动态体检，支持逐条勾选并生成预演";
pub const COPY_BTN_STAGE_MIX_DOCTOR: &str = "将已选建议加入预演";
pub const COPY_MIX_DOCTOR_EMPTY: &str = "当前分类下未发现需要处理的混音问题";

pub const COPY_ACCOMP_TITLE: &str = "符号伴奏风格与和弦选择器";
pub const COPY_ACCOMP_SUBTITLE: &str =
    "欧几里得节奏鼓组、锁拍贝斯与平滑声部和声，一次生成三套方案盲听";
pub const COPY_ACCOMP_STYLE_LABEL: &str = "曲风预设";
pub const COPY_ACCOMP_TEXTURE_LABEL: &str = "和声织体";
pub const COPY_ACCOMP_BASS_LABEL: &str = "贝斯锁拍";
pub const COPY_ACCOMP_KEY_LABEL: &str = "调性调式";
pub const COPY_ACCOMP_METER_LABEL: &str = "拍号";
pub const COPY_ACCOMP_CHORD_LABEL: &str = "和弦进行";
pub const COPY_ACCOMP_CHORD_PLACEHOLDER: &str = "输入级数进行，例如：I - V - vi - IV";
pub const COPY_BTN_STEP_SEED: &str = "换一组律动变化";
pub const COPY_BTN_GENERATE_ACCOMP: &str = "生成三套伴奏预演";

pub const COPY_BTN_SELECT_ALL: &str = "全选改动";
pub const COPY_BTN_SELECT_NONE: &str = "清空勾选";
pub const COPY_BTN_ARM_CONFIRM: &str = "第一步：审查并准备应用";
pub const COPY_BTN_COMMIT_NOW: &str = "第二步：确认写入工程";
pub const COPY_BTN_CANCEL_CONFIRM: &str = "返回继续审查";
pub const COPY_BTN_ROLLBACK_DISCARD: &str = "一键丢弃预演";
pub const COPY_BTN_ROLLBACK_REVERT: &str = "一键回滚至提案前";

pub const COPY_STAGE_IDLE: &str = "待机状态";
pub const COPY_STAGE_PREVIEW: &str = "预演审查中";
pub const COPY_STAGE_ARMED: &str = "待二次确认写入";
pub const COPY_STAGE_COMMITTED: &str = "已安全写入工程";
pub const COPY_STAGE_ROLLED_BACK: &str = "已回滚至提案前快照";

pub const COPY_STATUS_READY: &str = "副驾驶已就绪，输入指令或从诊断列表选择建议即可生成预演";
pub const COPY_STATUS_EMPTY_PROMPT: &str = "指令内容不能为空，请补充具体音乐制作意图";
pub const COPY_STATUS_SLOT_EMPTY: &str = "该对比槽位暂无方案，请先生成预演";
pub const COPY_STATUS_NO_SELECTION: &str = "请至少勾选一条改动后再进入确认步骤";
pub const COPY_STATUS_WARN_REQUIRED: &str = "请先勾选确认声学提醒，再执行二次确认写入";
pub const COPY_STATUS_HARD_BLOCKED: &str = "当前方案触发声学安全拦截，已锁定写入按钮";
pub const COPY_STATUS_ARMED: &str = "已锁定当前勾选范围，点击确认写入即可单步应用到工程";
pub const COPY_STATUS_COMMITTED: &str = "已将勾选改动写入工程，可随时点击一键回滚恢复原状";
pub const COPY_STATUS_ROLLED_BACK: &str = "已一键回滚至提案前工程状态，所有临时改动均已撤销";
pub const COPY_STATUS_DISCARDED: &str = "已丢弃当前预演方案，工程保持原曲未修改状态";

pub const COPY_ACC_ROOT: &str = "音乐副驾驶面板";
pub const COPY_ACC_TABS: &str = "功能标签切换栏";
pub const COPY_ACC_AUDITION_BAR: &str = "四槽位声学盲听对比栏";
pub const COPY_ACC_PROMPT_BOX: &str = "音乐制作指令输入框";
pub const COPY_ACC_DIFF_CARD: &str = "预演差异与风险审查卡";
pub const COPY_ACC_RISK_METER: &str = "风险等级可视化指示条";
pub const COPY_ACC_DELTA_BAR: &str = "声学指标变化对比条";
pub const COPY_ACC_MIX_DOCTOR: &str = "混音医生诊断建议列表";
pub const COPY_ACC_ACCOMP_SELECTOR: &str = "符号伴奏风格与和弦配置区";
pub const COPY_ACC_FOOTER: &str = "分步确认与一键回滚操作栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_TAB_WORKSPACE,
    COPY_TAB_MIX_DOCTOR,
    COPY_TAB_SYMBOLIC_ACCOMP,
    COPY_AUDITION_BAR_LABEL,
    COPY_SLOT_BASELINE,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_SLOT_C,
    COPY_SLOT_EMPTY_TAG,
    COPY_PROMPT_SECTION_TITLE,
    COPY_PROMPT_PLACEHOLDER,
    COPY_BTN_RUN_DRY_RUN,
    COPY_BTN_CLEAR_PROMPT,
    COPY_PROMPT_EMPTY_HINT,
    COPY_PRESET_LOW_END,
    COPY_PRESET_VOCAL_BALANCE,
    COPY_PRESET_POP_ENSEMBLE,
    COPY_PRESET_MASTERING_CHECK,
    COPY_DIFF_SECTION_TITLE,
    COPY_DIFF_EMPTY_TITLE,
    COPY_DIFF_EMPTY_HINT,
    COPY_RISK_LABEL_PREFIX,
    COPY_RISK_LOW,
    COPY_RISK_MODERATE,
    COPY_RISK_HIGH,
    COPY_RISK_BLOCKED,
    COPY_GATE_CLEAR,
    COPY_GATE_SOFT_PREFIX,
    COPY_GATE_HARD_PREFIX,
    COPY_BTN_ACK_WARNING_OFF,
    COPY_BTN_ACK_WARNING_ON,
    COPY_TRACK_TOGGLE_BTN,
    COPY_DEPENDENCY_TAG,
    COPY_MIX_DOCTOR_TITLE,
    COPY_MIX_DOCTOR_SUBTITLE,
    COPY_BTN_STAGE_MIX_DOCTOR,
    COPY_MIX_DOCTOR_EMPTY,
    COPY_ACCOMP_TITLE,
    COPY_ACCOMP_SUBTITLE,
    COPY_ACCOMP_STYLE_LABEL,
    COPY_ACCOMP_TEXTURE_LABEL,
    COPY_ACCOMP_BASS_LABEL,
    COPY_ACCOMP_KEY_LABEL,
    COPY_ACCOMP_METER_LABEL,
    COPY_ACCOMP_CHORD_LABEL,
    COPY_ACCOMP_CHORD_PLACEHOLDER,
    COPY_BTN_STEP_SEED,
    COPY_BTN_GENERATE_ACCOMP,
    COPY_BTN_SELECT_ALL,
    COPY_BTN_SELECT_NONE,
    COPY_BTN_ARM_CONFIRM,
    COPY_BTN_COMMIT_NOW,
    COPY_BTN_CANCEL_CONFIRM,
    COPY_BTN_ROLLBACK_DISCARD,
    COPY_BTN_ROLLBACK_REVERT,
    COPY_STAGE_IDLE,
    COPY_STAGE_PREVIEW,
    COPY_STAGE_ARMED,
    COPY_STAGE_COMMITTED,
    COPY_STAGE_ROLLED_BACK,
    COPY_STATUS_READY,
    COPY_STATUS_EMPTY_PROMPT,
    COPY_STATUS_SLOT_EMPTY,
    COPY_STATUS_NO_SELECTION,
    COPY_STATUS_WARN_REQUIRED,
    COPY_STATUS_HARD_BLOCKED,
    COPY_STATUS_ARMED,
    COPY_STATUS_COMMITTED,
    COPY_STATUS_ROLLED_BACK,
    COPY_STATUS_DISCARDED,
    COPY_ACC_ROOT,
    COPY_ACC_TABS,
    COPY_ACC_AUDITION_BAR,
    COPY_ACC_PROMPT_BOX,
    COPY_ACC_DIFF_CARD,
    COPY_ACC_RISK_METER,
    COPY_ACC_DELTA_BAR,
    COPY_ACC_MIX_DOCTOR,
    COPY_ACC_ACCOMP_SELECTOR,
    COPY_ACC_FOOTER,
];

pub const fn tab_label(tab: CopilotStudioTab) -> &'static str {
    match tab {
        CopilotStudioTab::Workspace => COPY_TAB_WORKSPACE,
        CopilotStudioTab::MixDoctor => COPY_TAB_MIX_DOCTOR,
        CopilotStudioTab::SymbolicAccomp => COPY_TAB_SYMBOLIC_ACCOMP,
    }
}

pub const fn audition_slot_label(slot: AuditionSlot) -> &'static str {
    match slot {
        AuditionSlot::Baseline => COPY_SLOT_BASELINE,
        AuditionSlot::ProposalA => COPY_SLOT_A,
        AuditionSlot::ProposalB => COPY_SLOT_B,
        AuditionSlot::ProposalC => COPY_SLOT_C,
    }
}

pub const fn risk_level_label(level: RiskLevel) -> &'static str {
    match level {
        RiskLevel::Low => COPY_RISK_LOW,
        RiskLevel::Moderate => COPY_RISK_MODERATE,
        RiskLevel::High => COPY_RISK_HIGH,
        RiskLevel::Blocked => COPY_RISK_BLOCKED,
    }
}

pub const fn confirmation_stage_label(stage: ConfirmationStage) -> &'static str {
    match stage {
        ConfirmationStage::Idle => COPY_STAGE_IDLE,
        ConfirmationStage::PreviewReady => COPY_STAGE_PREVIEW,
        ConfirmationStage::StepConfirmArmed => COPY_STAGE_ARMED,
        ConfirmationStage::Committed => COPY_STAGE_COMMITTED,
        ConfirmationStage::RolledBack => COPY_STAGE_ROLLED_BACK,
    }
}

pub const fn change_target_kind_label(kind: ChangeTargetKind) -> &'static str {
    match kind {
        ChangeTargetKind::InsertEffectNode => "效果器插入",
        ChangeTargetKind::TrackParameter => "效果参数",
        ChangeTargetKind::VolumeAndPan => "音量与声像",
        ChangeTargetKind::MidiClipNotes => "音符片段",
        ChangeTargetKind::ArrangementStructure => "段落编排",
    }
}

pub const fn mix_doctor_category_label(category: MixDoctorCategory) -> &'static str {
    match category {
        MixDoctorCategory::All => "全部诊断",
        MixDoctorCategory::SpectralMasking => "频谱冲突",
        MixDoctorCategory::LoudnessBalance => "响度平衡",
        MixDoctorCategory::StereoAndPhase => "声像与相位",
        MixDoctorCategory::DynamicsControl => "动态控制",
    }
}

pub const fn accomp_style_label(style: AccompStyle) -> &'static str {
    match style {
        AccompStyle::Pop => "流行",
        AccompStyle::LoFi => "低保真",
        AccompStyle::Edm => "电子舞曲",
        AccompStyle::Funk => "放克",
        AccompStyle::Jazz => "爵士",
        AccompStyle::Cinematic => "电影配乐",
        AccompStyle::Trap => "陷阱说唱",
        AccompStyle::OddMeter => "奇数拍律动",
    }
}

pub const fn harmony_texture_label(texture: HarmonyTexture) -> &'static str {
    match texture {
        HarmonyTexture::BlockChords => "柱式和弦",
        HarmonyTexture::ArpeggioUpDown => "分解琶音",
        HarmonyTexture::SyncopatedComping => "切分伴奏",
        HarmonyTexture::SustainedPad => "长音铺底",
    }
}

pub const fn bass_pocket_label(mode: BassPocketMode) -> &'static str {
    match mode {
        BassPocketMode::RootOctave => "根音八度",
        BassPocketMode::WalkingPassing => "行走低音",
        BassPocketMode::SyncopatedFunk => "切分放克",
        BassPocketMode::SubPedal => "持续低音",
    }
}

pub const fn key_root_label(root: MusicalKeyRoot) -> &'static str {
    match root {
        MusicalKeyRoot::C => "C 调",
        MusicalKeyRoot::D => "D 调",
        MusicalKeyRoot::E => "E 调",
        MusicalKeyRoot::F => "F 调",
        MusicalKeyRoot::G => "G 调",
        MusicalKeyRoot::A => "A 调",
        MusicalKeyRoot::B => "B 调",
    }
}

pub const fn scale_mode_label(mode: MusicalScaleMode) -> &'static str {
    match mode {
        MusicalScaleMode::Major => "自然大调",
        MusicalScaleMode::NaturalMinor => "自然小调",
        MusicalScaleMode::Dorian => "多利亚调式",
        MusicalScaleMode::Mixolydian => "混合利底亚调式",
        MusicalScaleMode::HarmonicMinor => "和声小调",
    }
}

pub const fn time_signature_label(meter: TimeSignaturePreset) -> &'static str {
    match meter {
        TimeSignaturePreset::FourFour => "四四拍",
        TimeSignaturePreset::ThreeFour => "三四拍",
        TimeSignaturePreset::SixEight => "六八拍",
        TimeSignaturePreset::FiveFour => "五四拍",
        TimeSignaturePreset::SevenEight => "七八拍",
    }
}

pub const fn chord_preset_label(preset: ChordProgressionPreset) -> &'static str {
    match preset {
        ChordProgressionPreset::PopAxis => "流行经典进行",
        ChordProgressionPreset::JazzTurnaround => "爵士二五一回转",
        ChordProgressionPreset::EpicMinor => "史诗小调推进",
        ChordProgressionPreset::LoFiNostalgia => "复古下行七和弦",
        ChordProgressionPreset::FunkVamp => "放克律动循环",
    }
}

pub const fn prompt_preset_label(preset: PromptPreset) -> &'static str {
    match preset {
        PromptPreset::CleanLowEndMasking => COPY_PRESET_LOW_END,
        PromptPreset::BalanceVocalAndBacking => COPY_PRESET_VOCAL_BALANCE,
        PromptPreset::GeneratePopEnsemble => COPY_PRESET_POP_ENSEMBLE,
        PromptPreset::MasteringLoudnessCheck => COPY_PRESET_MASTERING_CHECK,
    }
}

pub const fn prompt_preset_instruction(preset: PromptPreset) -> &'static str {
    match preset {
        PromptPreset::CleanLowEndMasking => {
            "清理底鼓与贝斯在低频段的掩蔽冲突，并保持低频单声道居中"
        }
        PromptPreset::BalanceVocalAndBacking => "提升主唱中高频清晰度，并为铺底音色做对称声像让位",
        PromptPreset::GeneratePopEnsemble => {
            "按当前调性与四四拍生成鼓组、锁拍贝斯与切分和声三轨伴奏"
        }
        PromptPreset::MasteringLoudnessCheck => "检查母带响度与真峰值余量，给出安全动态控制建议",
    }
}

pub fn format_selected_summary(selected: usize, total: usize, track_count: usize) -> String {
    format!("已勾选 {selected}/{total} 项改动 · 涉及 {track_count} 条音轨")
}

pub fn format_acoustic_summary(
    lufs_before: f32,
    lufs_after: f32,
    peak_after: f32,
    masking_drop_pct: f32,
) -> String {
    format!(
        "响度 {lufs_before:.1} → {lufs_after:.1} 响度单位 · 真峰值 {peak_after:.1} 分贝 · 掩蔽改善 {masking_drop_pct:.0}%"
    )
}

pub fn format_dependency_linked_notice(count: usize) -> String {
    format!("已自动连选 {count} 项前置依赖节点，避免孤立参数改动")
}

pub fn format_bars_and_seed(bars: u8, seed: u64) -> String {
    format!("小节数：{bars} 小节 · 律动编号：{seed}")
}
