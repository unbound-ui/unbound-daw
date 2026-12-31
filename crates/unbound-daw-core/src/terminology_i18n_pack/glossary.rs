use std::collections::{BTreeMap, BTreeSet};

use crate::terminology_i18n_pack::locale::{LocaleTag, TermDomain};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TermEntry {
    pub key: String,
    pub domain: TermDomain,
    pub translations: BTreeMap<LocaleTag, String>,
    pub forbidden_variants: BTreeMap<LocaleTag, Vec<String>>,
    pub placeholders: BTreeSet<String>,
    pub context_note: String,
}

fn insert_entry(
    map: &mut BTreeMap<String, TermEntry>,
    key: &str,
    domain: TermDomain,
    translations: [(LocaleTag, &str); 5],
    forbidden: &[(LocaleTag, &[&str])],
    placeholders: &[&str],
    context_note: &str,
) {
    let mut trans_map = BTreeMap::new();
    for (locale, text) in translations {
        trans_map.insert(locale, text.to_owned());
    }

    let mut forbidden_map = BTreeMap::new();
    for (locale, variants) in forbidden {
        let list = variants.iter().map(|v| (*v).to_owned()).collect();
        forbidden_map.insert(*locale, list);
    }

    let placeholder_set = placeholders.iter().map(|p| (*p).to_owned()).collect();

    map.insert(
        key.to_owned(),
        TermEntry {
            key: key.to_owned(),
            domain,
            translations: trans_map,
            forbidden_variants: forbidden_map,
            placeholders: placeholder_set,
            context_note: context_note.to_owned(),
        },
    );
}

pub fn default_zh_cn_glossary() -> BTreeMap<String, TermEntry> {
    default_glossary()
}

pub fn default_glossary() -> BTreeMap<String, TermEntry> {
    let mut entries = BTreeMap::new();

    insert_entry(
        &mut entries,
        "transport.playhead_position",
        TermDomain::Transport,
        [
            (LocaleTag::ZhCn, "播放头位置：{bar} 小节 {beat} 拍"),
            (LocaleTag::ZhTw, "播放頭位置：{bar} 小節 {beat} 拍"),
            (LocaleTag::EnUs, "Playhead at bar {bar}, beat {beat}"),
            (LocaleTag::JaJp, "再生ヘッド位置：{bar} 小節 {beat} 拍"),
            (
                LocaleTag::DeDe,
                "Abspielkopf bei Takt {bar}, Zählzeit {beat}",
            ),
        ],
        &[(LocaleTag::ZhCn, &["游标位置", "走针位置"])],
        &["bar", "beat"],
        "时间轴当前播放头坐标展示",
    );

    insert_entry(
        &mut entries,
        "transport.metronome_count_in",
        TermDomain::Transport,
        [
            (LocaleTag::ZhCn, "节拍器预备拍：{bars} 小节"),
            (LocaleTag::ZhTw, "節拍器預備拍：{bars} 小節"),
            (LocaleTag::EnUs, "Metronome count-in: {bars} bars"),
            (LocaleTag::JaJp, "メトロノームカウントイン：{bars} 小節"),
            (LocaleTag::DeDe, "Metronom-Einzähler: {bars} Takte"),
        ],
        &[(LocaleTag::ZhCn, &["倒数拍", "打拍器"])],
        &["bars"],
        "录音启动前的节拍器预备拍长度",
    );

    insert_entry(
        &mut entries,
        "mixer.send_pre_fader",
        TermDomain::Mixer,
        [
            (LocaleTag::ZhCn, "推子前发送"),
            (LocaleTag::ZhTw, "推桿前傳送"),
            (LocaleTag::EnUs, "Pre-Fader Send"),
            (LocaleTag::JaJp, "プリフェーダーセンド"),
            (LocaleTag::DeDe, "Pre-Fader-Send"),
        ],
        &[(LocaleTag::ZhCn, &["滑块前输出", "推子前传出"])],
        &[],
        "调音台通道在音量推子之前的辅助发送路由",
    );

    insert_entry(
        &mut entries,
        "mixer.gain_staging",
        TermDomain::Mixer,
        [
            (LocaleTag::ZhCn, "增益分级：{db} dB"),
            (LocaleTag::ZhTw, "增益分級：{db} dB"),
            (LocaleTag::EnUs, "Gain staging: {db} dB"),
            (LocaleTag::JaJp, "ゲインステージング：{db} dB"),
            (LocaleTag::DeDe, "Gain-Staging: {db} dB"),
        ],
        &[(LocaleTag::ZhCn, &["放大分级", "音量阶梯"])],
        &["db"],
        "混音链路上各级节点的电平余量控制",
    );

    insert_entry(
        &mut entries,
        "automation.touch_mode",
        TermDomain::Automation,
        [
            (LocaleTag::ZhCn, "触摸自动化模式"),
            (LocaleTag::ZhTw, "觸控自動化模式"),
            (LocaleTag::EnUs, "Touch Automation Mode"),
            (LocaleTag::JaJp, "タッチオートメーションモード"),
            (LocaleTag::DeDe, "Touch-Automationsmodus"),
        ],
        &[(LocaleTag::ZhCn, &["碰触自动模式"])],
        &[],
        "仅在操作参数期间写入自动化并在松手后回归原值",
    );

    insert_entry(
        &mut entries,
        "automation.curve_tension",
        TermDomain::Automation,
        [
            (LocaleTag::ZhCn, "包络曲线张力：{value}%"),
            (LocaleTag::ZhTw, "包絡曲線張力：{value}%"),
            (LocaleTag::EnUs, "Automation curve tension: {value}%"),
            (LocaleTag::JaJp, "オートメーションカーブ張力：{value}%"),
            (LocaleTag::DeDe, "Automationskurven-Spannung: {value}%"),
        ],
        &[(LocaleTag::ZhCn, &["自动线弯曲度"])],
        &["value"],
        "自动化节点之间的曲线弯曲系数",
    );

    insert_entry(
        &mut entries,
        "midi.quantize_grid",
        TermDomain::Midi,
        [
            (LocaleTag::ZhCn, "量化网格：{grid}"),
            (LocaleTag::ZhTw, "量化格線：{grid}"),
            (LocaleTag::EnUs, "Quantize grid: {grid}"),
            (LocaleTag::JaJp, "クオンタイズグリッド：{grid}"),
            (LocaleTag::DeDe, "Quantisierungsraster: {grid}"),
        ],
        &[(LocaleTag::ZhCn, &["对齐格子", "吸附方格"])],
        &["grid"],
        "MIDI 音符时值量化对齐的节奏分辨率",
    );

    insert_entry(
        &mut entries,
        "midi.velocity_curve",
        TermDomain::Midi,
        [
            (LocaleTag::ZhCn, "力度曲线"),
            (LocaleTag::ZhTw, "力度曲線"),
            (LocaleTag::EnUs, "Velocity Curve"),
            (LocaleTag::JaJp, "ベロシティカーブ"),
            (LocaleTag::DeDe, "Anschlagdynamik-Kurve"),
        ],
        &[(LocaleTag::ZhCn, &["速度曲线", "按键速度图"])],
        &[],
        "键盘输入力度到 MIDI 力度值的映射曲线",
    );

    insert_entry(
        &mut entries,
        "synthesis.wavetable_morph",
        TermDomain::Synthesis,
        [
            (LocaleTag::ZhCn, "波表变形位置：{pos}%"),
            (LocaleTag::ZhTw, "波表變形位置：{pos}%"),
            (LocaleTag::EnUs, "Wavetable morph position: {pos}%"),
            (LocaleTag::JaJp, "ウェーブテーブルモーフィング：{pos}%"),
            (LocaleTag::DeDe, "Wavetable-Morph-Position: {pos}%"),
        ],
        &[(LocaleTag::ZhCn, &["波形表扭曲"])],
        &["pos"],
        "波表振荡器在帧序列中的插值扫描位置",
    );

    insert_entry(
        &mut entries,
        "synthesis.envelope_adsr",
        TermDomain::Synthesis,
        [
            (LocaleTag::ZhCn, "包络发生器（起音/衰减/保持/释音）"),
            (LocaleTag::ZhTw, "包絡產生器（起音/衰減/持續/釋音）"),
            (LocaleTag::EnUs, "Envelope Generator (ADSR)"),
            (LocaleTag::JaJp, "エンベロープジェネレーター（ADSR）"),
            (LocaleTag::DeDe, "Hüllkurvengenerator (ADSR)"),
        ],
        &[(LocaleTag::ZhCn, &["音量包扎器"])],
        &[],
        "控制振幅或滤波器随时间变化的四段包络",
    );

    insert_entry(
        &mut entries,
        "spatial_audio.binaural_pan",
        TermDomain::SpatialAudio,
        [
            (LocaleTag::ZhCn, "双耳空间声像：方位 {azimuth}°"),
            (LocaleTag::ZhTw, "雙耳空間聲像：方位 {azimuth}°"),
            (LocaleTag::EnUs, "Binaural pan: azimuth {azimuth}°"),
            (LocaleTag::JaJp, "バイノーラルパン：方位角 {azimuth}°"),
            (LocaleTag::DeDe, "Binaurales Panning: Azimut {azimuth}°"),
        ],
        &[(LocaleTag::ZhCn, &["双耳平移", "左右声道挪移"])],
        &["azimuth"],
        "面向耳机监听的 HRTF 空间定位方位角",
    );

    insert_entry(
        &mut entries,
        "spatial_audio.ambisonics_bed",
        TermDomain::SpatialAudio,
        [
            (LocaleTag::ZhCn, "环境声场床轨（Ambisonics）"),
            (LocaleTag::ZhTw, "環境聲場床軌（Ambisonics）"),
            (LocaleTag::EnUs, "Ambisonics Bed Track"),
            (LocaleTag::JaJp, "アンビソニックスベッドトラック"),
            (LocaleTag::DeDe, "Ambisonics-Bed-Spur"),
        ],
        &[(LocaleTag::ZhCn, &["环绕声床单轨"])],
        &[],
        "承载沉浸式背景声场的高阶声场总线轨道",
    );

    insert_entry(
        &mut entries,
        "mastering.integrated_loudness",
        TermDomain::Mastering,
        [
            (LocaleTag::ZhCn, "综合响度：{lufs} LUFS"),
            (LocaleTag::ZhTw, "綜合響度：{lufs} LUFS"),
            (LocaleTag::EnUs, "Integrated loudness: {lufs} LUFS"),
            (LocaleTag::JaJp, "インテグレーテッドラウドネス：{lufs} LUFS"),
            (LocaleTag::DeDe, "Integrierte Lautheit: {lufs} LUFS"),
        ],
        &[(LocaleTag::ZhCn, &["平均音量响度", "总分贝响度"])],
        &["lufs"],
        "符合 ITU-R BS.1770 标准的整曲综合响度指标",
    );

    insert_entry(
        &mut entries,
        "mastering.true_peak_ceiling",
        TermDomain::Mastering,
        [
            (LocaleTag::ZhCn, "真实峰值上限：{dbtp} dBTP"),
            (LocaleTag::ZhTw, "真實峰值上限：{dbtp} dBTP"),
            (LocaleTag::EnUs, "True peak ceiling: {dbtp} dBTP"),
            (LocaleTag::JaJp, "トゥルーピーク上限：{dbtp} dBTP"),
            (LocaleTag::DeDe, "True-Peak-Grenze: {dbtp} dBTP"),
        ],
        &[(LocaleTag::ZhCn, &["采样间天花板", "真峰值顶棚"])],
        &["dbtp"],
        "过采样重建后的母带限制器峰值上限",
    );

    insert_entry(
        &mut entries,
        "education.checkpoint_progress",
        TermDomain::Education,
        [
            (LocaleTag::ZhCn, "课程检查点：{done}/{total} 已完成"),
            (LocaleTag::ZhTw, "課程檢查點：{done}/{total} 已完成"),
            (
                LocaleTag::EnUs,
                "Lesson checkpoints: {done}/{total} completed",
            ),
            (
                LocaleTag::JaJp,
                "レッスンチェックポイント：{done}/{total} 完了",
            ),
            (
                LocaleTag::DeDe,
                "Lektions-Checkpoints: {done}/{total} abgeschlossen",
            ),
        ],
        &[(LocaleTag::ZhCn, &["关卡存档点"])],
        &["done", "total"],
        "互动教学课程中的当前任务完成进度",
    );

    insert_entry(
        &mut entries,
        "education.guided_hint",
        TermDomain::Education,
        [
            (LocaleTag::ZhCn, "引导提示：请先尝试调整当前轨道参数"),
            (LocaleTag::ZhTw, "引導提示：請先嘗試調整目前軌道參數"),
            (
                LocaleTag::EnUs,
                "Guided hint: try adjusting the current track parameter first",
            ),
            (
                LocaleTag::JaJp,
                "ガイドヒント：まず現在のトラックパラメーターを調整してください",
            ),
            (
                LocaleTag::DeDe,
                "Hinweis: Passen Sie zuerst den aktuellen Spurparameter an",
            ),
        ],
        &[(LocaleTag::ZhCn, &["答案剧透"])],
        &[],
        "教学引导浮层中的渐进式提示文案",
    );

    entries
}

pub fn entries_in_domain(
    entries: &BTreeMap<String, TermEntry>,
    domain: TermDomain,
) -> Vec<&TermEntry> {
    entries
        .values()
        .filter(|entry| entry.domain == domain)
        .collect()
}
