use serde::{Deserialize, Serialize};

use super::model::{PitchInterval, TuningCategory, TuningScaleDefinition};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuiltinTuningPresetId {
    TwelveTet,
    ZhuZaiyuEqual,
    ChineseSanfenSunyi,
    ChinesePentatonicPure,
    JustIntonation5Limit,
    JustIntonation7Limit,
    Pythagorean,
    QuarterCommaMeantone,
    SixthCommaMeantone,
    WerckmeisterIii,
    KirnbergerIii,
    Vallotti,
    Young1799,
    Edo19,
    Edo22,
    Edo24,
    Edo31,
    Edo53,
    ArabicMaqamRast,
    ArabicMaqamBayati,
    ArabicMaqamHijaz,
    GamelanPelog,
    GamelanSlendro,
    BohlenPierce,
}

impl BuiltinTuningPresetId {
    pub const ALL: [Self; 24] = [
        Self::TwelveTet,
        Self::ZhuZaiyuEqual,
        Self::ChineseSanfenSunyi,
        Self::ChinesePentatonicPure,
        Self::JustIntonation5Limit,
        Self::JustIntonation7Limit,
        Self::Pythagorean,
        Self::QuarterCommaMeantone,
        Self::SixthCommaMeantone,
        Self::WerckmeisterIii,
        Self::KirnbergerIii,
        Self::Vallotti,
        Self::Young1799,
        Self::Edo19,
        Self::Edo22,
        Self::Edo24,
        Self::Edo31,
        Self::Edo53,
        Self::ArabicMaqamRast,
        Self::ArabicMaqamBayati,
        Self::ArabicMaqamHijaz,
        Self::GamelanPelog,
        Self::GamelanSlendro,
        Self::BohlenPierce,
    ];
}

pub fn builtin_tuning_presets() -> Vec<TuningScaleDefinition> {
    BuiltinTuningPresetId::ALL
        .into_iter()
        .map(builtin_tuning_preset)
        .collect()
}

pub fn builtin_tuning_preset(id: BuiltinTuningPresetId) -> TuningScaleDefinition {
    match id {
        BuiltinTuningPresetId::TwelveTet => build_edo(
            "twelve_tet",
            "十二平均律 (12-TET)",
            "现代标准十二等分八度平均律，相邻半音严格相距 100 音分，支持任意调性无失真转调。",
            12,
            western_12_labels(),
        ),
        BuiltinTuningPresetId::ZhuZaiyuEqual => TuningScaleDefinition {
            id: "zhu_zaiyu_equal".to_owned(),
            name_zh: "朱载堉新法密率 · 十二律吕".to_owned(),
            category: TuningCategory::ChineseTraditional,
            description_zh: "明代朱载堉《律吕精义》首创之新法密率，以十二次根号二等分八度并沿用传统十二律吕音名。".to_owned(),
            period_cents: 1200.0,
            degrees: equal_octave_degrees(12),
            degree_labels_zh: chinese_12_lu_labels(),
        },
        BuiltinTuningPresetId::ChineseSanfenSunyi => TuningScaleDefinition {
            id: "chinese_sanfen_sunyi".to_owned(),
            name_zh: "中国传统三分损益法 · 十二律".to_owned(),
            category: TuningCategory::ChineseTraditional,
            description_zh: "以黄钟为宫，按三分损一与三分益一循环生律十一律，精确保留林钟 3/2 与仲吕 177147/131072 等有理数比值。".to_owned(),
            period_cents: 1200.0,
            degrees: ratio_degrees(&[
                (2187, 2048),
                (9, 8),
                (19683, 16384),
                (81, 64),
                (177147, 131072),
                (729, 512),
                (3, 2),
                (6561, 4096),
                (27, 16),
                (59049, 32768),
                (243, 128),
                (2, 1),
            ]),
            degree_labels_zh: chinese_12_lu_labels(),
        },
        BuiltinTuningPresetId::ChinesePentatonicPure => TuningScaleDefinition {
            id: "chinese_pentatonic_pure".to_owned(),
            name_zh: "中国传统纯律五声 · 宫商角徵羽".to_owned(),
            category: TuningCategory::ChineseTraditional,
            description_zh: "融合纯五度与纯律大三度的传统五声音阶，突出宫商角徵羽清澈协和的泛音共鸣。".to_owned(),
            period_cents: 1200.0,
            degrees: ratio_degrees(&[(9, 8), (5, 4), (3, 2), (5, 3), (2, 1)]),
            degree_labels_zh: to_strings(&["宫", "商", "角", "徵", "羽"]),
        },
        BuiltinTuningPresetId::JustIntonation5Limit => TuningScaleDefinition {
            id: "just_intonation_5_limit".to_owned(),
            name_zh: "5-Limit 纯律大调".to_owned(),
            category: TuningCategory::JustAndPythagorean,
            description_zh: "基于素数因子 2、3、5 的经典纯律十二音阶，大三度 5/4 与纯五度 3/2 无拍频共振。".to_owned(),
            period_cents: 1200.0,
            degrees: ratio_degrees(&[
                (16, 15),
                (9, 8),
                (6, 5),
                (5, 4),
                (4, 3),
                (45, 32),
                (3, 2),
                (8, 5),
                (5, 3),
                (9, 5),
                (15, 8),
                (2, 1),
            ]),
            degree_labels_zh: western_12_labels(),
        },
        BuiltinTuningPresetId::JustIntonation7Limit => TuningScaleDefinition {
            id: "just_intonation_7_limit".to_owned(),
            name_zh: "7-Limit 自然七度纯律".to_owned(),
            category: TuningCategory::JustAndPythagorean,
            description_zh: "引入第 7 泛音的七限纯律体系，包含自然七度 7/4、七限小三度 7/6 与七限三全音 7/5。".to_owned(),
            period_cents: 1200.0,
            degrees: ratio_degrees(&[
                (15, 14),
                (8, 7),
                (7, 6),
                (5, 4),
                (4, 3),
                (7, 5),
                (3, 2),
                (8, 5),
                (5, 3),
                (7, 4),
                (15, 8),
                (2, 1),
            ]),
            degree_labels_zh: western_12_labels(),
        },
        BuiltinTuningPresetId::Pythagorean => TuningScaleDefinition {
            id: "pythagorean".to_owned(),
            name_zh: "毕达哥拉斯五度相生律".to_owned(),
            category: TuningCategory::JustAndPythagorean,
            description_zh: "全部由纯五度 3/2 叠置推导的经典古希腊律制，具备明亮紧张的大三度与纯净五度。".to_owned(),
            period_cents: 1200.0,
            degrees: ratio_degrees(&[
                (256, 243),
                (9, 8),
                (32, 27),
                (81, 64),
                (4, 3),
                (729, 512),
                (3, 2),
                (128, 81),
                (27, 16),
                (16, 9),
                (243, 128),
                (2, 1),
            ]),
            degree_labels_zh: western_12_labels(),
        },
        BuiltinTuningPresetId::QuarterCommaMeantone => {
            let fifth_cents = 1200.0 * 5.0_f64.powf(0.25).log2();
            TuningScaleDefinition {
                id: "quarter_comma_meantone".to_owned(),
                name_zh: "四分之一音差均值律".to_owned(),
                category: TuningCategory::HistoricalWellTemperament,
                description_zh: "文艺复兴与早期巴洛克主流键盘律制，将每个五度收窄 1/4 合成音差以换取纯正 5/4 大三度。".to_owned(),
                period_cents: 1200.0,
                degrees: meantone_degrees(fifth_cents),
                degree_labels_zh: western_12_labels(),
            }
        }
        BuiltinTuningPresetId::SixthCommaMeantone => {
            let pure_fifth = 1200.0 * 1.5_f64.log2();
            let syntonic_comma = 1200.0 * (81.0_f64 / 80.0).log2();
            let fifth_cents = pure_fifth - syntonic_comma / 6.0;
            TuningScaleDefinition {
                id: "sixth_comma_meantone".to_owned(),
                name_zh: "六分之一音差均值律".to_owned(),
                category: TuningCategory::HistoricalWellTemperament,
                description_zh: "将五度收窄 1/6 合成音差的折中均值律，在三度协和与远关系调可用性之间取得平衡。".to_owned(),
                period_cents: 1200.0,
                degrees: meantone_degrees(fifth_cents),
                degree_labels_zh: western_12_labels(),
            }
        }
        BuiltinTuningPresetId::WerckmeisterIii => build_werckmeister_iii(),
        BuiltinTuningPresetId::KirnbergerIii => build_kirnberger_iii(),
        BuiltinTuningPresetId::Vallotti => build_vallotti(),
        BuiltinTuningPresetId::Young1799 => build_young_1799(),
        BuiltinTuningPresetId::Edo19 => build_edo(
            "edo_19",
            "19 平均律 (19-EDO)",
            "十九等分八度平均律，具备极接近 1/3 音差均值律的小三度与流畅半音阶色彩。",
            19,
            numbered_degree_labels(19),
        ),
        BuiltinTuningPresetId::Edo22 => build_edo(
            "edo_22",
            "22 平均律 (22-EDO)",
            "二十二等分八度平均律，兼顾 5-Limit 与 7-Limit 音程精度，常用于现代微分音与印度律制探索。",
            22,
            numbered_degree_labels(22),
        ),
        BuiltinTuningPresetId::Edo24 => build_edo(
            "edo_24",
            "24 平均律 · 四分之一音 (24-EDO)",
            "二十四等分八度平均律，步距 50 音分，完整涵盖十二平均律并扩展中性音程与四分之一音。",
            24,
            numbered_degree_labels(24),
        ),
        BuiltinTuningPresetId::Edo31 => build_edo(
            "edo_31",
            "31 平均律 (31-EDO)",
            "三十一等分八度平均律（惠更斯律），高度逼近四分之一音差均值律与 7-Limit 自然七度。",
            31,
            numbered_degree_labels(31),
        ),
        BuiltinTuningPresetId::Edo53 => build_edo(
            "edo_53",
            "53 平均律 (53-EDO)",
            "五十三等分八度平均律（京房律近似），以极高精度同时逼近纯五度 3/2 与纯律大三度 5/4。",
            53,
            numbered_degree_labels(53),
        ),
        BuiltinTuningPresetId::ArabicMaqamRast => TuningScaleDefinition {
            id: "arabic_maqam_rast".to_owned(),
            name_zh: "阿拉伯木卡姆 · 拉斯特 (Maqam Rast)".to_owned(),
            category: TuningCategory::MiddleEasternMaqam,
            description_zh: "阿拉伯经典木卡姆拉斯特音阶，以 350 音分中性三度与 1050 音分中性七度为标志性听感。".to_owned(),
            period_cents: 1200.0,
            degrees: cents_degrees(&[200.0, 350.0, 500.0, 700.0, 900.0, 1050.0, 1200.0]),
            degree_labels_zh: to_strings(&[
                "主音 Rast",
                "大二度 Dukah",
                "中性三度 Sikah",
                "纯四度 Jaharkah",
                "纯五度 Nawa",
                "大六度 Husayni",
                "中性七度 Awj",
            ]),
        },
        BuiltinTuningPresetId::ArabicMaqamBayati => TuningScaleDefinition {
            id: "arabic_maqam_bayati".to_owned(),
            name_zh: "阿拉伯木卡姆 · 巴亚提 (Maqam Bayati)".to_owned(),
            category: TuningCategory::MiddleEasternMaqam,
            description_zh: "阿拉伯抒情木卡姆巴亚提音阶，以 150 音分中性二度开启，兼具温暖小调色彩。".to_owned(),
            period_cents: 1200.0,
            degrees: cents_degrees(&[150.0, 300.0, 500.0, 700.0, 800.0, 1000.0, 1200.0]),
            degree_labels_zh: to_strings(&[
                "主音 Dukah",
                "中性二度 Sikah",
                "小三度 Jaharkah",
                "纯四度 Nawa",
                "纯五度 Husayni",
                "小六度 Ajam",
                "小七度 Kardan",
            ]),
        },
        BuiltinTuningPresetId::ArabicMaqamHijaz => TuningScaleDefinition {
            id: "arabic_maqam_hijaz".to_owned(),
            name_zh: "阿拉伯木卡姆 · 希贾兹 (Maqam Hijaz)".to_owned(),
            category: TuningCategory::MiddleEasternMaqam,
            description_zh: "中东经典希贾兹木卡姆，以二度至三度之间富有张力的微调增二度音程为核心特征。".to_owned(),
            period_cents: 1200.0,
            degrees: cents_degrees(&[100.0, 375.0, 500.0, 700.0, 800.0, 1000.0, 1200.0]),
            degree_labels_zh: to_strings(&[
                "主音",
                "小二度",
                "希贾兹三度",
                "纯四度",
                "纯五度",
                "小六度",
                "小七度",
            ]),
        },
        BuiltinTuningPresetId::GamelanPelog => TuningScaleDefinition {
            id: "gamelan_pelog".to_owned(),
            name_zh: "印尼甘美兰 · 佩洛格 (Pelog 七声)".to_owned(),
            category: TuningCategory::IndonesianGamelan,
            description_zh: "爪哇甘美兰七声佩洛格非均匀律制，包含大小交替的宽窄音程并呈现独特金属共鸣。".to_owned(),
            period_cents: 1200.0,
            degrees: cents_degrees(&[120.0, 270.0, 540.0, 670.0, 785.0, 950.0, 1200.0]),
            degree_labels_zh: to_strings(&[
                "Bem (1)",
                "Gulu (2)",
                "Dada (3)",
                "Pelog (4)",
                "Lima (5)",
                "Nem (6)",
                "Barang (7)",
            ]),
        },
        BuiltinTuningPresetId::GamelanSlendro => TuningScaleDefinition {
            id: "gamelan_slendro".to_owned(),
            name_zh: "印尼甘美兰 · 斯伦德罗 (Slendro 五声)".to_owned(),
            category: TuningCategory::IndonesianGamelan,
            description_zh: "爪哇甘美兰近均等五声斯伦德罗律制，每级步距约 235 至 245 音分，色彩明朗开阔。".to_owned(),
            period_cents: 1200.0,
            degrees: cents_degrees(&[235.0, 480.0, 725.0, 965.0, 1200.0]),
            degree_labels_zh: to_strings(&[
                "Barang (1)",
                "Gulu (2)",
                "Dada (3)",
                "Lima (5)",
                "Nem (6)",
            ]),
        },
        BuiltinTuningPresetId::BohlenPierce => {
            let tritave_cents = 1200.0 * 3.0_f64.log2();
            let mut degrees = Vec::with_capacity(13);
            for step in 1..13 {
                degrees.push(PitchInterval::Cents(tritave_cents * (step as f64) / 13.0));
            }
            degrees.push(PitchInterval::Ratio {
                numerator: 3,
                denominator: 1,
            });
            TuningScaleDefinition {
                id: "bohlen_pierce".to_owned(),
                name_zh: "博伦-皮尔斯三倍频律 (13-ED3)".to_owned(),
                category: TuningCategory::Experimental,
                description_zh: "以纯十二度 3/1（约 1901.96 音分）取代八度作为周期并十三等分的实验性非八度律制。".to_owned(),
                period_cents: tritave_cents,
                degrees,
                degree_labels_zh: to_strings(&[
                    "C", "C#", "D", "E", "F", "F#", "G", "H", "J", "A", "B", "B#", "C+",
                ]),
            }
        }
    }
}

fn build_edo(
    id: &str,
    name_zh: &str,
    description_zh: &str,
    divisions: usize,
    degree_labels_zh: Vec<String>,
) -> TuningScaleDefinition {
    TuningScaleDefinition {
        id: id.to_owned(),
        name_zh: name_zh.to_owned(),
        category: TuningCategory::EqualTemperament,
        description_zh: description_zh.to_owned(),
        period_cents: 1200.0,
        degrees: equal_octave_degrees(divisions),
        degree_labels_zh,
    }
}

fn equal_octave_degrees(divisions: usize) -> Vec<PitchInterval> {
    let mut degrees = Vec::with_capacity(divisions);
    for step in 1..divisions {
        degrees.push(PitchInterval::Cents(
            1200.0 * (step as f64) / (divisions as f64),
        ));
    }
    degrees.push(PitchInterval::Ratio {
        numerator: 2,
        denominator: 1,
    });
    degrees
}

fn ratio_degrees(ratios: &[(u64, u64)]) -> Vec<PitchInterval> {
    ratios
        .iter()
        .map(|&(numerator, denominator)| PitchInterval::Ratio {
            numerator,
            denominator,
        })
        .collect()
}

fn cents_degrees(values: &[f64]) -> Vec<PitchInterval> {
    values
        .iter()
        .map(|&value| {
            if (value - 1200.0).abs() <= 1e-12 {
                PitchInterval::Ratio {
                    numerator: 2,
                    denominator: 1,
                }
            } else {
                PitchInterval::Cents(value)
            }
        })
        .collect()
}

fn fold_octave(cents: f64) -> f64 {
    let wrapped = cents.rem_euclid(1200.0);
    if wrapped <= 1e-12 { 1200.0 } else { wrapped }
}

fn meantone_degrees(fifth_cents: f64) -> Vec<PitchInterval> {
    let fifth_steps: [i32; 11] = [7, 2, -3, 4, -1, 6, 1, 8, 3, -2, 5];
    let mut degrees = Vec::with_capacity(12);
    for steps in fifth_steps {
        degrees.push(PitchInterval::Cents(fold_octave(
            f64::from(steps) * fifth_cents,
        )));
    }
    degrees.push(PitchInterval::Ratio {
        numerator: 2,
        denominator: 1,
    });
    degrees
}

fn build_werckmeister_iii() -> TuningScaleDefinition {
    let pure_fifth = 1200.0 * 1.5_f64.log2();
    let pyth_comma = 1200.0 * (531_441.0_f64 / 524_288.0).log2();
    let quarter_p = pyth_comma / 4.0;

    let g = pure_fifth - quarter_p;
    let d = fold_octave(g + pure_fifth - quarter_p);
    let a = fold_octave(d + pure_fifth - quarter_p);
    let e = fold_octave(a + pure_fifth);
    let b = fold_octave(e + pure_fifth);
    let f_sharp = fold_octave(b + pure_fifth - quarter_p);
    let c_sharp = fold_octave(f_sharp + pure_fifth);
    let g_sharp = fold_octave(c_sharp + pure_fifth);
    let d_sharp = fold_octave(g_sharp + pure_fifth);
    let b_flat = fold_octave(d_sharp + pure_fifth);
    let f = fold_octave(b_flat + pure_fifth);

    TuningScaleDefinition {
        id: "werckmeister_iii".to_owned(),
        name_zh: "韦克迈斯特第三律 (Werckmeister III)".to_owned(),
        category: TuningCategory::HistoricalWellTemperament,
        description_zh: "德国巴洛克良律代表，将四个五度各收窄 1/4 毕达哥拉斯音差，所有大小调皆可演奏且各具调性色彩。".to_owned(),
        period_cents: 1200.0,
        degrees: cents_degrees(&[
            c_sharp, d, d_sharp, e, f, f_sharp, g, g_sharp, a, b_flat, b, 1200.0,
        ]),
        degree_labels_zh: western_12_labels(),
    }
}

fn build_kirnberger_iii() -> TuningScaleDefinition {
    let pure_fifth = 1200.0 * 1.5_f64.log2();
    let syntonic_comma = 1200.0 * (81.0_f64 / 80.0).log2();
    let pyth_comma = 1200.0 * (531_441.0_f64 / 524_288.0).log2();
    let schisma = pyth_comma - syntonic_comma;
    let quarter_s = syntonic_comma / 4.0;

    let g = pure_fifth - quarter_s;
    let d = fold_octave(g + pure_fifth - quarter_s);
    let a = fold_octave(d + pure_fifth - quarter_s);
    let e = fold_octave(a + pure_fifth - quarter_s);
    let b = fold_octave(e + pure_fifth);
    let f_sharp = fold_octave(b + pure_fifth);
    let c_sharp = fold_octave(f_sharp + pure_fifth - schisma);
    let g_sharp = fold_octave(c_sharp + pure_fifth);
    let d_sharp = fold_octave(g_sharp + pure_fifth);
    let b_flat = fold_octave(d_sharp + pure_fifth);
    let f = fold_octave(b_flat + pure_fifth);

    TuningScaleDefinition {
        id: "kirnberger_iii".to_owned(),
        name_zh: "基恩伯格第三律 (Kirnberger III)".to_owned(),
        category: TuningCategory::HistoricalWellTemperament,
        description_zh:
            "巴赫弟子基恩伯格创立的经典良律，保留 C-E 纯律大三度并将合成音差均分于四个五度。"
                .to_owned(),
        period_cents: 1200.0,
        degrees: cents_degrees(&[
            c_sharp, d, d_sharp, e, f, f_sharp, g, g_sharp, a, b_flat, b, 1200.0,
        ]),
        degree_labels_zh: western_12_labels(),
    }
}

fn build_vallotti() -> TuningScaleDefinition {
    let pure_fifth = 1200.0 * 1.5_f64.log2();
    let pyth_comma = 1200.0 * (531_441.0_f64 / 524_288.0).log2();
    let sixth_p = pyth_comma / 6.0;
    let tempered = pure_fifth - sixth_p;

    let g = tempered;
    let d = fold_octave(g + tempered);
    let a = fold_octave(d + tempered);
    let e = fold_octave(a + tempered);
    let b = fold_octave(e + tempered);
    let f_sharp = fold_octave(b + pure_fifth);
    let c_sharp = fold_octave(f_sharp + pure_fifth);
    let g_sharp = fold_octave(c_sharp + pure_fifth);
    let d_sharp = fold_octave(g_sharp + pure_fifth);
    let b_flat = fold_octave(d_sharp + pure_fifth);
    let f = fold_octave(b_flat + pure_fifth);

    TuningScaleDefinition {
        id: "vallotti".to_owned(),
        name_zh: "瓦洛蒂不平均律 (Vallotti)".to_owned(),
        category: TuningCategory::HistoricalWellTemperament,
        description_zh: "意大利巴洛克晚期对称良律，六个自然音五度各收窄 1/6 毕达哥拉斯音差，六个变化音五度保持纯净。".to_owned(),
        period_cents: 1200.0,
        degrees: cents_degrees(&[
            c_sharp, d, d_sharp, e, f, f_sharp, g, g_sharp, a, b_flat, b, 1200.0,
        ]),
        degree_labels_zh: western_12_labels(),
    }
}

fn build_young_1799() -> TuningScaleDefinition {
    let pure_fifth = 1200.0 * 1.5_f64.log2();
    let pyth_comma = 1200.0 * (531_441.0_f64 / 524_288.0).log2();
    let sixth_p = pyth_comma / 6.0;
    let tempered = pure_fifth - sixth_p;

    let g = tempered;
    let d = fold_octave(g + tempered);
    let a = fold_octave(d + tempered);
    let e = fold_octave(a + tempered);
    let b = fold_octave(e + tempered);
    let f_sharp = fold_octave(b + tempered);
    let c_sharp = fold_octave(f_sharp + pure_fifth);
    let g_sharp = fold_octave(c_sharp + pure_fifth);
    let d_sharp = fold_octave(g_sharp + pure_fifth);
    let b_flat = fold_octave(d_sharp + pure_fifth);
    let f = fold_octave(b_flat + pure_fifth);

    TuningScaleDefinition {
        id: "young_1799".to_owned(),
        name_zh: "托马斯·杨律 (Young 1799)".to_owned(),
        category: TuningCategory::HistoricalWellTemperament,
        description_zh:
            "古典时期物理学家托马斯·杨设计的良律方案，从 C 至 F# 六个五度均收窄 1/6 音差。"
                .to_owned(),
        period_cents: 1200.0,
        degrees: cents_degrees(&[
            c_sharp, d, d_sharp, e, f, f_sharp, g, g_sharp, a, b_flat, b, 1200.0,
        ]),
        degree_labels_zh: western_12_labels(),
    }
}

fn western_12_labels() -> Vec<String> {
    to_strings(&[
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ])
}

fn chinese_12_lu_labels() -> Vec<String> {
    to_strings(&[
        "黄钟", "大吕", "太簇", "夹钟", "姑洗", "仲吕", "蕤宾", "林钟", "夷则", "南吕", "无射",
        "应钟",
    ])
}

fn numbered_degree_labels(count: usize) -> Vec<String> {
    (0..count).map(|idx| format!("第{idx}级")).collect()
}

fn to_strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|&item| item.to_owned()).collect()
}
