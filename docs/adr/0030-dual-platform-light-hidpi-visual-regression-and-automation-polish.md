# 0030：Epoch 5 双平台浅色与 HiDPI 视觉回归、自动化交互增强、音色匹配频谱条与看板自动化

**Status**: accepted

我们决定在 Epoch 5（Milestone `#15`：`E5-desktop-waveform-shortcuts-visual`，关联 Spec `#120`，规划基线 `#1#issuecomment-8119700969`）系统性收口 Epoch 4 独立视觉与声学裁判移交的全部四项视觉与体验精修（**J5-1 ~ J5-4**）：（1）补齐自动化曲线、音色匹配面板、崩溃恢复横幅 3 个核心场景的**浅色主题（Light）高对比度配色**与 **125%/150% HiDPI 缩放自适应**双平台回归（`J5-1`）；（2）升级时间轴自动化曲线的**随动数值胶囊**、**指数段曲线张力手柄**与**多轨/多曲线叠层非激活虚线区分度**（`J5-2`）；（3）在音色匹配面板新增**“参考音 vs 候选音”紧凑频谱对比条与分项匹配度条（音高/明亮度/响度）**，并落地 **`< 1100px` 窄视口崩溃恢复横幅三按钮（立即恢复/保留备份/忽略）双行防挤压排版**（`J5-3`）；（4）在 Wave 2 打通由 `.github/visual-manifest.toml` 单一事实源自动生成看板描述，并在 MP4 录制脚手架关键状态切换后强制追加 **`200ms` 驻留帧**（`J5-4`）。全流程保持零 `[skip-visual]` 豁免，须通过 Linux Lavapipe 与 Windows 2025 VDD 双平台真机实拍验收。

## Context

Epoch 4 双平台实拍（视觉看板 `#119`，异常数 `0`）验证了自动化曲线、音色匹配与崩溃恢复三大新场景在默认 `1280×800` 深色主题下的功能闭环，但独立视觉与声学裁判（`#1#issuecomment-8119368026`）指出了四类面向真实制作人日常使用的精致度缺口（`J5-1..J5-4`）：

1. **J5-1（浅色主题与 HiDPI 回归空白）**：`.github/visual-scenarios/epoch4-workspace.json` 中仅 `timeline_pad_cyan_align` 覆盖了 `["dark", "light"]`，而 `timeline_automation_curve`、`sound_match_panel_ready`、`autosave_recovery_banner` 均仅在 `dark` 100% DPI 下实拍；且当前 `views/timeline/automation.rs` 直接使用 `Token::WARNING` / `Token::ACCENT` 与半透明白点，在浅色背景下与亮色网格/片段对比度偏弱；125%/150% HiDPI 缩放下部分固定像素宽度容器（如 `240.0px` 进度条、`60.0px` 数值气泡、恢复横幅单行按钮）存在文字截断或溢出风险。
2. **J5-2（自动化曲线精细交互与多轨可读性不足）**：
   - 现有 `views/timeline/automation.rs` 仅在关键帧被选中或拖拽时于固定偏移 `(px + 8.0, py - 16.0)` 渲染 `60×15px` 静态框，未支持悬停即时预览与四边防溢出避让；
   - `AutomationCurve::Exponential { tension }` 已在核心模型与求值函数 `evaluate_automation_segment` 中支持 `tension ∈ [-1.0, 1.0]`，但桌面画布尚无中点张力手柄，制作人无法直观弯折曲线；
   - 多条自动化曲线或非激活轨曲线同屏叠层时均以实线（`opacity: 0.92`）绘制，激活曲线与背景参照曲线缺乏清晰的视觉层级区分。
3. **J5-3（音色匹配信息密度与窄视口恢复横幅排版缺口）**：
   - `views/audio_to_patch.rs` 当前仅展示总进度条、总残差与总匹配度百分比，制作人无法直观判断候选音色与参考音在频谱分布、音高、明亮度与响度维度的具体偏差；
   - `views/layout.rs` 中的 `build_recovery_banner` 当前仅渲染了「恢复工程」与「忽略」两枚按钮且采用强制单行容器，缺少控制面已支持的「保留备份」（`RecoveryAction::KeepBackup`）桌面按钮，且在 `< 1100px` 窄视口下长工程名叠加三按钮必然发生挤压裁切。
4. **J5-4（看板文案手工漂移与 MP4 瞬态切换过快）**：
   - 看板文案若靠人工撰写同步，容易出现 `J1`/`J4` 编号或场景描述与 `.github/visual-manifest.toml` 不一致的笔误；
   - MP4 动态流程录屏中，连续状态切换（如 A/B 切换、应用/回滚、自动化点变更）在 15–20fps 下若缺少驻留帧，审阅者难以看清每个关键瞬态的 UI 反馈。

## Decision

### 1. J5-1：3 大核心场景浅色主题高对比度配色与 125%/150% HiDPI 适配（Wave 1C + Wave 2）

1. **浅色主题高对比度专用色板（确保文字、曲线与边框对比度 `>= 4.5:1`）**：
   - **自动化曲线（`views/timeline/automation.rs`）**：引入主题感知绘制函数 `automation_curve_draw_color(is_selected: bool, is_dark: bool) -> Draw2dColor`：
     - 深色主题：激活曲线暖琥珀高亮 `rgba(0.98, 0.72, 0.22, 1.0)`，非激活曲线低饱和冷青灰 `rgba(0.42, 0.72, 0.80, 0.55)`；
     - 浅色主题：激活曲线深焦橙/绛琥珀 `rgba(0.76, 0.34, 0.04, 1.0)`（搭配深色描边与高对比白底数值胶囊），非激活曲线深板岩青 `rgba(0.18, 0.44, 0.54, 0.62)`，避免亮底白字或浅黄线发虚；
   - **音色匹配面板（`views/audio_to_patch.rs`）**：进度条、频谱对比柱与分项匹配条统一按 `is_dark` 区分浅色高对比色值（参考音深板岩蓝 `rgba(0.18, 0.42, 0.68, 0.88)` vs 候选音深翠绿 `rgba(0.08, 0.56, 0.36, 0.92)`）；
   - **崩溃恢复横幅（`views/layout/recovery.rs`）**：浅色主题使用柔和暖底 + 深琥珀边框与高对比深色正文，三按钮层级分明（`Primary` / `Secondary` / `Subtle`）。
2. **125% / 150% HiDPI 缩放自适应约束**：
   - 在 `views/layout/state.rs` 新增 `HiDpiLayoutMetrics::for_scale(scale_factor: f32)`，对逻辑视口宽度（如 `1920/1.25 = 1536`、`1920/1.5 = 1280`、`1280/1.25 = 1024`）统一应用弹性宽度分配；
   - 取消关键控件对超大固定像素宽度的硬假设（如音色匹配进度条宽度改为按可用区夹紧 `[140.0, 240.0]`、数值胶囊宽度按格式化字符串字宽动态计算 `compute_capsule_width_px(label)`），确保 125% 与 150% HiDPI 下零文字截断、零按钮裁切、零重叠。

### 2. J5-2：自动化曲线随动数值胶囊、张力手柄与多轨虚线区分度（Wave 1C）

1. **悬停/拖拽随动数值胶囊（`views/timeline/automation.rs` + `views/viewmodel/automation.rs`）**：
   - 在 `AutomationOverlayState` 新增 `hovered_point: Option<(AutomationLaneId, AutomationPointId)>` 与 `hovered_tension_segment: Option<(AutomationLaneId, AutomationPointId)>`；
   - 悬停或拖拽关键帧时，在节点旁渲染随动圆角数值胶囊（动态宽度 + 文本精确居中，展示如 `-3.2 dB`、`L25`、`2.4 kHz` 或张力值 `张力 +0.35`）；
   - 实现四边避让算法 `clamp_capsule_rect(anchor, size, canvas_bounds, ruler_h)`：靠近右缘时自动翻转至节点左侧，靠近顶栏标尺时自动翻转至节点下方，杜绝胶囊被画布边缘裁切。
2. **指数段曲线张力手柄（`views/timeline/{automation,hit_test}.rs` + `views/viewmodel/automation.rs`）**：
   - 对当前激活曲线的每个非阶梯（`Linear` / `Exponential`）相邻关键帧段，在屏幕横坐标中点 `mid_x = (ax + bx) * 0.5` 且段宽 `>= 28.0px` 时，于曲线中点位置绘制菱形张力手柄（半径 `4.5px`，悬停/拖拽态 `5.5px` 高亮描边）；
   - `hit_test_automation_tension_handle` 优先识别中点手柄；纵向拖拽手柄更新 `TransientAutomationTensionDrag`，将垂直像素位移单调映射至 `tension ∈ [-1.0, 1.0]`（实时触发 `DirtyFlags::PAINT` 并显示 `张力 ±0.XX` 随动胶囊），释放时提交单笔 `Command::UpsertAutomationPoint`（将左端点曲线设为 `AutomationCurve::Exponential { tension }`，当 `|tension| < 0.03` 时自动吸附回 `AutomationCurve::Linear`）。
3. **多轨/多曲线叠层非激活虚线区分度**：
   - 激活曲线保持 `2.0px` 实线高亮 + 完整圆形关键帧与张力手柄；
   - 非激活曲线（同轨次要曲线或其他未选中轨道的叠加曲线）通过纯几何分段器 `push_dashed_polyline(cmds, &pts, dash_px = 6.0, gap_px = 4.0, color, width = 1.25, opacity = 0.55)` 绘制低饱和虚线，且关键帧缩小为 `2.5px` 低对比参考点，并严格受 `MAX_FRAME_PRIMITIVES_BUDGET` 上限保护。

### 3. J5-3：音色匹配紧凑频谱/分项条与 `< 1100px` 窄视口恢复横幅（Wave 1C）

1. **音色匹配面板“参考音 vs 候选音”紧凑频谱与分项匹配度条（`views/audio_to_patch.rs`）**：
   - 在寻优进度行下方新增紧凑双栏可视化区（纯原生 `Draw2dCommand` 画布，高度 `44px`，支持深浅双主题与 HiDPI）：
     - **左侧紧凑频谱对比条**：6–8 频带并排双柱（参考音柱与候选音柱紧邻对比，展示低/中低/中/中高/高/超高频段能量贴合度）；消费 Wave 0 在 `AudioToPatchCandidateView` 新增的可选 `reference_band_levels` / `candidate_band_levels`（若快照未提供则按特征摘要或均匀占位安全降级，零 panic）；
     - **右侧三项分项匹配度条**：紧凑水平进度条分别展示 **「音高」**、**「明亮度」**、**「响度」** 匹配百分比（`pitch_match_pct` / `brightness_match_pct` / `loudness_match_pct`，缺省时按总匹配度平滑派生回退），全部中文自然标签，零 `[ui_copy]` 违规。
2. **`< 1100px` 窄视口崩溃恢复横幅三按钮排版（`views/layout/recovery.rs`）**：
   - 常量阈值 `RECOVERY_BANNER_NARROW_WIDTH_PX: f32 = 1100.0`；
   - 完整补齐三个交互按钮：**「立即恢复」**（`RecoveryAction::Recover`，`Primary`）、**「保留备份」**（`RecoveryAction::KeepBackup`，`Secondary`）、**「忽略」**（`RecoveryAction::Discard`，`Subtle`），按钮组固定 `gap(6.0)`；
   - **宽视口（`viewport_width >= 1100.0`）**：单行水平排布（左侧摘要文案 `flex_grow(1.0)` + 右侧三按钮组）；
   - **窄视口（`viewport_width < 1100.0`，含 `1024×768` 或 125%/150% HiDPI 逻辑窄屏）**：自动切换为双行紧凑垂直容器（上行摘要文案支持截断省略 + 下行三按钮组独立一行、间距 `>= 6.0px`），并由无头集成测试硬断言三按钮边界无重叠、无右缘裁切。

### 4. J5-4：Manifest 单一事实源看板描述生成与 MP4 `200ms` 驻留帧（Wave 2）

1. **看板描述由 `.github/visual-manifest.toml` 自动生成**：
   - 在 Wave 2 视觉交付/看板更新脚本中，严格解析 `.github/visual-manifest.toml` 的 `[[visual_boards]]`、`[[surfaces]]`、`states[].{id, description}` 与 `flows[].{id, description}` 作为唯一真源，自动渲染看板各场景标题与说明段落，禁止在看板模板中手写重复场景编号或说明，彻底杜绝类似 Epoch 4 手工 `J1`/`J4` 编号笔误。
2. **MP4 关键状态切换 `200ms` 驻留帧保障**：
   - 在 `.github/visual-scenarios/epoch5-workspace.json` 与录屏驱动脚手架中，为每个 `flows[].steps` 中的关键 `control` 状态切换动作引入统一驻留约束（默认 `dwellMs: 200`，或在动作后自动插入 `>= 200ms` 帧驻留采样）；
   - 在 `.github/visual-scenarios/check-visual-coverage.mjs` 增补静态门禁断言：校验 `epoch5-workspace.json` 中所有关键状态切换步骤均满足 `>= 200ms` 驻留窗口，且所有 `states` / `flows` ID 与 `.github/visual-manifest.toml` 1-to-1 对齐。

### 5. Wave 2 双平台无豁免视觉实拍矩阵与活体战争迷雾红线

- **活体战争迷雾强制保持**：
  1. `crates/unbound-daw/src/main.rs` 永久保留 `.with_desktop_startup_warmup(false)`；
  2. 控制面固定 `--ctl --ctl-http --ctl-no-auth`，Windows 侧本地 HTTP 严格串行排队（`enqueueHttp` + `Connection: close`）；
  3. Linux 无头实拍环境必须安装 `fonts-noto-cjk`。
- **双平台（Linux Lavapipe `ubuntu-24.04` + Windows 2025 VDD `windows-2025`）零 `[skip-visual]` 新增实拍矩阵（`.github/visual-scenarios/epoch5-workspace.json`）**：

| 场景 ID | 媒体 | 主题 / 视口 / DPI | 验收覆盖点 |
| :--- | :---: | :---: | :--- |
| `automation_light_hidpi` | WebP | `light` · 125% & 150% HiDPI | **J5-1 + J5-2**：浅色高对比自动化曲线、随动数值胶囊避让、指数段张力菱形手柄、多轨非激活低饱和虚线 |
| `sound_match_light_spectrum` | WebP | `dark`, `light` · 100% & 125% HiDPI | **J5-1 + J5-3**：音色匹配浅色高对比度、“参考音 vs 候选音”紧凑双柱频谱条与音高/明亮度/响度分项匹配条 |
| `recovery_banner_narrow_light` | WebP | `light` · `< 1100px`（`1024×768`）& 125% HiDPI | **J5-1 + J5-3**：窄视口崩溃恢复横幅双行折行与「立即恢复 / 保留备份 / 忽略」三按钮零挤压、零裁切 |
| `timeline_audio_waveform` | WebP | `dark`, `light` | **A5-2 UI**：音频轨对称波形包络、起止裁剪边缘高亮与淡入/淡出斜坡 |
| `midi_record_armed_loopback` | WebP | `dark` | **A5-1 UI**：音轨头录谱武装态、MIDI 输入端口选择器、预备拍倒计时与输入脉冲反馈 |
| `daw_e5_waveform_midi_polish_flow` | MP4 | `dark`（关键切换 `>= 200ms` 驻留帧） | **J5-2 + J5-4 + A5-1..A5-4**：波形导入裁剪 → 自动化拖拽数值胶囊与张力手柄调节 → 虚拟回环 MIDI 录谱 → 快捷键操作 → WAV 导出声学闭环 |

## Considered Options

- **仅在深色主题下微调参数，将浅色与 HiDPI 推迟至 Epoch 6**：会导致 `J5-1` 长期遗留，且浅色/HiDPI 下文字与曲线对比度缺陷在日常桌面使用中影响显著；在 Epoch 5 一次性纳入双平台无豁免实拍矩阵成本最低。
- **采用第三方 SVG/图表库绘制音色匹配频谱条与自动化虚线**：违背纯 Rust + 原生 `unbound-ui` `Draw2dCommand` 轻量架构且增加依赖体积；纯 `Draw2dCommand` 矩形/线段分段实现零新依赖且可 100% 无头几何断言。
- **在 `< 1100px` 窄视口下直接隐藏「保留备份」按钮**：会丢失用户安全保留崩溃快照的能力；采用双行紧凑排版既保留全部三按钮功能又消除横向挤压。
- **继续手工维护视觉看板 Markdown 描述**：实践证明极易出现 `J1`/`J4` 编号漂移；由 `.github/visual-manifest.toml` 自动生成是最彻底的单一事实源解法。

## Consequences

- `J5-1` ~ `J5-4` 全部具备可编译、可无头断言、可双平台真机实拍验收的确定性工程规格。
- 浅色主题与 125%/150% HiDPI、`< 1100px` 窄视口正式进入双平台自动化视觉回归防线，杜绝深色单主题盲区。
- 看板描述与 `.github/visual-manifest.toml` 强一致，MP4 动态录屏具备 `>= 200ms` 清晰可读的瞬态驻留帧。
