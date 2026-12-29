use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::TrackId;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::track_header_pro::copy::{
    COPY_COLOR_NAMES, COPY_COLOR_PALETTE_CLOSE, COPY_COLOR_PALETTE_TITLE, COPY_INST_BASS,
    COPY_INST_DRUMS, COPY_INST_EFFECT_BUS, COPY_INST_GUITAR, COPY_INST_PIANO, COPY_INST_STRINGS,
    COPY_INST_SYNTH, COPY_INST_VOCAL_SAMPLE, COPY_INSTRUMENT_PICKER_CLOSE,
    COPY_INSTRUMENT_PICKER_TITLE, format_color_swatch_a11y, format_instrument_a11y,
};
use crate::views::track_header_pro::view::{PopoverNavKey, TrackHeaderProAction};

pub const TRACK_PRO_COLOR_COUNT: usize = 16;
pub const MAX_TRACK_PRO_COLOR_INDEX: u8 = 15;
pub const PALETTE_GRID_COLS: usize = 4;
pub const PALETTE_GRID_ROWS: usize = 4;
pub const TRACK_COLOR_STRIP_WIDTH_PX: f32 = 4.0;
pub const DARK_SURFACE_REFERENCE_RGBA: [u8; 4] = [24, 27, 34, 255];
pub const LIGHT_SURFACE_REFERENCE_RGBA: [u8; 4] = [245, 247, 250, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackColorSwatch {
    pub index: u8,
    pub name: &'static str,
    pub dark_rgba: [u8; 4],
    pub light_rgba: [u8; 4],
    pub dark_soft_rgba: [u8; 4],
    pub light_soft_rgba: [u8; 4],
}

impl TrackColorSwatch {
    pub const fn fill_rgba(self, dark: bool) -> [u8; 4] {
        if dark {
            self.dark_rgba
        } else {
            self.light_rgba
        }
    }

    pub const fn soft_rgba(self, dark: bool) -> [u8; 4] {
        if dark {
            self.dark_soft_rgba
        } else {
            self.light_soft_rgba
        }
    }

    pub const fn fill_draw(self, dark: bool) -> Draw2dColor {
        Draw2dColor::Rgba(self.fill_rgba(dark))
    }

    pub const fn soft_draw(self, dark: bool) -> Draw2dColor {
        Draw2dColor::Rgba(self.soft_rgba(dark))
    }
}

pub const TRACK_PRO_PALETTE: [TrackColorSwatch; TRACK_PRO_COLOR_COUNT] = [
    TrackColorSwatch {
        index: 0,
        name: COPY_COLOR_NAMES[0],
        dark_rgba: [64, 148, 255, 255],
        light_rgba: [18, 92, 196, 255],
        dark_soft_rgba: [35, 62, 102, 255],
        light_soft_rgba: [219, 234, 254, 255],
    },
    TrackColorSwatch {
        index: 1,
        name: COPY_COLOR_NAMES[1],
        dark_rgba: [56, 189, 248, 255],
        light_rgba: [2, 108, 161, 255],
        dark_soft_rgba: [28, 72, 96, 255],
        light_soft_rgba: [224, 242, 254, 255],
    },
    TrackColorSwatch {
        index: 2,
        name: COPY_COLOR_NAMES[2],
        dark_rgba: [45, 212, 191, 255],
        light_rgba: [13, 122, 110, 255],
        dark_soft_rgba: [24, 76, 72, 255],
        light_soft_rgba: [204, 251, 241, 255],
    },
    TrackColorSwatch {
        index: 3,
        name: COPY_COLOR_NAMES[3],
        dark_rgba: [52, 211, 153, 255],
        light_rgba: [15, 124, 84, 255],
        dark_soft_rgba: [26, 74, 58, 255],
        light_soft_rgba: [209, 250, 229, 255],
    },
    TrackColorSwatch {
        index: 4,
        name: COPY_COLOR_NAMES[4],
        dark_rgba: [74, 222, 128, 255],
        light_rgba: [21, 128, 61, 255],
        dark_soft_rgba: [30, 74, 46, 255],
        light_soft_rgba: [220, 252, 231, 255],
    },
    TrackColorSwatch {
        index: 5,
        name: COPY_COLOR_NAMES[5],
        dark_rgba: [163, 230, 53, 255],
        light_rgba: [77, 124, 15, 255],
        dark_soft_rgba: [58, 76, 26, 255],
        light_soft_rgba: [236, 252, 203, 255],
    },
    TrackColorSwatch {
        index: 6,
        name: COPY_COLOR_NAMES[6],
        dark_rgba: [250, 204, 21, 255],
        light_rgba: [146, 98, 6, 255],
        dark_soft_rgba: [84, 68, 20, 255],
        light_soft_rgba: [254, 249, 195, 255],
    },
    TrackColorSwatch {
        index: 7,
        name: COPY_COLOR_NAMES[7],
        dark_rgba: [251, 146, 60, 255],
        light_rgba: [178, 74, 12, 255],
        dark_soft_rgba: [92, 54, 26, 255],
        light_soft_rgba: [255, 237, 213, 255],
    },
    TrackColorSwatch {
        index: 8,
        name: COPY_COLOR_NAMES[8],
        dark_rgba: [248, 113, 113, 255],
        light_rgba: [185, 28, 28, 255],
        dark_soft_rgba: [92, 38, 42, 255],
        light_soft_rgba: [254, 226, 226, 255],
    },
    TrackColorSwatch {
        index: 9,
        name: COPY_COLOR_NAMES[9],
        dark_rgba: [251, 113, 133, 255],
        light_rgba: [190, 18, 60, 255],
        dark_soft_rgba: [92, 36, 52, 255],
        light_soft_rgba: [255, 228, 230, 255],
    },
    TrackColorSwatch {
        index: 10,
        name: COPY_COLOR_NAMES[10],
        dark_rgba: [244, 114, 182, 255],
        light_rgba: [172, 24, 102, 255],
        dark_soft_rgba: [88, 36, 66, 255],
        light_soft_rgba: [252, 231, 243, 255],
    },
    TrackColorSwatch {
        index: 11,
        name: COPY_COLOR_NAMES[11],
        dark_rgba: [216, 132, 252, 255],
        light_rgba: [126, 34, 206, 255],
        dark_soft_rgba: [74, 42, 92, 255],
        light_soft_rgba: [243, 232, 255, 255],
    },
    TrackColorSwatch {
        index: 12,
        name: COPY_COLOR_NAMES[12],
        dark_rgba: [167, 139, 250, 255],
        light_rgba: [91, 33, 182, 255],
        dark_soft_rgba: [58, 44, 96, 255],
        light_soft_rgba: [237, 233, 254, 255],
    },
    TrackColorSwatch {
        index: 13,
        name: COPY_COLOR_NAMES[13],
        dark_rgba: [129, 140, 248, 255],
        light_rgba: [55, 48, 163, 255],
        dark_soft_rgba: [46, 48, 96, 255],
        light_soft_rgba: [224, 231, 255, 255],
    },
    TrackColorSwatch {
        index: 14,
        name: COPY_COLOR_NAMES[14],
        dark_rgba: [196, 168, 142, 255],
        light_rgba: [112, 82, 56, 255],
        dark_soft_rgba: [72, 60, 50, 255],
        light_soft_rgba: [242, 234, 226, 255],
    },
    TrackColorSwatch {
        index: 15,
        name: COPY_COLOR_NAMES[15],
        dark_rgba: [168, 178, 194, 255],
        light_rgba: [78, 88, 104, 255],
        dark_soft_rgba: [56, 62, 74, 255],
        light_soft_rgba: [229, 233, 240, 255],
    },
];

pub const fn normalize_color_index(color_index: u8) -> u8 {
    color_index % (TRACK_PRO_COLOR_COUNT as u8)
}

pub const fn track_pro_swatch(color_index: u8) -> TrackColorSwatch {
    TRACK_PRO_PALETTE[normalize_color_index(color_index) as usize]
}

pub fn relative_luminance(rgba: [u8; 4]) -> f32 {
    let channel = |v: u8| -> f32 {
        let s = f32::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgba[0]) + 0.7152 * channel(rgba[1]) + 0.0722 * channel(rgba[2])
}

pub fn contrast_ratio(fg: [u8; 4], bg: [u8; 4]) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn build_color_strip_commands(
    color_index: u8,
    height_px: f32,
    dark: bool,
    selected: bool,
) -> Vec<Draw2dCommand> {
    let swatch = track_pro_swatch(color_index);
    let strip_h = height_px.max(24.0);
    let mut cmds = Vec::with_capacity(2);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            0.0,
            1.0,
            TRACK_COLOR_STRIP_WIDTH_PX,
            (strip_h - 2.0).max(12.0),
        ),
        radii: [2.0; 4],
        fill: swatch.fill_draw(dark),
        stroke: Draw2dColor::Token(if selected {
            Token::ON_SURFACE
        } else {
            Token::NONE
        }),
        stroke_width: if selected { 0.75 } else { 0.0 },
        opacity: 1.0,
    });
    cmds
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentCategory {
    Synth,
    Drums,
    Bass,
    Piano,
    Guitar,
    Strings,
    VocalSample,
    EffectBus,
}

impl InstrumentCategory {
    pub const ALL: [Self; 8] = [
        Self::Synth,
        Self::Drums,
        Self::Bass,
        Self::Piano,
        Self::Guitar,
        Self::Strings,
        Self::VocalSample,
        Self::EffectBus,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Synth => 0,
            Self::Drums => 1,
            Self::Bass => 2,
            Self::Piano => 3,
            Self::Guitar => 4,
            Self::Strings => 5,
            Self::VocalSample => 6,
            Self::EffectBus => 7,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        Self::ALL[index % Self::ALL.len()]
    }

    pub const fn icon(self) -> FluentIcon {
        match self {
            Self::Synth => FluentIcon::Sparkles,
            Self::Drums => FluentIcon::DotGrid,
            Self::Bass => FluentIcon::Pulse,
            Self::Piano => FluentIcon::Keyboard,
            Self::Guitar => FluentIcon::Music,
            Self::Strings => FluentIcon::Layers,
            Self::VocalSample => FluentIcon::Audio,
            Self::EffectBus => FluentIcon::Sliders,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Synth => COPY_INST_SYNTH,
            Self::Drums => COPY_INST_DRUMS,
            Self::Bass => COPY_INST_BASS,
            Self::Piano => COPY_INST_PIANO,
            Self::Guitar => COPY_INST_GUITAR,
            Self::Strings => COPY_INST_STRINGS,
            Self::VocalSample => COPY_INST_VOCAL_SAMPLE,
            Self::EffectBus => COPY_INST_EFFECT_BUS,
        }
    }

    pub fn infer_from_track_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if name.contains("鼓")
            || name.contains("打击")
            || lower.contains("drum")
            || lower.contains("kick")
            || lower.contains("snare")
            || lower.contains("perc")
            || lower.contains("kit")
        {
            Self::Drums
        } else if name.contains("贝斯")
            || name.contains("低音")
            || lower.contains("bass")
            || lower.contains("sub")
        {
            Self::Bass
        } else if name.contains("钢琴")
            || name.contains("键盘")
            || name.contains("电钢")
            || lower.contains("piano")
            || lower.contains("keys")
            || lower.contains("rhodes")
        {
            Self::Piano
        } else if name.contains("吉他")
            || name.contains("拨弦")
            || lower.contains("guitar")
            || lower.contains("pluck")
        {
            Self::Guitar
        } else if name.contains("弦乐")
            || name.contains("提琴")
            || lower.contains("string")
            || lower.contains("violin")
            || lower.contains("cello")
        {
            Self::Strings
        } else if name.contains("人声")
            || name.contains("采样")
            || name.contains("主唱")
            || lower.contains("vocal")
            || lower.contains("vox")
            || lower.contains("sample")
        {
            Self::VocalSample
        } else if name.contains("总线")
            || name.contains("效果")
            || name.contains("混响")
            || name.contains("延迟")
            || lower.contains("bus")
            || lower.contains("send")
            || lower.contains("fx")
            || lower.contains("reverb")
            || lower.contains("delay")
        {
            Self::EffectBus
        } else {
            Self::Synth
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PalettePopoverState {
    pub track_id: TrackId,
    pub focused_index: usize,
}

impl PalettePopoverState {
    pub const fn new(track_id: TrackId, initial_color_index: u8) -> Self {
        Self {
            track_id,
            focused_index: normalize_color_index(initial_color_index) as usize,
        }
    }

    pub fn navigate(&mut self, key: PopoverNavKey) -> Option<u8> {
        match key {
            PopoverNavKey::ArrowLeft => {
                self.focused_index =
                    (self.focused_index + TRACK_PRO_COLOR_COUNT - 1) % TRACK_PRO_COLOR_COUNT;
                None
            }
            PopoverNavKey::ArrowRight => {
                self.focused_index = (self.focused_index + 1) % TRACK_PRO_COLOR_COUNT;
                None
            }
            PopoverNavKey::ArrowUp => {
                self.focused_index = (self.focused_index + TRACK_PRO_COLOR_COUNT
                    - PALETTE_GRID_COLS)
                    % TRACK_PRO_COLOR_COUNT;
                None
            }
            PopoverNavKey::ArrowDown => {
                self.focused_index =
                    (self.focused_index + PALETTE_GRID_COLS) % TRACK_PRO_COLOR_COUNT;
                None
            }
            PopoverNavKey::Confirm => Some(self.focused_index as u8),
            PopoverNavKey::Escape => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentPopoverState {
    pub track_id: TrackId,
    pub focused_index: usize,
}

impl InstrumentPopoverState {
    pub const fn new(track_id: TrackId, initial: InstrumentCategory) -> Self {
        Self {
            track_id,
            focused_index: initial.index(),
        }
    }

    pub fn navigate(&mut self, key: PopoverNavKey) -> Option<InstrumentCategory> {
        let len = InstrumentCategory::ALL.len();
        match key {
            PopoverNavKey::ArrowLeft => {
                self.focused_index = (self.focused_index + len - 1) % len;
                None
            }
            PopoverNavKey::ArrowRight => {
                self.focused_index = (self.focused_index + 1) % len;
                None
            }
            PopoverNavKey::ArrowUp => {
                self.focused_index = (self.focused_index + len - 4) % len;
                None
            }
            PopoverNavKey::ArrowDown => {
                self.focused_index = (self.focused_index + 4) % len;
                None
            }
            PopoverNavKey::Confirm => Some(InstrumentCategory::from_index(self.focused_index)),
            PopoverNavKey::Escape => None,
        }
    }
}

pub fn build_color_palette_popover(
    track_id: TrackId,
    track_name: &str,
    active_color_index: u8,
    focused_index: usize,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let seed = track_id.get().wrapping_mul(0x9E37_79B9);
    let popover_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);
    view.container(
        ui_key!("daw_thp_palette_popover") ^ seed,
        popover_desc,
        |pop| {
            pop.row(ui_key!("daw_thp_palette_hdr") ^ seed, |hdr| {
                hdr.text(
                    ui_key!("daw_thp_palette_title") ^ seed,
                    COPY_COLOR_PALETTE_TITLE,
                    TextStyle::sized(11.5),
                );
                let close_btn = ButtonDesc::new(Rect::ZERO, COPY_COLOR_PALETTE_CLOSE)
                    .with_shell_icon(FluentIcon::Close)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_COLOR_PALETTE_CLOSE);
                hdr.button_action(
                    ui_key!("daw_thp_palette_close") ^ seed,
                    close_btn,
                    TrackHeaderProAction::ClosePopovers,
                );
            });

            for row_idx in 0..PALETTE_GRID_ROWS {
                let row_key = ui_key!("daw_thp_palette_row") ^ seed ^ (row_idx as u64 + 1);
                pop.row(row_key, |row| {
                    for col_idx in 0..PALETTE_GRID_COLS {
                        let color_idx = row_idx * PALETTE_GRID_COLS + col_idx;
                        let swatch = TRACK_PRO_PALETTE[color_idx];
                        let is_selected = normalize_color_index(active_color_index) == swatch.index;
                        let is_focused = focused_index == color_idx;
                        let cell_key =
                            ui_key!("daw_thp_palette_cell") ^ seed ^ (color_idx as u64 + 1);
                        let preview_cmds = vec![Draw2dCommand::RoundedRect {
                            rect: Rect::new(0.0, 0.0, 14.0, 14.0),
                            radii: [3.0; 4],
                            fill: swatch.fill_draw(dark),
                            stroke: Draw2dColor::Token(if is_selected || is_focused {
                                Token::ON_SURFACE
                            } else {
                                Token::OUTLINE
                            }),
                            stroke_width: if is_selected || is_focused { 1.5 } else { 0.75 },
                            opacity: 1.0,
                        }];
                        row.canvas_draw_list(
                            ui_key!("daw_thp_palette_dot") ^ seed ^ (color_idx as u64 + 1),
                            Some(Vec2::new(14.0, 14.0)),
                            preview_cmds,
                        );
                        let btn = ButtonDesc::toggle_button(swatch.name, is_selected || is_focused)
                            .compact()
                            .with_accessible_name(format_color_swatch_a11y(
                                track_name,
                                swatch.name,
                            ));
                        row.button_action(
                            cell_key,
                            btn,
                            TrackHeaderProAction::SelectTrackColor {
                                track_id,
                                color_index: swatch.index,
                            },
                        );
                    }
                });
            }
            pop.declare_semantic(
                ui_key!("daw_thp_palette_popover") ^ seed,
                Role::Group,
                COPY_COLOR_PALETTE_TITLE,
            );
        },
    );
}

pub fn build_instrument_picker_popover(
    track_id: TrackId,
    track_name: &str,
    active_category: InstrumentCategory,
    focused_index: usize,
    view: &mut ViewBuilder<'_>,
) {
    let seed = track_id.get().wrapping_mul(0xBF58_476D);
    let popover_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);
    view.container(
        ui_key!("daw_thp_inst_popover") ^ seed,
        popover_desc,
        |pop| {
            pop.row(ui_key!("daw_thp_inst_hdr") ^ seed, |hdr| {
                hdr.text(
                    ui_key!("daw_thp_inst_title") ^ seed,
                    COPY_INSTRUMENT_PICKER_TITLE,
                    TextStyle::sized(11.5),
                );
                let close_btn = ButtonDesc::new(Rect::ZERO, COPY_INSTRUMENT_PICKER_CLOSE)
                    .with_shell_icon(FluentIcon::Close)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_INSTRUMENT_PICKER_CLOSE);
                hdr.button_action(
                    ui_key!("daw_thp_inst_close") ^ seed,
                    close_btn,
                    TrackHeaderProAction::ClosePopovers,
                );
            });

            for (row_idx, chunk) in InstrumentCategory::ALL.chunks(4).enumerate() {
                let row_key = ui_key!("daw_thp_inst_row") ^ seed ^ (row_idx as u64 + 1);
                pop.row(row_key, |row| {
                    for &category in chunk {
                        let is_selected = category == active_category;
                        let is_focused = category.index() == focused_index;
                        let btn =
                            ButtonDesc::toggle_button(category.label(), is_selected || is_focused)
                                .with_shell_icon(category.icon())
                                .compact()
                                .with_accessible_name(format_instrument_a11y(
                                    track_name,
                                    category.label(),
                                ));
                        row.button_action(
                            ui_key!("daw_thp_inst_cell") ^ seed ^ (category.index() as u64 + 1),
                            btn,
                            TrackHeaderProAction::SelectInstrument { track_id, category },
                        );
                    }
                });
            }
            pop.declare_semantic(
                ui_key!("daw_thp_inst_popover") ^ seed,
                Role::Group,
                COPY_INSTRUMENT_PICKER_TITLE,
            );
        },
    );
}
