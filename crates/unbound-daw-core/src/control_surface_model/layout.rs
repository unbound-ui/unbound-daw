use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::ControlSurfaceError;

pub const DEFAULT_MCU_STRIP_COUNT: usize = 8;
pub const DEFAULT_MCU_LCD_COLUMNS: usize = 56;
pub const DEFAULT_MCU_LCD_ROWS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaderResolution {
    Bit7,
    Bit14,
}

impl FaderResolution {
    #[must_use]
    pub const fn max_value(self) -> u16 {
        match self {
            Self::Bit7 => 127,
            Self::Bit14 => 16_383,
        }
    }

    #[must_use]
    pub fn normalize(self, raw: u16) -> f64 {
        let max = self.max_value();
        let clamped = raw.min(max);
        f64::from(clamped) / f64::from(max)
    }

    #[must_use]
    pub fn quantize(self, normalized: f64) -> u16 {
        if !normalized.is_finite() {
            return 0;
        }
        let clamped = normalized.clamp(0.0, 1.0);
        let scaled = (clamped * f64::from(self.max_value())).round();
        if scaled <= 0.0 {
            0
        } else if scaled >= f64::from(self.max_value()) {
            self.max_value()
        } else {
            scaled as u16
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VPotMode {
    SingleDot,
    BoostCut,
    Wrap,
    Spread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportButton {
    Play,
    Stop,
    Record,
    Rewind,
    FastForward,
    Loop,
    Cycle,
    Click,
    PunchIn,
    PunchOut,
    MarkerPrev,
    MarkerNext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceStrip {
    pub strip_index: usize,
    pub label: String,
    pub has_motorized_fader: bool,
    pub fader_resolution: FaderResolution,
    pub has_vpot: bool,
    pub default_vpot_mode: VPotMode,
    pub has_mute: bool,
    pub has_solo: bool,
    pub has_rec_arm: bool,
    pub has_select: bool,
    pub has_lcd_segment: bool,
}

impl SurfaceStrip {
    #[must_use]
    pub fn mcu_channel(strip_index: usize) -> Self {
        Self {
            strip_index,
            label: format!("CH {}", strip_index.saturating_add(1)),
            has_motorized_fader: true,
            fader_resolution: FaderResolution::Bit14,
            has_vpot: true,
            default_vpot_mode: VPotMode::BoostCut,
            has_mute: true,
            has_solo: true,
            has_rec_arm: true,
            has_select: true,
            has_lcd_segment: true,
        }
    }

    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        if self.label.trim().is_empty() {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: format!("strip {} label must not be empty", self.strip_index),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceLayout {
    pub id: String,
    pub name: String,
    pub strips: Vec<SurfaceStrip>,
    pub has_master_fader: bool,
    pub master_fader_resolution: FaderResolution,
    pub lcd_columns: usize,
    pub lcd_rows: usize,
    pub transport_buttons: BTreeSet<TransportButton>,
}

impl SurfaceLayout {
    #[must_use]
    pub fn mcu_8_channel() -> Self {
        let strips = (0..DEFAULT_MCU_STRIP_COUNT)
            .map(SurfaceStrip::mcu_channel)
            .collect();
        let transport_buttons = BTreeSet::from([
            TransportButton::Play,
            TransportButton::Stop,
            TransportButton::Record,
            TransportButton::Rewind,
            TransportButton::FastForward,
            TransportButton::Loop,
            TransportButton::Cycle,
            TransportButton::Click,
            TransportButton::MarkerPrev,
            TransportButton::MarkerNext,
        ]);
        Self {
            id: "mcu-8ch-standard".to_owned(),
            name: "MCU 8-Channel Control Surface".to_owned(),
            strips,
            has_master_fader: true,
            master_fader_resolution: FaderResolution::Bit14,
            lcd_columns: DEFAULT_MCU_LCD_COLUMNS,
            lcd_rows: DEFAULT_MCU_LCD_ROWS,
            transport_buttons,
        }
    }

    #[must_use]
    pub fn generic_midi_8ch() -> Self {
        let strips = (0..DEFAULT_MCU_STRIP_COUNT)
            .map(|idx| SurfaceStrip {
                strip_index: idx,
                label: format!("CC {}", idx.saturating_add(1)),
                has_motorized_fader: false,
                fader_resolution: FaderResolution::Bit7,
                has_vpot: true,
                default_vpot_mode: VPotMode::SingleDot,
                has_mute: true,
                has_solo: true,
                has_rec_arm: false,
                has_select: true,
                has_lcd_segment: false,
            })
            .collect();
        let transport_buttons = BTreeSet::from([
            TransportButton::Play,
            TransportButton::Stop,
            TransportButton::Record,
            TransportButton::Loop,
        ]);
        Self {
            id: "generic-midi-8ch".to_owned(),
            name: "Generic MIDI 8-Channel Controller".to_owned(),
            strips,
            has_master_fader: true,
            master_fader_resolution: FaderResolution::Bit7,
            lcd_columns: 0,
            lcd_rows: 0,
            transport_buttons,
        }
    }

    #[must_use]
    pub fn osc_touch_8ch() -> Self {
        let strips = (0..DEFAULT_MCU_STRIP_COUNT)
            .map(|idx| SurfaceStrip {
                strip_index: idx,
                label: format!("OSC {}", idx.saturating_add(1)),
                has_motorized_fader: true,
                fader_resolution: FaderResolution::Bit14,
                has_vpot: true,
                default_vpot_mode: VPotMode::Wrap,
                has_mute: true,
                has_solo: true,
                has_rec_arm: true,
                has_select: true,
                has_lcd_segment: true,
            })
            .collect();
        let transport_buttons = BTreeSet::from([
            TransportButton::Play,
            TransportButton::Stop,
            TransportButton::Record,
            TransportButton::Rewind,
            TransportButton::FastForward,
            TransportButton::Loop,
            TransportButton::Click,
        ]);
        Self {
            id: "osc-touch-8ch".to_owned(),
            name: "OSC Touch 8-Channel Console".to_owned(),
            strips,
            has_master_fader: true,
            master_fader_resolution: FaderResolution::Bit14,
            lcd_columns: DEFAULT_MCU_LCD_COLUMNS,
            lcd_rows: DEFAULT_MCU_LCD_ROWS,
            transport_buttons,
        }
    }

    #[must_use]
    pub fn strip_count(&self) -> usize {
        self.strips.len()
    }

    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        if self.id.trim().is_empty() {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: "layout id must not be empty".to_owned(),
            });
        }
        if self.name.trim().is_empty() {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: "layout name must not be empty".to_owned(),
            });
        }
        if self.strips.is_empty() {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: "layout must define at least one channel strip".to_owned(),
            });
        }
        if (self.lcd_columns == 0) != (self.lcd_rows == 0) {
            return Err(ControlSurfaceError::InvalidLayout {
                reason: "lcd_columns and lcd_rows must both be zero or both non-zero".to_owned(),
            });
        }

        let mut seen_indices = BTreeSet::new();
        for strip in &self.strips {
            strip.validate()?;
            if !seen_indices.insert(strip.strip_index) {
                return Err(ControlSurfaceError::InvalidLayout {
                    reason: format!("duplicate strip_index {}", strip.strip_index),
                });
            }
        }
        Ok(())
    }
}
