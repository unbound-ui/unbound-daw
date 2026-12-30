#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudCopyEntry {
    pub key: &'static str,
    pub zh_cn: &'static str,
}

pub const UI_COPY_CATALOG: &[HudCopyEntry] = &[
    HudCopyEntry {
        key: "hud_title",
        zh_cn: "量化跟拍与安全状态",
    },
    HudCopyEntry {
        key: "beat_follow",
        zh_cn: "跟拍锁定",
    },
    HudCopyEntry {
        key: "beat_free",
        zh_cn: "自由同步",
    },
    HudCopyEntry {
        key: "follow_queue",
        zh_cn: "跟拍动作队列",
    },
    HudCopyEntry {
        key: "mode_idle",
        zh_cn: "待机",
    },
    HudCopyEntry {
        key: "mode_record",
        zh_cn: "首遍录制",
    },
    HudCopyEntry {
        key: "mode_overdub",
        zh_cn: "循环叠录",
    },
    HudCopyEntry {
        key: "mode_punch",
        zh_cn: "切入叠录",
    },
    HudCopyEntry {
        key: "safety_limiter",
        zh_cn: "安全限幅已启用",
    },
    HudCopyEntry {
        key: "sanitized_warn",
        zh_cn: "已净化异常采样",
    },
];

pub const COPY_BPM_LABEL: &str = "当前速度";
pub const COPY_TARGET_BPM_LABEL: &str = "目标速度";
pub const COPY_BEAT_PHASE_LABEL: &str = "拍相位";
pub const COPY_BAR_PHASE_LABEL: &str = "小节相位";
pub const COPY_PEAK_LABEL: &str = "输出峰值";
pub const COPY_LIMITER_STANDBY: &str = "安全限幅待命";
pub const COPY_QUEUE_EMPTY: &str = "当前无待执行跟拍动作";
pub const COPY_MODE_SECTION: &str = "循环器状态";

#[must_use]
pub fn copy_zh_cn(key: &str) -> &'static str {
    for entry in UI_COPY_CATALOG {
        if entry.key == key {
            return entry.zh_cn;
        }
    }
    "待机"
}

#[must_use]
pub const fn sync_status_key(locked: bool) -> &'static str {
    if locked { "beat_follow" } else { "beat_free" }
}

#[must_use]
pub fn sync_status_label(locked: bool) -> &'static str {
    copy_zh_cn(sync_status_key(locked))
}

#[must_use]
pub fn looper_mode_label(mode_key: &str) -> &'static str {
    match mode_key {
        "mode_idle" | "mode_record" | "mode_overdub" | "mode_punch" => copy_zh_cn(mode_key),
        _ => copy_zh_cn("mode_idle"),
    }
}

#[must_use]
pub fn format_bpm(bpm: f32) -> String {
    format!("{bpm:.1} 拍/分")
}

#[must_use]
pub fn format_peak_db(peak_db: f32) -> String {
    format!("{peak_db:.1} 分贝")
}

#[must_use]
pub fn format_countdown_beats(beats: f32) -> String {
    format!("{beats:.2} 拍后")
}

#[must_use]
pub fn format_beat_indicator(beat_in_bar: u8, time_sig_num: u8) -> String {
    format!("第 {beat_in_bar}/{time_sig_num} 拍")
}

#[must_use]
pub fn format_sanitized_notice(count: u64) -> String {
    format!("{}（{count}）", copy_zh_cn("sanitized_warn"))
}
