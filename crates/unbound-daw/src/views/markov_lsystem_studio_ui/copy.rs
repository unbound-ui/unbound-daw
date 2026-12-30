pub const COPY_ACC_ROOT: &str = "马尔可夫与 L-System 算法作曲控制台";
pub const COPY_ACC_CANVAS: &str = "马尔可夫热力矩阵、L-System 分形规则与种子演化画布";

pub const COPY_STUDIO_TITLE: &str = "马尔可夫与 L-System 算法作曲台";
pub const COPY_STUDIO_SUBTITLE: &str = "概率转移矩阵、分形规则展开与确定性种子演化控制";

pub const COPY_MARKOV_TITLE: &str = "马尔可夫转移矩阵";
pub const COPY_MARKOV_SUBTITLE: &str = "拖拽单元格调节转移权重，点击行归一化保持概率和为 100%";
pub const COPY_MARKOV_ORDER_FIRST: &str = "一阶转移";
pub const COPY_MARKOV_ORDER_SECOND: &str = "二阶转移";
pub const COPY_MARKOV_PAGE_LOW: &str = "状态 1-8";
pub const COPY_MARKOV_PAGE_HIGH: &str = "状态 9-16";
pub const COPY_MARKOV_NORMALIZE_ROW: &str = "行归一化";
pub const COPY_MARKOV_NORMALIZE_ALL: &str = "全表归一化";
pub const COPY_MARKOV_TEMPERATURE: &str = "温度";
pub const COPY_MARKOV_ACTIVE_EDGE: &str = "活跃转移";
pub const COPY_MARKOV_ROW_SUM: &str = "行和";

pub const COPY_LSYSTEM_TITLE: &str = "L-System 分形规则";
pub const COPY_LSYSTEM_AXIOM: &str = "公理";
pub const COPY_LSYSTEM_DEPTH: &str = "迭代深度";
pub const COPY_LSYSTEM_ADD_RULE: &str = "新增规则";
pub const COPY_LSYSTEM_REMOVE_RULE: &str = "移除";
pub const COPY_LSYSTEM_RULE_ON: &str = "启用";
pub const COPY_LSYSTEM_RULE_OFF: &str = "停用";
pub const COPY_LSYSTEM_TURTLE_LABEL: &str = "海龟映射";
pub const COPY_LSYSTEM_TURTLE_INTERVAL: &str = "音程步进";
pub const COPY_LSYSTEM_TURTLE_FIFTHS: &str = "五度循环";
pub const COPY_LSYSTEM_TURTLE_CHORD: &str = "和弦分解";
pub const COPY_LSYSTEM_TURTLE_DURATION: &str = "时值律动";
pub const COPY_LSYSTEM_CONTOUR_TITLE: &str = "展开序列轮廓预览";
pub const COPY_LSYSTEM_CURSOR_LABEL: &str = "当前游标";

pub const COPY_EVOLUTION_TITLE: &str = "确定性种子冻结与变奏演化";
pub const COPY_SEED_LABEL: &str = "随机种子";
pub const COPY_SEED_REROLL: &str = "重摇种子";
pub const COPY_FREEZE_RHYTHM: &str = "冻结节奏";
pub const COPY_FREEZE_PITCH: &str = "冻结音高";
pub const COPY_FREEZE_VELOCITY: &str = "冻结力度";
pub const COPY_FREEZE_PROBABILITY: &str = "冻结概率";
pub const COPY_MUTATION_RATE: &str = "突变率";
pub const COPY_EVOLUTION_CYCLE: &str = "跨小节演化";
pub const COPY_HARMONY_SNAP: &str = "和声吸附";
pub const COPY_HARMONY_ON: &str = "已开启";
pub const COPY_HARMONY_OFF: &str = "已关闭";
pub const COPY_SNAPSHOT_LABEL: &str = "变奏快照";
pub const COPY_BAKE_MIDI_CLIP: &str = "烘焙至 MIDI 片段";
pub const COPY_BAKE_READY: &str = "就绪";
pub const COPY_BAKE_DONE_PREFIX: &str = "已烘焙";

pub const COPY_SCALE_DORIAN: &str = "D 多利亚调式";
pub const COPY_SCALE_MINOR: &str = "A 自然小调";
pub const COPY_SCALE_MAJOR: &str = "C 自然大调";
pub const COPY_SCALE_PENTATONIC: &str = "C 五声音阶";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_STUDIO_TITLE,
    COPY_STUDIO_SUBTITLE,
    COPY_MARKOV_TITLE,
    COPY_MARKOV_SUBTITLE,
    COPY_MARKOV_ORDER_FIRST,
    COPY_MARKOV_ORDER_SECOND,
    COPY_MARKOV_PAGE_LOW,
    COPY_MARKOV_PAGE_HIGH,
    COPY_MARKOV_NORMALIZE_ROW,
    COPY_MARKOV_NORMALIZE_ALL,
    COPY_MARKOV_TEMPERATURE,
    COPY_MARKOV_ACTIVE_EDGE,
    COPY_MARKOV_ROW_SUM,
    COPY_LSYSTEM_TITLE,
    COPY_LSYSTEM_AXIOM,
    COPY_LSYSTEM_DEPTH,
    COPY_LSYSTEM_ADD_RULE,
    COPY_LSYSTEM_REMOVE_RULE,
    COPY_LSYSTEM_RULE_ON,
    COPY_LSYSTEM_RULE_OFF,
    COPY_LSYSTEM_TURTLE_LABEL,
    COPY_LSYSTEM_TURTLE_INTERVAL,
    COPY_LSYSTEM_TURTLE_FIFTHS,
    COPY_LSYSTEM_TURTLE_CHORD,
    COPY_LSYSTEM_TURTLE_DURATION,
    COPY_LSYSTEM_CONTOUR_TITLE,
    COPY_LSYSTEM_CURSOR_LABEL,
    COPY_EVOLUTION_TITLE,
    COPY_SEED_LABEL,
    COPY_SEED_REROLL,
    COPY_FREEZE_RHYTHM,
    COPY_FREEZE_PITCH,
    COPY_FREEZE_VELOCITY,
    COPY_FREEZE_PROBABILITY,
    COPY_MUTATION_RATE,
    COPY_EVOLUTION_CYCLE,
    COPY_HARMONY_SNAP,
    COPY_HARMONY_ON,
    COPY_HARMONY_OFF,
    COPY_SNAPSHOT_LABEL,
    COPY_BAKE_MIDI_CLIP,
    COPY_BAKE_READY,
    COPY_BAKE_DONE_PREFIX,
    COPY_SCALE_DORIAN,
    COPY_SCALE_MINOR,
    COPY_SCALE_MAJOR,
    COPY_SCALE_PENTATONIC,
];

const STATE_NOTE_NAMES: [&str; 16] = [
    "C3", "D3", "E3", "F3", "G3", "A3", "B3", "C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5", "休",
];

#[must_use]
pub fn state_label(index: usize) -> &'static str {
    STATE_NOTE_NAMES.get(index).copied().unwrap_or("休")
}

#[must_use]
pub fn format_seed_hex(seed: u64) -> String {
    format!("{seed:016X}")
}

#[must_use]
pub fn format_temperature(temperature: f32) -> String {
    let clamped = if temperature.is_finite() {
        temperature.clamp(0.05, 4.0)
    } else {
        1.0
    };
    format!("{clamped:.2}")
}

#[must_use]
pub fn format_percent(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_cell_weight(weight: f32) -> String {
    let clamped = if weight.is_finite() {
        weight.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}")
}

#[must_use]
pub fn format_evolution_bars(bars: u8) -> String {
    let clamped = bars.clamp(1, 32);
    format!("{clamped} 小节")
}

#[must_use]
pub fn format_depth(depth: u8) -> String {
    let clamped = depth.clamp(1, 6);
    format!("{clamped} 代")
}

#[must_use]
pub fn format_bake_status(bake_count: u32) -> String {
    if bake_count == 0 {
        COPY_BAKE_READY.to_string()
    } else {
        format!("{COPY_BAKE_DONE_PREFIX} {bake_count} 次")
    }
}
