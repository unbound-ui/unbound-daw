use unbound_ui::math::Rect;

use crate::views::plugin_sandbox_host_ui::copy::{
    COPY_PERM_AUDIO_STEREO, COPY_PERM_MIDI_IN, COPY_PERM_OFFLINE_ONLY, COPY_PERM_PRESET_STATE,
    COPY_PERM_SIDECHAIN, COPY_PERM_TEMPO_SYNC,
};

pub const SANDBOX_HOST_PRIMITIVE_BUDGET: usize = 1150;
pub const MAX_VISIBLE_SLOTS: usize = 16;
pub const MAX_VISIBLE_PERMISSION_BADGES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSlotStatusBadge {
    Active,
    SafeBypass,
    FaultIsolated,
    IncompatibleAbi,
}

impl HostSlotStatusBadge {
    #[must_use]
    pub const fn is_fault_or_error(self) -> bool {
        matches!(self, Self::FaultIsolated | Self::IncompatibleAbi)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostSlotCardModel {
    pub slot_index: u16,
    pub plugin_name_zh: String,
    pub vendor: String,
    pub status: HostSlotStatusBadge,
    pub cpu_percent: f32,
    pub latency_samples: u32,
    pub fault_count: u32,
    pub permission_labels_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PluginSandboxHostUiState {
    pub selected_slot: Option<u16>,
    pub filter_faults_only: bool,
    pub slots: Vec<HostSlotCardModel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginSandboxHostAction {
    SelectSlot { slot_index: u16 },
    ToggleSafeBypass { slot_index: u16 },
    RecoverFault { slot_index: u16 },
    ToggleFaultFilter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotCardRects {
    pub slot_index: u16,
    pub card_rect: Rect,
    pub badge_rect: Rect,
    pub cpu_track_rect: Rect,
    pub bypass_btn_rect: Rect,
    pub recover_btn_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SandboxHostLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub title_rect: Rect,
    pub summary_rect: Rect,
    pub filter_btn_rect: Rect,
    pub grid_rect: Rect,
    pub footer_rect: Rect,
    pub footer_text_rect: Rect,
    pub columns: usize,
    pub cards: Vec<SlotCardRects>,
}

impl SandboxHostLayout {
    #[must_use]
    pub fn compute(
        state: &PluginSandboxHostUiState,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        let width = if viewport_width.is_finite() {
            viewport_width.max(480.0)
        } else {
            1280.0
        };
        let height = if viewport_height.is_finite() {
            viewport_height.max(360.0)
        } else {
            800.0
        };

        let pad = 12.0;
        let gap = 10.0;
        let header_h = 56.0;
        let footer_h = 34.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, (width - pad * 2.0).max(120.0), header_h);
        let filter_w = 138.0;
        let filter_h = 30.0;
        let filter_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - filter_w - 12.0,
            header_rect.origin.y + (header_h - filter_h) * 0.5,
            filter_w,
            filter_h,
        );
        let title_rect = Rect::new(
            header_rect.origin.x + 12.0,
            header_rect.origin.y + 8.0,
            (filter_btn_rect.origin.x - header_rect.origin.x - 24.0).max(80.0),
            20.0,
        );
        let summary_rect = Rect::new(
            title_rect.origin.x,
            header_rect.origin.y + 30.0,
            title_rect.size.x,
            18.0,
        );

        let footer_rect = Rect::new(
            pad,
            (height - pad - footer_h).max(header_rect.origin.y + header_h + gap),
            header_rect.size.x,
            footer_h,
        );
        let footer_text_rect = Rect::new(
            footer_rect.origin.x + 12.0,
            footer_rect.origin.y + 8.0,
            (footer_rect.size.x - 24.0).max(80.0),
            18.0,
        );

        let grid_top = header_rect.origin.y + header_h + gap;
        let grid_h = (footer_rect.origin.y - gap - grid_top).max(120.0);
        let grid_rect = Rect::new(pad, grid_top, header_rect.size.x, grid_h);

        let columns = if width >= 1120.0 {
            4
        } else if width >= 820.0 {
            3
        } else {
            2
        };

        let items = visible_slots(state);
        let count = items.len().min(MAX_VISIBLE_SLOTS);
        let rows = if count == 0 {
            1
        } else {
            count.div_ceil(columns)
        };

        let cell_w = ((grid_rect.size.x - gap * (columns.saturating_sub(1) as f32))
            / columns as f32)
            .max(120.0);
        let cell_h = ((grid_rect.size.y - gap * (rows.saturating_sub(1) as f32)) / rows as f32)
            .clamp(112.0, 168.0);

        let mut cards = Vec::with_capacity(count);
        for (idx, slot) in items.iter().take(count).enumerate() {
            let col = idx % columns;
            let row = idx / columns;
            let x = grid_rect.origin.x + col as f32 * (cell_w + gap);
            let y = grid_rect.origin.y + row as f32 * (cell_h + gap);
            let card_rect = Rect::new(x, y, cell_w, cell_h);

            let badge_w = 78.0_f32.min((cell_w - 24.0).max(40.0));
            let badge_rect = Rect::new(x + cell_w - badge_w - 10.0, y + 8.0, badge_w, 20.0);
            let cpu_track_rect = Rect::new(x + 10.0, y + 66.0, (cell_w - 20.0).max(40.0), 8.0);

            let btn_h = 22.0;
            let btn_y = y + cell_h - btn_h - 8.0;
            let btn_gap = 6.0;
            let btn_w = ((cell_w - 20.0 - btn_gap) * 0.5).max(48.0);
            let bypass_btn_rect = Rect::new(x + 10.0, btn_y, btn_w, btn_h);
            let recover_btn_rect = Rect::new(x + 10.0 + btn_w + btn_gap, btn_y, btn_w, btn_h);

            cards.push(SlotCardRects {
                slot_index: slot.slot_index,
                card_rect,
                badge_rect,
                cpu_track_rect,
                bypass_btn_rect,
                recover_btn_rect,
            });
        }

        Self {
            root_rect,
            header_rect,
            title_rect,
            summary_rect,
            filter_btn_rect,
            grid_rect,
            footer_rect,
            footer_text_rect,
            columns,
            cards,
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn visible_slots(state: &PluginSandboxHostUiState) -> Vec<&HostSlotCardModel> {
    state
        .slots
        .iter()
        .filter(|slot| {
            if state.filter_faults_only {
                slot.status.is_fault_or_error() || slot.fault_count > 0
            } else {
                true
            }
        })
        .collect()
}

pub fn apply_sandbox_host_action(
    state: &mut PluginSandboxHostUiState,
    action: PluginSandboxHostAction,
) -> bool {
    match action {
        PluginSandboxHostAction::SelectSlot { slot_index } => {
            if state.slots.iter().any(|slot| slot.slot_index == slot_index)
                && state.selected_slot != Some(slot_index)
            {
                state.selected_slot = Some(slot_index);
                return true;
            }
            false
        }
        PluginSandboxHostAction::ToggleSafeBypass { slot_index } => {
            let Some(slot) = state
                .slots
                .iter_mut()
                .find(|slot| slot.slot_index == slot_index)
            else {
                return false;
            };
            match slot.status {
                HostSlotStatusBadge::Active => {
                    slot.status = HostSlotStatusBadge::SafeBypass;
                    true
                }
                HostSlotStatusBadge::SafeBypass => {
                    slot.status = HostSlotStatusBadge::Active;
                    true
                }
                HostSlotStatusBadge::FaultIsolated | HostSlotStatusBadge::IncompatibleAbi => false,
            }
        }
        PluginSandboxHostAction::RecoverFault { slot_index } => {
            let Some(slot) = state
                .slots
                .iter_mut()
                .find(|slot| slot.slot_index == slot_index)
            else {
                return false;
            };
            if matches!(slot.status, HostSlotStatusBadge::FaultIsolated) {
                slot.status = HostSlotStatusBadge::Active;
                slot.fault_count = 0;
                true
            } else {
                false
            }
        }
        PluginSandboxHostAction::ToggleFaultFilter => {
            state.filter_faults_only = !state.filter_faults_only;
            true
        }
    }
}

#[must_use]
pub fn slot_summary_counts(state: &PluginSandboxHostUiState) -> (usize, usize, usize, usize) {
    let total = state.slots.len();
    let mut active = 0usize;
    let mut bypassed = 0usize;
    let mut faulted = 0usize;
    for slot in &state.slots {
        match slot.status {
            HostSlotStatusBadge::Active => active += 1,
            HostSlotStatusBadge::SafeBypass => bypassed += 1,
            HostSlotStatusBadge::FaultIsolated | HostSlotStatusBadge::IncompatibleAbi => {
                faulted += 1;
            }
        }
    }
    (total, active, bypassed, faulted)
}

#[must_use]
pub fn sample_sixteen_slot_state() -> PluginSandboxHostUiState {
    let mut slots = Vec::with_capacity(16);
    let names = [
        "母带均衡器",
        "光学压缩器",
        "模拟饱和器",
        "立体声混响",
        "乒乓延迟线",
        "动态去齿音",
        "瞬态整形器",
        "谐波激励器",
        "砖墙限制器",
        "共振滤波器",
        "合唱调制器",
        "磁带仿真器",
        "侧链闪避器",
        "频谱分析仪",
        "相位对齐器",
        "空间声像仪",
    ];
    let vendors = ["声学工坊", "星河音频", "青松声电", "澄音科技"];
    for idx in 0..16u16 {
        let status = match idx {
            3 | 10 => HostSlotStatusBadge::SafeBypass,
            6 | 13 => HostSlotStatusBadge::FaultIsolated,
            15 => HostSlotStatusBadge::IncompatibleAbi,
            _ => HostSlotStatusBadge::Active,
        };
        let fault_count = match status {
            HostSlotStatusBadge::FaultIsolated => 3,
            HostSlotStatusBadge::IncompatibleAbi => 1,
            _ => 0,
        };
        let perms = match idx % 4 {
            0 => vec![
                COPY_PERM_AUDIO_STEREO.to_string(),
                COPY_PERM_PRESET_STATE.to_string(),
            ],
            1 => vec![
                COPY_PERM_AUDIO_STEREO.to_string(),
                COPY_PERM_SIDECHAIN.to_string(),
                COPY_PERM_TEMPO_SYNC.to_string(),
            ],
            2 => vec![
                COPY_PERM_AUDIO_STEREO.to_string(),
                COPY_PERM_MIDI_IN.to_string(),
            ],
            _ => vec![
                COPY_PERM_AUDIO_STEREO.to_string(),
                COPY_PERM_OFFLINE_ONLY.to_string(),
            ],
        };
        slots.push(HostSlotCardModel {
            slot_index: idx,
            plugin_name_zh: names[idx as usize].to_string(),
            vendor: vendors[(idx as usize) % vendors.len()].to_string(),
            status,
            cpu_percent: 2.5 + (idx as f32) * 3.1,
            latency_samples: (idx as u32) * 32,
            fault_count,
            permission_labels_zh: perms,
        });
    }
    PluginSandboxHostUiState {
        selected_slot: Some(0),
        filter_faults_only: false,
        slots,
    }
}
