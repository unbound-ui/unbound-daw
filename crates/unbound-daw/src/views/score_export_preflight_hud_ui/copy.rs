pub const COPY_HUD_TITLE: &str = "乐谱矢量导出合规预检与分谱页眉";
pub const COPY_HUD_SUBTITLE: &str = "单源出版配置预检、版心装订线校验与分谱页眉实时预览";
pub const COPY_ACC_ROOT: &str = "乐谱矢量导出合规预检与分谱页眉视图";
pub const COPY_ACC_CANVAS: &str = "乐谱导出预检与页眉绘制画布";

pub const COPY_STATUS_PASS: &str = "合规通过";
pub const COPY_STATUS_WARNING: &str = "建议核查";
pub const COPY_STATUS_BLOCKER: &str = "存在阻断项";
pub const COPY_EXPORT_READY: &str = "可安全执行矢量导出";
pub const COPY_EXPORT_BLOCKED: &str = "请先修复阻断项后再导出";

pub const COPY_SECTION_PART_HEADER: &str = "分谱页眉预览";
pub const COPY_SECTION_PREFLIGHT: &str = "导出合规预检项";
pub const COPY_SECTION_PAGE_WIREFRAME: &str = "版心与奇偶装订线";
pub const COPY_SECTION_SUMMARY: &str = "出版汇总";

pub const COPY_MODE_FULL_SCORE: &str = "总谱模式";
pub const COPY_MODE_EXTRACTED_PART: &str = "分谱模式";
pub const COPY_HIDE_EMPTY_ON: &str = "已隐藏空谱表";
pub const COPY_HIDE_EMPTY_OFF: &str = "显示全部谱表";

pub const COPY_PAGE_ODD: &str = "奇数页（装订线居左）";
pub const COPY_PAGE_EVEN: &str = "偶数页（装订线居右）";

pub const COPY_FORMAT_PDF: &str = "矢量便携文档一点四";
pub const COPY_FORMAT_SVG: &str = "多页矢量图形一点一";
pub const COPY_FORMAT_MUSICXML: &str = "音乐交换标记四点零";

pub const COPY_PAPER_A4: &str = "标准四号纸";
pub const COPY_PAPER_A3: &str = "标准三号纸";
pub const COPY_PAPER_LETTER: &str = "美式信纸";
pub const COPY_PAPER_TABLOID: &str = "美式小报";
pub const COPY_PAPER_B4: &str = "国际四号纸";

pub const COPY_ORIENT_PORTRAIT: &str = "纵向";
pub const COPY_ORIENT_LANDSCAPE: &str = "横向";

pub const COPY_CLEF_TREBLE: &str = "高音谱号";
pub const COPY_CLEF_BASS: &str = "低音谱号";
pub const COPY_CLEF_ALTO: &str = "中音谱号";
pub const COPY_CLEF_TENOR: &str = "次中音谱号";
pub const COPY_CLEF_PERCUSSION: &str = "打击乐谱号";

pub const COPY_CHECK_MARGINS: &str = "版心与装订线余量";
pub const COPY_CHECK_STAFF_SPACE: &str = "五线谱线距范围";
pub const COPY_CHECK_TEMPO: &str = "速度标记范围";
pub const COPY_CHECK_NOTEHEAD_COLLISION: &str = "符头与升降号零重叠";
pub const COPY_CHECK_LYRIC_GAP: &str = "歌词音节最小间距";
pub const COPY_CHECK_BEAM_SLOPE: &str = "符杠斜率钳位";
pub const COPY_CHECK_FILENAME_SAFE: &str = "分谱文件名安全守卫";
pub const COPY_CHECK_VECTOR_STRUCTURE: &str = "矢量交叉引用与良构标记";

pub const COPY_ERR_MARGIN_INVALID: &str = "边距或装订线数值非法或超出纸张尺寸";
pub const COPY_ERR_STAFF_SPACE_RANGE: &str = "线距必须在零点八至三点五毫米之间";
pub const COPY_ERR_TEMPO_RANGE: &str = "速度标记必须在每分钟二十至三百二十拍之间";
pub const COPY_ERR_FILENAME_UNSAFE: &str = "分谱文件名包含路径分隔符或系统保留名";
pub const COPY_ERR_VECTOR_INVALID: &str = "矢量输出结构校验未通过";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_STATUS_PASS,
    COPY_STATUS_WARNING,
    COPY_STATUS_BLOCKER,
    COPY_EXPORT_READY,
    COPY_EXPORT_BLOCKED,
    COPY_SECTION_PART_HEADER,
    COPY_SECTION_PREFLIGHT,
    COPY_SECTION_PAGE_WIREFRAME,
    COPY_SECTION_SUMMARY,
    COPY_MODE_FULL_SCORE,
    COPY_MODE_EXTRACTED_PART,
    COPY_HIDE_EMPTY_ON,
    COPY_HIDE_EMPTY_OFF,
    COPY_PAGE_ODD,
    COPY_PAGE_EVEN,
    COPY_FORMAT_PDF,
    COPY_FORMAT_SVG,
    COPY_FORMAT_MUSICXML,
    COPY_PAPER_A4,
    COPY_PAPER_A3,
    COPY_PAPER_LETTER,
    COPY_PAPER_TABLOID,
    COPY_PAPER_B4,
    COPY_ORIENT_PORTRAIT,
    COPY_ORIENT_LANDSCAPE,
    COPY_CLEF_TREBLE,
    COPY_CLEF_BASS,
    COPY_CLEF_ALTO,
    COPY_CLEF_TENOR,
    COPY_CLEF_PERCUSSION,
    COPY_CHECK_MARGINS,
    COPY_CHECK_STAFF_SPACE,
    COPY_CHECK_TEMPO,
    COPY_CHECK_NOTEHEAD_COLLISION,
    COPY_CHECK_LYRIC_GAP,
    COPY_CHECK_BEAM_SLOPE,
    COPY_CHECK_FILENAME_SAFE,
    COPY_CHECK_VECTOR_STRUCTURE,
    COPY_ERR_MARGIN_INVALID,
    COPY_ERR_STAFF_SPACE_RANGE,
    COPY_ERR_TEMPO_RANGE,
    COPY_ERR_FILENAME_UNSAFE,
    COPY_ERR_VECTOR_INVALID,
];

#[must_use]
pub fn format_page_badge(page_index: u16, total_pages: u16, odd_page: bool) -> String {
    let side = if odd_page { "奇" } else { "偶" };
    format!("第 {page_index}/{total_pages} 页 · {side}")
}

#[must_use]
pub fn format_transpose_label(semitones: i8) -> String {
    if semitones == 0 {
        "实音记谱".to_string()
    } else if semitones > 0 {
        format!("移调 +{semitones} 半音")
    } else {
        format!("移调 {semitones} 半音")
    }
}

#[must_use]
pub fn format_tempo_label(bpm: u16) -> String {
    format!("每分钟 {bpm} 拍")
}

#[must_use]
pub fn format_gutter_label(gutter_mm: f32) -> String {
    format!("装订线 {gutter_mm:.1} 毫米")
}

#[must_use]
pub fn format_staff_space_label(staff_space_mm: f32) -> String {
    format!("线距 {staff_space_mm:.2} 毫米")
}

#[must_use]
pub fn format_summary_line(
    total_pages: u16,
    folded_rest_bars: u16,
    pass_count: usize,
    warn_count: usize,
    block_count: usize,
) -> String {
    format!(
        "共 {total_pages} 页 · 折叠休止 {folded_rest_bars} 小节 · 通过 {pass_count} / 提醒 {warn_count} / 阻断 {block_count}"
    )
}
