use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::project_archive::{
    ArchiveOptions, MissingAssetDescriptor, MissingAssetReason, RelocationOutcomeKind,
    RelocationResolution,
};

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{mutating_cmd, readonly_cmd, req_str};
use crate::views::WorkspaceViewState;
use crate::views::project_archive::ArchiveDialogTab;

fn strict_empty_schema() -> Value {
    json!({ "type": "object", "additionalProperties": false, "properties": {} })
}

pub fn project_archive_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.archive.open",
            "打开工程归档与缺失素材重定位面板，可指定初始页签",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "tab": {
                        "type": "string",
                        "enum": ["confirm", "metadata", "relocator"]
                    }
                }
            }),
        ),
        mutating_cmd(
            "daw.archive.close",
            "关闭工程归档与缺失素材重定位面板",
            strict_empty_schema(),
        ),
        readonly_cmd(
            "daw.archive.metadata_get",
            "读取当前工程的归档元数据并同步到编辑面板",
            strict_empty_schema(),
        ),
        mutating_cmd(
            "daw.archive.metadata_set",
            "通过事务总线原子更新工程归档元数据（保留撤销栈）",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "title": { "type": "string" },
                    "author": { "type": "string" },
                    "producer": { "type": "string" },
                    "key_signature": { "type": "string" },
                    "bpm_summary": { "type": "string" },
                    "copyright": { "type": "string" },
                    "isrc": { "type": "string" },
                    "custom_tags": {
                        "type": "array",
                        "items": { "type": "string" }
                    }
                }
            }),
        ),
        mutating_cmd(
            "daw.archive.collect_save",
            "收集全部音频素材并保存自包含工程归档包",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string" },
                    "write_legacy_compat": { "type": "boolean" }
                }
            }),
        ),
        mutating_cmd(
            "daw.archive.load",
            "加载工程归档包或兼容旧版工程文件并同步缺失素材列表",
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "lenient": { "type": "boolean" }
                }
            }),
        ),
        readonly_cmd(
            "daw.archive.scan_missing",
            "扫描指定目录以发现缺失音频素材的智能重定位候选",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "search_dirs": {
                        "type": "array",
                        "items": { "type": "string" }
                    }
                }
            }),
        ),
        mutating_cmd(
            "daw.archive.relocate_apply",
            "按当前选择或自动最佳匹配批量应用缺失素材重定位",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "search_dirs": {
                        "type": "array",
                        "items": { "type": "string" }
                    },
                    "silent_placeholder_all": { "type": "boolean" }
                }
            }),
        ),
    ]
}

fn current_missing_descriptors(workspace: &WorkspaceViewState) -> Vec<MissingAssetDescriptor> {
    workspace
        .project_archive
        .missing_rows
        .iter()
        .map(|row| MissingAssetDescriptor {
            asset_id: row.asset_id,
            original_name: row.original_name.clone(),
            original_relative_path: row.expected_path.clone(),
            expected_bundle_rel_path: row.expected_path.clone(),
            expected_sha256: String::new(),
            expected_byte_len: 0,
            expected_sample_rate_hz: row.expected_sample_rate_hz,
            expected_channels: 2,
            expected_frame_count: 0,
            expected_duration_ms: row.expected_duration_ms,
            referencing_track_ids: Vec::new(),
            referencing_track_names: row.referencing_track_names.clone(),
            reason: MissingAssetReason::NotFound,
        })
        .collect()
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.archive.open" => {
            if let Ok(meta) = bridge.project_archive_metadata() {
                workspace.project_archive.sync_from_metadata(&meta);
            }
            if let Some(tab) = params.get("tab").and_then(Value::as_str) {
                workspace.project_archive.active_tab = match tab {
                    "confirm" => ArchiveDialogTab::ArchiveConfirm,
                    "metadata" => ArchiveDialogTab::MetadataEditor,
                    "relocator" => ArchiveDialogTab::MissingAssetRelocator,
                    other => {
                        return Err(BridgeError::InvalidParam(format!("未知归档页签：{other}")));
                    }
                };
            }
            workspace.layout.open_project_archive();
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.close" => {
            workspace.layout.project_archive_open = false;
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.metadata_get" => {
            let meta = bridge.project_archive_metadata()?;
            workspace.project_archive.sync_from_metadata(&meta);
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.metadata_set" => {
            let mut meta = bridge.project_archive_metadata()?;
            if let Some(v) = params.get("title").and_then(Value::as_str) {
                meta.title = v.to_string();
            }
            if let Some(v) = params.get("author").and_then(Value::as_str) {
                meta.author = v.to_string();
            }
            if let Some(v) = params.get("producer").and_then(Value::as_str) {
                meta.producer = v.to_string();
            }
            if let Some(v) = params.get("key_signature").and_then(Value::as_str) {
                meta.key_signature = v.to_string();
            }
            if let Some(v) = params.get("bpm_summary").and_then(Value::as_str) {
                meta.bpm_summary = v.to_string();
            }
            if let Some(v) = params.get("copyright").and_then(Value::as_str) {
                meta.copyright = v.to_string();
            }
            if let Some(v) = params.get("isrc").and_then(Value::as_str) {
                meta.isrc = v.to_string();
            }
            if let Some(tags) = params.get("custom_tags").and_then(Value::as_array) {
                meta.custom_tags = tags
                    .iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect();
            }
            let saved = bridge.update_project_archive_metadata(&meta)?;
            workspace.project_archive.sync_from_metadata(&saved);
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.collect_save" => {
            let path = params
                .get("path")
                .and_then(Value::as_str)
                .map(PathBuf::from)
                .unwrap_or_else(|| default_export_dir.join("project_archive.ubdaw"));
            let opts = ArchiveOptions {
                write_legacy_v1_manifest: params
                    .get("write_legacy_compat")
                    .and_then(Value::as_bool)
                    .unwrap_or(workspace.project_archive.confirm.write_legacy_compat),
                ..ArchiveOptions::default()
            };
            let saved = bridge.collect_all_and_save_archive(&path, &opts)?;
            workspace.project_archive.sync_from_summary(&saved.summary);
            workspace.project_archive.status_message =
                format!("已完成归档保存：{}", saved.path.display());
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.load" => {
            let path = PathBuf::from(req_str(params, "path")?);
            let lenient = params
                .get("lenient")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let loaded = bridge.load_project_archive(&path, lenient)?;
            workspace.project_archive.confirm.source_format = loaded.source_format;
            workspace.project_archive.sync_from_summary(&loaded.summary);
            workspace
                .project_archive
                .sync_from_metadata(&loaded.metadata);
            workspace
                .project_archive
                .sync_from_missing_descriptors(&loaded.missing_assets);
            workspace.project_bundle.missing_asset_count = loaded.missing_assets.len();
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.scan_missing" => {
            let dirs: Vec<PathBuf> = params
                .get("search_dirs")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(PathBuf::from)
                        .collect()
                })
                .unwrap_or_else(|| vec![default_export_dir.to_path_buf()]);
            let missing = current_missing_descriptors(workspace);
            let report = bridge.scan_missing_asset_candidates(&missing, &dirs)?;
            workspace.project_archive.sync_from_scan_report(&report);
            Ok(Some(bridge.snapshot()))
        }
        "daw.archive.relocate_apply" => {
            let dirs: Vec<PathBuf> = params
                .get("search_dirs")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(PathBuf::from)
                        .collect()
                })
                .unwrap_or_else(|| vec![default_export_dir.to_path_buf()]);
            let missing = current_missing_descriptors(workspace);
            let scan_report = if missing.is_empty() {
                None
            } else {
                Some(bridge.scan_missing_asset_candidates(&missing, &dirs)?)
            };
            let resolutions: BTreeMap<AudioAssetId, RelocationResolution> = if params
                .get("silent_placeholder_all")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                missing
                    .iter()
                    .map(|m| (m.asset_id, RelocationResolution::SilentPlaceholder))
                    .collect()
            } else {
                workspace.project_archive.to_resolutions_map()
            };
            let report = bridge.apply_missing_asset_relocations(
                &missing,
                scan_report.as_ref(),
                &resolutions,
            )?;
            workspace.project_archive.missing_rows.retain(|row| {
                !report.outcomes.iter().any(|item| {
                    item.asset_id == row.asset_id
                        && item.outcome != RelocationOutcomeKind::Unresolved
                })
            });
            workspace.project_bundle.missing_asset_count =
                workspace.project_archive.missing_rows.len();
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
