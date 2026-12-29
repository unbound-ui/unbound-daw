use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::persistence::write_bytes_atomic;
use unbound_ui::theme::ThemeKind;

use crate::views::workspace_shell::copy::{
    COPY_STATUS_PERSIST_FALLBACK_CORRUPT, COPY_STATUS_PERSIST_FALLBACK_MISSING,
    COPY_STATUS_PERSIST_FALLBACK_VERSION,
};
use crate::views::workspace_shell::state::{
    WorkspaceShellState, clamp_bottom_height, clamp_left_width, clamp_right_width,
};
use crate::views::workspace_shell::types::{
    BottomDrawerGroup, BrowserCategory, WorkspaceLayoutPreset,
};

pub const WORKSPACE_LAYOUT_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedWorkspaceLayout {
    pub schema_version: u32,
    pub active_preset: WorkspaceLayoutPreset,
    pub left_browser_open: bool,
    pub left_browser_width_px: f32,
    pub right_inspector_open: bool,
    pub right_inspector_width_px: f32,
    pub bottom_drawer_open: bool,
    pub bottom_drawer_height_px: f32,
    pub active_bottom_group: BottomDrawerGroup,
    pub browser_category: BrowserCategory,
}

impl PersistedWorkspaceLayout {
    pub fn from_state(state: &WorkspaceShellState) -> Self {
        Self {
            schema_version: WORKSPACE_LAYOUT_SCHEMA_VERSION_V1,
            active_preset: state.active_preset,
            left_browser_open: state.left_browser_open,
            left_browser_width_px: clamp_left_width(state.left_browser_width_px),
            right_inspector_open: state.right_inspector_open,
            right_inspector_width_px: clamp_right_width(state.right_inspector_width_px),
            bottom_drawer_open: state.bottom_drawer_open,
            bottom_drawer_height_px: clamp_bottom_height(state.bottom_drawer_height_px),
            active_bottom_group: state.active_bottom_group,
            browser_category: state.browser_category,
        }
    }

    pub fn apply_to_state(&self, state: &mut WorkspaceShellState) {
        state.active_preset = self.active_preset;
        state.left_browser_open = self.left_browser_open;
        state.left_browser_width_px = clamp_left_width(self.left_browser_width_px);
        state.right_inspector_open = self.right_inspector_open;
        state.right_inspector_width_px = clamp_right_width(self.right_inspector_width_px);
        state.bottom_drawer_open = self.bottom_drawer_open;
        state.bottom_drawer_height_px = clamp_bottom_height(self.bottom_drawer_height_px);
        state.active_bottom_group = self.active_bottom_group;
        state.browser_category = self.browser_category;
        state.revision = state.revision.saturating_add(1);
    }
}

#[derive(Debug, Error)]
pub enum LayoutPersistenceError {
    #[error("序列化工作区布局配置失败: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("工作区布局目标目录创建失败 '{}': {source}", path.display())]
    CreateParentDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("原子写入工作区布局文件 '{}' 失败: {source}", path.display())]
    AtomicWrite {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutLoadDiagnostic {
    MissingFile,
    IoReadFailure { detail: String },
    CorruptPayload { detail: String },
    UnsupportedSchemaVersion { found: Option<u32>, supported: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutLoadReport {
    pub state: WorkspaceShellState,
    pub used_fallback: bool,
    pub diagnostic: Option<LayoutLoadDiagnostic>,
    pub user_notice: Option<String>,
}

pub fn encode_layout_json(state: &WorkspaceShellState) -> Result<String, LayoutPersistenceError> {
    let persisted = PersistedWorkspaceLayout::from_state(state);
    let mut json = serde_json::to_string_pretty(&persisted)?;
    json.push('\n');
    Ok(json)
}

pub fn save_layout_atomic(
    path: &Path,
    state: &WorkspaceShellState,
) -> Result<(), LayoutPersistenceError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| LayoutPersistenceError::CreateParentDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let payload = encode_layout_json(state)?;
    write_bytes_atomic(path, payload.as_bytes()).map_err(|source| {
        LayoutPersistenceError::AtomicWrite {
            path: path.to_path_buf(),
            source,
        }
    })
}

pub fn decode_layout_with_fallback(input: &str, theme: ThemeKind) -> LayoutLoadReport {
    let raw_value: serde_json::Value = match serde_json::from_str(input) {
        Ok(value) => value,
        Err(err) => {
            return fallback_report(
                theme,
                LayoutLoadDiagnostic::CorruptPayload {
                    detail: err.to_string(),
                },
                COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
            );
        }
    };

    let Some(obj) = raw_value.as_object() else {
        return fallback_report(
            theme,
            LayoutLoadDiagnostic::CorruptPayload {
                detail: "根节点必须是对象".to_string(),
            },
            COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
        );
    };

    let found_version = obj
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());

    if found_version != Some(WORKSPACE_LAYOUT_SCHEMA_VERSION_V1) {
        return fallback_report(
            theme,
            LayoutLoadDiagnostic::UnsupportedSchemaVersion {
                found: found_version,
                supported: WORKSPACE_LAYOUT_SCHEMA_VERSION_V1,
            },
            COPY_STATUS_PERSIST_FALLBACK_VERSION,
        );
    }

    let persisted: PersistedWorkspaceLayout = match serde_json::from_value(raw_value) {
        Ok(parsed) => parsed,
        Err(err) => {
            return fallback_report(
                theme,
                LayoutLoadDiagnostic::CorruptPayload {
                    detail: err.to_string(),
                },
                COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
            );
        }
    };

    if !persisted.left_browser_width_px.is_finite()
        || !persisted.right_inspector_width_px.is_finite()
        || !persisted.bottom_drawer_height_px.is_finite()
    {
        return fallback_report(
            theme,
            LayoutLoadDiagnostic::CorruptPayload {
                detail: "面板尺寸存在非有限数值".to_string(),
            },
            COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
        );
    }

    let mut state = WorkspaceShellState::from_preset(persisted.active_preset, theme);
    persisted.apply_to_state(&mut state);
    LayoutLoadReport {
        state,
        used_fallback: false,
        diagnostic: None,
        user_notice: None,
    }
}

pub fn load_layout_with_fallback(path: &Path, theme: ThemeKind) -> LayoutLoadReport {
    if !path.exists() {
        return fallback_report(
            theme,
            LayoutLoadDiagnostic::MissingFile,
            COPY_STATUS_PERSIST_FALLBACK_MISSING,
        );
    }
    match fs::read_to_string(path) {
        Ok(content) => decode_layout_with_fallback(&content, theme),
        Err(err) => fallback_report(
            theme,
            LayoutLoadDiagnostic::IoReadFailure {
                detail: err.to_string(),
            },
            COPY_STATUS_PERSIST_FALLBACK_CORRUPT,
        ),
    }
}

fn fallback_report(
    theme: ThemeKind,
    diagnostic: LayoutLoadDiagnostic,
    notice: &str,
) -> LayoutLoadReport {
    let mut state =
        WorkspaceShellState::from_preset(WorkspaceLayoutPreset::DefaultArrangement, theme);
    state.status_message = notice.to_string();
    LayoutLoadReport {
        state,
        used_fallback: true,
        diagnostic: Some(diagnostic),
        user_notice: Some(notice.to_string()),
    }
}
