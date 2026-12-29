use thiserror::Error;
use unbound_app::{AppRuntime, Application};
use unbound_daw_core::folder_vca::{
    FolderVcaCommand, FolderVcaError, FolderVcaHistory, TrackFolderId, VcaGroupId,
    load_project_folder_vca,
};
use unbound_daw_core::model::{GainDb, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, Project};
use unbound_daw_core::timebase::Tick;
use unbound_ui::theme::ThemeKind;

#[derive(Debug, Clone, PartialEq)]
pub enum FolderVcaViewAction {
    SelectFolder {
        folder_id: TrackFolderId,
    },
    ToggleFolderCollapse {
        folder_id: TrackFolderId,
    },
    SelectVca {
        vca_id: VcaGroupId,
    },
    SetVcaMasterGain {
        vca_id: VcaGroupId,
        gain_db: f64,
    },
    ToggleVcaMute {
        vca_id: VcaGroupId,
    },
    ToggleVcaSolo {
        vca_id: VcaGroupId,
    },
    BakeVcaAutomation {
        vca_id: VcaGroupId,
        reset_vca_after_bake: bool,
    },
    SetPreviewTick(Tick),
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FolderVcaViewError {
    #[error("无法应用轨道文件夹或 VCA 编组操作：{0}")]
    Core(#[from] FolderVcaError),
    #[error("主控推子增益超出有效范围")]
    InvalidGainDb,
}

#[derive(Debug, Clone)]
pub struct FolderVcaViewState {
    pub selected_folder_id: Option<TrackFolderId>,
    pub selected_vca_id: Option<VcaGroupId>,
    pub preview_tick: Tick,
    pub total_timeline_ticks: u64,
    pub status_message: String,
    pub last_error: Option<String>,
    pub revision: u64,
    pub theme: ThemeKind,
}

impl Default for FolderVcaViewState {
    fn default() -> Self {
        Self {
            selected_folder_id: None,
            selected_vca_id: None,
            preview_tick: Tick::ZERO,
            total_timeline_ticks: 15_360,
            status_message: "轨道文件夹与 VCA 编组已就绪".to_string(),
            last_error: None,
            revision: 0,
            theme: ThemeKind::Dark,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FolderVcaViewController {
    pub history: FolderVcaHistory,
    pub view_state: FolderVcaViewState,
}

impl FolderVcaViewController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply_action(
        &mut self,
        project: &mut Project,
        action: FolderVcaViewAction,
    ) -> Result<bool, FolderVcaViewError> {
        self.view_state.last_error = None;
        let changed = match action {
            FolderVcaViewAction::SelectFolder { folder_id } => {
                if self.view_state.selected_folder_id == Some(folder_id) {
                    false
                } else {
                    self.view_state.selected_folder_id = Some(folder_id);
                    self.view_state.status_message = "已选中轨道文件夹".to_string();
                    true
                }
            }
            FolderVcaViewAction::ToggleFolderCollapse { folder_id } => {
                let current = load_project_folder_vca(project)?;
                let folder = current
                    .folders
                    .get(&folder_id)
                    .ok_or(FolderVcaError::FolderNotFound(folder_id))?;
                let next_collapsed = !folder.collapsed;
                let folder_name = folder.name.as_str().to_string();
                self.history.apply(
                    project,
                    &FolderVcaCommand::SetFolderCollapsed {
                        folder_id,
                        collapsed: next_collapsed,
                    },
                )?;
                self.view_state.selected_folder_id = Some(folder_id);
                self.view_state.status_message = if next_collapsed {
                    format!("已折叠文件夹「{folder_name}」并显示缩略预览")
                } else {
                    format!("已展开文件夹「{folder_name}」")
                };
                true
            }
            FolderVcaViewAction::SelectVca { vca_id } => {
                if self.view_state.selected_vca_id == Some(vca_id) {
                    false
                } else {
                    self.view_state.selected_vca_id = Some(vca_id);
                    self.view_state.status_message = "已选中 VCA 编组主控".to_string();
                    true
                }
            }
            FolderVcaViewAction::SetVcaMasterGain { vca_id, gain_db } => {
                if !gain_db.is_finite() {
                    return Err(FolderVcaViewError::InvalidGainDb);
                }
                let clamped = gain_db.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
                let gain = GainDb::new(clamped).map_err(|_| FolderVcaViewError::InvalidGainDb)?;
                self.history.apply(
                    project,
                    &FolderVcaCommand::SetVcaMasterGain {
                        vca_id,
                        master_gain_db: gain,
                    },
                )?;
                self.view_state.selected_vca_id = Some(vca_id);
                self.view_state.status_message =
                    format!("已调节 VCA 主控推子至 {:+.1} dB", gain.get());
                true
            }
            FolderVcaViewAction::ToggleVcaMute { vca_id } => {
                let current = load_project_folder_vca(project)?;
                let vca = current
                    .vca_groups
                    .get(&vca_id)
                    .ok_or(FolderVcaError::VcaGroupNotFound(vca_id))?;
                let next_muted = !vca.muted;
                let vca_name = vca.name.as_str().to_string();
                self.history.apply(
                    project,
                    &FolderVcaCommand::SetVcaMute {
                        vca_id,
                        muted: next_muted,
                    },
                )?;
                self.view_state.selected_vca_id = Some(vca_id);
                self.view_state.status_message = if next_muted {
                    format!("已开启「{vca_name}」编组静音")
                } else {
                    format!("已取消「{vca_name}」编组静音")
                };
                true
            }
            FolderVcaViewAction::ToggleVcaSolo { vca_id } => {
                let current = load_project_folder_vca(project)?;
                let vca = current
                    .vca_groups
                    .get(&vca_id)
                    .ok_or(FolderVcaError::VcaGroupNotFound(vca_id))?;
                let next_soloed = !vca.soloed;
                let vca_name = vca.name.as_str().to_string();
                self.history.apply(
                    project,
                    &FolderVcaCommand::SetVcaSolo {
                        vca_id,
                        soloed: next_soloed,
                    },
                )?;
                self.view_state.selected_vca_id = Some(vca_id);
                self.view_state.status_message = if next_soloed {
                    format!("已开启「{vca_name}」编组独奏")
                } else {
                    format!("已取消「{vca_name}」编组独奏")
                };
                true
            }
            FolderVcaViewAction::BakeVcaAutomation {
                vca_id,
                reset_vca_after_bake,
            } => {
                let current = load_project_folder_vca(project)?;
                let vca_name = current
                    .vca_groups
                    .get(&vca_id)
                    .ok_or(FolderVcaError::VcaGroupNotFound(vca_id))?
                    .name
                    .as_str()
                    .to_string();
                self.history.apply(
                    project,
                    &FolderVcaCommand::BakeVcaAutomationToMembers {
                        vca_id,
                        reset_vca_after_bake,
                    },
                )?;
                self.view_state.selected_vca_id = Some(vca_id);
                self.view_state.status_message =
                    format!("已将「{vca_name}」自动化烘焙写入成员音轨");
                true
            }
            FolderVcaViewAction::SetPreviewTick(tick) => {
                if self.view_state.preview_tick == tick {
                    false
                } else {
                    self.view_state.preview_tick = tick;
                    true
                }
            }
            FolderVcaViewAction::Undo => {
                let undone = self.history.undo(project)?.is_some();
                if undone {
                    self.view_state.status_message = "已撤销上一步文件夹或编组操作".to_string();
                }
                undone
            }
            FolderVcaViewAction::Redo => {
                let redone = self.history.redo(project)?.is_some();
                if redone {
                    self.view_state.status_message = "已重做文件夹或编组操作".to_string();
                }
                redone
            }
        };

        if changed {
            self.view_state.revision = self.view_state.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_folder_vca_action<A: Application>(
    controller: &mut FolderVcaViewController,
    project: &mut Project,
    runtime: &mut AppRuntime<A>,
    action: FolderVcaViewAction,
) -> Result<bool, FolderVcaViewError> {
    let result = controller.apply_action(project, action);
    match &result {
        Ok(true) => {
            runtime.invalidate();
        }
        Err(err) => {
            controller.view_state.last_error = Some(err.to_string());
            controller.view_state.status_message = err.to_string();
            runtime.invalidate();
        }
        Ok(false) => {}
    }
    result
}
