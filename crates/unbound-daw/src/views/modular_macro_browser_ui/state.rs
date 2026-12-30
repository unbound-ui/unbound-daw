use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::modular_macro_browser_ui::copy::{
    COPY_STATUS_READY, format_added_feedback, format_located_route,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MODULAR_MACRO_BROWSER_MAX_PRIMITIVES: usize = 1000;
pub const MODULAR_PATCHBAY_BUDGET_PRIMITIVES: usize = 1350;
pub const MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;

pub const HEADER_BAR_MAX_PRIMITIVES: usize = 40;
pub const BROWSER_PANEL_MAX_PRIMITIVES: usize = 260;
pub const MACRO_PANEL_MAX_PRIMITIVES: usize = 320;
pub const ROUTING_PANEL_MAX_PRIMITIVES: usize = 220;
pub const DIFF_PANEL_MAX_PRIMITIVES: usize = 160;

pub const MACRO_COUNT: usize = 8;
pub const MAX_VISIBLE_MODULES: usize = 6;
pub const MAX_VISIBLE_ROUTES: usize = 6;
pub const MAX_VISIBLE_DIFF_ENTRIES: usize = 6;

#[must_use]
pub const fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        index += 1;
    }
    hash
}

fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModuleCategory {
    All,
    Oscillator,
    Filter,
    EnvelopeLfo,
    VcaSampleHold,
    MixerUtility,
}

impl ModuleCategory {
    pub const ALL_TABS: [Self; 6] = [
        Self::All,
        Self::Oscillator,
        Self::Filter,
        Self::EnvelopeLfo,
        Self::VcaSampleHold,
        Self::MixerUtility,
    ];

    pub const FIVE_GROUPS: [Self; 5] = [
        Self::Oscillator,
        Self::Filter,
        Self::EnvelopeLfo,
        Self::VcaSampleHold,
        Self::MixerUtility,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleCatalogItem {
    pub id: String,
    pub name: String,
    pub category: ModuleCategory,
    pub width_hp: u8,
    pub input_ports: u8,
    pub output_ports: u8,
    pub summary: String,
    pub keywords: String,
}

impl ModuleCatalogItem {
    #[must_use]
    pub fn matches_filter(&self, category: ModuleCategory, query_trimmed: &str) -> bool {
        if category != ModuleCategory::All && self.category != category {
            return false;
        }
        if query_trimmed.is_empty() {
            return true;
        }
        let needle = query_trimmed.to_lowercase();
        self.name.to_lowercase().contains(&needle)
            || self.summary.to_lowercase().contains(&needle)
            || self.keywords.to_lowercase().contains(&needle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroCurveMode {
    Linear,
    Exponential,
    Logarithmic,
}

impl MacroCurveMode {
    pub const ALL: [Self; 3] = [Self::Linear, Self::Exponential, Self::Logarithmic];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Linear => Self::Exponential,
            Self::Exponential => Self::Logarithmic,
            Self::Logarithmic => Self::Linear,
        }
    }

    #[must_use]
    pub fn shape(self, norm: f32) -> f32 {
        let x = sanitize_unit(norm);
        match self {
            Self::Linear => x,
            Self::Exponential => x * x,
            Self::Logarithmic => x.sqrt(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSlotBinding {
    pub slot_index: u8,
    pub label: String,
    pub value_norm: f32,
    pub target_module: Option<String>,
    pub target_param: Option<String>,
    pub min_norm: f32,
    pub max_norm: f32,
    pub curve: MacroCurveMode,
}

impl MacroSlotBinding {
    #[must_use]
    pub fn mapped_output(&self) -> f32 {
        let shaped = self.curve.shape(self.value_norm);
        let lo = sanitize_unit(self.min_norm);
        let hi = sanitize_unit(self.max_norm).max(lo);
        lo + (hi - lo) * shaped
    }

    #[must_use]
    pub fn target_display(&self) -> Option<String> {
        match (&self.target_module, &self.target_param) {
            (Some(module_name), Some(param_name)) => Some(format!("{module_name} · {param_name}")),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvSignalDomain {
    Audio,
    CvUnipolar,
    CvBipolar,
    GateTrigger,
    Clock,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CvModulationRoute {
    pub route_id: String,
    pub source_module: String,
    pub source_port: String,
    pub target_module: String,
    pub target_port: String,
    pub domain: CvSignalDomain,
    pub depth: f32,
    pub has_feedback_delay: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetIntegrityStatus {
    Valid,
    Modified,
    Corrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetDiffScope {
    Module,
    Cable,
    MacroBinding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetDiffKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDiffEntry {
    pub scope: PresetDiffScope,
    pub kind: PresetDiffKind,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDiffSummary {
    pub base_version_name: String,
    pub current_version_name: String,
    pub expected_checksum: u64,
    pub computed_checksum: u64,
    pub integrity: PresetIntegrityStatus,
    pub entries: Vec<PresetDiffEntry>,
}

impl PresetDiffSummary {
    #[must_use]
    pub fn scope_counts(&self) -> (usize, usize, usize) {
        let mut modules = 0usize;
        let mut cables = 0usize;
        let mut macros = 0usize;
        for entry in &self.entries {
            match entry.scope {
                PresetDiffScope::Module => modules += 1,
                PresetDiffScope::Cable => cables += 1,
                PresetDiffScope::MacroBinding => macros += 1,
            }
        }
        (modules, cables, macros)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModularMacroBrowserState {
    pub theme_id: DawThemeId,
    pub preset_name: String,
    pub active_category: ModuleCategory,
    pub search_query: String,
    pub catalog: Vec<ModuleCatalogItem>,
    pub macros: [MacroSlotBinding; MACRO_COUNT],
    pub selected_macro: usize,
    pub routes: Vec<CvModulationRoute>,
    pub highlighted_route_id: Option<String>,
    pub diff_summary: PresetDiffSummary,
    pub pending_add_module_id: Option<String>,
    pub last_status_note: String,
}

impl ModularMacroBrowserState {
    #[must_use]
    pub fn filtered_catalog(&self) -> Vec<&ModuleCatalogItem> {
        let trimmed = self.search_query.trim();
        self.catalog
            .iter()
            .filter(|item| item.matches_filter(self.active_category, trimmed))
            .collect()
    }

    #[must_use]
    pub fn feedback_route_count(&self) -> usize {
        self.routes.iter().filter(|r| r.has_feedback_delay).count()
    }

    #[must_use]
    pub fn active_route_count(&self) -> usize {
        self.routes.iter().filter(|r| !r.muted).count()
    }

    #[must_use]
    pub fn recompute_state_checksum(&self) -> u64 {
        let mut payload = String::with_capacity(512);
        payload.push_str(&self.preset_name);
        for slot in &self.macros {
            payload.push('|');
            payload.push_str(&slot.label);
            let val_bp = (sanitize_unit(slot.value_norm) * 1000.0).round() as u32;
            let min_bp = (sanitize_unit(slot.min_norm) * 1000.0).round() as u32;
            let max_bp = (sanitize_unit(slot.max_norm) * 1000.0).round() as u32;
            let curve_id = match slot.curve {
                MacroCurveMode::Linear => 0u8,
                MacroCurveMode::Exponential => 1u8,
                MacroCurveMode::Logarithmic => 2u8,
            };
            payload.push_str(&format!(":{val_bp}:{min_bp}:{max_bp}:{curve_id}"));
            if let Some(target) = slot.target_display() {
                payload.push(':');
                payload.push_str(&target);
            }
        }
        for route in &self.routes {
            payload.push('|');
            payload.push_str(&route.route_id);
            payload.push(':');
            payload.push_str(if route.muted { "0" } else { "1" });
            payload.push(':');
            payload.push_str(if route.has_feedback_delay { "F" } else { "N" });
        }
        compute_fnv1a_64(payload.as_bytes())
    }

    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let catalog = default_module_catalog();
        let macros = default_macro_slots();
        let routes = default_modulation_routes();
        let diff_entries = default_diff_entries();

        let mut state = Self {
            theme_id,
            preset_name: String::from("深空酸液合成 · 快照四"),
            active_category: ModuleCategory::All,
            search_query: String::new(),
            catalog,
            macros,
            selected_macro: 0,
            routes,
            highlighted_route_id: Some(String::from("route_feedback_03")),
            diff_summary: PresetDiffSummary {
                base_version_name: String::from("基线三"),
                current_version_name: String::from("快照四"),
                expected_checksum: 0,
                computed_checksum: 0,
                integrity: PresetIntegrityStatus::Valid,
                entries: diff_entries,
            },
            pending_add_module_id: None,
            last_status_note: String::from(COPY_STATUS_READY),
        };
        let digest = state.recompute_state_checksum();
        state.diff_summary.expected_checksum = digest;
        state.diff_summary.computed_checksum = digest;
        state
    }

    #[must_use]
    pub fn demo_modified_preset(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.active_category = ModuleCategory::Filter;
        state.macros[0].value_norm = 0.78;
        state.macros[0].curve = MacroCurveMode::Exponential;
        state.diff_summary.computed_checksum = state.recompute_state_checksum();
        state.diff_summary.integrity = PresetIntegrityStatus::Modified;
        state
    }

    #[must_use]
    pub fn demo_corrupted_preset(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.diff_summary.expected_checksum = state.diff_summary.computed_checksum ^ 0x5A5A_1234;
        state.diff_summary.integrity = PresetIntegrityStatus::Corrupted;
        state
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModularMacroBrowserAction {
    SelectCategory(ModuleCategory),
    SetSearchQuery(String),
    ClearSearchQuery,
    AddModuleToRack {
        module_id: String,
    },
    SelectMacroSlot(usize),
    SetMacroValue {
        slot_index: usize,
        value_norm: f32,
    },
    SetMacroRange {
        slot_index: usize,
        min_norm: f32,
        max_norm: f32,
    },
    SetMacroCurve {
        slot_index: usize,
        curve: MacroCurveMode,
    },
    CycleMacroCurve(usize),
    BindMacroTarget {
        slot_index: usize,
        module_name: String,
        param_name: String,
    },
    LocateRoute {
        route_id: String,
    },
    ToggleRouteMute {
        route_id: String,
    },
    SetIntegrityStatus(PresetIntegrityStatus),
    ReverifyChecksum,
    SetTheme(DawThemeId),
}

pub fn apply_modular_macro_browser_action(
    state: &mut ModularMacroBrowserState,
    action: &ModularMacroBrowserAction,
) {
    match action {
        ModularMacroBrowserAction::SelectCategory(category) => {
            state.active_category = *category;
        }
        ModularMacroBrowserAction::SetSearchQuery(query) => {
            state.search_query = query.clone();
        }
        ModularMacroBrowserAction::ClearSearchQuery => {
            state.search_query.clear();
        }
        ModularMacroBrowserAction::AddModuleToRack { module_id } => {
            state.pending_add_module_id = Some(module_id.clone());
            if let Some(item) = state.catalog.iter().find(|m| m.id == *module_id) {
                state.last_status_note = format_added_feedback(&item.name);
            }
        }
        ModularMacroBrowserAction::SelectMacroSlot(slot_index) => {
            if *slot_index < MACRO_COUNT {
                state.selected_macro = *slot_index;
            }
        }
        ModularMacroBrowserAction::SetMacroValue {
            slot_index,
            value_norm,
        } => {
            if let Some(slot) = state.macros.get_mut(*slot_index) {
                slot.value_norm = sanitize_unit(*value_norm);
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::SetMacroRange {
            slot_index,
            min_norm,
            max_norm,
        } => {
            if let Some(slot) = state.macros.get_mut(*slot_index) {
                let lo = sanitize_unit(*min_norm);
                let hi = sanitize_unit(*max_norm);
                if lo <= hi {
                    slot.min_norm = lo;
                    slot.max_norm = hi;
                } else {
                    slot.min_norm = hi;
                    slot.max_norm = lo;
                }
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::SetMacroCurve { slot_index, curve } => {
            if let Some(slot) = state.macros.get_mut(*slot_index) {
                slot.curve = *curve;
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::CycleMacroCurve(slot_index) => {
            if let Some(slot) = state.macros.get_mut(*slot_index) {
                slot.curve = slot.curve.next();
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::BindMacroTarget {
            slot_index,
            module_name,
            param_name,
        } => {
            if let Some(slot) = state.macros.get_mut(*slot_index) {
                slot.target_module = Some(module_name.clone());
                slot.target_param = Some(param_name.clone());
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::LocateRoute { route_id } => {
            state.highlighted_route_id = Some(route_id.clone());
            if let Some(route) = state.routes.iter().find(|r| r.route_id == *route_id) {
                state.last_status_note =
                    format_located_route(&route.source_module, &route.target_module);
            }
        }
        ModularMacroBrowserAction::ToggleRouteMute { route_id } => {
            if let Some(route) = state.routes.iter_mut().find(|r| r.route_id == *route_id) {
                route.muted = !route.muted;
                mark_preset_modified(state);
            }
        }
        ModularMacroBrowserAction::SetIntegrityStatus(status) => {
            state.diff_summary.integrity = *status;
            if *status == PresetIntegrityStatus::Corrupted {
                state.diff_summary.expected_checksum =
                    state.diff_summary.computed_checksum ^ 0xA5A5_00FF;
            }
        }
        ModularMacroBrowserAction::ReverifyChecksum => {
            let digest = state.recompute_state_checksum();
            state.diff_summary.computed_checksum = digest;
            state.diff_summary.expected_checksum = digest;
            state.diff_summary.integrity = PresetIntegrityStatus::Valid;
        }
        ModularMacroBrowserAction::SetTheme(theme_id) => {
            state.theme_id = *theme_id;
        }
    }
}

fn mark_preset_modified(state: &mut ModularMacroBrowserState) {
    let digest = state.recompute_state_checksum();
    state.diff_summary.computed_checksum = digest;
    if state.diff_summary.integrity != PresetIntegrityStatus::Corrupted {
        state.diff_summary.integrity = if digest == state.diff_summary.expected_checksum {
            PresetIntegrityStatus::Valid
        } else {
            PresetIntegrityStatus::Modified
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModularMacroBrowserLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub browser_rect: Rect,
    pub macro_panel_rect: Rect,
    pub routing_rect: Rect,
    pub diff_rect: Rect,
    pub category_tab_rects: [Rect; 6],
    pub search_bar_rect: Rect,
    pub search_clear_rect: Rect,
    pub macro_card_rects: [Rect; MACRO_COUNT],
    pub macro_curve_badge_rects: [Rect; MACRO_COUNT],
    pub reverify_btn_rect: Rect,
}

impl ModularMacroBrowserLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 54.0;
        let inner_x = rect.origin.x + pad;
        let inner_y = rect.origin.y + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(600.0);
        let inner_h = (rect.size.y - pad * 2.0).max(440.0);

        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);
        let body_y = inner_y + header_h + gap;
        let body_h = (inner_h - header_h - gap).max(360.0);

        let browser_w = (inner_w * 0.30).clamp(290.0, 390.0);
        let browser_rect = Rect::new(inner_x, body_y, browser_w, body_h);

        let right_x = inner_x + browser_w + gap;
        let right_w = (inner_w - browser_w - gap).max(300.0);
        let macro_h = (body_h * 0.47).clamp(220.0, 340.0);
        let macro_panel_rect = Rect::new(right_x, body_y, right_w, macro_h);

        let bottom_y = body_y + macro_h + gap;
        let bottom_h = (body_h - macro_h - gap).max(160.0);
        let routing_w = (right_w * 0.56).max(200.0);
        let routing_rect = Rect::new(right_x, bottom_y, routing_w, bottom_h);
        let diff_x = right_x + routing_w + gap;
        let diff_w = (right_w - routing_w - gap).max(160.0);
        let diff_rect = Rect::new(diff_x, bottom_y, diff_w, bottom_h);

        let b_pad = 10.0;
        let tab_gap = 6.0;
        let tab_cols = 3usize;
        let tab_w = ((browser_w - b_pad * 2.0 - tab_gap * 2.0) / tab_cols as f32).max(64.0);
        let tab_h = 24.0;
        let tab_y0 = browser_rect.origin.y + 42.0;
        let mut category_tab_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (idx, slot) in category_tab_rects.iter_mut().enumerate() {
            let col = idx % tab_cols;
            let row = idx / tab_cols;
            *slot = Rect::new(
                browser_rect.origin.x + b_pad + col as f32 * (tab_w + tab_gap),
                tab_y0 + row as f32 * (tab_h + 6.0),
                tab_w,
                tab_h,
            );
        }

        let search_y = tab_y0 + (tab_h + 6.0) * 2.0 + 4.0;
        let search_w = (browser_w - b_pad * 2.0).max(120.0);
        let search_bar_rect = Rect::new(browser_rect.origin.x + b_pad, search_y, search_w, 28.0);
        let search_clear_rect = Rect::new(
            search_bar_rect.origin.x + search_bar_rect.size.x - 46.0,
            search_bar_rect.origin.y + 3.0,
            42.0,
            22.0,
        );

        let m_pad = 10.0;
        let m_gap = 8.0;
        let grid_top = macro_panel_rect.origin.y + 42.0;
        let grid_bottom_reserve = 32.0;
        let grid_h = (macro_panel_rect.size.y - 42.0 - grid_bottom_reserve - m_pad).max(120.0);
        let card_w = ((macro_panel_rect.size.x - m_pad * 2.0 - m_gap * 3.0) / 4.0).max(90.0);
        let card_h = ((grid_h - m_gap) / 2.0).max(60.0);

        let mut macro_card_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MACRO_COUNT];
        let mut macro_curve_badge_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MACRO_COUNT];
        for idx in 0..MACRO_COUNT {
            let col = idx % 4;
            let row = idx / 4;
            let card = Rect::new(
                macro_panel_rect.origin.x + m_pad + col as f32 * (card_w + m_gap),
                grid_top + row as f32 * (card_h + m_gap),
                card_w,
                card_h,
            );
            macro_card_rects[idx] = card;
            macro_curve_badge_rects[idx] = Rect::new(
                card.origin.x + card.size.x - 44.0,
                card.origin.y + 6.0,
                38.0,
                18.0,
            );
        }

        let reverify_btn_rect = Rect::new(
            diff_rect.origin.x + diff_rect.size.x - 84.0,
            diff_rect.origin.y + 48.0,
            72.0,
            24.0,
        );

        Self {
            root_rect: rect,
            header_rect,
            browser_rect,
            macro_panel_rect,
            routing_rect,
            diff_rect,
            category_tab_rects,
            search_bar_rect,
            search_clear_rect,
            macro_card_rects,
            macro_curve_badge_rects,
            reverify_btn_rect,
        }
    }

    #[must_use]
    pub fn module_row_rect(&self, row_index: usize) -> Rect {
        let start_y = self.search_bar_rect.origin.y + self.search_bar_rect.size.y + 10.0;
        let row_h = 78.0;
        let row_gap = 7.0;
        Rect::new(
            self.browser_rect.origin.x + 10.0,
            start_y + row_index as f32 * (row_h + row_gap),
            (self.browser_rect.size.x - 20.0).max(120.0),
            row_h,
        )
    }

    #[must_use]
    pub fn module_add_button_rect(&self, row_index: usize) -> Rect {
        let row = self.module_row_rect(row_index);
        Rect::new(
            row.origin.x + row.size.x - 74.0,
            row.origin.y + row.size.y - 28.0,
            66.0,
            22.0,
        )
    }

    #[must_use]
    pub fn route_row_rect(&self, row_index: usize) -> Rect {
        let start_y = self.routing_rect.origin.y + 44.0;
        let row_h = 46.0;
        let row_gap = 6.0;
        Rect::new(
            self.routing_rect.origin.x + 10.0,
            start_y + row_index as f32 * (row_h + row_gap),
            (self.routing_rect.size.x - 20.0).max(160.0),
            row_h,
        )
    }

    #[must_use]
    pub fn route_locate_button_rect(&self, row_index: usize) -> Rect {
        let row = self.route_row_rect(row_index);
        Rect::new(
            row.origin.x + row.size.x - 98.0,
            row.origin.y + 12.0,
            44.0,
            22.0,
        )
    }

    #[must_use]
    pub fn route_mute_button_rect(&self, row_index: usize) -> Rect {
        let row = self.route_row_rect(row_index);
        Rect::new(
            row.origin.x + row.size.x - 48.0,
            row.origin.y + 12.0,
            42.0,
            22.0,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModularMacroBrowserRenderStats {
    pub header_primitives: usize,
    pub browser_primitives: usize,
    pub macro_primitives: usize,
    pub routing_primitives: usize,
    pub diff_primitives: usize,
    pub total_primitives: usize,
}

fn default_module_catalog() -> Vec<ModuleCatalogItem> {
    vec![
        ModuleCatalogItem {
            id: String::from("mod_vco_dual"),
            name: String::from("双核锯齿振荡器"),
            category: ModuleCategory::Oscillator,
            width_hp: 12,
            input_ports: 3,
            output_ports: 2,
            summary: String::from("线性调频与脉宽调制双核声源"),
            keywords: String::from("振荡 锯齿 方波 调频 声源"),
        },
        ModuleCatalogItem {
            id: String::from("mod_vco_wavetable"),
            name: String::from("波表形态振荡器"),
            category: ModuleCategory::Oscillator,
            width_hp: 14,
            input_ports: 4,
            output_ports: 2,
            summary: String::from("平滑插值谐波扫描与子倍频输出"),
            keywords: String::from("波表 谐波 扫描 振荡"),
        },
        ModuleCatalogItem {
            id: String::from("mod_vcf_ladder"),
            name: String::from("四阶梯形低通滤波器"),
            category: ModuleCategory::Filter,
            width_hp: 10,
            input_ports: 3,
            output_ports: 1,
            summary: String::from("温暖饱和自激共振经典低通"),
            keywords: String::from("滤波 梯形 低通 共振 截止"),
        },
        ModuleCatalogItem {
            id: String::from("mod_vcf_svf"),
            name: String::from("多模式状态变量滤波"),
            category: ModuleCategory::Filter,
            width_hp: 10,
            input_ports: 3,
            output_ports: 3,
            summary: String::from("同步输出低通带通高通三路频段"),
            keywords: String::from("滤波 带通 高通 低通 状态"),
        },
        ModuleCatalogItem {
            id: String::from("mod_env_adsr"),
            name: String::from("四段指数包络发生器"),
            category: ModuleCategory::EnvelopeLfo,
            width_hp: 8,
            input_ports: 2,
            output_ports: 2,
            summary: String::from("门控触发与反相包络双输出"),
            keywords: String::from("包络 起音 衰减 延音 释放"),
        },
        ModuleCatalogItem {
            id: String::from("mod_lfo_quad"),
            name: String::from("四相正交低频振荡器"),
            category: ModuleCategory::EnvelopeLfo,
            width_hp: 8,
            input_ports: 2,
            output_ports: 4,
            summary: String::from("时钟同步与四相位偏移调制源"),
            keywords: String::from("低频 周期 调制 同步 正交"),
        },
        ModuleCatalogItem {
            id: String::from("mod_vca_dual"),
            name: String::from("双通道压控放大器"),
            category: ModuleCategory::VcaSampleHold,
            width_hp: 6,
            input_ports: 4,
            output_ports: 2,
            summary: String::from("线性与指数响应切换双路增益"),
            keywords: String::from("放大 增益 动态 压控"),
        },
        ModuleCatalogItem {
            id: String::from("mod_sh_noise"),
            name: String::from("采样保持与白噪源"),
            category: ModuleCategory::VcaSampleHold,
            width_hp: 6,
            input_ports: 2,
            output_ports: 2,
            summary: String::from("随机阶梯控制电压与平滑滑音"),
            keywords: String::from("采样 保持 噪声 随机 阶梯"),
        },
        ModuleCatalogItem {
            id: String::from("mod_mix_quad"),
            name: String::from("四路衰减混音工具"),
            category: ModuleCategory::MixerUtility,
            width_hp: 8,
            input_ports: 4,
            output_ports: 2,
            summary: String::from("支持音频与控制电压双极反转混音"),
            keywords: String::from("混音 衰减 反相 工具 求和"),
        },
    ]
}

fn default_macro_slots() -> [MacroSlotBinding; MACRO_COUNT] {
    [
        MacroSlotBinding {
            slot_index: 0,
            label: String::from("截止频率"),
            value_norm: 0.64,
            target_module: Some(String::from("梯形滤波")),
            target_param: Some(String::from("截止点")),
            min_norm: 0.15,
            max_norm: 0.92,
            curve: MacroCurveMode::Exponential,
        },
        MacroSlotBinding {
            slot_index: 1,
            label: String::from("共振强度"),
            value_norm: 0.48,
            target_module: Some(String::from("梯形滤波")),
            target_param: Some(String::from("共振")),
            min_norm: 0.10,
            max_norm: 0.85,
            curve: MacroCurveMode::Linear,
        },
        MacroSlotBinding {
            slot_index: 2,
            label: String::from("调频深度"),
            value_norm: 0.35,
            target_module: Some(String::from("双核振荡")),
            target_param: Some(String::from("调频量")),
            min_norm: 0.00,
            max_norm: 0.70,
            curve: MacroCurveMode::Exponential,
        },
        MacroSlotBinding {
            slot_index: 3,
            label: String::from("包络释放"),
            value_norm: 0.52,
            target_module: Some(String::from("指数包络")),
            target_param: Some(String::from("释放时长")),
            min_norm: 0.08,
            max_norm: 0.88,
            curve: MacroCurveMode::Logarithmic,
        },
        MacroSlotBinding {
            slot_index: 4,
            label: String::from("低频速率"),
            value_norm: 0.72,
            target_module: Some(String::from("正交低频")),
            target_param: Some(String::from("频率倍率")),
            min_norm: 0.20,
            max_norm: 0.95,
            curve: MacroCurveMode::Exponential,
        },
        MacroSlotBinding {
            slot_index: 5,
            label: String::from("随机偏移"),
            value_norm: 0.28,
            target_module: Some(String::from("采样保持")),
            target_param: Some(String::from("平滑量")),
            min_norm: 0.05,
            max_norm: 0.60,
            curve: MacroCurveMode::Linear,
        },
        MacroSlotBinding {
            slot_index: 6,
            label: String::from("输出驱动"),
            value_norm: 0.60,
            target_module: Some(String::from("压控放大")),
            target_param: Some(String::from("饱和增益")),
            min_norm: 0.25,
            max_norm: 0.90,
            curve: MacroCurveMode::Logarithmic,
        },
        MacroSlotBinding {
            slot_index: 7,
            label: String::from("混音平衡"),
            value_norm: 0.50,
            target_module: None,
            target_param: None,
            min_norm: 0.00,
            max_norm: 1.00,
            curve: MacroCurveMode::Linear,
        },
    ]
}

fn default_modulation_routes() -> Vec<CvModulationRoute> {
    vec![
        CvModulationRoute {
            route_id: String::from("route_01"),
            source_module: String::from("双核振荡"),
            source_port: String::from("锯齿输出"),
            target_module: String::from("梯形滤波"),
            target_port: String::from("音频输入"),
            domain: CvSignalDomain::Audio,
            depth: 1.00,
            has_feedback_delay: false,
            muted: false,
        },
        CvModulationRoute {
            route_id: String::from("route_02"),
            source_module: String::from("指数包络"),
            source_port: String::from("正向输出"),
            target_module: String::from("梯形滤波"),
            target_port: String::from("截止调制"),
            domain: CvSignalDomain::CvUnipolar,
            depth: 0.68,
            has_feedback_delay: false,
            muted: false,
        },
        CvModulationRoute {
            route_id: String::from("route_feedback_03"),
            source_module: String::from("梯形滤波"),
            source_port: String::from("低通输出"),
            target_module: String::from("双核振荡"),
            target_port: String::from("线性调频"),
            domain: CvSignalDomain::Audio,
            depth: 0.34,
            has_feedback_delay: true,
            muted: false,
        },
        CvModulationRoute {
            route_id: String::from("route_04"),
            source_module: String::from("正交低频"),
            source_port: String::from("正弦相位"),
            target_module: String::from("双核振荡"),
            target_port: String::from("脉宽调制"),
            domain: CvSignalDomain::CvBipolar,
            depth: -0.42,
            has_feedback_delay: false,
            muted: false,
        },
        CvModulationRoute {
            route_id: String::from("route_05"),
            source_module: String::from("主时钟"),
            source_port: String::from("八分脉冲"),
            target_module: String::from("采样保持"),
            target_port: String::from("触发输入"),
            domain: CvSignalDomain::Clock,
            depth: 1.00,
            has_feedback_delay: false,
            muted: false,
        },
        CvModulationRoute {
            route_id: String::from("route_feedback_06"),
            source_module: String::from("压控放大"),
            source_port: String::from("主输出"),
            target_module: String::from("正交低频"),
            target_port: String::from("速率调制"),
            domain: CvSignalDomain::CvUnipolar,
            depth: 0.22,
            has_feedback_delay: true,
            muted: true,
        },
    ]
}

fn default_diff_entries() -> Vec<PresetDiffEntry> {
    vec![
        PresetDiffEntry {
            scope: PresetDiffScope::Module,
            kind: PresetDiffKind::Added,
            summary: String::from("采样保持与白噪源（槽位 6）"),
        },
        PresetDiffEntry {
            scope: PresetDiffScope::Module,
            kind: PresetDiffKind::Modified,
            summary: String::from("梯形滤波器 共振基线调高"),
        },
        PresetDiffEntry {
            scope: PresetDiffScope::Cable,
            kind: PresetDiffKind::Added,
            summary: String::from("梯形滤波 → 双核振荡（单采样反馈）"),
        },
        PresetDiffEntry {
            scope: PresetDiffScope::Cable,
            kind: PresetDiffKind::Removed,
            summary: String::from("旧噪声源 → 混音工具 输入三"),
        },
        PresetDiffEntry {
            scope: PresetDiffScope::MacroBinding,
            kind: PresetDiffKind::Modified,
            summary: String::from("宏一范围调整为 15%–92%（指数）"),
        },
        PresetDiffEntry {
            scope: PresetDiffScope::MacroBinding,
            kind: PresetDiffKind::Added,
            summary: String::from("宏六绑定至 采样保持 · 平滑量"),
        },
    ]
}
