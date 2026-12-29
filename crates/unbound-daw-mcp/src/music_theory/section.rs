use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ClipId, ProjectRevision, TrackId};
use unbound_daw_core::model::{GainDb, Pan};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BpmMilli, Tick, TickDuration, TickRange, Timebase};

use crate::error::McpError;
use crate::music_theory::theory::{
    Genre, SplitMix64, build_default_patch, build_midi_note, parse_non_empty_label,
    parse_time_signature,
};
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateSectionsArgs {
    pub genre: Genre,
    pub total_bars: u32,
    #[serde(default)]
    pub bpm: Option<f64>,
    #[serde(default)]
    pub time_signature_numerator: Option<u8>,
    #[serde(default)]
    pub time_signature_denominator: Option<u8>,
    pub seed: u64,
    #[serde(default)]
    pub track_id: Option<TrackId>,
    #[serde(default)]
    pub track_name: Option<String>,
    #[serde(default)]
    pub set_loop_region: Option<bool>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    pub execution_mode: ExecutionMode,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SectionSpec {
    pub name: String,
    pub role: String,
    pub start_bar: u32,
    pub bars: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub energy: f64,
    pub marker_label: String,
}

struct TemplateSlot {
    name: &'static str,
    role: &'static str,
    weight: u32,
    base_energy: f64,
}

fn genre_template(genre: Genre) -> &'static [TemplateSlot] {
    match genre {
        Genre::Pop => &[
            TemplateSlot {
                name: "Intro",
                role: "intro",
                weight: 1,
                base_energy: 0.30,
            },
            TemplateSlot {
                name: "Verse 1",
                role: "verse",
                weight: 2,
                base_energy: 0.50,
            },
            TemplateSlot {
                name: "Pre-Chorus",
                role: "pre_chorus",
                weight: 1,
                base_energy: 0.70,
            },
            TemplateSlot {
                name: "Chorus 1",
                role: "chorus",
                weight: 2,
                base_energy: 0.90,
            },
            TemplateSlot {
                name: "Bridge",
                role: "bridge",
                weight: 1,
                base_energy: 0.65,
            },
            TemplateSlot {
                name: "Chorus 2",
                role: "chorus",
                weight: 2,
                base_energy: 0.95,
            },
            TemplateSlot {
                name: "Outro",
                role: "outro",
                weight: 1,
                base_energy: 0.25,
            },
        ],
        Genre::Edm => &[
            TemplateSlot {
                name: "Intro",
                role: "intro",
                weight: 1,
                base_energy: 0.35,
            },
            TemplateSlot {
                name: "Build-Up 1",
                role: "buildup",
                weight: 1,
                base_energy: 0.72,
            },
            TemplateSlot {
                name: "Drop 1",
                role: "drop",
                weight: 2,
                base_energy: 0.98,
            },
            TemplateSlot {
                name: "Breakdown",
                role: "breakdown",
                weight: 2,
                base_energy: 0.40,
            },
            TemplateSlot {
                name: "Build-Up 2",
                role: "buildup",
                weight: 1,
                base_energy: 0.78,
            },
            TemplateSlot {
                name: "Drop 2",
                role: "drop",
                weight: 2,
                base_energy: 1.00,
            },
            TemplateSlot {
                name: "Outro",
                role: "outro",
                weight: 1,
                base_energy: 0.28,
            },
        ],
        Genre::Jazz => &[
            TemplateSlot {
                name: "Intro",
                role: "intro",
                weight: 1,
                base_energy: 0.35,
            },
            TemplateSlot {
                name: "Head In",
                role: "head",
                weight: 2,
                base_energy: 0.62,
            },
            TemplateSlot {
                name: "Solo Chorus 1",
                role: "solo",
                weight: 2,
                base_energy: 0.78,
            },
            TemplateSlot {
                name: "Solo Chorus 2",
                role: "solo",
                weight: 2,
                base_energy: 0.86,
            },
            TemplateSlot {
                name: "Head Out",
                role: "head",
                weight: 2,
                base_energy: 0.65,
            },
            TemplateSlot {
                name: "Tag Outro",
                role: "outro",
                weight: 1,
                base_energy: 0.30,
            },
        ],
        Genre::Cinematic => &[
            TemplateSlot {
                name: "Atmosphere",
                role: "intro",
                weight: 2,
                base_energy: 0.22,
            },
            TemplateSlot {
                name: "Theme Exposition",
                role: "theme",
                weight: 2,
                base_energy: 0.48,
            },
            TemplateSlot {
                name: "Development",
                role: "development",
                weight: 2,
                base_energy: 0.68,
            },
            TemplateSlot {
                name: "Climax",
                role: "climax",
                weight: 2,
                base_energy: 0.96,
            },
            TemplateSlot {
                name: "Resolution",
                role: "outro",
                weight: 2,
                base_energy: 0.26,
            },
        ],
        Genre::LoFi => &[
            TemplateSlot {
                name: "Dusty Intro",
                role: "intro",
                weight: 1,
                base_energy: 0.25,
            },
            TemplateSlot {
                name: "Main Loop A",
                role: "loop_a",
                weight: 3,
                base_energy: 0.52,
            },
            TemplateSlot {
                name: "Tape Break",
                role: "break",
                weight: 1,
                base_energy: 0.32,
            },
            TemplateSlot {
                name: "Main Loop B",
                role: "loop_b",
                weight: 3,
                base_energy: 0.60,
            },
            TemplateSlot {
                name: "Fade Outro",
                role: "outro",
                weight: 2,
                base_energy: 0.20,
            },
        ],
    }
}

fn allocate_section_bars(total_bars: u32, template: &[TemplateSlot]) -> Vec<(usize, u32)> {
    let slot_count = template.len().min(total_bars as usize);
    let active = &template[..slot_count];
    let total_weight: u32 = active.iter().map(|s| s.weight).sum();
    let mut bars: Vec<u32> = active
        .iter()
        .map(|s| ((total_bars * s.weight) / total_weight).max(1))
        .collect();

    let mut assigned: u32 = bars.iter().sum();
    let mut cursor = 0_usize;
    while assigned < total_bars {
        bars[cursor % slot_count] += 1;
        assigned += 1;
        cursor += 1;
    }
    while assigned > total_bars {
        let mut reduced = false;
        for b in bars.iter_mut().rev() {
            if *b > 1 {
                *b -= 1;
                assigned -= 1;
                reduced = true;
                if assigned == total_bars {
                    break;
                }
            }
        }
        if !reduced {
            break;
        }
    }

    bars.into_iter().enumerate().collect()
}

pub fn generate_sections(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: GenerateSectionsArgs = parse_args(arguments)?;
    if !(4..=256).contains(&args.total_bars) {
        return Err(McpError::invalid_field(
            "total_bars",
            "total_bars must be within 4..=256",
        ));
    }

    let bpm = args.bpm.unwrap_or_else(|| args.genre.default_bpm());
    if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
        return Err(McpError::invalid_field(
            "bpm",
            "bpm must be finite and within 20.0..=400.0",
        ));
    }
    let bpm_milli_raw = (bpm * 1000.0).round() as u32;
    let bpm_milli = BpmMilli::new(bpm_milli_raw)
        .map_err(|err| McpError::invalid_field("bpm", err.to_string()))?;

    let num = args.time_signature_numerator.unwrap_or(4);
    let den = args.time_signature_denominator.unwrap_or(4);
    let time_sig = parse_time_signature(num, den)?;
    let timebase = Timebase::new(bpm_milli, time_sig);
    let ticks_per_bar = time_sig.ticks_per_bar();

    let template = genre_template(args.genre);
    let allocation = allocate_section_bars(args.total_bars, template);
    let mut rng = SplitMix64::new(args.seed ^ 0x5EC7_1045_u64);

    let mut sections = Vec::with_capacity(allocation.len());
    let mut start_bar = 0_u32;
    for (idx, bars) in allocation {
        let slot = &template[idx];
        let jitter = (rng.next_f64() - 0.5) * 0.08;
        let energy = ((slot.base_energy + jitter).clamp(0.05, 1.0) * 100.0).round() / 100.0;
        let start_tick = u64::from(start_bar) * ticks_per_bar;
        let duration_ticks = u64::from(bars) * ticks_per_bar;
        let marker_label = format!("[{}] {} ({} bars)", slot.role, slot.name, bars);
        sections.push(SectionSpec {
            name: slot.name.to_string(),
            role: slot.role.to_string(),
            start_bar,
            bars,
            start_tick,
            duration_ticks,
            energy,
            marker_label,
        });
        start_bar += bars;
    }

    let energy_curve: Vec<f64> = sections.iter().map(|s| s.energy).collect();
    let markers: Vec<Value> = sections
        .iter()
        .map(|s| {
            json!({
                "bar": s.start_bar,
                "tick": s.start_tick,
                "label": s.marker_label,
                "energy": s.energy,
            })
        })
        .collect();

    if args.dry_run {
        return Ok(json!({
            "dry_run": true,
            "genre": args.genre.as_str(),
            "total_bars": args.total_bars,
            "bpm": bpm,
            "time_signature": { "numerator": num, "denominator": den },
            "seed": args.seed,
            "sections": sections,
            "energy_curve": energy_curve,
            "markers": markers,
        }));
    }

    let base = host.working_snapshot(args.execution_mode);
    let mut alloc = base.id_allocator.clone();
    let mut commands = Vec::new();

    commands.push(Command::SetTimebase { timebase });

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
                    .unwrap_or_else(|| format!("Arranger ({})", args.genre.as_str())),
            )
            .map_err(|err| McpError::invalid_field("track_name", err.to_string()))?;
            let patch = build_default_patch(&mut alloc)?;
            commands.push(Command::AddTrack {
                track_id: tid,
                name,
                gain_db: GainDb::new(0.0)
                    .map_err(|err| McpError::invalid_field("gain_db", err.to_string()))?,
                pan: Pan::new(0.0)
                    .map_err(|err| McpError::invalid_field("pan", err.to_string()))?,
                patch,
            });
            commands.push(Command::SetTrackColor {
                track_id: tid,
                color_index: 2,
            });
            (tid, true)
        }
    };

    let mut clip_ids: Vec<ClipId> = Vec::with_capacity(sections.len());
    for section in &sections {
        let clip_id = alloc
            .allocate_clip()
            .map_err(|err| McpError::Bus(err.into()))?;
        let clip_name = NonEmptyString::new(format!("{} (E={:.2})", section.name, section.energy))
            .map_err(|err| McpError::invalid_field("clip_name", err.to_string()))?;
        let duration = TickDuration::new(section.duration_ticks)
            .map_err(|err| McpError::invalid_field("duration", err.to_string()))?;
        commands.push(Command::AddMidiClip {
            track_id,
            clip_id,
            name: clip_name,
            start: Tick::new(section.start_tick),
            duration,
        });
        let mut extra = BTreeMap::new();
        extra.insert("section_name".to_string(), json!(section.name));
        extra.insert("section_role".to_string(), json!(section.role));
        extra.insert("energy".to_string(), json!(section.energy));
        extra.insert("marker_label".to_string(), json!(section.marker_label));
        let vel = ((section.energy * 100.0).round() as u8).clamp(20, 120);
        let marker_note = build_midi_note(
            &mut alloc,
            0,
            time_sig.ticks_per_beat().min(section.duration_ticks),
            60,
            vel,
            extra,
        )?;
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note: marker_note,
        });
        clip_ids.push(clip_id);
    }

    if args.set_loop_region.unwrap_or(false) {
        let total_ticks = u64::from(args.total_bars) * ticks_per_bar;
        let range = TickRange::new(Tick::new(0), Tick::new(total_ticks))
            .map_err(|err| McpError::invalid_field("total_bars", err.to_string()))?;
        commands.push(Command::SetLoopRegion {
            enabled: true,
            range: Some(range),
        });
    }

    let label = parse_non_empty_label(args.label, "Generate arrangement sections")?;
    let mut result =
        host.execute_commands(label, commands, args.expected_revision, args.execution_mode)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("dry_run".to_string(), json!(false));
        obj.insert("genre".to_string(), json!(args.genre.as_str()));
        obj.insert("total_bars".to_string(), json!(args.total_bars));
        obj.insert("bpm".to_string(), json!(bpm));
        obj.insert(
            "time_signature".to_string(),
            json!({ "numerator": num, "denominator": den }),
        );
        obj.insert("seed".to_string(), json!(args.seed));
        obj.insert("track_id".to_string(), json!(track_id));
        obj.insert("created_track".to_string(), json!(created_track));
        obj.insert("clip_ids".to_string(), json!(clip_ids));
        obj.insert("sections".to_string(), json!(sections));
        obj.insert("energy_curve".to_string(), json!(energy_curve));
        obj.insert("markers".to_string(), json!(markers));
    }
    Ok(result)
}
