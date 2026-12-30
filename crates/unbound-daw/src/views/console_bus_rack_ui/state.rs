use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::copy::{
    COPY_BUS_NAME_0, COPY_BUS_NAME_1, COPY_BUS_NAME_2, COPY_BUS_NAME_3, COPY_BUS_NAME_4,
    COPY_BUS_NAME_5, COPY_BUS_NAME_6, COPY_BUS_NAME_7, COPY_STATUS_AUTO_CALIBRATED,
    COPY_STATUS_BYPASS_DISABLED, COPY_STATUS_BYPASS_ENABLED, COPY_STATUS_COPIED_A_TO_B,
    COPY_STATUS_KNOB_RESET, COPY_STATUS_READY,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_GROUP_LINK_SLOTS: usize = 8;
pub const CONSOLE_BUS_RACK_MAX_PRIMITIVES: usize = 1050;
pub const TAPE_CONSOLE_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const AB_COMPARE_BAR_MAX_PRIMITIVES: usize = 110;
pub const TOPOLOGY_SELECTOR_MAX_PRIMITIVES: usize = 170;
pub const GROUP_LINK_RACK_MAX_PRIMITIVES: usize = 420;
pub const CALIBRATION_KNOBS_MAX_PRIMITIVES: usize = 340;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ConsoleTopologyKind {
    #[default]
    BritishVca,
    AmericanDiscrete,
    TubeBus,
}

impl ConsoleTopologyKind {
    pub const ALL: [Self; 3] = [Self::BritishVca, Self::AmericanDiscrete, Self::TubeBus];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::BritishVca => Self::AmericanDiscrete,
            Self::AmericanDiscrete => Self::TubeBus,
            Self::TubeBus => Self::BritishVca,
        }
    }

    #[must_use]
    pub const fn nominal_transformer_depth(self) -> f32 {
        match self {
            Self::BritishVca => 0.38,
            Self::AmericanDiscrete => 0.64,
            Self::TubeBus => 0.84,
        }
    }

    #[must_use]
    pub const fn base_thd_percent(self) -> f32 {
        match self {
            Self::BritishVca => 0.42,
            Self::AmericanDiscrete => 0.78,
            Self::TubeBus => 1.35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TapeSpeedSetting {
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedSetting {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Ips7_5 => Self::Ips15,
            Self::Ips15 => Self::Ips30,
            Self::Ips30 => Self::Ips7_5,
        }
    }

    #[must_use]
    pub const fn thd_multiplier(self) -> f32 {
        match self {
            Self::Ips7_5 => 1.24,
            Self::Ips15 => 1.0,
            Self::Ips30 => 0.82,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TapeFormulaTag {
    #[default]
    Formula456,
    Formula900,
    FormulaGp9,
    Formula250,
}

impl TapeFormulaTag {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Formula456 => Self::Formula900,
            Self::Formula900 => Self::FormulaGp9,
            Self::FormulaGp9 => Self::Formula250,
            Self::Formula250 => Self::Formula456,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationKnobId {
    CrosstalkAmount,
    TapeNoiseLevel,
    BiasTrimDb,
    InputDriveDb,
    OutputMakeupDb,
    TransformerDepth,
}

impl CalibrationKnobId {
    pub const ALL: [Self; 6] = [
        Self::CrosstalkAmount,
        Self::TapeNoiseLevel,
        Self::BiasTrimDb,
        Self::InputDriveDb,
        Self::OutputMakeupDb,
        Self::TransformerDepth,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AbSnapshotSlot {
    #[default]
    SlotA,
    SlotB,
}

impl AbSnapshotSlot {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupLinkSlotVm {
    pub group_index: usize,
    pub label_zh: String,
    pub enabled: bool,
    pub bypassed: bool,
    pub linked_track_count: u16,
    pub drive_trim_db: f32,
    pub bus_level_norm: f32,
    pub formula_tag: TapeFormulaTag,
}

impl GroupLinkSlotVm {
    #[must_use]
    pub fn new(
        group_index: usize,
        label_zh: &str,
        enabled: bool,
        linked_track_count: u16,
        drive_trim_db: f32,
        bus_level_norm: f32,
        formula_tag: TapeFormulaTag,
    ) -> Self {
        Self {
            group_index: group_index.min(MAX_GROUP_LINK_SLOTS - 1),
            label_zh: label_zh.to_string(),
            enabled,
            bypassed: false,
            linked_track_count,
            drive_trim_db: clamp_finite(drive_trim_db, -6.0, 6.0, 0.0),
            bus_level_norm: clamp_finite(bus_level_norm, 0.0, 1.0, 0.0),
            formula_tag,
        }
    }

    #[must_use]
    pub const fn with_bypassed(mut self, bypassed: bool) -> Self {
        self.bypassed = bypassed;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationSnapshotVm {
    pub topology: ConsoleTopologyKind,
    pub speed_ips: TapeSpeedSetting,
    pub formula_tag: TapeFormulaTag,
    pub crosstalk_norm: f32,
    pub tape_noise_norm: f32,
    pub bias_trim_db: f32,
    pub input_drive_db: f32,
    pub output_makeup_db: f32,
    pub transformer_depth_norm: f32,
    pub thd_percent: f32,
    pub output_level_dbfs: f32,
}

impl CalibrationSnapshotVm {
    #[must_use]
    pub fn compute_thd(
        topology: ConsoleTopologyKind,
        speed_ips: TapeSpeedSetting,
        input_drive_db: f32,
        transformer_depth_norm: f32,
        bias_trim_db: f32,
    ) -> f32 {
        let drive_factor = 1.0 + ((input_drive_db + 12.0) / 24.0).clamp(0.0, 1.0) * 1.65;
        let xfmr_factor = 0.65 + transformer_depth_norm.clamp(0.0, 1.0) * 0.85;
        let bias_factor = 1.0 - (bias_trim_db.clamp(-3.0, 3.0) * 0.04);
        let raw = topology.base_thd_percent()
            * speed_ips.thd_multiplier()
            * drive_factor
            * xfmr_factor
            * bias_factor;
        clamp_finite(raw, 0.05, 12.0, 0.5)
    }

    #[must_use]
    pub fn compute_output_level(
        vu_reference_dbfs: f32,
        input_drive_db: f32,
        output_makeup_db: f32,
    ) -> f32 {
        let compressed_drive = input_drive_db.clamp(-12.0, 12.0) * 0.72;
        let raw = vu_reference_dbfs + compressed_drive + output_makeup_db.clamp(-12.0, 12.0);
        clamp_finite(raw, -48.0, 0.0, -18.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleBusRackState {
    pub theme_id: DawThemeId,
    pub topology: ConsoleTopologyKind,
    pub speed_ips: TapeSpeedSetting,
    pub formula_tag: TapeFormulaTag,
    pub crosstalk_norm: f32,
    pub tape_noise_norm: f32,
    pub bias_trim_db: f32,
    pub input_drive_db: f32,
    pub output_makeup_db: f32,
    pub transformer_depth_norm: f32,
    pub vu_reference_dbfs: f32,
    pub selected_group: usize,
    pub groups: [GroupLinkSlotVm; MAX_GROUP_LINK_SLOTS],
    pub active_snapshot: AbSnapshotSlot,
    pub snapshot_a: CalibrationSnapshotVm,
    pub snapshot_b: CalibrationSnapshotVm,
    pub bypass_active: bool,
    pub auto_gain_calibrated: bool,
    pub auto_gain_trigger_count: u32,
    pub measured_thd_percent: f32,
    pub measured_level_dbfs: f32,
    pub delta_thd_percent: f32,
    pub delta_level_db: f32,
    pub status_summary_zh: String,
}

impl ConsoleBusRackState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let groups = [
            GroupLinkSlotVm::new(
                0,
                COPY_BUS_NAME_0,
                true,
                10,
                1.8,
                0.78,
                TapeFormulaTag::Formula456,
            ),
            GroupLinkSlotVm::new(
                1,
                COPY_BUS_NAME_1,
                true,
                4,
                1.2,
                0.71,
                TapeFormulaTag::Formula900,
            ),
            GroupLinkSlotVm::new(
                2,
                COPY_BUS_NAME_2,
                true,
                6,
                0.6,
                0.68,
                TapeFormulaTag::FormulaGp9,
            ),
            GroupLinkSlotVm::new(
                3,
                COPY_BUS_NAME_3,
                true,
                8,
                2.1,
                0.74,
                TapeFormulaTag::Formula456,
            ),
            GroupLinkSlotVm::new(
                4,
                COPY_BUS_NAME_4,
                true,
                6,
                -0.4,
                0.56,
                TapeFormulaTag::FormulaGp9,
            ),
            GroupLinkSlotVm::new(
                5,
                COPY_BUS_NAME_5,
                false,
                5,
                0.0,
                0.44,
                TapeFormulaTag::Formula900,
            ),
            GroupLinkSlotVm::new(
                6,
                COPY_BUS_NAME_6,
                false,
                4,
                -1.5,
                0.31,
                TapeFormulaTag::Formula250,
            )
            .with_bypassed(true),
            GroupLinkSlotVm::new(
                7,
                COPY_BUS_NAME_7,
                true,
                2,
                0.9,
                0.82,
                TapeFormulaTag::Formula456,
            ),
        ];

        let snapshot_a = CalibrationSnapshotVm {
            topology: ConsoleTopologyKind::AmericanDiscrete,
            speed_ips: TapeSpeedSetting::Ips15,
            formula_tag: TapeFormulaTag::Formula456,
            crosstalk_norm: 0.48,
            tape_noise_norm: 0.26,
            bias_trim_db: 0.4,
            input_drive_db: 3.2,
            output_makeup_db: -2.3,
            transformer_depth_norm: 0.64,
            thd_percent: CalibrationSnapshotVm::compute_thd(
                ConsoleTopologyKind::AmericanDiscrete,
                TapeSpeedSetting::Ips15,
                3.2,
                0.64,
                0.4,
            ),
            output_level_dbfs: CalibrationSnapshotVm::compute_output_level(-18.0, 3.2, -2.3),
        };

        let snapshot_b = CalibrationSnapshotVm {
            topology: ConsoleTopologyKind::BritishVca,
            speed_ips: TapeSpeedSetting::Ips30,
            formula_tag: TapeFormulaTag::FormulaGp9,
            crosstalk_norm: 0.24,
            tape_noise_norm: 0.12,
            bias_trim_db: 0.0,
            input_drive_db: 1.0,
            output_makeup_db: -0.7,
            transformer_depth_norm: 0.38,
            thd_percent: CalibrationSnapshotVm::compute_thd(
                ConsoleTopologyKind::BritishVca,
                TapeSpeedSetting::Ips30,
                1.0,
                0.38,
                0.0,
            ),
            output_level_dbfs: CalibrationSnapshotVm::compute_output_level(-18.0, 1.0, -0.7),
        };

        let mut state = Self {
            theme_id,
            topology: snapshot_a.topology,
            speed_ips: snapshot_a.speed_ips,
            formula_tag: snapshot_a.formula_tag,
            crosstalk_norm: snapshot_a.crosstalk_norm,
            tape_noise_norm: snapshot_a.tape_noise_norm,
            bias_trim_db: snapshot_a.bias_trim_db,
            input_drive_db: snapshot_a.input_drive_db,
            output_makeup_db: snapshot_a.output_makeup_db,
            transformer_depth_norm: snapshot_a.transformer_depth_norm,
            vu_reference_dbfs: -18.0,
            selected_group: 0,
            groups,
            active_snapshot: AbSnapshotSlot::SlotA,
            snapshot_a,
            snapshot_b,
            bypass_active: false,
            auto_gain_calibrated: true,
            auto_gain_trigger_count: 1,
            measured_thd_percent: 0.0,
            measured_level_dbfs: -18.0,
            delta_thd_percent: 0.0,
            delta_level_db: 0.0,
            status_summary_zh: COPY_STATUS_READY.to_string(),
        };
        recompute_metrics(&mut state);
        state
    }

    #[must_use]
    pub fn demo_tube_ab_compare(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        apply_console_bus_rack_action(
            &mut state,
            &ConsoleBusRackAction::SelectTopology(ConsoleTopologyKind::TubeBus),
        );
        apply_console_bus_rack_action(
            &mut state,
            &ConsoleBusRackAction::SetTapeSpeed(TapeSpeedSetting::Ips7_5),
        );
        apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::SelectGroup(7));
        state
    }

    #[must_use]
    pub fn knob_normalized(&self, knob: CalibrationKnobId) -> f32 {
        match knob {
            CalibrationKnobId::CrosstalkAmount => self.crosstalk_norm.clamp(0.0, 1.0),
            CalibrationKnobId::TapeNoiseLevel => self.tape_noise_norm.clamp(0.0, 1.0),
            CalibrationKnobId::BiasTrimDb => ((self.bias_trim_db + 3.0) / 6.0).clamp(0.0, 1.0),
            CalibrationKnobId::InputDriveDb => {
                ((self.input_drive_db + 12.0) / 24.0).clamp(0.0, 1.0)
            }
            CalibrationKnobId::OutputMakeupDb => {
                ((self.output_makeup_db + 12.0) / 24.0).clamp(0.0, 1.0)
            }
            CalibrationKnobId::TransformerDepth => self.transformer_depth_norm.clamp(0.0, 1.0),
        }
    }

    #[must_use]
    pub fn active_linked_group_count(&self) -> usize {
        self.groups
            .iter()
            .filter(|g| g.enabled && !g.bypassed)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleBusRackAction {
    SelectTopology(ConsoleTopologyKind),
    CycleTopology,
    SetTapeSpeed(TapeSpeedSetting),
    CycleTapeSpeed,
    CycleTapeFormula,
    SelectGroup(usize),
    ToggleGroupEnabled(usize),
    ToggleGroupBypass(usize),
    SetGroupDriveTrim {
        group_index: usize,
        drive_trim_db: f32,
    },
    AdjustGroupDriveTrim {
        group_index: usize,
        delta_db: f32,
    },
    DragKnobDelta {
        knob: CalibrationKnobId,
        delta_norm: f32,
        fine: bool,
    },
    SetKnobNormalized {
        knob: CalibrationKnobId,
        value_norm: f32,
    },
    ResetKnobDefault(CalibrationKnobId),
    SwitchAbSlot(AbSnapshotSlot),
    ToggleAbSlot,
    CopyAToB,
    TriggerAutoGainStaging,
    ToggleBypass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleBusRackLayoutMetrics {
    pub root_rect: Draw2dRect,
    pub ab_compare_bar_rect: Draw2dRect,
    pub topology_selector_rect: Draw2dRect,
    pub group_link_rack_rect: Draw2dRect,
    pub calibration_knobs_rect: Draw2dRect,
}

impl ConsoleBusRackLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Draw2dRect) -> Self {
        let w = rect.size.x.max(640.0);
        let h = rect.size.y.max(480.0);
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (w - pad * 2.0).max(600.0);
        let usable_h = (h - pad * 2.0 - gap * 3.0).max(400.0);

        let ab_h = (usable_h * 0.105).clamp(64.0, 76.0);
        let topo_h = (usable_h * 0.185).clamp(112.0, 144.0);
        let group_h = (usable_h * 0.355).clamp(186.0, 276.0);
        let knobs_h = (usable_h - ab_h - topo_h - group_h).max(150.0);

        let y0 = rect.origin.y + pad;
        let y1 = y0 + ab_h + gap;
        let y2 = y1 + topo_h + gap;
        let y3 = y2 + group_h + gap;

        Self {
            root_rect: Rect::new(rect.origin.x, rect.origin.y, w, h),
            ab_compare_bar_rect: Rect::new(inner_x, y0, inner_w, ab_h),
            topology_selector_rect: Rect::new(inner_x, y1, inner_w, topo_h),
            group_link_rack_rect: Rect::new(inner_x, y2, inner_w, group_h),
            calibration_knobs_rect: Rect::new(inner_x, y3, inner_w, knobs_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConsoleBusRackRenderStats {
    pub ab_compare_bar_primitives: usize,
    pub topology_selector_primitives: usize,
    pub group_link_rack_primitives: usize,
    pub calibration_knobs_primitives: usize,
    pub total_primitives: usize,
}

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn capture_current_snapshot(state: &ConsoleBusRackState) -> CalibrationSnapshotVm {
    let thd_percent = CalibrationSnapshotVm::compute_thd(
        state.topology,
        state.speed_ips,
        state.input_drive_db,
        state.transformer_depth_norm,
        state.bias_trim_db,
    );
    let output_level_dbfs = CalibrationSnapshotVm::compute_output_level(
        state.vu_reference_dbfs,
        state.input_drive_db,
        state.output_makeup_db,
    );
    CalibrationSnapshotVm {
        topology: state.topology,
        speed_ips: state.speed_ips,
        formula_tag: state.formula_tag,
        crosstalk_norm: state.crosstalk_norm,
        tape_noise_norm: state.tape_noise_norm,
        bias_trim_db: state.bias_trim_db,
        input_drive_db: state.input_drive_db,
        output_makeup_db: state.output_makeup_db,
        transformer_depth_norm: state.transformer_depth_norm,
        thd_percent,
        output_level_dbfs,
    }
}

fn restore_snapshot(state: &mut ConsoleBusRackState, snap: &CalibrationSnapshotVm) {
    state.topology = snap.topology;
    state.speed_ips = snap.speed_ips;
    state.formula_tag = snap.formula_tag;
    state.crosstalk_norm = clamp_finite(snap.crosstalk_norm, 0.0, 1.0, 0.4);
    state.tape_noise_norm = clamp_finite(snap.tape_noise_norm, 0.0, 1.0, 0.2);
    state.bias_trim_db = clamp_finite(snap.bias_trim_db, -3.0, 3.0, 0.0);
    state.input_drive_db = clamp_finite(snap.input_drive_db, -12.0, 12.0, 0.0);
    state.output_makeup_db = clamp_finite(snap.output_makeup_db, -12.0, 12.0, 0.0);
    state.transformer_depth_norm = clamp_finite(snap.transformer_depth_norm, 0.0, 1.0, 0.5);
}

fn recompute_metrics(state: &mut ConsoleBusRackState) {
    let current = capture_current_snapshot(state);
    match state.active_snapshot {
        AbSnapshotSlot::SlotA => state.snapshot_a = current.clone(),
        AbSnapshotSlot::SlotB => state.snapshot_b = current.clone(),
    }
    state.measured_thd_percent = if state.bypass_active {
        0.0
    } else {
        current.thd_percent
    };
    state.measured_level_dbfs = if state.bypass_active {
        state.vu_reference_dbfs
    } else {
        current.output_level_dbfs
    };
    let other = match state.active_snapshot {
        AbSnapshotSlot::SlotA => &state.snapshot_b,
        AbSnapshotSlot::SlotB => &state.snapshot_a,
    };
    state.delta_thd_percent = state.measured_thd_percent - other.thd_percent;
    state.delta_level_db = state.measured_level_dbfs - other.output_level_dbfs;
}

fn set_knob_normalized_inner(state: &mut ConsoleBusRackState, knob: CalibrationKnobId, norm: f32) {
    let clamped = clamp_finite(norm, 0.0, 1.0, 0.5);
    match knob {
        CalibrationKnobId::CrosstalkAmount => {
            state.crosstalk_norm = clamped;
        }
        CalibrationKnobId::TapeNoiseLevel => {
            state.tape_noise_norm = clamped;
        }
        CalibrationKnobId::BiasTrimDb => {
            state.bias_trim_db = -3.0 + clamped * 6.0;
        }
        CalibrationKnobId::InputDriveDb => {
            state.input_drive_db = -12.0 + clamped * 24.0;
            state.auto_gain_calibrated = false;
        }
        CalibrationKnobId::OutputMakeupDb => {
            state.output_makeup_db = -12.0 + clamped * 24.0;
            state.auto_gain_calibrated = false;
        }
        CalibrationKnobId::TransformerDepth => {
            state.transformer_depth_norm = clamped;
        }
    }
}

pub fn apply_console_bus_rack_action(
    state: &mut ConsoleBusRackState,
    action: &ConsoleBusRackAction,
) {
    match *action {
        ConsoleBusRackAction::SelectTopology(kind) => {
            state.topology = kind;
            state.transformer_depth_norm = kind.nominal_transformer_depth();
        }
        ConsoleBusRackAction::CycleTopology => {
            let next = state.topology.next();
            state.topology = next;
            state.transformer_depth_norm = next.nominal_transformer_depth();
        }
        ConsoleBusRackAction::SetTapeSpeed(speed) => {
            state.speed_ips = speed;
        }
        ConsoleBusRackAction::CycleTapeSpeed => {
            state.speed_ips = state.speed_ips.next();
        }
        ConsoleBusRackAction::CycleTapeFormula => {
            state.formula_tag = state.formula_tag.next();
        }
        ConsoleBusRackAction::SelectGroup(group_index) => {
            if group_index < MAX_GROUP_LINK_SLOTS {
                state.selected_group = group_index;
            }
        }
        ConsoleBusRackAction::ToggleGroupEnabled(group_index) => {
            if let Some(slot) = state.groups.get_mut(group_index) {
                slot.enabled = !slot.enabled;
            }
        }
        ConsoleBusRackAction::ToggleGroupBypass(group_index) => {
            if let Some(slot) = state.groups.get_mut(group_index) {
                slot.bypassed = !slot.bypassed;
            }
        }
        ConsoleBusRackAction::SetGroupDriveTrim {
            group_index,
            drive_trim_db,
        } => {
            if let Some(slot) = state.groups.get_mut(group_index) {
                slot.drive_trim_db = clamp_finite(drive_trim_db, -6.0, 6.0, slot.drive_trim_db);
            }
        }
        ConsoleBusRackAction::AdjustGroupDriveTrim {
            group_index,
            delta_db,
        } => {
            let safe_delta = clamp_finite(delta_db, -6.0, 6.0, 0.0);
            let is_linked = state
                .groups
                .get(group_index)
                .is_some_and(|g| g.enabled && !g.bypassed);
            if is_linked {
                for slot in &mut state.groups {
                    if slot.enabled && !slot.bypassed {
                        slot.drive_trim_db = (slot.drive_trim_db + safe_delta).clamp(-6.0, 6.0);
                    }
                }
            } else if let Some(slot) = state.groups.get_mut(group_index) {
                slot.drive_trim_db = (slot.drive_trim_db + safe_delta).clamp(-6.0, 6.0);
            }
        }
        ConsoleBusRackAction::DragKnobDelta {
            knob,
            delta_norm,
            fine,
        } => {
            let scale = if fine { 0.25 } else { 1.0 };
            let step = clamp_finite(delta_norm, -1.0, 1.0, 0.0) * scale;
            let next = (state.knob_normalized(knob) + step).clamp(0.0, 1.0);
            set_knob_normalized_inner(state, knob, next);
        }
        ConsoleBusRackAction::SetKnobNormalized { knob, value_norm } => {
            set_knob_normalized_inner(state, knob, value_norm);
        }
        ConsoleBusRackAction::ResetKnobDefault(knob) => {
            match knob {
                CalibrationKnobId::CrosstalkAmount => state.crosstalk_norm = 0.0,
                CalibrationKnobId::TapeNoiseLevel => state.tape_noise_norm = 0.0,
                CalibrationKnobId::BiasTrimDb => state.bias_trim_db = 0.0,
                CalibrationKnobId::InputDriveDb => state.input_drive_db = 0.0,
                CalibrationKnobId::OutputMakeupDb => state.output_makeup_db = 0.0,
                CalibrationKnobId::TransformerDepth => {
                    state.transformer_depth_norm = state.topology.nominal_transformer_depth();
                }
            }
            state.status_summary_zh = COPY_STATUS_KNOB_RESET.to_string();
        }
        ConsoleBusRackAction::SwitchAbSlot(target) => {
            if state.active_snapshot != target {
                let current = capture_current_snapshot(state);
                match state.active_snapshot {
                    AbSnapshotSlot::SlotA => state.snapshot_a = current,
                    AbSnapshotSlot::SlotB => state.snapshot_b = current,
                }
                state.active_snapshot = target;
                let restored = match target {
                    AbSnapshotSlot::SlotA => state.snapshot_a.clone(),
                    AbSnapshotSlot::SlotB => state.snapshot_b.clone(),
                };
                restore_snapshot(state, &restored);
            }
        }
        ConsoleBusRackAction::ToggleAbSlot => {
            let next = state.active_snapshot.toggled();
            apply_console_bus_rack_action(state, &ConsoleBusRackAction::SwitchAbSlot(next));
            return;
        }
        ConsoleBusRackAction::CopyAToB => {
            let snap_a = match state.active_snapshot {
                AbSnapshotSlot::SlotA => capture_current_snapshot(state),
                AbSnapshotSlot::SlotB => state.snapshot_a.clone(),
            };
            state.snapshot_a = snap_a.clone();
            state.snapshot_b = snap_a;
            if state.active_snapshot == AbSnapshotSlot::SlotB {
                let restored = state.snapshot_b.clone();
                restore_snapshot(state, &restored);
            }
            state.status_summary_zh = COPY_STATUS_COPIED_A_TO_B.to_string();
        }
        ConsoleBusRackAction::TriggerAutoGainStaging => {
            let target_makeup = (-state.input_drive_db * 0.72).clamp(-12.0, 12.0);
            state.output_makeup_db = target_makeup;
            state.auto_gain_calibrated = true;
            state.auto_gain_trigger_count = state.auto_gain_trigger_count.saturating_add(1);
            state.status_summary_zh = COPY_STATUS_AUTO_CALIBRATED.to_string();
        }
        ConsoleBusRackAction::ToggleBypass => {
            state.bypass_active = !state.bypass_active;
            state.status_summary_zh = if state.bypass_active {
                COPY_STATUS_BYPASS_ENABLED.to_string()
            } else {
                COPY_STATUS_BYPASS_DISABLED.to_string()
            };
        }
    }
    recompute_metrics(state);
}
