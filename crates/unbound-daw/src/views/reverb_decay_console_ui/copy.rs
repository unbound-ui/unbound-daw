use crate::views::reverb_decay_console_ui::state::{CompareSlot, ConsoleFaderId};

pub const COPY_PANEL_TITLE: &str = "空间混响衰减与控制台";
pub const COPY_ACC_ROOT: &str = "空间混响衰减与控制台面板";
pub const COPY_ACC_CANVAS: &str = "分频混响衰减曲线、八路推子与预设对比画布";

pub const COPY_PRESET_LABEL: &str = "空间预设";
pub const COPY_BTN_PREV_PRESET: &str = "上个";
pub const COPY_BTN_NEXT_PRESET: &str = "下个";
pub const COPY_SLOT_A: &str = "方案甲";
pub const COPY_SLOT_B: &str = "方案乙";
pub const COPY_BTN_COPY_SLOT: &str = "复制对比";
pub const COPY_LOCK_DRY_WET_ON: &str = "锁定干湿比：开";
pub const COPY_LOCK_DRY_WET_OFF: &str = "锁定干湿比：关";
pub const COPY_BINAURAL_ON: &str = "双耳监听：开";
pub const COPY_BINAURAL_OFF: &str = "双耳监听：关";
pub const COPY_BTN_RESET_PRESET: &str = "恢复预设";

pub const COPY_SECTION_RT60_TITLE: &str = "分频混响衰减曲线";
pub const COPY_SECTION_RT60_HINT: &str = "拖拽低中高衰减节点与分频交越线实时重塑尾音";
pub const COPY_BAND_LOW: &str = "低频段";
pub const COPY_BAND_MID: &str = "中频段";
pub const COPY_BAND_HIGH: &str = "高频段";
pub const COPY_XOVER_LOW: &str = "低中分频";
pub const COPY_XOVER_HIGH: &str = "中高分频";
pub const COPY_AXIS_FREQ_TITLE: &str = "对数频率轴（六十三赫兹至十六千赫）";
pub const COPY_AXIS_TIME_TITLE: &str = "衰减时长（秒）";

pub const COPY_SECTION_FADER_TITLE: &str = "八路精密混响推子台";
pub const COPY_SECTION_FADER_HINT: &str = "拖拽推子调节参数 · 按住上档键精细微调 · 双击恢复默认";

pub const COPY_FADER_PRE_DELAY: &str = "预延迟";
pub const COPY_FADER_EARLY_LATE: &str = "早晚平衡";
pub const COPY_FADER_DIFFUSION: &str = "扩散度";
pub const COPY_FADER_MOD_RATE: &str = "调制速率";
pub const COPY_FADER_MOD_DEPTH: &str = "调制深度";
pub const COPY_FADER_HIGH_DAMPING: &str = "高频阻尼";
pub const COPY_FADER_STEREO_WIDTH: &str = "立体声宽度";
pub const COPY_FADER_DRY_WET: &str = "干湿比";

pub const COPY_PRESET_VIENNA_HALL: &str = "维也纳交响大厅";
pub const COPY_PRESET_CHAMBER_WOOD: &str = "木质室内乐厅";
pub const COPY_PRESET_STONE_CATHEDRAL: &str = "高穹顶石砌教堂";
pub const COPY_PRESET_DRY_VOCAL_BOOTH: &str = "干声人声录音棚";
pub const COPY_PRESET_NATURAL_PLATE: &str = "自然金属板混响";
pub const COPY_PRESET_JAZZ_CLUB: &str = "小型爵士俱乐部";
pub const COPY_PRESET_VINTAGE_SPRING: &str = "复古弹簧混响室";
pub const COPY_PRESET_POP_STUDIO: &str = "现代流行录音厅";
pub const COPY_PRESET_WAREHOUSE: &str = "巨型工业仓库";
pub const COPY_PRESET_FOREST_STAGE: &str = "森林露天剧场";
pub const COPY_PRESET_OPERA_HOUSE: &str = "古典歌剧院主厅";
pub const COPY_PRESET_CANYON_ECHO: &str = "深邃峡谷自然回声";

pub const COPY_STATUS_READY: &str = "分频衰减曲线与八路控制台已就绪，支持双槽即时对比";
pub const COPY_STATUS_PRESET_SWITCHED: &str = "已切换声学空间脉冲预设";
pub const COPY_STATUS_PRESET_SWITCHED_LOCKED: &str = "已切换声学空间预设（已保持锁定干湿比）";
pub const COPY_STATUS_SLOT_A: &str = "当前监听方案甲对比槽位";
pub const COPY_STATUS_SLOT_B: &str = "当前监听方案乙对比槽位";
pub const COPY_STATUS_SLOT_COPIED: &str = "已将当前方案参数复制到另一对比槽位";
pub const COPY_STATUS_LOCK_ON: &str = "已开启锁定干湿比，切换预设或对比槽位保持干湿比不变";
pub const COPY_STATUS_LOCK_OFF: &str = "已关闭锁定干湿比，切换预设将同步载入默认干湿比";
pub const COPY_STATUS_BINAURAL_ON: &str = "已开启双耳空间监听模式";
pub const COPY_STATUS_BINAURAL_OFF: &str = "已切换回标准立体声监听模式";
pub const COPY_STATUS_RT60_UPDATED: &str = "已实时更新分频混响衰减曲线与交越频点";
pub const COPY_STATUS_FADER_UPDATED: &str = "已调节控制台精密推子参数";
pub const COPY_STATUS_FADER_RESET: &str = "已将选中推子恢复至当前预设默认值";
pub const COPY_STATUS_PRESET_RESET: &str = "已恢复当前槽位声学预设出厂参数";

pub const COPY_FOOTER_OVERVIEW_TITLE: &str = "混响总览";
pub const COPY_FOOTER_MODE_BINAURAL: &str = "监听：双耳";
pub const COPY_FOOTER_MODE_STEREO: &str = "监听：立体声";
pub const COPY_FOOTER_LOCK_BADGE: &str = "干湿锁定";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PRESET_LABEL,
    COPY_BTN_PREV_PRESET,
    COPY_BTN_NEXT_PRESET,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_BTN_COPY_SLOT,
    COPY_LOCK_DRY_WET_ON,
    COPY_LOCK_DRY_WET_OFF,
    COPY_BINAURAL_ON,
    COPY_BINAURAL_OFF,
    COPY_BTN_RESET_PRESET,
    COPY_SECTION_RT60_TITLE,
    COPY_SECTION_RT60_HINT,
    COPY_BAND_LOW,
    COPY_BAND_MID,
    COPY_BAND_HIGH,
    COPY_XOVER_LOW,
    COPY_XOVER_HIGH,
    COPY_AXIS_FREQ_TITLE,
    COPY_AXIS_TIME_TITLE,
    COPY_SECTION_FADER_TITLE,
    COPY_SECTION_FADER_HINT,
    COPY_FADER_PRE_DELAY,
    COPY_FADER_EARLY_LATE,
    COPY_FADER_DIFFUSION,
    COPY_FADER_MOD_RATE,
    COPY_FADER_MOD_DEPTH,
    COPY_FADER_HIGH_DAMPING,
    COPY_FADER_STEREO_WIDTH,
    COPY_FADER_DRY_WET,
    COPY_PRESET_VIENNA_HALL,
    COPY_PRESET_CHAMBER_WOOD,
    COPY_PRESET_STONE_CATHEDRAL,
    COPY_PRESET_DRY_VOCAL_BOOTH,
    COPY_PRESET_NATURAL_PLATE,
    COPY_PRESET_JAZZ_CLUB,
    COPY_PRESET_VINTAGE_SPRING,
    COPY_PRESET_POP_STUDIO,
    COPY_PRESET_WAREHOUSE,
    COPY_PRESET_FOREST_STAGE,
    COPY_PRESET_OPERA_HOUSE,
    COPY_PRESET_CANYON_ECHO,
    COPY_STATUS_READY,
    COPY_STATUS_PRESET_SWITCHED,
    COPY_STATUS_PRESET_SWITCHED_LOCKED,
    COPY_STATUS_SLOT_A,
    COPY_STATUS_SLOT_B,
    COPY_STATUS_SLOT_COPIED,
    COPY_STATUS_LOCK_ON,
    COPY_STATUS_LOCK_OFF,
    COPY_STATUS_BINAURAL_ON,
    COPY_STATUS_BINAURAL_OFF,
    COPY_STATUS_RT60_UPDATED,
    COPY_STATUS_FADER_UPDATED,
    COPY_STATUS_FADER_RESET,
    COPY_STATUS_PRESET_RESET,
    COPY_FOOTER_OVERVIEW_TITLE,
    COPY_FOOTER_MODE_BINAURAL,
    COPY_FOOTER_MODE_STEREO,
    COPY_FOOTER_LOCK_BADGE,
];

#[must_use]
pub const fn fader_label(fader: ConsoleFaderId) -> &'static str {
    match fader {
        ConsoleFaderId::PreDelay => COPY_FADER_PRE_DELAY,
        ConsoleFaderId::EarlyLateBalance => COPY_FADER_EARLY_LATE,
        ConsoleFaderId::Diffusion => COPY_FADER_DIFFUSION,
        ConsoleFaderId::ModRate => COPY_FADER_MOD_RATE,
        ConsoleFaderId::ModDepth => COPY_FADER_MOD_DEPTH,
        ConsoleFaderId::HighDamping => COPY_FADER_HIGH_DAMPING,
        ConsoleFaderId::StereoWidth => COPY_FADER_STEREO_WIDTH,
        ConsoleFaderId::DryWet => COPY_FADER_DRY_WET,
    }
}

#[must_use]
pub const fn compare_slot_label(slot: CompareSlot) -> &'static str {
    match slot {
        CompareSlot::SlotA => COPY_SLOT_A,
        CompareSlot::SlotB => COPY_SLOT_B,
    }
}

#[must_use]
pub fn format_preset_index(index: usize, total: usize) -> String {
    format!("{:02}/{:02}", index + 1, total)
}

#[must_use]
pub fn format_rt60_seconds(seconds: f32) -> String {
    let safe = if seconds.is_finite() {
        seconds.clamp(0.15, 12.0)
    } else {
        1.5
    };
    format!("{safe:.2} 秒")
}

#[must_use]
pub fn format_freq_hz(freq_hz: f32) -> String {
    let safe = if freq_hz.is_finite() {
        freq_hz.clamp(63.0, 16_000.0)
    } else {
        1000.0
    };
    if safe >= 1000.0 {
        format!("{:.1} 千赫", safe / 1000.0)
    } else {
        format!("{safe:.0} 赫兹")
    }
}

#[must_use]
pub fn format_axis_freq_tick(freq_hz: f32) -> String {
    if freq_hz >= 1000.0 {
        let khz = (freq_hz / 1000.0).round() as i32;
        format!("{khz}千")
    } else {
        let hz = freq_hz.round() as i32;
        format!("{hz}")
    }
}

#[must_use]
pub fn format_axis_time_tick(seconds: f32) -> String {
    if seconds >= 1.0 {
        format!("{seconds:.0}秒")
    } else {
        format!("{seconds:.1}秒")
    }
}

#[must_use]
pub fn format_fader_value(fader: ConsoleFaderId, value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    match fader {
        ConsoleFaderId::PreDelay => format!("{:.0} 毫秒", safe.clamp(0.0, 250.0)),
        ConsoleFaderId::EarlyLateBalance => {
            let clamped = safe.clamp(-12.0, 12.0);
            if clamped > 0.05 {
                format!("+{clamped:.1} 分贝")
            } else {
                format!("{clamped:.1} 分贝")
            }
        }
        ConsoleFaderId::Diffusion => format!("{:.0}%", safe.clamp(0.0, 100.0)),
        ConsoleFaderId::ModRate => format!("{:.2} 赫兹", safe.clamp(0.05, 5.0)),
        ConsoleFaderId::ModDepth => format!("{:.1} 音分", safe.clamp(0.0, 50.0)),
        ConsoleFaderId::HighDamping => format!("{:.0}%", safe.clamp(0.0, 100.0)),
        ConsoleFaderId::StereoWidth => format!("{:.0}%", safe.clamp(0.0, 200.0)),
        ConsoleFaderId::DryWet => format!("{:.0}%", safe.clamp(0.0, 100.0)),
    }
}

#[must_use]
pub fn format_overview_badge(rt60_mid_s: f32, pre_delay_ms: f32, dry_wet_pct: f32) -> String {
    let rt = if rt60_mid_s.is_finite() {
        rt60_mid_s.clamp(0.15, 12.0)
    } else {
        1.8
    };
    let pd = if pre_delay_ms.is_finite() {
        pre_delay_ms.clamp(0.0, 250.0)
    } else {
        18.0
    };
    let dw = if dry_wet_pct.is_finite() {
        dry_wet_pct.clamp(0.0, 100.0)
    } else {
        35.0
    };
    format!("中频衰减 {rt:.2} 秒 · 预延迟 {pd:.0} 毫秒 · 干湿 {dw:.0}%")
}
