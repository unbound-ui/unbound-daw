use crate::notation_svg_export::xml_escape::escape_xml_text;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarChordShape {
    pub base_fret: u8,
    pub frets: [Option<u8>; 6],
}

pub fn lookup_guitar_chord(symbol: &str) -> Option<GuitarChordShape> {
    let normalized = symbol.trim();
    let shape = match normalized {
        "C" | "CMaj" | "Cmaj" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(0), Some(1), Some(0)],
        },
        "Cm" => GuitarChordShape {
            base_fret: 3,
            frets: [None, Some(3), Some(5), Some(5), Some(4), Some(3)],
        },
        "C7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(3), Some(1), Some(0)],
        },
        "Cmaj7" | "CMaj7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(0), Some(0), Some(0)],
        },
        "D" | "DMaj" | "Dmaj" => GuitarChordShape {
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(2)],
        },
        "Dm" => GuitarChordShape {
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(1)],
        },
        "Dm7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(1), Some(1)],
        },
        "D7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(1), Some(2)],
        },
        "E" | "EMaj" | "Emaj" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
        },
        "Em" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)],
        },
        "Em7" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
        },
        "E7" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)],
        },
        "F" | "FMaj" | "Fmaj" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(1), Some(3), Some(3), Some(2), Some(1), Some(1)],
        },
        "Fm" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(1), Some(3), Some(3), Some(1), Some(1), Some(1)],
        },
        "Fmaj7" | "FMaj7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, None, Some(3), Some(2), Some(1), Some(0)],
        },
        "G" | "GMaj" | "Gmaj" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)],
        },
        "Gm" => GuitarChordShape {
            base_fret: 3,
            frets: [Some(3), Some(5), Some(5), Some(3), Some(3), Some(3)],
        },
        "G7" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(1)],
        },
        "Gsus4" => GuitarChordShape {
            base_fret: 1,
            frets: [Some(3), Some(3), Some(0), Some(0), Some(1), Some(3)],
        },
        "A" | "AMaj" | "Amaj" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(2), Some(0)],
        },
        "Am" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(1), Some(0)],
        },
        "Am7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(0), Some(1), Some(0)],
        },
        "A7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(0), Some(2), Some(0)],
        },
        "B" | "BMaj" | "Bmaj" => GuitarChordShape {
            base_fret: 2,
            frets: [None, Some(2), Some(4), Some(4), Some(4), Some(2)],
        },
        "Bm" => GuitarChordShape {
            base_fret: 2,
            frets: [None, Some(2), Some(4), Some(4), Some(3), Some(2)],
        },
        "B7" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(2), Some(1), Some(2), Some(0), Some(2)],
        },
        "Bb" => GuitarChordShape {
            base_fret: 1,
            frets: [None, Some(1), Some(3), Some(3), Some(3), Some(1)],
        },
        _ => return None,
    };
    Some(shape)
}

fn parse_chord_root_and_suffix(symbol: &str) -> Option<(u8, &str)> {
    let trimmed = symbol.trim();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    let base = match first {
        'C' | 'c' => 0u8,
        'D' | 'd' => 2u8,
        'E' | 'e' => 4u8,
        'F' | 'f' => 5u8,
        'G' | 'g' => 7u8,
        'A' | 'a' => 9u8,
        'B' | 'b' => 11u8,
        _ => return None,
    };
    let rest = &trimmed[first.len_utf8()..];
    if let Some(after_sharp) = rest.strip_prefix('#') {
        Some(((base + 1) % 12, after_sharp))
    } else if let Some(after_flat) = rest.strip_prefix('b') {
        Some(((base + 11) % 12, after_flat))
    } else {
        Some((base, rest))
    }
}

pub fn lookup_piano_chord_pitch_classes(symbol: &str) -> Vec<u8> {
    let Some((root, suffix)) = parse_chord_root_and_suffix(symbol) else {
        return Vec::new();
    };
    let intervals: &[u8] = if suffix.starts_with("maj7") || suffix.starts_with("Maj7") {
        &[0, 4, 7, 11]
    } else if suffix.starts_with("m7") || suffix.starts_with("min7") {
        &[0, 3, 7, 10]
    } else if suffix.starts_with("sus2") {
        &[0, 2, 7]
    } else if suffix.starts_with("sus4") {
        &[0, 5, 7]
    } else if suffix.starts_with("dim") {
        &[0, 3, 6]
    } else if suffix.starts_with("aug") {
        &[0, 4, 8]
    } else if suffix.starts_with("add9") {
        &[0, 4, 7, 2]
    } else if suffix.starts_with('7') {
        &[0, 4, 7, 10]
    } else if suffix.starts_with('m') && !suffix.starts_with("maj") {
        &[0, 3, 7]
    } else {
        &[0, 4, 7]
    };
    intervals.iter().map(|i| (root + i) % 12).collect()
}

pub fn render_guitar_chord_svg(
    buf: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    shape: GuitarChordShape,
) -> usize {
    let mut count = 0usize;
    let label_y = y + h * 0.20;
    let grid_top = y + h * 0.34;
    let grid_h = (h * 0.60).max(1.0);
    let grid_left = x + w * 0.14;
    let grid_w = (w * 0.72).max(1.0);
    let string_step = grid_w / 5.0;
    let fret_step = grid_h / 4.0;

    let _ = writeln!(
        buf,
        "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"{:.3}\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
        x + w * 0.5,
        label_y,
        (h * 0.22).max(1.5),
        escape_xml_text(label)
    );
    count += 1;

    for s in 0..6 {
        let sx = grid_left + string_step * s as f32;
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#222222\" stroke-width=\"0.16\"/>",
            sx,
            grid_top,
            sx,
            grid_top + grid_h
        );
        count += 1;
    }

    for f in 0..5 {
        let fy = grid_top + fret_step * f as f32;
        let stroke_w = if f == 0 && shape.base_fret == 1 {
            0.48
        } else {
            0.16
        };
        let _ = writeln!(
            buf,
            "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#222222\" stroke-width=\"{:.3}\"/>",
            grid_left,
            fy,
            grid_left + grid_w,
            fy,
            stroke_w
        );
        count += 1;
    }

    for (s, fret_opt) in shape.frets.iter().enumerate() {
        let sx = grid_left + string_step * s as f32;
        match fret_opt {
            None => {
                let my = grid_top - fret_step * 0.35;
                let r = (string_step * 0.28).min(0.45);
                let _ = writeln!(
                    buf,
                    "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#444444\" stroke-width=\"0.16\"/>",
                    sx - r,
                    my - r,
                    sx + r,
                    my + r
                );
                let _ = writeln!(
                    buf,
                    "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#444444\" stroke-width=\"0.16\"/>",
                    sx + r,
                    my - r,
                    sx - r,
                    my + r
                );
                count += 2;
            }
            Some(0) => {
                let my = grid_top - fret_step * 0.35;
                let r = (string_step * 0.26).min(0.45);
                let _ = writeln!(
                    buf,
                    "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"none\" stroke=\"#222222\" stroke-width=\"0.16\"/>",
                    sx, my, r
                );
                count += 1;
            }
            Some(fret) => {
                let rel = fret.saturating_sub(shape.base_fret).min(3) as f32;
                let cy = grid_top + fret_step * (rel + 0.5);
                let r = (string_step * 0.36).min(fret_step * 0.34);
                let _ = writeln!(
                    buf,
                    "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#111111\"/>",
                    sx, cy, r
                );
                count += 1;
            }
        }
    }

    count
}

pub fn render_piano_chord_svg(
    buf: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    pitch_classes: &[u8],
) -> usize {
    let mut count = 0usize;
    let label_y = y + h * 0.24;
    let kb_top = y + h * 0.38;
    let kb_h = (h * 0.58).max(1.0);
    let white_w = w / 7.0;
    let white_pcs = [0u8, 2, 4, 5, 7, 9, 11];
    let black_slots: [(u8, usize); 5] = [(1, 0), (3, 1), (6, 3), (8, 4), (10, 5)];

    let _ = writeln!(
        buf,
        "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"{:.3}\" font-family=\"sans-serif\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#111111\">{}</text>",
        x + w * 0.5,
        label_y,
        (h * 0.24).max(1.5),
        escape_xml_text(label)
    );
    count += 1;

    for (idx, pc) in white_pcs.iter().enumerate() {
        let kx = x + white_w * idx as f32;
        let active = pitch_classes.contains(pc);
        let fill = if active { "#2563eb" } else { "#ffffff" };
        let _ = writeln!(
            buf,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"{}\" stroke=\"#222222\" stroke-width=\"0.16\"/>",
            kx, kb_top, white_w, kb_h, fill
        );
        count += 1;
    }

    let black_w = white_w * 0.62;
    let black_h = kb_h * 0.60;
    for (pc, left_white_idx) in black_slots {
        let kx = x + white_w * (left_white_idx as f32 + 0.69);
        let active = pitch_classes.contains(&pc);
        let fill = if active { "#2563eb" } else { "#111111" };
        let _ = writeln!(
            buf,
            "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"{}\" stroke=\"#111111\" stroke-width=\"0.10\"/>",
            kx, kb_top, black_w, black_h, fill
        );
        count += 1;
    }

    count
}
