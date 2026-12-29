use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, ui_key};
use unbound_daw_core::id::TrackId;
use unbound_ui::icons::FluentIcon;
use unbound_ui::theme::Token;

use crate::views::track_header_pro::copy::{
    COPY_BADGE_FREEZE_NAME, COPY_BADGE_MONITOR_NAME, COPY_BADGE_MUTE_NAME, COPY_BADGE_RECORD_NAME,
    COPY_BADGE_SOLO_NAME, COPY_CONFLICT_FROZEN_RECORD, COPY_CONFLICT_MUTE_SOLO, format_badge_a11y,
};
use crate::views::track_header_pro::view::TrackHeaderProAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrackStatusFlags {
    pub mute: bool,
    pub solo: bool,
    pub record_arm: bool,
    pub frozen: bool,
    pub input_monitor: bool,
}

impl TrackStatusFlags {
    pub const fn has_mute_solo_conflict(self) -> bool {
        self.mute && self.solo
    }

    pub const fn has_frozen_record_conflict(self) -> bool {
        self.frozen && self.record_arm
    }

    pub const fn conflict_hint(self) -> Option<&'static str> {
        if self.has_mute_solo_conflict() {
            Some(COPY_CONFLICT_MUTE_SOLO)
        } else if self.has_frozen_record_conflict() {
            Some(COPY_CONFLICT_FROZEN_RECORD)
        } else {
            None
        }
    }

    pub const fn is_active(self, kind: TrackBadgeKind) -> bool {
        match kind {
            TrackBadgeKind::Mute => self.mute,
            TrackBadgeKind::Solo => self.solo,
            TrackBadgeKind::RecordArm => self.record_arm,
            TrackBadgeKind::Freeze => self.frozen,
            TrackBadgeKind::Monitor => self.input_monitor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackBadgeKind {
    Mute,
    Solo,
    RecordArm,
    Freeze,
    Monitor,
}

impl TrackBadgeKind {
    pub const CORE_COMPACT: [Self; 3] = [Self::Mute, Self::Solo, Self::RecordArm];
    pub const ALL: [Self; 5] = [
        Self::Mute,
        Self::Solo,
        Self::RecordArm,
        Self::Freeze,
        Self::Monitor,
    ];

    pub const fn glyph_label(self) -> &'static str {
        match self {
            Self::Mute => "M",
            Self::Solo => "S",
            Self::RecordArm => "R",
            Self::Freeze => "❄",
            Self::Monitor => "I",
        }
    }

    pub const fn chinese_name(self) -> &'static str {
        match self {
            Self::Mute => COPY_BADGE_MUTE_NAME,
            Self::Solo => COPY_BADGE_SOLO_NAME,
            Self::RecordArm => COPY_BADGE_RECORD_NAME,
            Self::Freeze => COPY_BADGE_FREEZE_NAME,
            Self::Monitor => COPY_BADGE_MONITOR_NAME,
        }
    }

    pub const fn active_token(self) -> Token {
        match self {
            Self::Mute => Token::WARNING,
            Self::Solo => Token::PRIMARY,
            Self::RecordArm => Token::ERROR,
            Self::Freeze => Token::ACCENT,
            Self::Monitor => Token::SUCCESS,
        }
    }

    pub const fn icon(self, active: bool) -> FluentIcon {
        match self {
            Self::Mute => {
                if active {
                    FluentIcon::VolumeMute
                } else {
                    FluentIcon::Volume
                }
            }
            Self::Solo => {
                if active {
                    FluentIcon::StarFilled
                } else {
                    FluentIcon::Star
                }
            }
            Self::RecordArm => FluentIcon::Dot,
            Self::Freeze => {
                if active {
                    FluentIcon::Lock
                } else {
                    FluentIcon::Unlock
                }
            }
            Self::Monitor => {
                if active {
                    FluentIcon::Radar
                } else {
                    FluentIcon::Eye
                }
            }
        }
    }

    pub const fn action_for(self, track_id: TrackId) -> TrackHeaderProAction {
        match self {
            Self::Mute => TrackHeaderProAction::ToggleMute { track_id },
            Self::Solo => TrackHeaderProAction::ToggleSolo { track_id },
            Self::RecordArm => TrackHeaderProAction::ToggleRecordArm { track_id },
            Self::Freeze => TrackHeaderProAction::ToggleFreeze { track_id },
            Self::Monitor => TrackHeaderProAction::ToggleInputMonitor { track_id },
        }
    }

    pub const fn key_salt(self) -> u64 {
        match self {
            Self::Mute => 1,
            Self::Solo => 2,
            Self::RecordArm => 3,
            Self::Freeze => 4,
            Self::Monitor => 5,
        }
    }
}

pub fn build_track_badge_group(
    track_id: TrackId,
    track_name: &str,
    flags: TrackStatusFlags,
    kinds: &[TrackBadgeKind],
    show_conflict_badge: bool,
    view: &mut ViewBuilder<'_>,
) {
    let seed = track_id.get().wrapping_mul(0x517C_C1B7);
    for &kind in kinds {
        let active = flags.is_active(kind);
        let btn = ButtonDesc::toggle_button(kind.glyph_label(), active)
            .with_shell_icon(kind.icon(active))
            .with_variant(if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(format_badge_a11y(track_name, kind.chinese_name(), active));
        view.button_action(
            ui_key!("daw_thp_badge_btn") ^ seed ^ kind.key_salt(),
            btn,
            kind.action_for(track_id),
        );
    }

    if show_conflict_badge && let Some(conflict) = flags.conflict_hint() {
        view.badge(
            ui_key!("daw_thp_conflict_badge") ^ seed,
            BadgeDesc::label(conflict),
        );
    }
}
