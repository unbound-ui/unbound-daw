#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiCopyEntry {
    pub key: &'static str,
    pub zh_cn: &'static str,
}

pub const UI_COPY_CATALOG: &[UiCopyEntry] = &[
    UiCopyEntry {
        key: "panel_title",
        zh_cn: "现场循环场景矩阵",
    },
    UiCopyEntry {
        key: "launch_scene",
        zh_cn: "触发场景",
    },
    UiCopyEntry {
        key: "stop_all",
        zh_cn: "全部停止",
    },
    UiCopyEntry {
        key: "arm_track",
        zh_cn: "预备录音",
    },
    UiCopyEntry {
        key: "mute_track",
        zh_cn: "静音",
    },
    UiCopyEntry {
        key: "solo_track",
        zh_cn: "独奏",
    },
    UiCopyEntry {
        key: "state_empty",
        zh_cn: "空槽位",
    },
    UiCopyEntry {
        key: "state_recording",
        zh_cn: "录音中",
    },
    UiCopyEntry {
        key: "state_overdub",
        zh_cn: "叠录中",
    },
    UiCopyEntry {
        key: "state_playing",
        zh_cn: "播放中",
    },
    UiCopyEntry {
        key: "state_queued",
        zh_cn: "等待量化",
    },
    UiCopyEntry {
        key: "state_stopped",
        zh_cn: "已停止",
    },
    UiCopyEntry {
        key: "track_prefix",
        zh_cn: "音轨",
    },
    UiCopyEntry {
        key: "scene_prefix",
        zh_cn: "场景",
    },
    UiCopyEntry {
        key: "active_scene",
        zh_cn: "当前场景",
    },
    UiCopyEntry {
        key: "quantize_progress",
        zh_cn: "量化倒计时",
    },
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    for entry in UI_COPY_CATALOG {
        if entry.key == key {
            return entry.zh_cn;
        }
    }
    "现场循环场景矩阵"
}

#[must_use]
pub fn state_label(state_key: &str) -> &'static str {
    match state_key {
        "state_empty" | "empty" => copy_text("state_empty"),
        "state_recording" | "recording" => copy_text("state_recording"),
        "state_overdub" | "overdub" => copy_text("state_overdub"),
        "state_playing" | "playing" => copy_text("state_playing"),
        "state_queued" | "queued" => copy_text("state_queued"),
        "state_stopped" | "stopped" => copy_text("state_stopped"),
        _ => copy_text("state_empty"),
    }
}

#[must_use]
pub fn format_track_label(track_index: usize) -> String {
    format!(
        "{}{}",
        copy_text("track_prefix"),
        track_index.saturating_add(1)
    )
}

#[must_use]
pub fn format_scene_label(scene_index: usize) -> String {
    format!(
        "{}{}",
        copy_text("scene_prefix"),
        scene_index.saturating_add(1)
    )
}
