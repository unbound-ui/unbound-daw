use crate::views::update_center_ui::copy::{
    COPY_CHANNEL_LTS, COPY_CHANNEL_PREVIEW, COPY_CHANNEL_STABLE, COPY_STATE_IDLE,
    COPY_STATE_ROLLED_BACK,
};

pub const MAX_ROLLBACK_SLOTS: usize = 3;
pub const MAX_PROGRESS_PERMILLE: u16 = 1000;
pub const MAX_DELTA_SAVING_PERCENT: u8 = 100;
pub const MAX_VISIBLE_CHANGELOG_ITEMS: usize = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub enum ReleaseChannelOption {
    #[default]
    Stable,
    Preview,
    LongTermSupport,
}

impl ReleaseChannelOption {
    pub const ALL: [Self; 3] = [Self::Stable, Self::Preview, Self::LongTermSupport];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => COPY_CHANNEL_STABLE,
            Self::Preview => COPY_CHANNEL_PREVIEW,
            Self::LongTermSupport => COPY_CHANNEL_LTS,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RollbackSlotItem {
    pub slot_index: usize,
    pub version: String,
    pub channel_label: String,
    pub installed_date: String,
    pub verified: bool,
    pub can_rollback: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateCenterAction {
    CheckForUpdates,
    SelectChannel(ReleaseChannelOption),
    ApplyUpdate,
    RequestRollback(usize),
    ConfirmRollback(usize),
    CancelRollback,
    CloseDrawer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpdateCenterViewModel {
    pub current_version: String,
    pub target_version: Option<String>,
    pub channel_label: String,
    pub state_label: String,
    pub download_progress_permille: u16,
    pub delta_saving_percent: u8,
    pub signature_verified: bool,
    pub changelog_items: Vec<String>,
    pub rollback_slots: Vec<RollbackSlotItem>,
    pub confirm_rollback_slot: Option<usize>,
}

impl Default for UpdateCenterViewModel {
    fn default() -> Self {
        Self {
            current_version: "1.0.0".to_string(),
            target_version: None,
            channel_label: COPY_CHANNEL_STABLE.to_string(),
            state_label: COPY_STATE_IDLE.to_string(),
            download_progress_permille: 0,
            delta_saving_percent: 0,
            signature_verified: false,
            changelog_items: Vec::new(),
            rollback_slots: Vec::new(),
            confirm_rollback_slot: None,
        }
    }
}

impl UpdateCenterViewModel {
    #[must_use]
    pub fn can_apply_update(&self) -> bool {
        self.signature_verified && self.target_version.is_some()
    }

    #[must_use]
    pub const fn clamped_progress_permille(&self) -> u16 {
        if self.download_progress_permille > MAX_PROGRESS_PERMILLE {
            MAX_PROGRESS_PERMILLE
        } else {
            self.download_progress_permille
        }
    }

    #[must_use]
    pub fn clamped_progress_ratio(&self) -> f32 {
        f32::from(self.clamped_progress_permille()) / f32::from(MAX_PROGRESS_PERMILLE)
    }

    #[must_use]
    pub const fn clamped_delta_saving(&self) -> u8 {
        if self.delta_saving_percent > MAX_DELTA_SAVING_PERCENT {
            MAX_DELTA_SAVING_PERCENT
        } else {
            self.delta_saving_percent
        }
    }

    #[must_use]
    pub fn visible_rollback_slots(&self) -> &[RollbackSlotItem] {
        let len = self.rollback_slots.len().min(MAX_ROLLBACK_SLOTS);
        &self.rollback_slots[..len]
    }

    #[must_use]
    pub fn pending_rollback_item(&self) -> Option<&RollbackSlotItem> {
        let target_idx = self.confirm_rollback_slot?;
        self.visible_rollback_slots()
            .iter()
            .find(|item| item.slot_index == target_idx && item.can_rollback)
    }

    #[must_use]
    pub fn is_channel_active(&self, option: ReleaseChannelOption) -> bool {
        self.channel_label == option.label()
    }

    pub fn apply_action(&mut self, action: UpdateCenterAction) -> bool {
        match action {
            UpdateCenterAction::SelectChannel(option) => {
                self.channel_label = option.label().to_string();
                true
            }
            UpdateCenterAction::RequestRollback(slot_index) => {
                let valid = self
                    .visible_rollback_slots()
                    .iter()
                    .any(|item| item.slot_index == slot_index && item.can_rollback);
                if valid {
                    self.confirm_rollback_slot = Some(slot_index);
                    true
                } else {
                    false
                }
            }
            UpdateCenterAction::ConfirmRollback(slot_index) => {
                if self.confirm_rollback_slot != Some(slot_index) {
                    return false;
                }
                let next_version = self
                    .visible_rollback_slots()
                    .iter()
                    .find(|item| item.slot_index == slot_index && item.can_rollback)
                    .map(|item| item.version.clone());
                if let Some(version) = next_version {
                    self.current_version = version;
                    self.state_label = COPY_STATE_ROLLED_BACK.to_string();
                    self.confirm_rollback_slot = None;
                    self.target_version = None;
                    self.download_progress_permille = 0;
                    true
                } else {
                    self.confirm_rollback_slot = None;
                    false
                }
            }
            UpdateCenterAction::CancelRollback => {
                let changed = self.confirm_rollback_slot.is_some();
                self.confirm_rollback_slot = None;
                changed
            }
            UpdateCenterAction::ApplyUpdate => self.can_apply_update(),
            UpdateCenterAction::CheckForUpdates | UpdateCenterAction::CloseDrawer => true,
        }
    }
}
