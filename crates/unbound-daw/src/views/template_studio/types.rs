use unbound_daw_core::template_studio::{CommercialTemplateId, TemplateCategory};
use unbound_ui::math::Vec2;

pub const fn template_studio_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_template_key(base: u64, idx: usize) -> u64 {
    base ^ ((idx as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_STUDIO_ROOT: u64 = template_studio_key("daw_m9_tpl_root");
pub const KEY_STUDIO_HEADER: u64 = template_studio_key("daw_m9_tpl_header");
pub const KEY_STUDIO_TAB_ROW: u64 = template_studio_key("daw_m9_tpl_tab_row");
pub const KEY_STUDIO_SCROLL: u64 = template_studio_key("daw_m9_tpl_scroll");
pub const KEY_STUDIO_STATUS_TEXT: u64 = template_studio_key("daw_m9_tpl_status_text");
pub const KEY_STUDIO_WARNING_BANNER: u64 = template_studio_key("daw_m9_tpl_warning_banner");

pub const KEY_TAB_LIBRARY_BTN: u64 = template_studio_key("daw_m9_tpl_tab_library");
pub const KEY_TAB_COMMERCIAL_BTN: u64 = template_studio_key("daw_m9_tpl_tab_commercial");
pub const KEY_TAB_WIZARD_BTN: u64 = template_studio_key("daw_m9_tpl_tab_wizard");
pub const KEY_TAB_SAVE_AS_BTN: u64 = template_studio_key("daw_m9_tpl_tab_save_as");

pub const KEY_FILTER_ALL_BTN: u64 = template_studio_key("daw_m9_tpl_filter_all");
pub const KEY_FILTER_CAT_BASE: u64 = template_studio_key("daw_m9_tpl_filter_cat_base");
pub const KEY_FILTER_FAV_BTN: u64 = template_studio_key("daw_m9_tpl_filter_fav");
pub const KEY_IMPORT_BTN: u64 = template_studio_key("daw_m9_tpl_import_btn");
pub const KEY_EXPORT_BTN: u64 = template_studio_key("daw_m9_tpl_export_btn");

pub const KEY_CARD_BASE: u64 = template_studio_key("daw_m9_tpl_card_base");
pub const KEY_CARD_SELECT_BASE: u64 = template_studio_key("daw_m9_tpl_card_select_base");
pub const KEY_CARD_CREATE_BASE: u64 = template_studio_key("daw_m9_tpl_card_create_base");
pub const KEY_CARD_FAV_BASE: u64 = template_studio_key("daw_m9_tpl_card_fav_base");
pub const KEY_CARD_PIN_BASE: u64 = template_studio_key("daw_m9_tpl_card_pin_base");
pub const KEY_CARD_DEFAULT_BASE: u64 = template_studio_key("daw_m9_tpl_card_default_base");

pub const KEY_WIZARD_PANEL: u64 = template_studio_key("daw_m9_tpl_wizard_panel");
pub const KEY_WIZARD_GENRE_BASE: u64 = template_studio_key("daw_m9_tpl_wizard_genre_base");
pub const KEY_WIZARD_BPM_DOWN_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_bpm_down");
pub const KEY_WIZARD_BPM_UP_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_bpm_up");
pub const KEY_WIZARD_TIME_SIG_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_time_sig");
pub const KEY_WIZARD_KEY_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_key");
pub const KEY_WIZARD_SCALE_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_scale");
pub const KEY_WIZARD_LOUDNESS_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_loudness");
pub const KEY_WIZARD_GROUP_TOGGLE: u64 = template_studio_key("daw_m9_tpl_wizard_group_toggle");
pub const KEY_WIZARD_REVERB_TOGGLE: u64 = template_studio_key("daw_m9_tpl_wizard_reverb_toggle");
pub const KEY_WIZARD_DELAY_TOGGLE: u64 = template_studio_key("daw_m9_tpl_wizard_delay_toggle");
pub const KEY_WIZARD_MASTER_TOGGLE: u64 = template_studio_key("daw_m9_tpl_wizard_master_toggle");
pub const KEY_WIZARD_TOPOLOGY_CANVAS: u64 = template_studio_key("daw_m9_tpl_wizard_topology");
pub const KEY_WIZARD_GENERATE_BTN: u64 = template_studio_key("daw_m9_tpl_wizard_generate_btn");

pub const KEY_SAVE_PANEL: u64 = template_studio_key("daw_m9_tpl_save_panel");
pub const KEY_SAVE_CLEAR_MIDI_BTN: u64 = template_studio_key("daw_m9_tpl_save_clear_midi");
pub const KEY_SAVE_CLEAR_AUDIO_BTN: u64 = template_studio_key("daw_m9_tpl_save_clear_audio");
pub const KEY_SAVE_RESET_LOOP_BTN: u64 = template_studio_key("daw_m9_tpl_save_reset_loop");
pub const KEY_SAVE_PRESERVE_BUS_BTN: u64 = template_studio_key("daw_m9_tpl_save_preserve_bus");
pub const KEY_SAVE_PRESERVE_SEND_BTN: u64 = template_studio_key("daw_m9_tpl_save_preserve_send");
pub const KEY_SAVE_PRESERVE_FX_BTN: u64 = template_studio_key("daw_m9_tpl_save_preserve_fx");
pub const KEY_SAVE_PRESERVE_COLOR_BTN: u64 = template_studio_key("daw_m9_tpl_save_preserve_color");
pub const KEY_SAVE_SUBMIT_BTN: u64 = template_studio_key("daw_m9_tpl_save_submit_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateStudioTab {
    #[default]
    Library,
    CommercialPacks,
    QuickStartWizard,
    SaveAsTemplate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TemplateStudioViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub topology_canvas_size: Vec2,
}

impl TemplateStudioViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.25 {
            scale_factor
        } else {
            1.0
        };
        let width_logical = (width_px / safe_scale).max(480.0);
        let height_logical = (height_px / safe_scale).max(360.0);
        let narrow = width_logical < 780.0;
        let canvas_w = (width_logical - 48.0).clamp(300.0, 960.0);
        let canvas_h = if narrow { 92.0 } else { 116.0 };
        Self {
            width_logical,
            height_logical,
            scale_factor: safe_scale,
            narrow,
            topology_canvas_size: Vec2::new(canvas_w, canvas_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateStudioAction {
    SelectTab(TemplateStudioTab),
    SetCategoryFilter(Option<TemplateCategory>),
    ToggleFavoritesOnly,
    SelectTemplate(String),
    ToggleFavorite(String),
    TogglePinned(String),
    SetDefaultStartup(Option<String>),
    RequestCreateFromTemplate(String),
    RequestImportTemplate,
    RequestExportSelectedTemplate,
    WizardSelectGenre(CommercialTemplateId),
    WizardAdjustBpmMilli(i32),
    WizardCycleTimeSignature,
    WizardCycleMusicalKey,
    WizardCycleMusicalScale,
    WizardCycleLoudnessScenario,
    WizardToggleGroupBuses,
    WizardToggleReverbSend,
    WizardToggleDelaySend,
    WizardToggleMasterChain,
    WizardGenerateProject,
    SaveToggleClearMidiClips,
    SaveToggleClearAudioClips,
    SaveToggleResetPlayheadAndLoop,
    SaveTogglePreserveGroupBuses,
    SaveTogglePreserveSends,
    SaveTogglePreserveFxChains,
    SaveTogglePreserveColorsAndMetadata,
    RequestSaveCurrentAsTemplate,
}
