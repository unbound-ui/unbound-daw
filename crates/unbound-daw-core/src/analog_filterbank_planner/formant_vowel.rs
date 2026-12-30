use super::VowelFormantTriplet;

#[derive(Clone, Copy)]
struct VowelKnot {
    f1: f64,
    f2: f64,
    f3: f64,
    q1: f64,
    q2: f64,
    q3: f64,
    gain_db: [f64; 3],
}

const VOWEL_KNOTS: [VowelKnot; 5] = [
    VowelKnot {
        f1: 730.0,
        f2: 1090.0,
        f3: 2440.0,
        q1: 8.0,
        q2: 10.0,
        q3: 12.0,
        gain_db: [0.0, -5.0, -10.0],
    },
    VowelKnot {
        f1: 530.0,
        f2: 1840.0,
        f3: 2480.0,
        q1: 9.0,
        q2: 11.0,
        q3: 13.0,
        gain_db: [0.0, -4.0, -9.0],
    },
    VowelKnot {
        f1: 270.0,
        f2: 2290.0,
        f3: 3010.0,
        q1: 10.0,
        q2: 12.0,
        q3: 14.0,
        gain_db: [0.0, -6.0, -11.0],
    },
    VowelKnot {
        f1: 570.0,
        f2: 840.0,
        f3: 2410.0,
        q1: 8.5,
        q2: 9.5,
        q3: 12.0,
        gain_db: [0.0, -5.0, -12.0],
    },
    VowelKnot {
        f1: 300.0,
        f2: 870.0,
        f3: 2240.0,
        q1: 9.0,
        q2: 10.0,
        q3: 13.0,
        gain_db: [0.0, -7.0, -14.0],
    },
];

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(100.0, 768_000.0)
    } else {
        48_000.0
    }
}

fn monotone_hermite(y: [f64; 5], idx: usize, t: f64) -> f64 {
    let d = [y[1] - y[0], y[2] - y[1], y[3] - y[2], y[4] - y[3]];
    let mut m = [0.0; 5];
    m[0] = d[0];
    m[4] = d[3];
    for k in 1..4 {
        let prev = d[k - 1];
        let next = d[k];
        if prev * next > 0.0 {
            m[k] = (2.0 * prev * next) / (prev + next);
        } else {
            m[k] = 0.0;
        }
    }
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y[idx] + h10 * m[idx] + h01 * y[idx + 1] + h11 * m[idx + 1]
}

pub fn evaluate_vowel_formants(vowel_morph: f64, sample_rate_hz: f64) -> VowelFormantTriplet {
    let fs = sanitize_sample_rate(sample_rate_hz);
    let morph = if vowel_morph.is_finite() {
        vowel_morph.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let idx = (morph.floor() as usize).min(3);
    let t = (morph - idx as f64).clamp(0.0, 1.0);

    let f1_vals = VOWEL_KNOTS.map(|k| k.f1);
    let f2_vals = VOWEL_KNOTS.map(|k| k.f2);
    let f3_vals = VOWEL_KNOTS.map(|k| k.f3);
    let q1_vals = VOWEL_KNOTS.map(|k| k.q1);
    let q2_vals = VOWEL_KNOTS.map(|k| k.q2);
    let q3_vals = VOWEL_KNOTS.map(|k| k.q3);
    let g0_vals = VOWEL_KNOTS.map(|k| k.gain_db[0]);
    let g1_vals = VOWEL_KNOTS.map(|k| k.gain_db[1]);
    let g2_vals = VOWEL_KNOTS.map(|k| k.gain_db[2]);

    let raw_f1 = monotone_hermite(f1_vals, idx, t);
    let raw_f2 = monotone_hermite(f2_vals, idx, t);
    let raw_f3 = monotone_hermite(f3_vals, idx, t);

    let min_f = 20.0;
    let max_f = 0.45 * fs;
    let min_gap = ((max_f - min_f) / 4.0).min(20.0);

    let f1_hz = raw_f1.clamp(min_f, max_f - 2.0 * min_gap);
    let f2_hz = raw_f2.clamp(f1_hz + min_gap, max_f - min_gap);
    let f3_hz = raw_f3.clamp(f2_hz + min_gap, max_f);

    let q1 = monotone_hermite(q1_vals, idx, t).clamp(0.5, 40.0);
    let q2 = monotone_hermite(q2_vals, idx, t).clamp(0.5, 40.0);
    let q3 = monotone_hermite(q3_vals, idx, t).clamp(0.5, 40.0);

    let gain_db = [
        monotone_hermite(g0_vals, idx, t).clamp(-24.0, 6.0),
        monotone_hermite(g1_vals, idx, t).clamp(-24.0, 6.0),
        monotone_hermite(g2_vals, idx, t).clamp(-24.0, 6.0),
    ];

    VowelFormantTriplet {
        f1_hz,
        f2_hz,
        f3_hz,
        q1,
        q2,
        q3,
        gain_db,
    }
}
