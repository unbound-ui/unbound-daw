use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ClipId, ProjectRevision, TrackId};
use unbound_daw_core::model::{GainDb, MidiClip, Pan};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};

use crate::error::McpError;
use crate::music_theory::theory::{
    InlineChordInput, ScaleMode, SplitMix64, build_default_patch, build_midi_note,
    chord_pitch_classes, has_parallel_fifth_or_octave, parse_key_pitch_class,
    parse_non_empty_label, pitch_class_name, scale_pitches_in_range,
};
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CounterpointRole {
    Melody,
    CounterMelody,
    Bassline,
}

impl CounterpointRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Melody => "melody",
            Self::CounterMelody => "counter_melody",
            Self::Bassline => "bassline",
        }
    }

    pub const fn default_range(self) -> (u8, u8) {
        match self {
            Self::Melody => (60, 84),
            Self::CounterMelody => (52, 76),
            Self::Bassline => (36, 55),
        }
    }

    pub const fn default_track_name(self) -> &'static str {
        match self {
            Self::Melody => "Melody",
            Self::CounterMelody => "Counter Melody",
            Self::Bassline => "Bassline",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateCounterpointArgs {
    pub role: CounterpointRole,
    pub key: String,
    #[serde(default)]
    pub scale_mode: Option<ScaleMode>,
    #[serde(default)]
    pub harmony_track_id: Option<TrackId>,
    #[serde(default)]
    pub harmony_clip_id: Option<ClipId>,
    #[serde(default)]
    pub chord_progression: Option<Vec<InlineChordInput>>,
    #[serde(default)]
    pub min_pitch: Option<u8>,
    #[serde(default)]
    pub max_pitch: Option<u8>,
    #[serde(default)]
    pub max_tension_ratio: Option<f64>,
    #[serde(default)]
    pub density: Option<f64>,
    pub seed: u64,
    #[serde(default)]
    pub track_id: Option<TrackId>,
    #[serde(default)]
    pub track_name: Option<String>,
    #[serde(default)]
    pub clip_name: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    pub execution_mode: ExecutionMode,
}

#[derive(Debug, Clone)]
struct HarmonyFrame {
    start_tick: u64,
    duration_ticks: u64,
    chord_pcs: Vec<u8>,
    root_pc: u8,
    ref_bass: u8,
    ref_top: u8,
}

fn extract_frames_from_clip(clip: &MidiClip) -> Result<Vec<HarmonyFrame>, McpError> {
    let mut grouped: BTreeMap<u64, Vec<(u8, u64)>> = BTreeMap::new();
    for note in clip.notes.values() {
        grouped
            .entry(note.start_offset.get())
            .or_default()
            .push((note.pitch.get(), note.duration.get()));
    }
    if grouped.is_empty() {
        return Err(McpError::invalid_params(
            "harmony clip contains no MIDI notes",
        ));
    }
    let starts: Vec<u64> = grouped.keys().copied().collect();
    let clip_end = clip.duration.get();
    let mut frames = Vec::with_capacity(starts.len());
    for (idx, start_tick) in starts.iter().copied().enumerate() {
        let entries = &grouped[&start_tick];
        let mut pitches: Vec<u8> = entries.iter().map(|(p, _)| *p).collect();
        pitches.sort_unstable();
        let ref_bass = pitches[0];
        let ref_top = pitches[pitches.len() - 1];
        let mut chord_pcs: Vec<u8> = pitches.iter().map(|p| p % 12).collect();
        chord_pcs.sort_unstable();
        chord_pcs.dedup();
        let next_start = starts.get(idx + 1).copied().unwrap_or(clip_end);
        let max_note_dur = entries.iter().map(|(_, d)| *d).max().unwrap_or(1);
        let duration_ticks = next_start
            .saturating_sub(start_tick)
            .max(1)
            .min(max_note_dur.max(next_start.saturating_sub(start_tick)));
        frames.push(HarmonyFrame {
            start_tick,
            duration_ticks,
            chord_pcs,
            root_pc: ref_bass % 12,
            ref_bass,
            ref_top,
        });
    }
    Ok(frames)
}

fn extract_frames_from_inline(
    chords: &[InlineChordInput],
    ticks_per_bar: u64,
) -> Result<(Vec<HarmonyFrame>, u64), McpError> {
    if chords.is_empty() {
        return Err(McpError::invalid_field(
            "chord_progression",
            "chord_progression must not be empty",
        ));
    }
    let mut frames = Vec::with_capacity(chords.len());
    let mut cursor = 0_u64;
    for chord in chords {
        let root_pc = parse_key_pitch_class(&chord.root)?;
        let bars = chord.bars.unwrap_or(1);
        if bars == 0 || bars > 32 {
            return Err(McpError::invalid_field(
                "chord_progression",
                "chord bars must be within 1..=32",
            ));
        }
        let duration_ticks = u64::from(bars) * ticks_per_bar;
        let chord_pcs = chord_pitch_classes(root_pc, chord.quality);
        let ref_bass = 48 + root_pc;
        let ref_top = 60 + root_pc + chord.quality.intervals().last().copied().unwrap_or(7);
        frames.push(HarmonyFrame {
            start_tick: cursor,
            duration_ticks,
            chord_pcs,
            root_pc,
            ref_bass,
            ref_top,
        });
        cursor += duration_ticks;
    }
    Ok((frames, cursor))
}

fn violates_parallel(
    role: CounterpointRole,
    prev_pitch: Option<u8>,
    cand_pitch: u8,
    prev_frame: Option<&HarmonyFrame>,
    curr_frame: &HarmonyFrame,
) -> bool {
    let (Some(pp), Some(pf)) = (prev_pitch, prev_frame) else {
        return false;
    };
    match role {
        CounterpointRole::Melody => {
            has_parallel_fifth_or_octave(pp, cand_pitch, pf.ref_bass, curr_frame.ref_bass)
        }
        CounterpointRole::Bassline => {
            has_parallel_fifth_or_octave(pp, cand_pitch, pf.ref_top, curr_frame.ref_top)
        }
        CounterpointRole::CounterMelody => {
            has_parallel_fifth_or_octave(pp, cand_pitch, pf.ref_bass, curr_frame.ref_bass)
                || has_parallel_fifth_or_octave(pp, cand_pitch, pf.ref_top, curr_frame.ref_top)
        }
    }
}

pub fn generate_counterpoint(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: GenerateCounterpointArgs = parse_args(arguments)?;
    let key_pc = parse_key_pitch_class(&args.key)?;
    let scale_mode = args.scale_mode.unwrap_or(ScaleMode::Major);

    let (def_min, def_max) = args.role.default_range();
    let min_pitch = args.min_pitch.unwrap_or(def_min);
    let max_pitch = args.max_pitch.unwrap_or(def_max);
    if max_pitch > 127 || min_pitch >= max_pitch {
        return Err(McpError::invalid_field(
            "min_pitch",
            "pitch range must satisfy 0 <= min_pitch < max_pitch <= 127",
        ));
    }

    let max_tension_ratio = args.max_tension_ratio.unwrap_or(0.25);
    if !max_tension_ratio.is_finite() || !(0.0..=0.5).contains(&max_tension_ratio) {
        return Err(McpError::invalid_field(
            "max_tension_ratio",
            "max_tension_ratio must be within 0.0..=0.5",
        ));
    }
    let density = args.density.unwrap_or(0.65);
    if !density.is_finite() || !(0.1..=1.0).contains(&density) {
        return Err(McpError::invalid_field(
            "density",
            "density must be within 0.1..=1.0",
        ));
    }

    let base = host.working_snapshot(args.execution_mode);
    let ticks_per_bar = base.timebase.time_signature().ticks_per_bar();
    let ticks_per_beat = base.timebase.time_signature().ticks_per_beat();

    let (frames, clip_start_tick, clip_total_ticks) = if let Some(h_tid) = args.harmony_track_id {
        let track = base.tracks.get(&h_tid).ok_or_else(|| {
            McpError::EntityNotFound(format!("harmony_track_id {} not found", h_tid.get()))
        })?;
        let clip = match args.harmony_clip_id {
            Some(cid) => track.clips.get(&cid).ok_or_else(|| {
                McpError::EntityNotFound(format!("harmony_clip_id {} not found", cid.get()))
            })?,
            None => track.clips.values().next().ok_or_else(|| {
                McpError::EntityNotFound(format!(
                    "harmony_track_id {} has no MIDI clips",
                    h_tid.get()
                ))
            })?,
        };
        let frames = extract_frames_from_clip(clip)?;
        (frames, clip.start.get(), clip.duration.get())
    } else if let Some(inline) = &args.chord_progression {
        let (frames, total) = extract_frames_from_inline(inline, ticks_per_bar)?;
        (frames, 0, total)
    } else {
        return Err(McpError::invalid_params(
            "either harmony_track_id or chord_progression is required",
        ));
    };

    let scale_pool = scale_pitches_in_range(key_pc, scale_mode, min_pitch, max_pitch);
    if scale_pool.is_empty() {
        return Err(McpError::invalid_field(
            "min_pitch",
            "no scale pitches available within min_pitch..=max_pitch",
        ));
    }

    let mut rng = SplitMix64::new(args.seed ^ 0xC047_E291_u64);
    let step_ticks = match args.role {
        CounterpointRole::Bassline => ticks_per_beat,
        CounterpointRole::Melody | CounterpointRole::CounterMelody => (ticks_per_beat / 2).max(1),
    };

    let mut generated: Vec<(u64, u64, u8, u8, bool)> = Vec::new();
    let mut prev_pitch: Option<u8> = None;
    let mut prev_frame_idx: Option<usize> = None;
    let mut tension_count = 0_usize;

    for (frame_idx, frame) in frames.iter().enumerate() {
        let steps_in_frame = (frame.duration_ticks / step_ticks).max(1);
        for sub in 0..steps_in_frame {
            let is_strong = sub == 0 || (args.role != CounterpointRole::Bassline && sub % 2 == 0);
            if !is_strong && rng.next_f64() > density {
                continue;
            }
            let onset = frame.start_tick + sub * step_ticks;
            let remaining = (frame.start_tick + frame.duration_ticks).saturating_sub(onset);
            if remaining == 0 {
                continue;
            }
            let raw_dur = if is_strong {
                (step_ticks * 9 / 10).max(1)
            } else {
                (step_ticks * 8 / 10).max(1)
            };
            let dur = raw_dur.min(remaining).max(1);

            let chord_tones: Vec<u8> = (min_pitch..=max_pitch)
                .filter(|p| frame.chord_pcs.contains(&(p % 12)))
                .collect();

            let allow_tension = !is_strong
                && ((tension_count as f64 + 1.0) / ((generated.len() + 1) as f64)
                    <= max_tension_ratio);

            let pool: Vec<u8> = if args.role == CounterpointRole::Bassline && is_strong {
                let roots: Vec<u8> = (min_pitch..=max_pitch)
                    .filter(|p| p % 12 == frame.root_pc)
                    .collect();
                if !roots.is_empty() {
                    roots
                } else if !chord_tones.is_empty() {
                    chord_tones.clone()
                } else {
                    scale_pool.clone()
                }
            } else if is_strong || !allow_tension {
                if !chord_tones.is_empty() {
                    chord_tones.clone()
                } else {
                    scale_pool.clone()
                }
            } else {
                scale_pool.clone()
            };

            let prev_frame = prev_frame_idx.map(|i| &frames[i]);
            let mut safe_candidates: Vec<u8> = pool
                .iter()
                .copied()
                .filter(|&cand| !violates_parallel(args.role, prev_pitch, cand, prev_frame, frame))
                .collect();

            if safe_candidates.is_empty() {
                safe_candidates = (min_pitch..=max_pitch)
                    .filter(|&cand| {
                        !violates_parallel(args.role, prev_pitch, cand, prev_frame, frame)
                    })
                    .collect();
            }
            if safe_candidates.is_empty() {
                safe_candidates.push(min_pitch);
            }

            let target = match prev_pitch {
                Some(pp) => {
                    let drift = match args.role {
                        CounterpointRole::CounterMelody => {
                            if let Some(pf) = prev_frame {
                                if frame.ref_top > pf.ref_top {
                                    -3_i16
                                } else if frame.ref_top < pf.ref_top {
                                    3_i16
                                } else {
                                    0_i16
                                }
                            } else {
                                0_i16
                            }
                        }
                        _ => (rng.next_range_u8(0, 6) as i16) - 3,
                    };
                    (i16::from(pp) + drift).clamp(i16::from(min_pitch), i16::from(max_pitch)) as u8
                }
                None => min_pitch + (max_pitch - min_pitch) / 2,
            };

            safe_candidates.sort_by_key(|&cand| {
                let leap = cand.abs_diff(target);
                let is_chord_bonus = if frame.chord_pcs.contains(&(cand % 12)) {
                    0_u16
                } else {
                    2_u16
                };
                u16::from(leap) * 4 + is_chord_bonus
            });

            let pick_span = safe_candidates.len().min(3);
            let chosen = safe_candidates[rng.next_usize(pick_span)];
            let is_tension = !frame.chord_pcs.contains(&(chosen % 12));
            if is_tension {
                tension_count += 1;
            }
            let base_vel = match args.role {
                CounterpointRole::Bassline => {
                    if is_strong {
                        92_u8
                    } else {
                        78_u8
                    }
                }
                CounterpointRole::Melody => {
                    if is_strong {
                        90_u8
                    } else {
                        76_u8
                    }
                }
                CounterpointRole::CounterMelody => {
                    if is_strong {
                        82_u8
                    } else {
                        70_u8
                    }
                }
            };
            let vel = rng
                .next_range_u8(base_vel.saturating_sub(6), (base_vel + 8).min(120))
                .clamp(1, 127);

            generated.push((onset, dur, chosen, vel, is_tension));
            prev_pitch = Some(chosen);
            prev_frame_idx = Some(frame_idx);
        }
    }

    let mut parallel_violations = 0_usize;
    for pair in generated.windows(2) {
        let f_prev = frames
            .iter()
            .rfind(|f| f.start_tick <= pair[0].0)
            .unwrap_or(&frames[0]);
        let f_curr = frames
            .iter()
            .rfind(|f| f.start_tick <= pair[1].0)
            .unwrap_or(&frames[0]);
        if violates_parallel(args.role, Some(pair[0].2), pair[1].2, Some(f_prev), f_curr) {
            parallel_violations += 1;
        }
    }

    let tension_ratio = if generated.is_empty() {
        0.0
    } else {
        (tension_count as f64) / (generated.len() as f64)
    };

    let preview_notes: Vec<Value> = generated
        .iter()
        .map(|(start, dur, pitch, vel, tension)| {
            json!({
                "start_offset": start,
                "duration": dur,
                "pitch": pitch,
                "velocity": vel,
                "is_tension": tension,
            })
        })
        .collect();

    if args.dry_run {
        return Ok(json!({
            "dry_run": true,
            "role": args.role.as_str(),
            "key": pitch_class_name(key_pc),
            "scale_mode": scale_mode.as_str(),
            "min_pitch": min_pitch,
            "max_pitch": max_pitch,
            "seed": args.seed,
            "note_count": generated.len(),
            "tension_ratio": (tension_ratio * 1000.0).round() / 1000.0,
            "parallel_violations": parallel_violations,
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
                    .unwrap_or_else(|| args.role.default_track_name().to_string()),
            )
            .map_err(|err| McpError::invalid_field("track_name", err.to_string()))?;
            let patch = build_default_patch(&mut alloc)?;
            commands.push(Command::AddTrack {
                track_id: tid,
                name,
                gain_db: GainDb::new(-2.0)
                    .map_err(|err| McpError::invalid_field("gain_db", err.to_string()))?,
                pan: Pan::new(0.0)
                    .map_err(|err| McpError::invalid_field("pan", err.to_string()))?,
                patch,
            });
            let color_index = match args.role {
                CounterpointRole::Melody => 6,
                CounterpointRole::CounterMelody => 8,
                CounterpointRole::Bassline => 1,
            };
            commands.push(Command::SetTrackColor {
                track_id: tid,
                color_index,
            });
            (tid, true)
        }
    };

    let clip_id = alloc
        .allocate_clip()
        .map_err(|err| McpError::Bus(err.into()))?;
    let clip_name = NonEmptyString::new(args.clip_name.unwrap_or_else(|| {
        format!(
            "{} ({})",
            args.role.default_track_name(),
            pitch_class_name(key_pc)
        )
    }))
    .map_err(|err| McpError::invalid_field("clip_name", err.to_string()))?;
    let clip_duration = TickDuration::new(clip_total_ticks.max(1))
        .map_err(|err| McpError::invalid_field("duration", err.to_string()))?;

    commands.push(Command::AddMidiClip {
        track_id,
        clip_id,
        name: clip_name,
        start: Tick::new(clip_start_tick),
        duration: clip_duration,
    });

    for (start_offset, duration, pitch, velocity, _) in &generated {
        let note = build_midi_note(
            &mut alloc,
            *start_offset,
            *duration,
            *pitch,
            *velocity,
            BTreeMap::new(),
        )?;
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        });
    }

    let label = parse_non_empty_label(args.label, "Generate counterpoint line")?;
    let mut result =
        host.execute_commands(label, commands, args.expected_revision, args.execution_mode)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("dry_run".to_string(), json!(false));
        obj.insert("role".to_string(), json!(args.role.as_str()));
        obj.insert("key".to_string(), json!(pitch_class_name(key_pc)));
        obj.insert("scale_mode".to_string(), json!(scale_mode.as_str()));
        obj.insert("min_pitch".to_string(), json!(min_pitch));
        obj.insert("max_pitch".to_string(), json!(max_pitch));
        obj.insert("seed".to_string(), json!(args.seed));
        obj.insert("track_id".to_string(), json!(track_id));
        obj.insert("created_track".to_string(), json!(created_track));
        obj.insert("clip_id".to_string(), json!(clip_id));
        obj.insert("note_count".to_string(), json!(generated.len()));
        obj.insert(
            "tension_ratio".to_string(),
            json!((tension_ratio * 1000.0).round() / 1000.0),
        );
        obj.insert(
            "parallel_violations".to_string(),
            json!(parallel_violations),
        );
    }
    Ok(result)
}
