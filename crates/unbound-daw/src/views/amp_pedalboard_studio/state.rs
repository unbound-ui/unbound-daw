use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::palette::StudioThemePalette;
use crate::views::studio_theme::preset::StudioThemeId;

pub const MAX_PEDAL_SLOTS: usize = 8;
pub const FREQ_RESPONSE_POINTS: usize = 64;
pub const AMP_STUDIO_MAX_FRAME_PRIMITIVES: usize = 2400;
pub const MIC_DISTANCE_MIN_CM: f32 = 2.0;
pub const MIC_DISTANCE_MAX_CM: f32 = 40.0;
pub const MIC_ANGLE_MIN_DEG: f32 = 0.0;
pub const MIC_ANGLE_MAX_DEG: f32 = 45.0;
pub const MIC_DELAY_MIN_MS: f32 = 0.0;
pub const MIC_DELAY_MAX_MS: f32 = 5.0;

pub const fn amp_studio_key(name: &str) -> u64 {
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

pub const fn indexed_amp_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_AMP_STUDIO_ROOT: u64 = amp_studio_key("daw_amp_studio_root");
pub const KEY_AMP_TOP_BAR: u64 = amp_studio_key("daw_amp_top_bar");
pub const KEY_AMP_UPPER_ROW: u64 = amp_studio_key("daw_amp_upper_row");
pub const KEY_AMP_HEAD_PANEL: u64 = amp_studio_key("daw_amp_head_panel");
pub const KEY_AMP_HEAD_CANVAS: u64 = amp_studio_key("daw_amp_head_canvas");
pub const KEY_AMP_PEDALBOARD_PANEL: u64 = amp_studio_key("daw_amp_pedalboard_panel");
pub const KEY_AMP_PEDALBOARD_CANVAS: u64 = amp_studio_key("daw_amp_pedalboard_canvas");
pub const KEY_AMP_DUAL_MIC_PANEL: u64 = amp_studio_key("daw_amp_dual_mic_panel");
pub const KEY_AMP_DUAL_MIC_CANVAS: u64 = amp_studio_key("daw_amp_dual_mic_canvas");
pub const KEY_AMP_TOPO_BTN_BASE: u64 = amp_studio_key("daw_amp_topo_btn");
pub const KEY_AMP_OS_BTN: u64 = amp_studio_key("daw_amp_os_btn");
pub const KEY_AMP_BYPASS_BTN: u64 = amp_studio_key("daw_amp_bypass_btn");
pub const KEY_AMP_BRIGHT_BTN: u64 = amp_studio_key("daw_amp_bright_btn");
pub const KEY_AMP_GATE_BTN: u64 = amp_studio_key("daw_amp_gate_btn");
pub const KEY_AMP_CAB_BTN_BASE: u64 = amp_studio_key("daw_amp_cab_btn");
pub const KEY_AMP_MIC_SELECT_BTN_BASE: u64 = amp_studio_key("daw_amp_mic_select_btn");
pub const KEY_AMP_MIC_MODEL_BTN: u64 = amp_studio_key("daw_amp_mic_model_btn");
pub const KEY_AMP_PHASE_BTN: u64 = amp_studio_key("daw_amp_phase_btn");
pub const KEY_AMP_IMPORT_IMPULSE_BTN: u64 = amp_studio_key("daw_amp_import_impulse_btn");
pub const KEY_AMP_PEDAL_MOVE_LEFT_BTN: u64 = amp_studio_key("daw_amp_pedal_move_left");
pub const KEY_AMP_PEDAL_MOVE_RIGHT_BTN: u64 = amp_studio_key("daw_amp_pedal_move_right");
pub const KEY_AMP_PEDAL_BYPASS_BTN: u64 = amp_studio_key("daw_amp_pedal_bypass");
pub const KEY_AMP_PEDAL_ZONE_BTN: u64 = amp_studio_key("daw_amp_pedal_zone");
pub const KEY_AMP_PEDAL_PARAM_MINUS_BASE: u64 = amp_studio_key("daw_amp_pedal_param_minus");
pub const KEY_AMP_PEDAL_PARAM_PLUS_BASE: u64 = amp_studio_key("daw_amp_pedal_param_plus");

pub const COPY_STUDIO_TITLE: &str = "箱头与单块踏板链工作台";
pub const COPY_STUDIO_SUBTITLE: &str = "白盒电子管箱头 · 八槽踏板链 · 双话筒箱体摆位";
pub const COPY_SECTION_AMP_HEAD: &str = "电子管箱头控制";
pub const COPY_SECTION_PEDALBOARD: &str = "八槽单块踏板链";
pub const COPY_SECTION_DUAL_MIC: &str = "双话筒箱体摆位与频响";
pub const COPY_ACC_STUDIO_ROOT: &str = "箱头与单块踏板链主工作台";
pub const COPY_ACC_AMP_CANVAS: &str = "电子管箱头旋钮、灯丝辉光与电源下垂画布";
pub const COPY_ACC_PEDAL_CANVAS: &str = "八槽单块效果器踏板链与前级后级分界画布";
pub const COPY_ACC_MIC_CANVAS: &str = "双话筒二维摆位与六十四点箱体频响曲线画布";
pub const COPY_LABEL_PRE_AMP: &str = "前级回路";
pub const COPY_LABEL_POST_AMP: &str = "后级回路";
pub const COPY_LABEL_DRAG_TARGET: &str = "拖拽插入位置";
pub const COPY_LABEL_TUBE_GLOW: &str = "真空管灯丝辉光";
pub const COPY_LABEL_SAG_METER: &str = "电源下垂动态";
pub const COPY_LABEL_MIC_PRIMARY: &str = "主话筒";
pub const COPY_LABEL_MIC_SECONDARY: &str = "副话筒";
pub const COPY_LABEL_CENTER_DOME: &str = "球顶中心";
pub const COPY_LABEL_CONE_EDGE: &str = "纸盆边缘";
pub const COPY_LABEL_FREQ_TITLE: &str = "箱体等效频响曲线";
pub const COPY_BTN_AMP_ACTIVE: &str = "箱头已启用";
pub const COPY_BTN_AMP_BYPASS: &str = "箱头已旁通";
pub const COPY_BTN_BRIGHT_ON: &str = "亮音电容开启";
pub const COPY_BTN_BRIGHT_OFF: &str = "亮音电容关闭";
pub const COPY_BTN_GATE_ON: &str = "噪声门开启";
pub const COPY_BTN_GATE_OFF: &str = "噪声门关闭";
pub const COPY_BTN_PHASE_NORMAL: &str = "副麦同相";
pub const COPY_BTN_PHASE_INVERT: &str = "副麦反相";
pub const COPY_BTN_IMPORT_IMPULSE: &str = "导入自定义脉冲响应";
pub const COPY_BTN_MOVE_LEFT: &str = "左移单块";
pub const COPY_BTN_MOVE_RIGHT: &str = "右移单块";
pub const COPY_BTN_TOGGLE_PEDAL_BYPASS: &str = "切换脚钉旁通";
pub const COPY_BTN_TOGGLE_PEDAL_ZONE: &str = "切换前后级回路";
pub const COPY_STATUS_READY: &str = "工作台已就绪，支持拖拽重排单块与双麦摆位";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE,
    COPY_STUDIO_SUBTITLE,
    COPY_SECTION_AMP_HEAD,
    COPY_SECTION_PEDALBOARD,
    COPY_SECTION_DUAL_MIC,
    COPY_ACC_STUDIO_ROOT,
    COPY_ACC_AMP_CANVAS,
    COPY_ACC_PEDAL_CANVAS,
    COPY_ACC_MIC_CANVAS,
    COPY_LABEL_PRE_AMP,
    COPY_LABEL_POST_AMP,
    COPY_LABEL_DRAG_TARGET,
    COPY_LABEL_TUBE_GLOW,
    COPY_LABEL_SAG_METER,
    COPY_LABEL_MIC_PRIMARY,
    COPY_LABEL_MIC_SECONDARY,
    COPY_LABEL_CENTER_DOME,
    COPY_LABEL_CONE_EDGE,
    COPY_LABEL_FREQ_TITLE,
    COPY_BTN_AMP_ACTIVE,
    COPY_BTN_AMP_BYPASS,
    COPY_BTN_BRIGHT_ON,
    COPY_BTN_BRIGHT_OFF,
    COPY_BTN_GATE_ON,
    COPY_BTN_GATE_OFF,
    COPY_BTN_PHASE_NORMAL,
    COPY_BTN_PHASE_INVERT,
    COPY_BTN_IMPORT_IMPULSE,
    COPY_BTN_MOVE_LEFT,
    COPY_BTN_MOVE_RIGHT,
    COPY_BTN_TOGGLE_PEDAL_BYPASS,
    COPY_BTN_TOGGLE_PEDAL_ZONE,
    COPY_STATUS_READY,
    "美式清音",
    "英式过载",
    "现代高增益",
    "经典贝斯直录",
    "标准单倍",
    "四倍过采样抗混叠",
    "八倍过采样抗混叠",
    "增益",
    "低频",
    "中频",
    "高频",
    "临场感",
    "电源下垂",
    "主音量",
    "经典过载",
    "复古法兹",
    "模拟合唱",
    "复古移相",
    "过零镶边",
    "弹簧混响",
    "光电颤音",
    "自动哇音",
    "开放式单十二寸箱体",
    "封闭式双十二寸箱体",
    "经典四十二寸斜箱",
    "八十寸贝斯箱体",
    "经典近场动圈话筒",
    "大振膜电容话筒",
    "温暖铝带话筒",
    "低频专用动圈话筒",
];

pub fn palette_for_theme(theme: ThemeKind) -> StudioThemePalette {
    let id = match theme {
        ThemeKind::Light | ThemeKind::HighContrast => StudioThemeId::DaylightHighContrast,
        ThemeKind::Dark => StudioThemeId::MidnightStudio,
    };
    StudioThemePalette::for_theme(id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmpTopologyKind {
    AmericanClean,
    BritishCrunch,
    ModernLead,
    ClassicBassDi,
}

impl AmpTopologyKind {
    pub const ALL: [Self; 4] = [
        Self::AmericanClean,
        Self::BritishCrunch,
        Self::ModernLead,
        Self::ClassicBassDi,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::AmericanClean => "美式清音",
            Self::BritishCrunch => "英式过载",
            Self::ModernLead => "现代高增益",
            Self::ClassicBassDi => "经典贝斯直录",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::AmericanClean => "双级三极管清音与宽动态推挽",
            Self::BritishCrunch => "三级级联中高频紧致过载",
            Self::ModernLead => "四级高增益与独立低频共振",
            Self::ClassicBassDi => "并联低频直通与温暖电子管过载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OversamplingMode {
    Standard,
    FourX,
    EightX,
}

impl OversamplingMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "标准单倍",
            Self::FourX => "四倍过采样抗混叠",
            Self::EightX => "八倍过采样抗混叠",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Standard => Self::FourX,
            Self::FourX => Self::EightX,
            Self::EightX => Self::Standard,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmpKnobKind {
    Gain,
    Bass,
    Middle,
    Treble,
    Presence,
    Sag,
    Master,
}

impl AmpKnobKind {
    pub const ALL: [Self; 7] = [
        Self::Gain,
        Self::Bass,
        Self::Middle,
        Self::Treble,
        Self::Presence,
        Self::Sag,
        Self::Master,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Gain => "增益",
            Self::Bass => "低频",
            Self::Middle => "中频",
            Self::Treble => "高频",
            Self::Presence => "临场感",
            Self::Sag => "电源下垂",
            Self::Master => "主音量",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalKind {
    Overdrive,
    Fuzz,
    Chorus,
    Phaser,
    Flanger,
    SpringReverb,
    Tremolo,
    AutoWah,
}

impl PedalKind {
    pub const ALL: [Self; MAX_PEDAL_SLOTS] = [
        Self::Overdrive,
        Self::Fuzz,
        Self::Chorus,
        Self::Phaser,
        Self::Flanger,
        Self::SpringReverb,
        Self::Tremolo,
        Self::AutoWah,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Overdrive => "经典过载",
            Self::Fuzz => "复古法兹",
            Self::Chorus => "模拟合唱",
            Self::Phaser => "复古移相",
            Self::Flanger => "过零镶边",
            Self::SpringReverb => "弹簧混响",
            Self::Tremolo => "光电颤音",
            Self::AutoWah => "自动哇音",
        }
    }

    pub const fn swatch_index(self) -> usize {
        match self {
            Self::Overdrive => 2,
            Self::Fuzz => 0,
            Self::Chorus => 4,
            Self::Phaser => 1,
            Self::Flanger => 5,
            Self::SpringReverb => 7,
            Self::Tremolo => 3,
            Self::AutoWah => 6,
        }
    }

    pub const fn param_labels(self) -> [&'static str; 4] {
        match self {
            Self::Overdrive => ["驱动", "音色", "输出", "中频拱起"],
            Self::Fuzz => ["失真度", "欠压门控", "音色", "输出"],
            Self::Chorus => ["速率", "深度", "色调", "干湿比"],
            Self::Phaser => ["级数", "速率", "深度", "反馈"],
            Self::Flanger => ["速率", "深度", "延迟基准", "反馈"],
            Self::SpringReverb => ["衰减", "弹性色调", "滴水感", "干湿比"],
            Self::Tremolo => ["速率", "深度", "波形", "立体声相位"],
            Self::AutoWah => ["灵敏度", "共振峰", "扫频范围", "干湿比"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalZone {
    PreAmp,
    PostAmpLoop,
}

impl PedalZone {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PreAmp => COPY_LABEL_PRE_AMP,
            Self::PostAmpLoop => COPY_LABEL_POST_AMP,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::PreAmp => Self::PostAmpLoop,
            Self::PostAmpLoop => Self::PreAmp,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSlotState {
    pub slot_id: u32,
    pub kind: PedalKind,
    pub zone: PedalZone,
    pub bypassed: bool,
    pub params: [f32; 4],
}

impl PedalSlotState {
    pub fn new(slot_id: u32, kind: PedalKind, zone: PedalZone, params: [f32; 4]) -> Self {
        Self {
            slot_id,
            kind,
            zone,
            bypassed: false,
            params: [
                params[0].clamp(0.0, 1.0),
                params[1].clamp(0.0, 1.0),
                params[2].clamp(0.0, 1.0),
                params[3].clamp(0.0, 1.0),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalDragState {
    pub source_index: usize,
    pub target_insert_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CabinetModelKind {
    OpenBack1x12,
    ClosedBack2x12,
    Vintage4x12,
    Bass8x10,
}

impl CabinetModelKind {
    pub const ALL: [Self; 4] = [
        Self::OpenBack1x12,
        Self::ClosedBack2x12,
        Self::Vintage4x12,
        Self::Bass8x10,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenBack1x12 => "开放式单十二寸箱体",
            Self::ClosedBack2x12 => "封闭式双十二寸箱体",
            Self::Vintage4x12 => "经典四十二寸斜箱",
            Self::Bass8x10 => "八十寸贝斯箱体",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::OpenBack1x12 => "单十二寸开放",
            Self::ClosedBack2x12 => "双十二寸封闭",
            Self::Vintage4x12 => "四十二寸斜箱",
            Self::Bass8x10 => "八十寸贝斯箱",
        }
    }

    pub const fn resonance_hz(self) -> f32 {
        match self {
            Self::OpenBack1x12 => 110.0,
            Self::ClosedBack2x12 => 95.0,
            Self::Vintage4x12 => 85.0,
            Self::Bass8x10 => 55.0,
        }
    }

    pub const fn rolloff_hz(self) -> f32 {
        match self {
            Self::OpenBack1x12 => 7200.0,
            Self::ClosedBack2x12 => 6800.0,
            Self::Vintage4x12 => 6500.0,
            Self::Bass8x10 => 4500.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicModelKind {
    Dynamic57,
    Condenser414,
    Ribbon121,
    BassDynamic52,
}

impl MicModelKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dynamic57 => "经典近场动圈话筒",
            Self::Condenser414 => "大振膜电容话筒",
            Self::Ribbon121 => "温暖铝带话筒",
            Self::BassDynamic52 => "低频专用动圈话筒",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Dynamic57 => Self::Condenser414,
            Self::Condenser414 => Self::Ribbon121,
            Self::Ribbon121 => Self::BassDynamic52,
            Self::BassDynamic52 => Self::Dynamic57,
        }
    }

    pub const fn presence_boost_db(self) -> f32 {
        match self {
            Self::Dynamic57 => 4.2,
            Self::Condenser414 => 2.4,
            Self::Ribbon121 => -2.5,
            Self::BassDynamic52 => 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicChannel {
    Primary,
    Secondary,
}

impl MicChannel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Primary => COPY_LABEL_MIC_PRIMARY,
            Self::Secondary => COPY_LABEL_MIC_SECONDARY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicPlacementState {
    pub model: MicModelKind,
    pub axis_offset: f32,
    pub distance_cm: f32,
    pub angle_deg: f32,
}

impl MicPlacementState {
    pub fn clamped(self) -> Self {
        Self {
            model: self.model,
            axis_offset: sanitize_range(self.axis_offset, 0.0, 1.0, 0.25),
            distance_cm: sanitize_range(
                self.distance_cm,
                MIC_DISTANCE_MIN_CM,
                MIC_DISTANCE_MAX_CM,
                8.0,
            ),
            angle_deg: sanitize_range(self.angle_deg, MIC_ANGLE_MIN_DEG, MIC_ANGLE_MAX_DEG, 0.0),
        }
    }
}

fn sanitize_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmpStudioViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub amp_head_canvas_size: Vec2,
    pub dual_mic_canvas_size: Vec2,
    pub pedalboard_canvas_size: Vec2,
}

impl AmpStudioViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = width.max(800.0);
        let h = height.max(600.0);
        let compact = w < 1160.0 || h < 760.0;
        let inner_w = (w - 28.0).max(760.0);
        let upper_h = if compact { 250.0 } else { 290.0 };
        let amp_w = (inner_w * 0.50).max(370.0);
        let mic_w = (inner_w - amp_w - 12.0).max(360.0);
        let pedal_h = if compact { 186.0 } else { 216.0 };

        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            amp_head_canvas_size: Vec2::new(amp_w - 16.0, upper_h),
            dual_mic_canvas_size: Vec2::new(mic_w - 16.0, upper_h),
            pedalboard_canvas_size: Vec2::new(inner_w - 16.0, pedal_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AmpStudioAction {
    SelectTopology(AmpTopologyKind),
    CycleOversampling,
    ToggleAmpBypass,
    ToggleBrightSwitch,
    ToggleNoiseGate,
    SetAmpKnob {
        kind: AmpKnobKind,
        value: f32,
    },
    SelectPedal(usize),
    TogglePedalBypass(usize),
    TogglePedalZone(usize),
    ReorderPedal {
        from: usize,
        to: usize,
    },
    BeginPedalDrag(usize),
    UpdatePedalDragTarget(usize),
    CommitPedalDrag,
    CancelPedalDrag,
    AdjustSelectedPedalParam {
        param_index: usize,
        delta: f32,
    },
    AddPedal {
        kind: PedalKind,
        zone: PedalZone,
    },
    RemovePedal(usize),
    SelectCabinet(CabinetModelKind),
    SelectMicChannel(MicChannel),
    CycleActiveMicModel,
    SetMicPlacement {
        channel: MicChannel,
        axis_offset: f32,
        distance_cm: f32,
    },
    AdjustActiveMicAngle(f32),
    ToggleSecondaryPhaseInvert,
    AdjustSecondaryDelayMs(f32),
    AdjustMicBlend(f32),
    ImportCustomImpulse(String),
    ClearCustomImpulse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmpPedalboardStudioState {
    pub theme: ThemeKind,
    pub amp_topology: AmpTopologyKind,
    pub oversampling: OversamplingMode,
    pub amp_bypassed: bool,
    pub bright_switch: bool,
    pub noise_gate_enabled: bool,
    pub amp_knobs: BTreeMap<AmpKnobKind, f32>,
    pub tube_filament_glow: f32,
    pub sag_meter_level: f32,
    pub pedals: Vec<PedalSlotState>,
    pub selected_pedal_index: Option<usize>,
    pub drag_state: Option<PedalDragState>,
    pub cabinet_model: CabinetModelKind,
    pub mic_primary: MicPlacementState,
    pub mic_secondary: MicPlacementState,
    pub active_mic: MicChannel,
    pub secondary_invert_phase: bool,
    pub secondary_delay_ms: f32,
    pub mic_blend: f32,
    pub custom_impulse_name: Option<String>,
    pub status_notice: String,
    pub next_slot_id: u32,
}

impl Default for AmpPedalboardStudioState {
    fn default() -> Self {
        Self::new_full_load_sample(ThemeKind::Dark)
    }
}

impl AmpPedalboardStudioState {
    pub fn new_full_load_sample(theme: ThemeKind) -> Self {
        let mut amp_knobs = BTreeMap::new();
        amp_knobs.insert(AmpKnobKind::Gain, 0.68);
        amp_knobs.insert(AmpKnobKind::Bass, 0.56);
        amp_knobs.insert(AmpKnobKind::Middle, 0.62);
        amp_knobs.insert(AmpKnobKind::Treble, 0.64);
        amp_knobs.insert(AmpKnobKind::Presence, 0.58);
        amp_knobs.insert(AmpKnobKind::Sag, 0.42);
        amp_knobs.insert(AmpKnobKind::Master, 0.72);

        let pedals = vec![
            PedalSlotState::new(
                1,
                PedalKind::AutoWah,
                PedalZone::PreAmp,
                [0.58, 0.65, 0.52, 0.70],
            ),
            PedalSlotState::new(
                2,
                PedalKind::Overdrive,
                PedalZone::PreAmp,
                [0.64, 0.55, 0.72, 0.60],
            ),
            PedalSlotState::new(
                3,
                PedalKind::Fuzz,
                PedalZone::PreAmp,
                [0.76, 0.34, 0.48, 0.68],
            ),
            PedalSlotState::new(
                4,
                PedalKind::Phaser,
                PedalZone::PreAmp,
                [0.50, 0.44, 0.58, 0.40],
            ),
            PedalSlotState::new(
                5,
                PedalKind::Chorus,
                PedalZone::PostAmpLoop,
                [0.38, 0.52, 0.60, 0.45],
            ),
            PedalSlotState::new(
                6,
                PedalKind::Flanger,
                PedalZone::PostAmpLoop,
                [0.32, 0.48, 0.35, 0.42],
            ),
            PedalSlotState::new(
                7,
                PedalKind::Tremolo,
                PedalZone::PostAmpLoop,
                [0.46, 0.50, 0.40, 0.55],
            ),
            PedalSlotState::new(
                8,
                PedalKind::SpringReverb,
                PedalZone::PostAmpLoop,
                [0.54, 0.62, 0.48, 0.38],
            ),
        ];

        let mut state = Self {
            theme,
            amp_topology: AmpTopologyKind::BritishCrunch,
            oversampling: OversamplingMode::EightX,
            amp_bypassed: false,
            bright_switch: true,
            noise_gate_enabled: true,
            amp_knobs,
            tube_filament_glow: 0.82,
            sag_meter_level: 0.46,
            pedals,
            selected_pedal_index: Some(1),
            drag_state: None,
            cabinet_model: CabinetModelKind::Vintage4x12,
            mic_primary: MicPlacementState {
                model: MicModelKind::Dynamic57,
                axis_offset: 0.24,
                distance_cm: 6.5,
                angle_deg: 12.0,
            },
            mic_secondary: MicPlacementState {
                model: MicModelKind::Ribbon121,
                axis_offset: 0.68,
                distance_cm: 18.0,
                angle_deg: 24.0,
            },
            active_mic: MicChannel::Primary,
            secondary_invert_phase: false,
            secondary_delay_ms: 0.65,
            mic_blend: 0.38,
            custom_impulse_name: None,
            status_notice: COPY_STATUS_READY.to_string(),
            next_slot_id: 9,
        };
        state.recompute_tube_indicators();
        state
    }

    pub fn knob_value(&self, kind: AmpKnobKind) -> f32 {
        self.amp_knobs.get(&kind).copied().unwrap_or(0.5)
    }

    pub fn active_mic_state(&self) -> MicPlacementState {
        match self.active_mic {
            MicChannel::Primary => self.mic_primary,
            MicChannel::Secondary => self.mic_secondary,
        }
    }

    pub fn selected_pedal(&self) -> Option<&PedalSlotState> {
        self.selected_pedal_index
            .and_then(|idx| self.pedals.get(idx))
    }

    pub fn pre_amp_count(&self) -> usize {
        self.pedals
            .iter()
            .filter(|slot| slot.zone == PedalZone::PreAmp)
            .count()
    }

    pub fn recompute_tube_indicators(&mut self) {
        if self.amp_bypassed {
            self.tube_filament_glow = 0.14;
            self.sag_meter_level = 0.0;
            return;
        }
        let gain = self.knob_value(AmpKnobKind::Gain);
        let master = self.knob_value(AmpKnobKind::Master);
        let sag = self.knob_value(AmpKnobKind::Sag);
        let topology_bias = match self.amp_topology {
            AmpTopologyKind::AmericanClean => 0.10,
            AmpTopologyKind::BritishCrunch => 0.18,
            AmpTopologyKind::ModernLead => 0.24,
            AmpTopologyKind::ClassicBassDi => 0.14,
        };
        self.tube_filament_glow =
            (0.38 + gain * 0.34 + master * 0.16 + topology_bias).clamp(0.2, 1.0);
        self.sag_meter_level = (sag * (0.35 + gain * 0.45 + master * 0.20)).clamp(0.0, 1.0);
    }

    pub fn apply_action(&mut self, action: AmpStudioAction) -> bool {
        match action {
            AmpStudioAction::SelectTopology(topo) => {
                self.amp_topology = topo;
                self.recompute_tube_indicators();
                self.status_notice = format!("已切换箱头模型：{}", topo.label());
                true
            }
            AmpStudioAction::CycleOversampling => {
                self.oversampling = self.oversampling.next();
                self.status_notice = format!("过采样模式：{}", self.oversampling.label());
                true
            }
            AmpStudioAction::ToggleAmpBypass => {
                self.amp_bypassed = !self.amp_bypassed;
                self.recompute_tube_indicators();
                self.status_notice = if self.amp_bypassed {
                    "电子管箱头已旁通".to_string()
                } else {
                    "电子管箱头已启用".to_string()
                };
                true
            }
            AmpStudioAction::ToggleBrightSwitch => {
                self.bright_switch = !self.bright_switch;
                self.status_notice = if self.bright_switch {
                    COPY_BTN_BRIGHT_ON.to_string()
                } else {
                    COPY_BTN_BRIGHT_OFF.to_string()
                };
                true
            }
            AmpStudioAction::ToggleNoiseGate => {
                self.noise_gate_enabled = !self.noise_gate_enabled;
                self.status_notice = if self.noise_gate_enabled {
                    COPY_BTN_GATE_ON.to_string()
                } else {
                    COPY_BTN_GATE_OFF.to_string()
                };
                true
            }
            AmpStudioAction::SetAmpKnob { kind, value } => {
                if !value.is_finite() {
                    return false;
                }
                self.amp_knobs.insert(kind, value.clamp(0.0, 1.0));
                self.recompute_tube_indicators();
                true
            }
            AmpStudioAction::SelectPedal(index) => {
                if index < self.pedals.len() {
                    self.selected_pedal_index = Some(index);
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::TogglePedalBypass(index) => {
                if let Some(slot) = self.pedals.get_mut(index) {
                    slot.bypassed = !slot.bypassed;
                    let label = slot.kind.label();
                    self.status_notice = if slot.bypassed {
                        format!("单块「{label}」已旁通")
                    } else {
                        format!("单块「{label}」已激活")
                    };
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::TogglePedalZone(index) => {
                if let Some(slot) = self.pedals.get_mut(index) {
                    slot.zone = slot.zone.toggled();
                    let label = slot.kind.label();
                    let zone_label = slot.zone.label();
                    self.status_notice = format!("单块「{label}」已移至{zone_label}");
                    self.sort_pedals_by_zone_stable(index);
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::ReorderPedal { from, to } => self.reorder_pedal(from, to),
            AmpStudioAction::BeginPedalDrag(source) => {
                if source < self.pedals.len() {
                    self.drag_state = Some(PedalDragState {
                        source_index: source,
                        target_insert_index: source,
                    });
                    self.selected_pedal_index = Some(source);
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::UpdatePedalDragTarget(target) => {
                if let Some(drag) = &mut self.drag_state {
                    drag.target_insert_index = target.min(self.pedals.len());
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::CommitPedalDrag => {
                let Some(drag) = self.drag_state.take() else {
                    return false;
                };
                if self.pedals.is_empty() || drag.source_index >= self.pedals.len() {
                    return false;
                }
                let target = if drag.target_insert_index > drag.source_index {
                    drag.target_insert_index.saturating_sub(1)
                } else {
                    drag.target_insert_index
                }
                .min(self.pedals.len().saturating_sub(1));
                self.reorder_pedal(drag.source_index, target)
            }
            AmpStudioAction::CancelPedalDrag => self.drag_state.take().is_some(),
            AmpStudioAction::AdjustSelectedPedalParam { param_index, delta } => {
                if !delta.is_finite() || param_index >= 4 {
                    return false;
                }
                let Some(idx) = self.selected_pedal_index else {
                    return false;
                };
                if let Some(slot) = self.pedals.get_mut(idx) {
                    slot.params[param_index] = (slot.params[param_index] + delta).clamp(0.0, 1.0);
                    true
                } else {
                    false
                }
            }
            AmpStudioAction::AddPedal { kind, zone } => {
                if self.pedals.len() >= MAX_PEDAL_SLOTS {
                    self.status_notice = "踏板链已达八槽上限".to_string();
                    return false;
                }
                let id = self.next_slot_id;
                self.next_slot_id = self.next_slot_id.saturating_add(1);
                let slot = PedalSlotState::new(id, kind, zone, [0.5, 0.5, 0.5, 0.5]);
                let insert_pos = match zone {
                    PedalZone::PreAmp => self.pre_amp_count(),
                    PedalZone::PostAmpLoop => self.pedals.len(),
                };
                self.pedals.insert(insert_pos, slot);
                self.selected_pedal_index = Some(insert_pos);
                self.status_notice = format!("已添加单块「{}」", kind.label());
                true
            }
            AmpStudioAction::RemovePedal(index) => {
                if index >= self.pedals.len() {
                    return false;
                }
                let removed = self.pedals.remove(index);
                self.drag_state = None;
                if self.pedals.is_empty() {
                    self.selected_pedal_index = None;
                } else {
                    self.selected_pedal_index = Some(index.min(self.pedals.len() - 1));
                }
                self.status_notice = format!("已移除单块「{}」", removed.kind.label());
                true
            }
            AmpStudioAction::SelectCabinet(cab) => {
                self.cabinet_model = cab;
                self.status_notice = format!("已切换箱体：{}", cab.label());
                true
            }
            AmpStudioAction::SelectMicChannel(channel) => {
                self.active_mic = channel;
                self.status_notice = format!("当前调节：{}", channel.label());
                true
            }
            AmpStudioAction::CycleActiveMicModel => {
                let mic = match self.active_mic {
                    MicChannel::Primary => &mut self.mic_primary,
                    MicChannel::Secondary => &mut self.mic_secondary,
                };
                mic.model = mic.model.next();
                self.status_notice =
                    format!("{}切换为{}", self.active_mic.label(), mic.model.label());
                true
            }
            AmpStudioAction::SetMicPlacement {
                channel,
                axis_offset,
                distance_cm,
            } => {
                if !axis_offset.is_finite() || !distance_cm.is_finite() {
                    return false;
                }
                let mic = match channel {
                    MicChannel::Primary => &mut self.mic_primary,
                    MicChannel::Secondary => &mut self.mic_secondary,
                };
                mic.axis_offset = axis_offset.clamp(0.0, 1.0);
                mic.distance_cm = distance_cm.clamp(MIC_DISTANCE_MIN_CM, MIC_DISTANCE_MAX_CM);
                true
            }
            AmpStudioAction::AdjustActiveMicAngle(delta_deg) => {
                if !delta_deg.is_finite() {
                    return false;
                }
                let mic = match self.active_mic {
                    MicChannel::Primary => &mut self.mic_primary,
                    MicChannel::Secondary => &mut self.mic_secondary,
                };
                mic.angle_deg =
                    (mic.angle_deg + delta_deg).clamp(MIC_ANGLE_MIN_DEG, MIC_ANGLE_MAX_DEG);
                true
            }
            AmpStudioAction::ToggleSecondaryPhaseInvert => {
                self.secondary_invert_phase = !self.secondary_invert_phase;
                self.status_notice = if self.secondary_invert_phase {
                    "副话筒已切换为反相".to_string()
                } else {
                    "副话筒已恢复同相".to_string()
                };
                true
            }
            AmpStudioAction::AdjustSecondaryDelayMs(delta_ms) => {
                if !delta_ms.is_finite() {
                    return false;
                }
                self.secondary_delay_ms =
                    (self.secondary_delay_ms + delta_ms).clamp(MIC_DELAY_MIN_MS, MIC_DELAY_MAX_MS);
                true
            }
            AmpStudioAction::AdjustMicBlend(delta) => {
                if !delta.is_finite() {
                    return false;
                }
                self.mic_blend = (self.mic_blend + delta).clamp(0.0, 1.0);
                true
            }
            AmpStudioAction::ImportCustomImpulse(name) => {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return false;
                }
                self.custom_impulse_name = Some(trimmed.to_string());
                self.status_notice = format!("已载入自定义脉冲响应：{trimmed}");
                true
            }
            AmpStudioAction::ClearCustomImpulse => {
                self.custom_impulse_name = None;
                self.status_notice = "已恢复程序化双麦箱体合成".to_string();
                true
            }
        }
    }

    fn sort_pedals_by_zone_stable(&mut self, focus_index: usize) {
        let focus_id = self.pedals.get(focus_index).map(|slot| slot.slot_id);
        let mut pre = Vec::with_capacity(self.pedals.len());
        let mut post = Vec::with_capacity(self.pedals.len());
        for slot in self.pedals.drain(..) {
            match slot.zone {
                PedalZone::PreAmp => pre.push(slot),
                PedalZone::PostAmpLoop => post.push(slot),
            }
        }
        pre.extend(post);
        self.pedals = pre;
        if let Some(id) = focus_id {
            self.selected_pedal_index = self.pedals.iter().position(|slot| slot.slot_id == id);
        }
    }

    fn reorder_pedal(&mut self, from: usize, to: usize) -> bool {
        if from >= self.pedals.len() || to >= self.pedals.len() || from == to {
            return false;
        }
        let target_zone = self.pedals[to].zone;
        let mut item = self.pedals.remove(from);
        item.zone = target_zone;
        let name = item.kind.label();
        self.pedals.insert(to, item);
        self.selected_pedal_index = Some(to);
        self.status_notice = format!("已将单块「{name}」移至第 {} 槽", to + 1);
        true
    }

    pub fn compute_cabinet_response_db(&self) -> [f32; FREQ_RESPONSE_POINTS] {
        let mut curve = [0.0_f32; FREQ_RESPONSE_POINTS];
        let min_log = 40.0_f32.ln();
        let max_log = 16_000.0_f32.ln();
        let res_hz = self.cabinet_model.resonance_hz();
        let rolloff_hz = self.cabinet_model.rolloff_hz();
        let blend = self.mic_blend.clamp(0.0, 1.0);
        let phase_sign = if self.secondary_invert_phase {
            -1.0_f32
        } else {
            1.0_f32
        };

        for (idx, slot) in curve.iter_mut().enumerate() {
            let t = idx as f32 / (FREQ_RESPONSE_POINTS - 1) as f32;
            let freq = (min_log + (max_log - min_log) * t).exp();

            let hp_ratio = (freq / res_hz).max(0.05);
            let low_shelf = if freq < res_hz {
                -18.0 * (1.0 - hp_ratio).powi(2)
            } else {
                3.2 * (-(freq / res_hz - 1.0).powi(2) / 0.35).exp()
            };

            let lp_ratio = (freq / rolloff_hz).max(0.05);
            let high_rolloff = if freq > rolloff_hz {
                -22.0 * lp_ratio.ln().max(0.0)
            } else {
                0.0
            };

            let mic_a = eval_single_mic_db(freq, self.mic_primary);
            let mic_b = eval_single_mic_db(freq, self.mic_secondary);

            let comb_phase = 2.0 * std::f32::consts::PI * freq * (self.secondary_delay_ms * 0.001);
            let comb_db = if blend > 0.01 {
                let interference = (1.0 - blend) + blend * phase_sign * comb_phase.cos();
                let mag = (interference * interference + (blend * comb_phase.sin()).powi(2))
                    .sqrt()
                    .clamp(0.22, 1.6);
                6.0 * mag.log10()
            } else {
                0.0
            };

            let custom_lift = if self.custom_impulse_name.is_some() {
                1.4 * ((t * 6.0).sin())
            } else {
                0.0
            };

            let combined = low_shelf
                + high_rolloff
                + mic_a * (1.0 - blend)
                + mic_b * blend
                + comb_db
                + custom_lift;
            *slot = combined.clamp(-24.0, 12.0);
        }
        curve
    }
}

fn eval_single_mic_db(freq_hz: f32, mic: MicPlacementState) -> f32 {
    let clamped = mic.clamped();
    let dist_norm =
        (clamped.distance_cm - MIC_DISTANCE_MIN_CM) / (MIC_DISTANCE_MAX_CM - MIC_DISTANCE_MIN_CM);
    let proximity = (1.0 - dist_norm) * 5.0 * (120.0 / (freq_hz + 120.0));
    let axis_peak_hz = 4800.0 - clamped.axis_offset * 2400.0;
    let axis_bump = (1.0 - clamped.axis_offset * 0.65)
        * 3.5
        * (-((freq_hz / axis_peak_hz).ln() / 0.42).powi(2)).exp();
    let angle_norm = clamped.angle_deg / MIC_ANGLE_MAX_DEG;
    let off_axis_drop = if freq_hz > 2000.0 {
        -(angle_norm * 5.5 + clamped.axis_offset * 4.0 + dist_norm * 3.0)
            * ((freq_hz / 2000.0).ln() / 2.2).clamp(0.0, 1.2)
    } else {
        0.0
    };
    let mic_presence =
        mic.model.presence_boost_db() * (-((freq_hz / 3200.0).ln() / 0.55).powi(2)).exp();
    proximity + axis_bump + off_axis_drop + mic_presence
}

pub fn canvas_point_to_mic_placement(plot_rect: Rect, point: Vec2) -> (f32, f32) {
    let w = plot_rect.size.x.max(1.0);
    let h = plot_rect.size.y.max(1.0);
    let axis_offset = ((point.x - plot_rect.origin.x) / w).clamp(0.0, 1.0);
    let dist_norm = ((point.y - plot_rect.origin.y) / h).clamp(0.0, 1.0);
    let distance_cm = MIC_DISTANCE_MIN_CM + dist_norm * (MIC_DISTANCE_MAX_CM - MIC_DISTANCE_MIN_CM);
    (axis_offset, distance_cm)
}

pub fn mic_placement_to_canvas_point(plot_rect: Rect, axis_offset: f32, distance_cm: f32) -> Vec2 {
    let x_norm = axis_offset.clamp(0.0, 1.0);
    let y_norm = ((distance_cm.clamp(MIC_DISTANCE_MIN_CM, MIC_DISTANCE_MAX_CM)
        - MIC_DISTANCE_MIN_CM)
        / (MIC_DISTANCE_MAX_CM - MIC_DISTANCE_MIN_CM))
        .clamp(0.0, 1.0);
    Vec2::new(
        plot_rect.origin.x + x_norm * plot_rect.size.x,
        plot_rect.origin.y + y_norm * plot_rect.size.y,
    )
}
