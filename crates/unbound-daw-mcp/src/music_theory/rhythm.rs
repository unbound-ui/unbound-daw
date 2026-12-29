use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::{GainDb, Pan};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};

use crate::error::McpError;
use crate::music_theory::theory::{
    SplitMix64, build_default_patch, build_midi_note, parse_non_empty_label,
};
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

pub const DRUM_KICK: u8 = 36;
pub const DRUM_RIM: u8 = 37;
pub const DRUM_SNARE: u8 = 38;
pub const DRUM_CLAP: u8 = 39;
pub const DRUM_LOW_TOM: u8 = 41;
pub const DRUM_CLOSED_HAT: u8 = 42;
pub const DRUM_MID_TOM: u8 = 45;
pub const DRUM_OPEN_HAT: u8 = 46;
pub const DRUM_HIGH_TOM: u8 = 48;
pub const DRUM_RIDE: u8 = 51;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumStyle {
    Pop,
    Edm,
    Jazz,
    Cinematic,
    #[serde(alias = "lo-fi", alias = "lofi")]
    LoFi,
    Funk,
    Rock,
    Trap,
}

impl DrumStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pop => "pop",
            Self::Edm => "edm",
            Self::Jazz => "jazz",
            Self::Cinematic => "cinematic",
            Self::LoFi => "lo_fi",
            Self::Funk => "funk",
            Self::Rock => "rock",
            Self::Trap => "trap",
        }
    }

    pub const fn default_swing(self) -> f64 {
        match self {
            Self::Jazz => 0.38,
            Self::LoFi => 0.24,
            Self::Funk => 0.18,
            Self::Pop | Self::Edm | Self::Cinematic | Self::Rock | Self::Trap => 0.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateDrumGrooveArgs {
    pub style: DrumStyle,
    pub bars: u32,
    #[serde(default)]
    pub swing: Option<f64>,
    #[serde(default)]
    pub syncopation: Option<f64>,
    #[serde(default)]
    pub ghost_note_density: Option<f64>,
    #[serde(default)]
    pub fill_bars: Option<Vec<u32>>,
    pub seed: u64,
    #[serde(default)]
    pub track_id: Option<TrackId>,
    #[serde(default)]
    pub track_name: Option<String>,
    #[serde(default)]
    pub clip_name: Option<String>,
    #[serde(default)]
    pub start_bar: Option<u32>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    pub execution_mode: ExecutionMode,
}

struct DrumHitSpec {
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
    is_ghost: bool,
    is_fill: bool,
}

fn kick_steps_for_style(style: DrumStyle) -> &'static [usize] {
    match style {
        DrumStyle::Pop => &[0, 6, 8, 10],
        DrumStyle::Edm => &[0, 4, 8, 12],
        DrumStyle::Jazz => &[0, 8],
        DrumStyle::Cinematic => &[0, 6, 12],
        DrumStyle::LoFi => &[0, 7, 10],
        DrumStyle::Funk => &[0, 3, 6, 10],
        DrumStyle::Rock => &[0, 8, 10],
        DrumStyle::Trap => &[0, 6, 10, 14],
    }
}

fn snare_steps_for_style(style: DrumStyle) -> &'static [usize] {
    match style {
        DrumStyle::Trap => &[8],
        DrumStyle::Cinematic => &[4, 12],
        _ => &[4, 12],
    }
}

fn swing_offset(step_in_bar: usize, step_ticks: u64, swing: f64) -> u64 {
    if step_in_bar % 2 == 1 {
        ((step_ticks as f64) * swing * 0.6).round() as u64
    } else {
        0
    }
}

pub fn generate_drum_groove(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: GenerateDrumGrooveArgs = parse_args(arguments)?;
    if !(1..=128).contains(&args.bars) {
        return Err(McpError::invalid_field(
            "bars",
            "bars must be within 1..=128",
        ));
    }
    let swing = args.swing.unwrap_or_else(|| args.style.default_swing());
    if !swing.is_finite() || !(0.0..=0.5).contains(&swing) {
        return Err(McpError::invalid_field(
            "swing",
            "swing must be within 0.0..=0.5",
        ));
    }
    let syncopation = args.syncopation.unwrap_or(0.35);
    if !syncopation.is_finite() || !(0.0..=1.0).contains(&syncopation) {
        return Err(McpError::invalid_field(
            "syncopation",
            "syncopation must be within 0.0..=1.0",
        ));
    }
    let ghost_density = args.ghost_note_density.unwrap_or(0.35);
    if !ghost_density.is_finite() || !(0.0..=1.0).contains(&ghost_density) {
        return Err(McpError::invalid_field(
            "ghost_note_density",
            "ghost_note_density must be within 0.0..=1.0",
        ));
    }

    let fill_set: BTreeSet<u32> = match args.fill_bars {
        Some(bars_list) => {
            let mut set = BTreeSet::new();
            for b in bars_list {
                if b == 0 || b > args.bars {
                    return Err(McpError::invalid_field(
                        "fill_bars",
                        format!("fill bar {b} must be within 1..={}", args.bars),
                    ));
                }
                set.insert(b);
            }
            set
        }
        None => {
            let mut set = BTreeSet::new();
            let mut b = 4_u32;
            while b <= args.bars {
                set.insert(b);
                b += 4;
            }
            set
        }
    };

    let start_bar = args.start_bar.unwrap_or(0);
    let base = host.working_snapshot(args.execution_mode);
    let ticks_per_bar = base.timebase.time_signature.ticks_per_bar();
    let steps_per_bar = usize::from(base.timebase.time_signature.numerator()).saturating_mul(4).max(4);
    let step_ticks = (ticks_per_bar / (steps_per_bar as u64)).max(1);
    let hit_dur = (step_ticks * 3 / 4).max(1);

    let mut rng = SplitMix64::new(args.seed ^ 0xD24B_6200_u64);
    let kick_steps = kick_steps_for_style(args.style);
    let snare_steps = snare_steps_for_style(args.style);
    let mut hits: Vec<DrumHitSpec> = Vec::new();

    for bar_zero in 0..args.bars {
        let bar_one = bar_zero + 1;
        let bar_start = u64::from(bar_zero) * ticks_per_bar;
        let is_fill_bar = fill_set.contains(&bar_one);
        let fill_start_step = steps_per_bar / 2;

        for step in 0..steps_per_bar {
            let rel_step = step % 16;
            let onset = bar_start
                + (step as u64) * step_ticks
                + swing_offset(step, step_ticks, swing);

            if is_fill_bar && step >= fill_start_step {
                let fill_phase = step - fill_start_step;
                let fill_pitch = match fill_phase % 4 {
                    0 => DRUM_HIGH_TOM,
                    1 => DRUM_MID_TOM,
                    2 => DRUM_LOW_TOM,
                    _ => DRUM_SNARE,
                };
                if fill_phase % 2 == 0 || rng.next_f64() < 0.72 {
                    let vel = rng.next_range_u8(84, 114);
                    hits.push(DrumHitSpec {
                        start_offset: onset,
                        duration: hit_dur,
                        pitch: fill_pitch,
                        velocity: vel,
                        is_ghost: false,
                        is_fill: true,
                    });
                }
                if step + 1 == steps_per_bar {
                    hits.push(DrumHitSpec {
                        start_offset: onset,
                        duration: hit_dur,
                        pitch: DRUM_OPEN_HAT,
                        velocity: rng.next_range_u8(90, 110),
                        is_ghost: false,
                        is_fill: true,
                    });
                }
                continue;
            }

            if kick_steps.contains(&rel_step) {
                hits.push(DrumHitSpec {
                    start_offset: onset,
                    duration: hit_dur,
                    pitch: DRUM_KICK,
                    velocity: rng.next_range_u8(96, 118),
                    is_ghost: false,
                    is_fill: false,
                });
            } else if rel_step % 2 == 1 && rng.next_f64() < syncopation * 0.25 {
                hits.push(DrumHitSpec {
                    start_offset: onset,
                    duration: hit_dur,
                    pitch: DRUM_KICK,
                    velocity: rng.next_range_u8(76, 94),
                    is_ghost: false,
                    is_fill: false,
                });
            }

            if snare_steps.contains(&rel_step) {
                let backbeat_pitch = match args.style {
                    DrumStyle::Edm => DRUM_CLAP,
                    DrumStyle::LoFi => {
                        if rng.next_f64() < 0.35 {
                            DRUM_RIM
                        } else {
                            DRUM_SNARE
                        }
                    }
                    _ => DRUM_SNARE,
                };
                hits.push(DrumHitSpec {
                    start_offset: onset,
                    duration: hit_dur,
                    pitch: backbeat_pitch,
                    velocity: rng.next_range_u8(92, 115),
                    is_ghost: false,
                    is_fill: false,
                });
            } else if matches!(rel_step, 3 | 7 | 9 | 11 | 15)
                && rng.next_f64() < ghost_density
            {
                hits.push(DrumHitSpec {
                    start_offset: onset,
                    duration: hit_dur,
                    pitch: DRUM_SNARE,
                    velocity: rng.next_range_u8(28, 46),
                    is_ghost: true,
                    is_fill: false,
                });
            }

            let cymbal_hit = match args.style {
                DrumStyle::Jazz => matches!(rel_step, 0 | 4 | 7 | 8 | 12 | 15),
                DrumStyle::Trap => true,
                DrumStyle::Cinematic => rel_step % 4 == 0,
                _ => rel_step % 2 == 0,
            };
            if cymbal_hit {
                let pitch = if args.style == DrumStyle::Jazz {
                    DRUM_RIDE
                } else if rel_step == 14 && rng.next_f64() < 0.45 {
                    DRUM_OPEN_HAT
                } else {
                    DRUM_CLOSED_HAT
                };
                let vel = if rel_step % 4 == 0 {
                    rng.next_range_u8(76, 94)
                } else {
                    rng.next_range_u8(54, 74)
                };
                hits.push(DrumHitSpec {
                    start_offset: onset,
                    duration: hit_dur,
                    pitch,
                    velocity: vel,
                    is_ghost: false,
                    is_fill: false,
                });
            }
        }
    }

    let ghost_note_count = hits.iter().filter(|h| h.is_ghost).count();
    let fill_note_count = hits.iter().filter(|h| h.is_fill).count();
    let fill_bars_vec: Vec<u32> = fill_set.into_iter().collect();
    let drum_map = json!({
        "kick": DRUM_KICK,
        "rim": DRUM_RIM,
        "snare": DRUM_SNARE,
        "clap": DRUM_CLAP,
        "low_tom": DRUM_LOW_TOM,
        "closed_hat": DRUM_CLOSED_HAT,
        "mid_tom": DRUM_MID_TOM,
        "open_hat": DRUM_OPEN_HAT,
        "high_tom": DRUM_HIGH_TOM,
        "ride": DRUM_RIDE,
    });

    if args.dry_run {
        let preview_notes: Vec<Value> = hits
            .iter()
            .map(|h| {
                json!({
                    "start_offset": h.start_offset,
                    "duration": h.duration,
                    "pitch": h.pitch,
                    "velocity": h.velocity,
                    "is_ghost": h.is_ghost,
                    "is_fill": h.is_fill,
                })
            })
            .collect();
        return Ok(json!({
            "dry_run": true,
            "style": args.style.as_str(),
            "bars": args.bars,
            "swing": swing,
            "syncopation": syncopation,
            "ghost_note_density": ghost_density,
            "fill_bars": fill_bars_vec,
            "seed": args.seed,
            "note_count": hits.len(),
            "ghost_note_count": ghost_note_count,
            "fill_note_count": fill_note_count,
            "drum_map": drum_map,
            "notes": preview_notes,
        }));
    }

    let mut alloc = base.id_allocator.clone();
    let mut commands = Vec::new();

    let (track_id, created_track) = match args.track_id {
        Some(tid) => {
            if !base.tracks.contains_key(&tid) {
                return Err(McpError::EntityNotFound(format!(
                    "track_id {} not found",
                    tid.get()
                )));
            }
            (tid, false)
        }
        None => {
            let tid = alloc
                .allocate_track()
                .map_err(|err| McpError::Bus(err.into()))?;
            let name = NonEmptyString::new(
                args.track_name
                    .unwrap_or_else(|| format!("Drum Kit ({})", args.style.as_str())),
            )
            .map_err(|err| McpError::invalid_field("track_name", err.to_string()))?;
            let patch = build_default_patch(&mut alloc)?;
            commands.push(Command::AddTrack {
                track_id: tid,
                name,
                gain_db: GainDb::new(-1.0)
                    .map_err(|err| McpError::invalid_field("gain_db", err.to_string()))?,
                pan: Pan::new(0.0)
                    .map_err(|err| McpError::invalid_field("pan", err.to_string()))?,
                patch,
            });
            commands.push(Command::SetTrackColor {
                track_id: tid,
                color_index: 10,
            });
            (tid, true)
        }
    };

    let clip_id = alloc
        .allocate_clip()
        .map_err(|err| McpError::Bus(err.into()))?;
    let clip_name = NonEmptyString::new(
        args.clip_name
            .unwrap_or_else(|| format!("Drum Groove {} ({}b)", args.style.as_str(), args.bars)),
    )
    .map_err(|err| McpError::invalid_field("clip_name", err.to_string()))?;
    let clip_start = Tick::new(u64::from(start_bar) * ticks_per_bar);
    let clip_duration = TickDuration::new(u64::from(args.bars) * ticks_per_bar)
        .map_err(|err| McpError::invalid_field("bars", err.to_string()))?;

    commands.push(Command::AddMidiClip {
        track_id,
        clip_id,
        name: clip_name,
        start: clip_start,
        duration: clip_duration,
    });

    for hit in &hits {
        let mut extra = BTreeMap::new();
        if hit.is_ghost {
            extra.insert("ghost_note".to_string(), json!(true));
        }
        if hit.is_fill {
            extra.insert("fill_note".to_string(), json!(true));
        }
        let note = build_midi_note(
            &mut alloc,
            hit.start_offset,
            hit.duration,
            hit.pitch,
            hit.velocity,
            extra,
        )?;
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        });
    }

    let label = parse_non_empty_label(args.label, "Generate drum groove")?;
    let mut result =
        host.execute_commands(label, commands, args.expected_revision, args.execution_mode)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("dry_run".to_string(), json!(false));
        obj.insert("style".to_string(), json!(args.style.as_str()));
        obj.insert("bars".to_string(), json!(args.bars));
        obj.insert("swing".to_string(), json!(swing));
        obj.insert("syncopation".to_string(), json!(syncopation));
        obj.insert("ghost_note_density".to_string(), json!(ghost_density));
        obj.insert("fill_bars".to_string(), json!(fill_bars_vec));
        obj.insert("seed".to_string(), json!(args.seed));
        obj.insert("track_id".to_string(), json!(track_id));
        obj.insert("created_track".to_string(), json!(created_track));
        obj.insert("clip_id".to_string(), json!(clip_id));
        obj.insert("note_count".to_string(), json!(hits.len()));
        obj.insert("ghost_note_count".to_string(), json!(ghost_note_count));
        obj.insert("fill_note_count".to_string(), json!(fill_note_count));
        obj.insert("drum_map".to_string(), drum_map);
    }
    Ok(result)
}
