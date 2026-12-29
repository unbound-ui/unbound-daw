use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::{GainDb, Pan};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};

use crate::error::McpError;
use crate::music_theory::theory::{
    ChordEvent, ChordQuality, Genre, ScaleMode, SplitMix64, build_default_patch, build_midi_note,
    parse_key_pitch_class, parse_non_empty_label, pitch_class_name, voice_lead_chord,
    voice_leading_distance,
};
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateHarmonyArgs {
    pub key: String,
    #[serde(default)]
    pub mode: ScaleMode,
    pub bars: u32,
    #[serde(default)]
    pub chords_per_bar: Option<u8>,
    #[serde(default)]
    pub style: Option<Genre>,
    #[serde(default)]
    pub allow_secondary_dominants: Option<bool>,
    #[serde(default)]
    pub allow_tritone_substitution: Option<bool>,
    #[serde(default)]
    pub min_pitch: Option<u8>,
    #[serde(default)]
    pub max_pitch: Option<u8>,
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

fn diatonic_chord_quality(mode: ScaleMode, degree: usize, use_sevenths: bool) -> ChordQuality {
    let intervals = mode.intervals();
    let r = intervals[degree % 7];
    let third = (intervals[(degree + 2) % 7] + 12 - r) % 12;
    let fifth = (intervals[(degree + 4) % 7] + 12 - r) % 12;
    let seventh = (intervals[(degree + 6) % 7] + 12 - r) % 12;

    if !use_sevenths {
        return match (third, fifth) {
            (4, 7) => ChordQuality::Major,
            (3, 7) => ChordQuality::Minor,
            (3, 6) => ChordQuality::Diminished,
            (4, 8) => ChordQuality::Augmented,
            _ => ChordQuality::Major,
        };
    }

    match (third, fifth, seventh) {
        (4, 7, 11) => ChordQuality::Major7,
        (4, 7, 10) => ChordQuality::Dominant7,
        (3, 7, 10) => ChordQuality::Minor7,
        (3, 6, 10) => ChordQuality::HalfDiminished7,
        (3, 6, 9) => ChordQuality::Diminished7,
        (4, 7, _) => ChordQuality::Major,
        (3, 7, _) => ChordQuality::Minor,
        _ => ChordQuality::Diminished,
    }
}

fn roman_numeral(degree: usize, quality: ChordQuality) -> String {
    let upper = ["I", "II", "III", "IV", "V", "VI", "VII"][degree % 7];
    let lower = ["i", "ii", "iii", "iv", "v", "vi", "vii"][degree % 7];
    match quality {
        ChordQuality::Major => upper.to_string(),
        ChordQuality::Major7 => format!("{upper}maj7"),
        ChordQuality::Dominant7 => format!("{upper}7"),
        ChordQuality::Minor => lower.to_string(),
        ChordQuality::Minor7 => format!("{lower}7"),
        ChordQuality::Diminished => format!("{lower}dim"),
        ChordQuality::HalfDiminished7 => format!("{lower}m7b5"),
        ChordQuality::Diminished7 => format!("{lower}dim7"),
        ChordQuality::Augmented => format!("{upper}+"),
    }
}

fn degree_function(degree: usize) -> &'static str {
    match degree % 7 {
        0 | 2 | 5 => "tonic",
        1 | 3 => "subdominant",
        _ => "dominant",
    }
}

fn select_degree_pattern(style: Genre, mode: ScaleMode, rng: &mut SplitMix64) -> &'static [usize] {
    match style {
        Genre::Jazz => {
            let patterns: [&[usize]; 3] = [&[1, 4, 0, 5], &[0, 5, 1, 4], &[2, 5, 1, 4]];
            patterns[rng.next_usize(patterns.len())]
        }
        Genre::LoFi => {
            let patterns: [&[usize]; 2] = [&[1, 4, 0, 0], &[3, 2, 1, 0]];
            patterns[rng.next_usize(patterns.len())]
        }
        Genre::Cinematic => {
            if mode.is_minor_family() {
                let patterns: [&[usize]; 2] = [&[0, 5, 2, 6], &[0, 3, 5, 4]];
                patterns[rng.next_usize(patterns.len())]
            } else {
                let patterns: [&[usize]; 2] = [&[0, 4, 5, 3], &[0, 2, 3, 4]];
                patterns[rng.next_usize(patterns.len())]
            }
        }
        Genre::Edm => {
            if mode.is_minor_family() {
                let patterns: [&[usize]; 2] = [&[0, 5, 6, 4], &[5, 6, 0, 0]];
                patterns[rng.next_usize(patterns.len())]
            } else {
                let patterns: [&[usize]; 2] = [&[5, 3, 0, 4], &[0, 4, 5, 3]];
                patterns[rng.next_usize(patterns.len())]
            }
        }
        Genre::Pop => {
            if mode.is_minor_family() {
                let patterns: [&[usize]; 2] = [&[0, 5, 2, 6], &[0, 3, 6, 2]];
                patterns[rng.next_usize(patterns.len())]
            } else {
                let patterns: [&[usize]; 3] = [&[0, 4, 5, 3], &[0, 5, 3, 4], &[0, 3, 5, 4]];
                patterns[rng.next_usize(patterns.len())]
            }
        }
    }
}

pub fn generate_harmony(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: GenerateHarmonyArgs = parse_args(arguments)?;
    let key_pc = parse_key_pitch_class(&args.key)?;
    if !(1..=128).contains(&args.bars) {
        return Err(McpError::invalid_field(
            "bars",
            "bars must be within 1..=128",
        ));
    }
    let chords_per_bar = args.chords_per_bar.unwrap_or(1);
    if !(1..=2).contains(&chords_per_bar) {
        return Err(McpError::invalid_field(
            "chords_per_bar",
            "chords_per_bar must be 1 or 2",
        ));
    }
    let min_pitch = args.min_pitch.unwrap_or(48);
    let max_pitch = args.max_pitch.unwrap_or(76);
    if max_pitch > 127 || min_pitch.saturating_add(12) > max_pitch {
        return Err(McpError::invalid_field(
            "min_pitch",
            "pitch range must satisfy min_pitch + 12 <= max_pitch <= 127",
        ));
    }

    let style = args.style.unwrap_or(Genre::Pop);
    let use_sevenths = matches!(style, Genre::Jazz | Genre::LoFi);
    let allow_sec_dom = args.allow_secondary_dominants.unwrap_or(true);
    let allow_tritone = args
        .allow_tritone_substitution
        .unwrap_or(matches!(style, Genre::Jazz));
    let start_bar = args.start_bar.unwrap_or(0);

    let base = host.working_snapshot(args.execution_mode);
    let ticks_per_bar = base.timebase.time_signature().ticks_per_bar();
    let slot_ticks = ticks_per_bar / u64::from(chords_per_bar);
    let total_slots = (args.bars as usize) * usize::from(chords_per_bar);

    let mut rng = SplitMix64::new(args.seed ^ 0x4A21_09F3_u64);
    let pattern = select_degree_pattern(style, args.mode, &mut rng);
    let intervals = args.mode.intervals();

    let mut planned: Vec<(u8, ChordQuality, String, String)> = Vec::with_capacity(total_slots);
    for slot in 0..total_slots {
        let deg = pattern[slot % pattern.len()];
        let root_pc = (key_pc + intervals[deg]) % 12;
        let quality = diatonic_chord_quality(args.mode, deg, use_sevenths);
        let roman = roman_numeral(deg, quality);
        let func = degree_function(deg).to_string();
        planned.push((root_pc, quality, roman, func));
    }

    for slot in 0..total_slots {
        if slot + 1 < total_slots && allow_sec_dom {
            let next_root = planned[slot + 1].0;
            let is_cadential_prep = (slot + 1) % 4 == 2 || (slot + 1) % 4 == 0;
            if is_cadential_prep && slot > 0 && rng.next_f64() < 0.35 {
                let sec_dom_root = (next_root + 7) % 12;
                planned[slot] = (
                    sec_dom_root,
                    ChordQuality::Dominant7,
                    format!("V7/{}", pitch_class_name(next_root)),
                    "secondary_dominant".to_string(),
                );
            }
        }
        if allow_tritone && planned[slot].1 == ChordQuality::Dominant7 && rng.next_f64() < 0.55 {
            let sub_root = (planned[slot].0 + 6) % 12;
            planned[slot] = (
                sub_root,
                ChordQuality::Dominant7,
                format!("subV7({})", pitch_class_name(sub_root)),
                "tritone_sub".to_string(),
            );
        }
    }

    let mut progression: Vec<ChordEvent> = Vec::with_capacity(total_slots);
    let mut total_vl_distance = 0_u32;
    let mut max_step_vl_distance = 0_u32;
    let mut prev_voicing: Option<Vec<u8>> = None;

    for (slot, (root_pc, quality, roman, function)) in planned.into_iter().enumerate() {
        let voicing = voice_lead_chord(
            root_pc,
            quality,
            prev_voicing.as_deref(),
            min_pitch,
            max_pitch,
        );
        if let Some(prev) = prev_voicing.as_deref() {
            let dist = voice_leading_distance(prev, &voicing);
            total_vl_distance += dist;
            max_step_vl_distance = max_step_vl_distance.max(dist);
        }
        let bar_index = start_bar + (slot as u32) / u32::from(chords_per_bar);
        let start_tick = (slot as u64) * slot_ticks;
        let symbol = format!("{}{}", pitch_class_name(root_pc), quality.suffix());
        prev_voicing = Some(voicing.clone());
        progression.push(ChordEvent {
            bar_index,
            start_tick,
            duration_ticks: slot_ticks,
            root_pc,
            quality,
            symbol,
            roman,
            function,
            voicing,
        });
    }

    let mut preview_notes: Vec<Value> = Vec::new();
    let mut note_specs: Vec<(u64, u64, u8, u8)> = Vec::new();
    for chord in &progression {
        let dur_ratio = 0.90 + rng.next_f64() * 0.06;
        let dur = ((chord.duration_ticks as f64) * dur_ratio).round().max(1.0) as u64;
        let base_vel = if chord.start_tick % ticks_per_bar == 0 {
            84_u8
        } else {
            76_u8
        };
        for &pitch in &chord.voicing {
            let vel = rng
                .next_range_u8(base_vel.saturating_sub(6), (base_vel + 8).min(115))
                .clamp(1, 127);
            note_specs.push((chord.start_tick, dur, pitch, vel));
            preview_notes.push(json!({
                "start_offset": chord.start_tick,
                "duration": dur,
                "pitch": pitch,
                "velocity": vel,
            }));
        }
    }

    if args.dry_run {
        return Ok(json!({
            "dry_run": true,
            "key": pitch_class_name(key_pc),
            "mode": args.mode.as_str(),
            "style": style.as_str(),
            "bars": args.bars,
            "seed": args.seed,
            "total_voice_leading_distance": total_vl_distance,
            "max_step_voice_leading_distance": max_step_vl_distance,
            "note_count": note_specs.len(),
            "progression": progression,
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
            let name = NonEmptyString::new(args.track_name.unwrap_or_else(|| {
                format!(
                    "Harmony ({} {})",
                    pitch_class_name(key_pc),
                    args.mode.as_str()
                )
            }))
            .map_err(|err| McpError::invalid_field("track_name", err.to_string()))?;
            let patch = build_default_patch(&mut alloc)?;
            commands.push(Command::AddTrack {
                track_id: tid,
                name,
                gain_db: GainDb::new(-3.0)
                    .map_err(|err| McpError::invalid_field("gain_db", err.to_string()))?,
                pan: Pan::new(0.0)
                    .map_err(|err| McpError::invalid_field("pan", err.to_string()))?,
                patch,
            });
            commands.push(Command::SetTrackColor {
                track_id: tid,
                color_index: 4,
            });
            (tid, true)
        }
    };

    let clip_id = alloc
        .allocate_clip()
        .map_err(|err| McpError::Bus(err.into()))?;
    let clip_name = NonEmptyString::new(args.clip_name.unwrap_or_else(|| {
        format!(
            "Harmony {} {} ({}b)",
            pitch_class_name(key_pc),
            args.mode.as_str(),
            args.bars
        )
    }))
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

    for (start_offset, duration, pitch, velocity) in &note_specs {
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

    let label = parse_non_empty_label(args.label, "Generate harmony progression")?;
    let mut result =
        host.execute_commands(label, commands, args.expected_revision, args.execution_mode)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("dry_run".to_string(), json!(false));
        obj.insert("key".to_string(), json!(pitch_class_name(key_pc)));
        obj.insert("mode".to_string(), json!(args.mode.as_str()));
        obj.insert("style".to_string(), json!(style.as_str()));
        obj.insert("bars".to_string(), json!(args.bars));
        obj.insert("seed".to_string(), json!(args.seed));
        obj.insert("track_id".to_string(), json!(track_id));
        obj.insert("created_track".to_string(), json!(created_track));
        obj.insert("clip_id".to_string(), json!(clip_id));
        obj.insert(
            "total_voice_leading_distance".to_string(),
            json!(total_vl_distance),
        );
        obj.insert(
            "max_step_voice_leading_distance".to_string(),
            json!(max_step_vl_distance),
        );
        obj.insert("note_count".to_string(), json!(note_specs.len()));
        obj.insert("progression".to_string(), json!(progression));
    }
    Ok(result)
}
