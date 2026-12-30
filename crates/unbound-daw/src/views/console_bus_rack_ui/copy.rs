use crate::views::console_bus_rack_ui::state::{
    AbSnapshotSlot, CalibrationKnobId, ConsoleTopologyKind, TapeFormulaTag, TapeSpeedSetting,
};

pub const COPY_PANEL_TITLE: &str = "模拟调音台母线校准机架";
pub const COPY_ACC_ROOT: &str = "模拟调音台母线校准机架与编组联动主面板";
pub const COPY_ACC_CANVAS: &str = "三拓扑控台选择、八组编组联动、物理校准旋钮与对比条画布";

pub const COPY_SECTION_TOPOLOGY: &str = "调音台母线拓扑";
pub const COPY_SECTION_TOPOLOGY_HINT: &str =
    "切换三类经典模拟电路拓扑 · 实时展示谐波特征与变压器染色深度";
pub const COPY_SECTION_GROUP_LINK: &str = "8 组编组联动机架";
pub const COPY_SECTION_GROUP_LINK_HINT: &str =
    "独立激活编组、查看绑定轨数、微调单组驱动偏移与旁通切换";
pub const COPY_SECTION_KNOBS: &str = "物理校准旋钮排";
pub const COPY_SECTION_KNOBS_HINT: &str = "拖拽微调步进 · 双击旋钮归零复位 · 耦合带速档位";

pub const COPY_TOPOLOGY_BRITISH_NAME: &str = "英式 VCA 控台";
pub const COPY_TOPOLOGY_BRITISH_CIRCUIT: &str = "双平衡 VCA · 紧致奇次";
pub const COPY_TOPOLOGY_BRITISH_HARMONIC: &str = "干脆瞬态 · 低串音 · 收紧极低频";

pub const COPY_TOPOLOGY_AMERICAN_NAME: &str = "美式离散 A 类";
pub const COPY_TOPOLOGY_AMERICAN_CIRCUIT: &str = "全离散 A 类 · 偶次突出";
pub const COPY_TOPOLOGY_AMERICAN_HARMONIC: &str = "厚实中低频 · 变压器温和中频隆起";

pub const COPY_TOPOLOGY_TUBE_NAME: &str = "电子管母线";
pub const COPY_TOPOLOGY_TUBE_CIRCUIT: &str = "三极管推挽 · 宽广非对称";
pub const COPY_TOPOLOGY_TUBE_HARMONIC: &str = "丝滑高频滚降 · 宽广邻道空间粘合";

pub const COPY_LABEL_TRANSFORMER_DEPTH: &str = "变压器染色深度";
pub const COPY_LABEL_ACTIVE_BADGE: &str = "当前生效";
pub const COPY_LABEL_STANDBY_BADGE: &str = "待命";

pub const COPY_GROUP_LINKED_ON: &str = "联动中";
pub const COPY_GROUP_LINKED_OFF: &str = "独立";
pub const COPY_GROUP_BYPASS_ON: &str = "已旁通";
pub const COPY_GROUP_BYPASS_OFF: &str = "直通";
pub const COPY_GROUP_DRIVE_LABEL: &str = "驱动偏移";

pub const COPY_KNOB_CROSSTALK: &str = "串音强度";
pub const COPY_KNOB_TAPE_NOISE: &str = "磁带底噪";
pub const COPY_KNOB_BIAS_TRIM: &str = "偏磁微调";
pub const COPY_KNOB_INPUT_DRIVE: &str = "输入驱动";
pub const COPY_KNOB_OUTPUT_MAKEUP: &str = "输出补偿";
pub const COPY_KNOB_TRANSFORMER: &str = "变压器染色";

pub const COPY_LABEL_TAPE_SPEED: &str = "带速档位";
pub const COPY_LABEL_SPEED_7_5: &str = "7.5 IPS 暖厚";
pub const COPY_LABEL_SPEED_15: &str = "15 IPS 标准";
pub const COPY_LABEL_SPEED_30: &str = "30 IPS 延展";

pub const COPY_LABEL_FORMULA: &str = "磁带配方";
pub const COPY_FORMULA_456: &str = "456 经典暖厚";
pub const COPY_FORMULA_900: &str = "900 高净空";
pub const COPY_FORMULA_GP9: &str = "GP9 低噪延展";
pub const COPY_FORMULA_250: &str = "250 复古饱和";

pub const COPY_AB_SLOT_A: &str = "快照 A";
pub const COPY_AB_SLOT_B: &str = "快照 B";
pub const COPY_BTN_COPY_A_TO_B: &str = "复制 A→B";
pub const COPY_BTN_AUTO_GAIN: &str = "-18 dBFS = 0 VU 自动校准";
pub const COPY_BTN_BYPASS_OFF: &str = "旁通对比";
pub const COPY_BTN_BYPASS_ON: &str = "旁通生效";
pub const COPY_LABEL_CALIBRATED: &str = "增益分级已对齐";
pub const COPY_LABEL_DOUBLE_CLICK_RESET: &str = "双击旋钮归零";

pub const COPY_STATUS_READY: &str = "母线校准就绪 · 0 VU 对齐 -18 dBFS";
pub const COPY_STATUS_COPIED_A_TO_B: &str = "已将当前快照 A 参数复制至快照 B";
pub const COPY_STATUS_AUTO_CALIBRATED: &str = "已完成 -18 dBFS = 0 VU 自动增益分级校准";
pub const COPY_STATUS_BYPASS_ENABLED: &str = "已开启全链路旁通对比";
pub const COPY_STATUS_BYPASS_DISABLED: &str = "已恢复模拟母线染色处理";
pub const COPY_STATUS_KNOB_RESET: &str = "已将旋钮归零复位至校准基准";

pub const COPY_BUS_NAME_0: &str = "鼓组母线";
pub const COPY_BUS_NAME_1: &str = "贝斯母线";
pub const COPY_BUS_NAME_2: &str = "主唱人声";
pub const COPY_BUS_NAME_3: &str = "电吉他组";
pub const COPY_BUS_NAME_4: &str = "键盘合成";
pub const COPY_BUS_NAME_5: &str = "弦乐铜管";
pub const COPY_BUS_NAME_6: &str = "效果返送";
pub const COPY_BUS_NAME_7: &str = "立体声总轨";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_TOPOLOGY,
    COPY_SECTION_TOPOLOGY_HINT,
    COPY_SECTION_GROUP_LINK,
    COPY_SECTION_GROUP_LINK_HINT,
    COPY_SECTION_KNOBS,
    COPY_SECTION_KNOBS_HINT,
    COPY_TOPOLOGY_BRITISH_NAME,
    COPY_TOPOLOGY_BRITISH_CIRCUIT,
    COPY_TOPOLOGY_BRITISH_HARMONIC,
    COPY_TOPOLOGY_AMERICAN_NAME,
    COPY_TOPOLOGY_AMERICAN_CIRCUIT,
    COPY_TOPOLOGY_AMERICAN_HARMONIC,
    COPY_TOPOLOGY_TUBE_NAME,
    COPY_TOPOLOGY_TUBE_CIRCUIT,
    COPY_TOPOLOGY_TUBE_HARMONIC,
    COPY_LABEL_TRANSFORMER_DEPTH,
    COPY_LABEL_ACTIVE_BADGE,
    COPY_LABEL_STANDBY_BADGE,
    COPY_GROUP_LINKED_ON,
    COPY_GROUP_LINKED_OFF,
    COPY_GROUP_BYPASS_ON,
    COPY_GROUP_BYPASS_OFF,
    COPY_GROUP_DRIVE_LABEL,
    COPY_KNOB_CROSSTALK,
    COPY_KNOB_TAPE_NOISE,
    COPY_KNOB_BIAS_TRIM,
    COPY_KNOB_INPUT_DRIVE,
    COPY_KNOB_OUTPUT_MAKEUP,
    COPY_KNOB_TRANSFORMER,
    COPY_LABEL_TAPE_SPEED,
    COPY_LABEL_SPEED_7_5,
    COPY_LABEL_SPEED_15,
    COPY_LABEL_SPEED_30,
    COPY_LABEL_FORMULA,
    COPY_FORMULA_456,
    COPY_FORMULA_900,
    COPY_FORMULA_GP9,
    COPY_FORMULA_250,
    COPY_AB_SLOT_A,
    COPY_AB_SLOT_B,
    COPY_BTN_COPY_A_TO_B,
    COPY_BTN_AUTO_GAIN,
    COPY_BTN_BYPASS_OFF,
    COPY_BTN_BYPASS_ON,
    COPY_LABEL_CALIBRATED,
    COPY_LABEL_DOUBLE_CLICK_RESET,
    COPY_STATUS_READY,
    COPY_STATUS_COPIED_A_TO_B,
    COPY_STATUS_AUTO_CALIBRATED,
    COPY_STATUS_BYPASS_ENABLED,
    COPY_STATUS_BYPASS_DISABLED,
    COPY_STATUS_KNOB_RESET,
    COPY_BUS_NAME_0,
    COPY_BUS_NAME_1,
    COPY_BUS_NAME_2,
    COPY_BUS_NAME_3,
    COPY_BUS_NAME_4,
    COPY_BUS_NAME_5,
    COPY_BUS_NAME_6,
    COPY_BUS_NAME_7,
];

#[must_use]
pub const fn topology_name_label(kind: ConsoleTopologyKind) -> &'static str {
    match kind {
        ConsoleTopologyKind::BritishVca => COPY_TOPOLOGY_BRITISH_NAME,
        ConsoleTopologyKind::AmericanDiscrete => COPY_TOPOLOGY_AMERICAN_NAME,
        ConsoleTopologyKind::TubeBus => COPY_TOPOLOGY_TUBE_NAME,
    }
}

#[must_use]
pub const fn topology_circuit_badge(kind: ConsoleTopologyKind) -> &'static str {
    match kind {
        ConsoleTopologyKind::BritishVca => COPY_TOPOLOGY_BRITISH_CIRCUIT,
        ConsoleTopologyKind::AmericanDiscrete => COPY_TOPOLOGY_AMERICAN_CIRCUIT,
        ConsoleTopologyKind::TubeBus => COPY_TOPOLOGY_TUBE_CIRCUIT,
    }
}

#[must_use]
pub const fn topology_harmonic_summary(kind: ConsoleTopologyKind) -> &'static str {
    match kind {
        ConsoleTopologyKind::BritishVca => COPY_TOPOLOGY_BRITISH_HARMONIC,
        ConsoleTopologyKind::AmericanDiscrete => COPY_TOPOLOGY_AMERICAN_HARMONIC,
        ConsoleTopologyKind::TubeBus => COPY_TOPOLOGY_TUBE_HARMONIC,
    }
}

#[must_use]
pub const fn tape_speed_label(speed: TapeSpeedSetting) -> &'static str {
    match speed {
        TapeSpeedSetting::Ips7_5 => COPY_LABEL_SPEED_7_5,
        TapeSpeedSetting::Ips15 => COPY_LABEL_SPEED_15,
        TapeSpeedSetting::Ips30 => COPY_LABEL_SPEED_30,
    }
}

#[must_use]
pub const fn tape_formula_label(formula: TapeFormulaTag) -> &'static str {
    match formula {
        TapeFormulaTag::Formula456 => COPY_FORMULA_456,
        TapeFormulaTag::Formula900 => COPY_FORMULA_900,
        TapeFormulaTag::FormulaGp9 => COPY_FORMULA_GP9,
        TapeFormulaTag::Formula250 => COPY_FORMULA_250,
    }
}

#[must_use]
pub const fn knob_label(knob: CalibrationKnobId) -> &'static str {
    match knob {
        CalibrationKnobId::CrosstalkAmount => COPY_KNOB_CROSSTALK,
        CalibrationKnobId::TapeNoiseLevel => COPY_KNOB_TAPE_NOISE,
        CalibrationKnobId::BiasTrimDb => COPY_KNOB_BIAS_TRIM,
        CalibrationKnobId::InputDriveDb => COPY_KNOB_INPUT_DRIVE,
        CalibrationKnobId::OutputMakeupDb => COPY_KNOB_OUTPUT_MAKEUP,
        CalibrationKnobId::TransformerDepth => COPY_KNOB_TRANSFORMER,
    }
}

#[must_use]
pub const fn ab_slot_label(slot: AbSnapshotSlot) -> &'static str {
    match slot {
        AbSnapshotSlot::SlotA => COPY_AB_SLOT_A,
        AbSnapshotSlot::SlotB => COPY_AB_SLOT_B,
    }
}

#[must_use]
pub fn format_signed_db(value_db: f32, min_db: f32, max_db: f32) -> String {
    let v = if value_db.is_finite() {
        value_db.clamp(min_db, max_db)
    } else {
        0.0
    };
    if v >= 0.05 {
        format!("+{v:.1} dB")
    } else if v <= -0.05 {
        format!("{v:.1} dB")
    } else {
        "0.0 dB".to_string()
    }
}

#[must_use]
pub fn format_crosstalk_db(norm: f32) -> String {
    let n = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let db = -58.0 + n * 22.0;
    format!("{db:.1} dB")
}

#[must_use]
pub fn format_noise_floor_dbfs(norm: f32) -> String {
    let n = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if n <= 0.005 {
        "静音".to_string()
    } else {
        let dbfs = -84.0 + n * 24.0;
        format!("{dbfs:.1} dBFS")
    }
}

#[must_use]
pub fn format_percent_norm(norm: f32) -> String {
    let pct = if norm.is_finite() {
        (norm.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("{pct}%")
}

#[must_use]
pub fn format_delta_thd_badge(delta_thd_pct: f32) -> String {
    let v = if delta_thd_pct.is_finite() {
        delta_thd_pct.clamp(-15.0, 15.0)
    } else {
        0.0
    };
    format!("ΔTHD {v:+.2}%")
}

#[must_use]
pub fn format_delta_level_badge(delta_level_db: f32) -> String {
    let v = if delta_level_db.is_finite() {
        delta_level_db.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    format!("Δ电平 {v:+.2} dB")
}

#[must_use]
pub fn format_group_tracks_badge(count: u16) -> String {
    format!("{count} 轨")
}

#[must_use]
pub fn format_group_header(group_index: usize) -> String {
    format!("编组 {}", group_index + 1)
}
