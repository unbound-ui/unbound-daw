pub mod bypass_switch;
pub mod copy;
pub mod fader;
pub mod inline_edit;
pub mod knob;
pub mod led_meter;
pub mod value_bubble;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::audio_widgets::bypass_switch::{
    BypassSwitchSpec, BypassSwitchState, build_bypass_switch_widget,
};
use crate::views::audio_widgets::copy::{
    COPY_ACC_SHOWCASE_ROOT, COPY_BYPASS_COMPACT_LABEL, COPY_BYPASS_MAIN_LABEL,
    COPY_FADER_MASTER_LABEL, COPY_KNOB_CUTOFF_LABEL, COPY_KNOB_EQ_GAIN_LABEL, COPY_KNOB_MIX_LABEL,
    COPY_KNOB_PAN_LABEL, COPY_METER_MONO_LABEL, COPY_METER_STEREO_LABEL, COPY_SECTION_BYPASS,
    COPY_SECTION_FADER, COPY_SECTION_KNOBS, COPY_SECTION_METERS, COPY_THEME_DARK, COPY_THEME_LIGHT,
    COPY_WIDGET_LIBRARY_SUBTITLE, COPY_WIDGET_LIBRARY_TITLE,
};
use crate::views::audio_widgets::fader::{
    FADER_FINE_PRECISION_SCALE, FADER_UNITY_DB, FaderCurve, FaderDiffOverlay, FaderError,
    FaderSpec, FaderState, STANDARD_FADER_TICKS, build_fader_widget,
};
use crate::views::audio_widgets::inline_edit::{InlineEditError, ParamUnit};
use crate::views::audio_widgets::knob::{
    KNOB_FINE_PRECISION_SCALE, KnobError, KnobKeyCommand, KnobMode, KnobSpec, KnobState,
    build_knob_widget,
};
use crate::views::audio_widgets::led_meter::{
    LED_METER_CLIP_THRESHOLD_DBFS, LED_METER_DEFAULT_FLOOR_DBFS, LED_METER_RED_THRESHOLD_DBFS,
    LED_METER_YELLOW_THRESHOLD_DBFS, LedMeterError, LedMeterSpec, LedMeterState, MeterChannelMode,
    MeterOrientation, build_led_meter_widget,
};
use crate::views::tracks::is_dark_theme;

const fn widget_key(name: &str) -> u64 {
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

pub const KEY_AUDIO_WIDGETS_ROOT: u64 = widget_key("daw_audio_widgets_root");
pub const KEY_KNOB_CUTOFF: u64 = widget_key("daw_audio_knob_cutoff");
pub const KEY_KNOB_MIX: u64 = widget_key("daw_audio_knob_mix");
pub const KEY_KNOB_PAN: u64 = widget_key("daw_audio_knob_pan");
pub const KEY_KNOB_EQ_GAIN: u64 = widget_key("daw_audio_knob_eq_gain");
pub const KEY_FADER_CHANNEL: u64 = widget_key("daw_audio_fader_channel");
pub const KEY_METER_STEREO: u64 = widget_key("daw_audio_meter_stereo");
pub const KEY_METER_MONO: u64 = widget_key("daw_audio_meter_mono");
pub const KEY_BYPASS_MAIN: u64 = widget_key("daw_audio_bypass_main");
pub const KEY_BYPASS_COMPACT: u64 = widget_key("daw_audio_bypass_compact");

#[derive(Debug, Clone, PartialEq)]
pub enum AudioWidgetError {
    Knob(KnobError),
    Fader(FaderError),
    LedMeter(LedMeterError),
    InlineEdit(InlineEditError),
    UnknownWidget(u64),
}

impl From<KnobError> for AudioWidgetError {
    fn from(err: KnobError) -> Self {
        Self::Knob(err)
    }
}

impl From<FaderError> for AudioWidgetError {
    fn from(err: FaderError) -> Self {
        Self::Fader(err)
    }
}

impl From<LedMeterError> for AudioWidgetError {
    fn from(err: LedMeterError) -> Self {
        Self::LedMeter(err)
    }
}

impl From<InlineEditError> for AudioWidgetError {
    fn from(err: InlineEditError) -> Self {
        Self::InlineEdit(err)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioWidgetAction {
    KnobWheel {
        widget_id: u64,
        steps: f32,
        shift_held: bool,
    },
    KnobDragDelta {
        widget_id: u64,
        delta_y: f32,
        shift_held: bool,
    },
    KnobKey {
        widget_id: u64,
        command: KnobKeyCommand,
        shift_held: bool,
    },
    ResetKnob {
        widget_id: u64,
    },
    OpenKnobInlineEdit {
        widget_id: u64,
    },
    CommitKnobInlineEdit {
        widget_id: u64,
        raw_text: String,
    },
    CancelKnobInlineEdit {
        widget_id: u64,
    },
    FaderWheel {
        widget_id: u64,
        steps: f32,
        shift_held: bool,
    },
    SetFaderDb {
        widget_id: u64,
        gain_db: f64,
    },
    ResetFader {
        widget_id: u64,
    },
    OpenFaderInlineEdit {
        widget_id: u64,
    },
    CommitFaderInlineEdit {
        widget_id: u64,
        raw_text: String,
    },
    CancelFaderInlineEdit {
        widget_id: u64,
    },
    FaderDoubleClickTrack {
        widget_id: u64,
        point: Vec2,
        canvas_size: Vec2,
    },
    ResetMeterClip {
        widget_id: u64,
    },
    MeterClickAt {
        widget_id: u64,
        point: Vec2,
        canvas_size: Vec2,
    },
    ToggleBypass {
        widget_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioWidgetViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub stereo_meter_size: Vec2,
    pub mono_meter_size: Vec2,
}

impl AudioWidgetViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(480.0);
        let compact = w < 1120.0 || h < 740.0;
        let stereo_meter_size = if compact {
            Vec2::new(62.0, 156.0)
        } else {
            Vec2::new(72.0, 196.0)
        };
        let mono_meter_size = if compact {
            Vec2::new(180.0, 38.0)
        } else {
            Vec2::new(220.0, 44.0)
        };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            stereo_meter_size,
            mono_meter_size,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioWidgetShowcaseState {
    pub theme: ThemeKind,
    pub cutoff_knob: KnobState,
    pub mix_knob: KnobState,
    pub pan_knob: KnobState,
    pub eq_gain_knob: KnobState,
    pub channel_fader: FaderState,
    pub stereo_meter: LedMeterState,
    pub mono_meter: LedMeterState,
    pub main_bypass: BypassSwitchState,
    pub compact_bypass: BypassSwitchState,
    pub revision: u64,
}

impl AudioWidgetShowcaseState {
    pub fn new(theme: ThemeKind) -> Result<Self, AudioWidgetError> {
        let cutoff_spec = KnobSpec::new(
            KEY_KNOB_CUTOFF,
            COPY_KNOB_CUTOFF_LABEL,
            ParamUnit::Hertz,
            KnobMode::Unipolar,
            20.0,
            20_000.0,
            1_200.0,
            0.05,
            KNOB_FINE_PRECISION_SCALE,
            56.0,
        )?;
        let mix_spec = KnobSpec::new(
            KEY_KNOB_MIX,
            COPY_KNOB_MIX_LABEL,
            ParamUnit::Percent,
            KnobMode::Unipolar,
            0.0,
            100.0,
            50.0,
            0.05,
            KNOB_FINE_PRECISION_SCALE,
            56.0,
        )?;
        let pan_spec = KnobSpec::new(
            KEY_KNOB_PAN,
            COPY_KNOB_PAN_LABEL,
            ParamUnit::Pan,
            KnobMode::Bipolar { center_value: 0.0 },
            -1.0,
            1.0,
            0.0,
            0.05,
            KNOB_FINE_PRECISION_SCALE,
            56.0,
        )?;
        let eq_gain_spec = KnobSpec::new(
            KEY_KNOB_EQ_GAIN,
            COPY_KNOB_EQ_GAIN_LABEL,
            ParamUnit::Decibel,
            KnobMode::Bipolar { center_value: 0.0 },
            -18.0,
            18.0,
            0.0,
            0.05,
            KNOB_FINE_PRECISION_SCALE,
            56.0,
        )?;
        let fader_spec = FaderSpec::new(
            KEY_FADER_CHANNEL,
            COPY_FADER_MASTER_LABEL,
            FADER_UNITY_DB,
            FaderCurve::console_standard(),
            STANDARD_FADER_TICKS.to_vec(),
            FADER_FINE_PRECISION_SCALE,
            196.0,
            88.0,
        )?;
        let stereo_meter_spec = LedMeterSpec::new(
            KEY_METER_STEREO,
            COPY_METER_STEREO_LABEL,
            MeterOrientation::Vertical,
            MeterChannelMode::Stereo,
            24,
            LED_METER_DEFAULT_FLOOR_DBFS,
            LED_METER_YELLOW_THRESHOLD_DBFS,
            LED_METER_RED_THRESHOLD_DBFS,
            LED_METER_CLIP_THRESHOLD_DBFS,
            1.2,
            24.0,
            0.35,
        )?;
        let mono_meter_spec = LedMeterSpec::new(
            KEY_METER_MONO,
            COPY_METER_MONO_LABEL,
            MeterOrientation::Horizontal,
            MeterChannelMode::Mono,
            20,
            LED_METER_DEFAULT_FLOOR_DBFS,
            LED_METER_YELLOW_THRESHOLD_DBFS,
            LED_METER_RED_THRESHOLD_DBFS,
            LED_METER_CLIP_THRESHOLD_DBFS,
            1.0,
            24.0,
            0.35,
        )?;

        let mut channel_fader = FaderState::new(fader_spec, -3.0)?;
        channel_fader.set_diff_overlay(Some(FaderDiffOverlay {
            before_db: -6.0,
            after_db: -3.0,
        }));

        Ok(Self {
            theme,
            cutoff_knob: KnobState::new(cutoff_spec, 1_200.0)?,
            mix_knob: KnobState::new(mix_spec, 45.0)?,
            pan_knob: KnobState::new(pan_spec, -0.35)?,
            eq_gain_knob: KnobState::new(eq_gain_spec, 3.0)?,
            channel_fader,
            stereo_meter: LedMeterState::new(stereo_meter_spec),
            mono_meter: LedMeterState::new(mono_meter_spec),
            main_bypass: BypassSwitchState::new(
                BypassSwitchSpec::new(KEY_BYPASS_MAIN, COPY_BYPASS_MAIN_LABEL, true, false),
                true,
            ),
            compact_bypass: BypassSwitchState::new(
                BypassSwitchSpec::new(KEY_BYPASS_COMPACT, COPY_BYPASS_COMPACT_LABEL, false, true),
                false,
            ),
            revision: 0,
        })
    }

    fn knob_mut(&mut self, widget_id: u64) -> Option<&mut KnobState> {
        if widget_id == self.cutoff_knob.spec.id {
            Some(&mut self.cutoff_knob)
        } else if widget_id == self.mix_knob.spec.id {
            Some(&mut self.mix_knob)
        } else if widget_id == self.pan_knob.spec.id {
            Some(&mut self.pan_knob)
        } else if widget_id == self.eq_gain_knob.spec.id {
            Some(&mut self.eq_gain_knob)
        } else {
            None
        }
    }

    pub fn apply_action(&mut self, action: AudioWidgetAction) -> Result<bool, AudioWidgetError> {
        let changed = match action {
            AudioWidgetAction::KnobWheel {
                widget_id,
                steps,
                shift_held,
            } => self
                .knob_mut(widget_id)
                .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                .apply_wheel(steps, shift_held),
            AudioWidgetAction::KnobDragDelta {
                widget_id,
                delta_y,
                shift_held,
            } => self
                .knob_mut(widget_id)
                .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                .drag_by_delta(delta_y, shift_held),
            AudioWidgetAction::KnobKey {
                widget_id,
                command,
                shift_held,
            } => self
                .knob_mut(widget_id)
                .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                .apply_key(command, shift_held),
            AudioWidgetAction::ResetKnob { widget_id } => self
                .knob_mut(widget_id)
                .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                .double_click_reset(),
            AudioWidgetAction::OpenKnobInlineEdit { widget_id } => {
                self.knob_mut(widget_id)
                    .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                    .open_inline_edit();
                true
            }
            AudioWidgetAction::CommitKnobInlineEdit {
                widget_id,
                raw_text,
            } => {
                let knob = self
                    .knob_mut(widget_id)
                    .ok_or(AudioWidgetError::UnknownWidget(widget_id))?;
                match knob.commit_inline_edit(&raw_text) {
                    Ok(_) => true,
                    Err(err) => {
                        self.revision = self.revision.saturating_add(1);
                        return Err(AudioWidgetError::InlineEdit(err));
                    }
                }
            }
            AudioWidgetAction::CancelKnobInlineEdit { widget_id } => {
                self.knob_mut(widget_id)
                    .ok_or(AudioWidgetError::UnknownWidget(widget_id))?
                    .cancel_inline_edit();
                true
            }
            AudioWidgetAction::FaderWheel {
                widget_id,
                steps,
                shift_held,
            } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.apply_wheel(steps, shift_held)
            }
            AudioWidgetAction::SetFaderDb { widget_id, gain_db } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.set_db(gain_db)?
            }
            AudioWidgetAction::ResetFader { widget_id } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.double_click_reset()
            }
            AudioWidgetAction::OpenFaderInlineEdit { widget_id } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.open_inline_edit();
                true
            }
            AudioWidgetAction::CommitFaderInlineEdit {
                widget_id,
                raw_text,
            } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                match self.channel_fader.commit_inline_edit(&raw_text) {
                    Ok(_) => true,
                    Err(err) => {
                        self.revision = self.revision.saturating_add(1);
                        return Err(AudioWidgetError::InlineEdit(err));
                    }
                }
            }
            AudioWidgetAction::CancelFaderInlineEdit { widget_id } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.cancel_inline_edit();
                true
            }
            AudioWidgetAction::FaderDoubleClickTrack {
                widget_id,
                point,
                canvas_size,
            } => {
                if widget_id != self.channel_fader.spec.id {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
                self.channel_fader.double_click_track_at(point, canvas_size)
            }
            AudioWidgetAction::ResetMeterClip { widget_id } => {
                if widget_id == self.stereo_meter.spec.id {
                    self.stereo_meter.reset_clip()
                } else if widget_id == self.mono_meter.spec.id {
                    self.mono_meter.reset_clip()
                } else {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
            }
            AudioWidgetAction::MeterClickAt {
                widget_id,
                point,
                canvas_size,
            } => {
                if widget_id == self.stereo_meter.spec.id {
                    self.stereo_meter.click_at(point, canvas_size)
                } else if widget_id == self.mono_meter.spec.id {
                    self.mono_meter.click_at(point, canvas_size)
                } else {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
            }
            AudioWidgetAction::ToggleBypass { widget_id } => {
                if widget_id == self.main_bypass.spec.id {
                    self.main_bypass.toggle();
                    true
                } else if widget_id == self.compact_bypass.spec.id {
                    self.compact_bypass.toggle();
                    true
                } else {
                    return Err(AudioWidgetError::UnknownWidget(widget_id));
                }
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_audio_widget_action<A: Application>(
    state: &mut AudioWidgetShowcaseState,
    runtime: &mut AppRuntime<A>,
    action: AudioWidgetAction,
) -> Result<bool, AudioWidgetError> {
    let result = state.apply_action(action);
    match result {
        Ok(changed) => {
            if changed {
                runtime.invalidate();
            }
            Ok(changed)
        }
        Err(err) => {
            runtime.invalidate();
            Err(err)
        }
    }
}

pub fn build_audio_widgets_showcase(
    state: &AudioWidgetShowcaseState,
    metrics: AudioWidgetViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let pad = if metrics.compact { 8.0 } else { 12.0 };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.compact { 8.0 } else { 12.0 });

    view.container(KEY_AUDIO_WIDGETS_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(widget_key("daw_aw_header"), header_desc, |hdr| {
            hdr.text(
                widget_key("daw_aw_title"),
                COPY_WIDGET_LIBRARY_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            hdr.badge(
                widget_key("daw_aw_theme_badge"),
                BadgeDesc::label(if dark {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
        });
        root.text(
            widget_key("daw_aw_subtitle"),
            COPY_WIDGET_LIBRARY_SUBTITLE,
            TextStyle::sized(11.0),
        );
        root.divider(widget_key("daw_aw_div"), DividerDesc::rule());

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(if metrics.compact { 10.0 } else { 16.0 });
        root.container(widget_key("daw_aw_body"), body_desc, |body| {
            let knobs_panel = RawNodeDesc::container()
                .column()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            body.container(widget_key("daw_aw_knobs_section"), knobs_panel, |sec| {
                sec.text(
                    widget_key("daw_aw_knobs_title"),
                    COPY_SECTION_KNOBS,
                    TextStyle::sized(12.5),
                );
                let row1 = RawNodeDesc::container().row().gap(10.0);
                sec.container(widget_key("daw_aw_knobs_row1"), row1, |r| {
                    build_knob_widget(&state.cutoff_knob, dark, r);
                    build_knob_widget(&state.mix_knob, dark, r);
                });
                let row2 = RawNodeDesc::container().row().gap(10.0);
                sec.container(widget_key("daw_aw_knobs_row2"), row2, |r| {
                    build_knob_widget(&state.pan_knob, dark, r);
                    build_knob_widget(&state.eq_gain_knob, dark, r);
                });
            });

            let fader_panel = RawNodeDesc::container()
                .column()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            body.container(widget_key("daw_aw_fader_section"), fader_panel, |sec| {
                sec.text(
                    widget_key("daw_aw_fader_title"),
                    COPY_SECTION_FADER,
                    TextStyle::sized(12.5),
                );
                build_fader_widget(&state.channel_fader, dark, sec);
            });

            let meter_panel = RawNodeDesc::container()
                .column()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            body.container(widget_key("daw_aw_meter_section"), meter_panel, |sec| {
                sec.text(
                    widget_key("daw_aw_meter_title"),
                    COPY_SECTION_METERS,
                    TextStyle::sized(12.5),
                );
                build_led_meter_widget(&state.stereo_meter, dark, metrics.stereo_meter_size, sec);
                build_led_meter_widget(&state.mono_meter, dark, metrics.mono_meter_size, sec);
            });

            let bypass_panel = RawNodeDesc::container()
                .column()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            body.container(widget_key("daw_aw_bypass_section"), bypass_panel, |sec| {
                sec.text(
                    widget_key("daw_aw_bypass_title"),
                    COPY_SECTION_BYPASS,
                    TextStyle::sized(12.5),
                );
                build_bypass_switch_widget(&state.main_bypass, dark, sec);
                build_bypass_switch_widget(&state.compact_bypass, dark, sec);
            });
        });

        root.declare_semantic(KEY_AUDIO_WIDGETS_ROOT, Role::Group, COPY_ACC_SHOWCASE_ROOT);
    });
}
