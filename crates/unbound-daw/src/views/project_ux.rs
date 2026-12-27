use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState, MidiHotplugEvent};
use unbound_daw_core::bundle::{LoadedProjectBundle, MissingBundledAsset, ProjectBundleManifest};
use unbound_daw_core::id::TrackId;

use crate::views::layout::ToastNotice;

pub const DEFAULT_UNTITLED_PROJECT_NAME: &str = "未命名工程";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectBundleUiSummary {
    pub project_name: String,
    pub has_unsaved_changes: bool,
    pub bundled_asset_count: usize,
    pub missing_asset_count: usize,
    pub last_saved_label: Option<String>,
}

impl Default for ProjectBundleUiSummary {
    fn default() -> Self {
        Self {
            project_name: DEFAULT_UNTITLED_PROJECT_NAME.to_string(),
            has_unsaved_changes: false,
            bundled_asset_count: 0,
            missing_asset_count: 0,
            last_saved_label: None,
        }
    }
}

impl ProjectBundleUiSummary {
    pub fn from_saved_manifest(
        project_name: impl Into<String>,
        manifest: &ProjectBundleManifest,
    ) -> Self {
        let name = normalize_project_name(project_name.into());
        let asset_count = manifest.assets.len();
        let saved_label = if asset_count > 0 {
            format!("已打包 {asset_count} 个音频素材")
        } else {
            "已保存工程".to_string()
        };
        Self {
            project_name: name,
            has_unsaved_changes: false,
            bundled_asset_count: asset_count,
            missing_asset_count: 0,
            last_saved_label: Some(saved_label),
        }
    }

    pub fn from_loaded_bundle(
        project_name: impl Into<String>,
        bundle: &LoadedProjectBundle,
    ) -> Self {
        let name = normalize_project_name(project_name.into());
        let bundled_asset_count = bundle.assets.len();
        let missing_asset_count = bundle.missing_assets.len();
        let last_saved_label = if missing_asset_count > 0 {
            Some(format!("缺失 {missing_asset_count} 个音频素材"))
        } else if bundled_asset_count > 0 {
            Some(format!("已载入 {bundled_asset_count} 个音频素材"))
        } else {
            None
        };
        Self {
            project_name: name,
            has_unsaved_changes: false,
            bundled_asset_count,
            missing_asset_count,
            last_saved_label,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.has_unsaved_changes = true;
    }

    pub const fn unsaved_badge_label(&self) -> Option<&'static str> {
        if self.has_unsaved_changes {
            Some("未保存")
        } else {
            None
        }
    }

    pub fn missing_assets_badge_label(&self, compact: bool) -> Option<String> {
        if self.missing_asset_count == 0 {
            return None;
        }
        if compact {
            Some(format!("缺素材 {}", self.missing_asset_count))
        } else {
            Some(format!("缺失 {} 个音频素材", self.missing_asset_count))
        }
    }

    pub fn title_bar_label(&self) -> String {
        if self.has_unsaved_changes {
            format!("Unbound DAW · {} *", self.project_name)
        } else {
            format!("Unbound DAW · {}", self.project_name)
        }
    }
}

fn normalize_project_name(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        DEFAULT_UNTITLED_PROJECT_NAME.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn format_missing_assets_detail(missing: &[MissingBundledAsset]) -> String {
    if missing.is_empty() {
        return "素材完整".to_string();
    }
    if missing.len() == 1 {
        let item = &missing[0];
        let name = item
            .bundle_rel_path
            .rsplit('/')
            .next()
            .unwrap_or(item.bundle_rel_path.as_str());
        format!("缺失 1 个音频素材（{name}）")
    } else {
        format!("缺失 {} 个音频素材，工程已降级打开", missing.len())
    }
}

pub fn build_bundle_saved_toast(file_name: &str, manifest: &ProjectBundleManifest) -> ToastNotice {
    let asset_count = manifest.assets.len();
    let detail = if asset_count > 0 {
        format!("已打包 {asset_count} 个音频素材")
    } else {
        "工程配置已保存".to_string()
    };
    ToastNotice {
        message: format!("已保存工程：{file_name}"),
        detail: Some(detail),
        is_error: false,
    }
}

pub fn build_bundle_loaded_toast(file_name: &str, bundle: &LoadedProjectBundle) -> ToastNotice {
    if !bundle.missing_assets.is_empty() {
        return ToastNotice {
            message: format!("已打开工程：{file_name}"),
            detail: Some(format_missing_assets_detail(&bundle.missing_assets)),
            is_error: true,
        };
    }
    let detail = if bundle.assets.is_empty() {
        "工程已载入".to_string()
    } else {
        format!("已载入 {} 个音频素材", bundle.assets.len())
    };
    ToastNotice {
        message: format!("已打开工程：{file_name}"),
        detail: Some(detail),
        is_error: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiHotplugNotice {
    pub message: String,
    pub compact_label: String,
    pub is_warning: bool,
}

impl MidiHotplugNotice {
    pub fn from_event(event: &MidiHotplugEvent) -> Self {
        match event {
            MidiHotplugEvent::Connected { port } => Self {
                message: format!("已接入 MIDI 设备：{}", port.name.as_str()),
                compact_label: format!("接入 {}", port.name.as_str()),
                is_warning: false,
            },
            MidiHotplugEvent::Disconnected {
                port,
                was_active: true,
            } => Self {
                message: format!("当前 MIDI 设备已断开：{}，已切回待机", port.name.as_str()),
                compact_label: "MIDI 已断开".to_string(),
                is_warning: true,
            },
            MidiHotplugEvent::Disconnected {
                port,
                was_active: false,
            } => Self {
                message: format!("MIDI 设备已断开：{}", port.name.as_str()),
                compact_label: format!("断开 {}", port.name.as_str()),
                is_warning: false,
            },
        }
    }

    pub fn to_toast_notice(&self) -> ToastNotice {
        ToastNotice {
            message: self.message.clone(),
            detail: if self.is_warning {
                Some("已切回待机".to_string())
            } else {
                None
            },
            is_error: self.is_warning,
        }
    }
}

pub fn format_audio_input_device_label(
    devices: &[AudioInputDeviceInfo],
    selected_id: Option<&str>,
) -> String {
    if let Some(target) = selected_id
        && let Some(found) = devices.iter().find(|d| d.device_id.as_str() == target)
    {
        return found.name.as_str().to_string();
    }
    if let Some(default_dev) = devices.iter().find(|d| d.is_default) {
        return default_dev.name.as_str().to_string();
    }
    if let Some(first) = devices.first() {
        return first.name.as_str().to_string();
    }
    "未选音频输入".to_string()
}

pub fn format_audio_record_status_badge(state: &AudioRecordState, compact: bool) -> Option<String> {
    match state {
        AudioRecordState::Idle => None,
        AudioRecordState::Armed { .. } => {
            Some(if compact { "待录" } else { "音频待录" }.to_string())
        }
        AudioRecordState::Recording {
            dropped_frames,
            peak_l,
            peak_r,
            ..
        } => {
            if *dropped_frames > 0 {
                Some(format!("丢帧 {dropped_frames}"))
            } else {
                let peak = peak_l.get().abs().max(peak_r.get().abs()).clamp(0.0, 1.0);
                let pct = (peak * 100.0).round() as u32;
                if compact {
                    Some(format!("录中 {pct}%"))
                } else {
                    Some(format!("音频录制中 · {pct}%"))
                }
            }
        }
        AudioRecordState::Finalizing { .. } => Some("正在保存".to_string()),
        AudioRecordState::Failed { .. } => Some("录音异常".to_string()),
    }
}

pub fn build_audio_record_failed_toast(state: &AudioRecordState) -> Option<ToastNotice> {
    match state {
        AudioRecordState::Failed { .. } => Some(ToastNotice {
            message: "音频录制异常中止".to_string(),
            detail: Some("请检查输入设备并重试".to_string()),
            is_error: true,
        }),
        _ => None,
    }
}

pub fn track_audio_record_badges(state: &AudioRecordState, track_id: TrackId) -> Vec<String> {
    match state {
        AudioRecordState::Armed {
            track_id: active_id,
            monitor_input,
            ..
        } if *active_id == track_id => {
            if *monitor_input {
                vec!["音频待录".to_string(), "监听开".to_string()]
            } else {
                vec!["音频待录".to_string()]
            }
        }
        AudioRecordState::Recording {
            track_id: active_id,
            dropped_frames,
            peak_l,
            peak_r,
            ..
        } if *active_id == track_id => {
            let peak = peak_l.get().abs().max(peak_r.get().abs()).clamp(0.0, 1.0);
            let pct = (peak * 100.0).round() as u32;
            let mut badges = vec![format!("录中 {pct}%")];
            if *dropped_frames > 0 {
                badges.push(format!("丢帧 {dropped_frames}"));
            }
            badges
        }
        AudioRecordState::Finalizing {
            track_id: active_id,
            ..
        } if *active_id == track_id => vec!["正在保存".to_string()],
        _ => Vec::new(),
    }
}
