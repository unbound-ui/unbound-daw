# 0029：波形时间轴渲染、硬件 MIDI 录谱 UI、全局快捷键、原生文件对话框与临界 UI 文件拆分

**Status**: accepted

我们决定在 Epoch 5（Milestone `#15`：`E5-desktop-waveform-shortcuts-visual`，关联 Spec `#120`，规划基线 `#1#issuecomment-8119700969`）完成桌面端核心交互能力演进与临界文件防膨胀治理：（1）分阶段拆分 `crates/unbound-daw/src` 中逼近 `550` LOC 红线的五个核心前端文件（Wave 1C 拆 `views/layout.rs`、`views/viewmodel/actions.rs`、`views/timeline/canvas.rs`，Wave 2 拆 `control/actions.rs` 与 `control/e4_actions.rs`），确保全仓桌面源码严格 `< 550` LOC；（2）在 `views/timeline/waveform.rs` 落地基于原生 `unbound-ui` `Draw2dCommand` 的音频轨波形时间轴渲染（`A5-2`）；（3）在 `views/{tracks,transport}.rs` 补齐硬件 MIDI 录谱武装、端口选择、预备拍与脉冲反馈 UI（`A5-1`）；（4）新增声明式专业 DAW 全局快捷键映射 `views/shortcuts.rs` 与隔离 `rfd` 的原生系统文件对话框抽象 `views/file_dialog.rs`（`FileDialogPort` + `HeadlessFileDialogStub`，`A5-4`）。全链路严守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、全仓零 `unsafe` / 零 `extern` / 零 `.rs` 解释性注释、`.pengj-templates/gate.toml [ui_copy]` 零内部工程术语红线与零 `[skip-visual]` 豁免。

## Context

截至 Epoch 4 合龙基线（`main` @ `0538ee7b8a159064e847257f9ad88be87bf3fc03`），`crates/unbound-daw/src/` 下全部 43 个 `.rs` 文件虽均 `< 550` LOC，但 Top-5 文件已紧贴警戒线，留白不足 `20–57` 行：

1. `crates/unbound-daw/src/control/e4_actions.rs`（`530` LOC）与 `crates/unbound-daw/src/control/actions.rs`（`506` LOC）：按 Epoch 临时分文件，若 Epoch 5 继续追加音频片段、硬件 MIDI 录谱、Auto-Mix、快捷键与文件对话框控制指令，必然突破 `550` LOC 并破坏业务内聚性。
2. `crates/unbound-daw/src/views/layout.rs`（`524` LOC）：同时承载 `WorkspaceLayoutState` 几何状态、底部抽屉手柄与页签栏、协同条、Toast 省略算法与崩溃恢复横幅；Epoch 5 需新增 `< 1100px` 窄视口恢复横幅三按钮排版与 HiDPI 缩放适配，单文件必然超限。
3. `crates/unbound-daw/src/views/viewmodel/actions.rs`（`511` LOC）：集中编译所有音轨、混音台、MIDI 片段与音符事务，Epoch 5 新增 `AudioClip` 与 MIDI 录谱事务编译后将直接越线。
4. `crates/unbound-daw/src/views/timeline/canvas.rs`（`493` LOC）：同时绘制标尺、网格、Loop Brace、MIDI 片段与 Diff 幽灵层，若直接叠加音频波形包络与淡入/淡出斜坡渲染，将突破 `650` LOC。

与此同时，桌面制作人在 Epoch 5 需要补齐四项端到端原生桌面体验：
- **音频轨可视化**：Track A 将落地 `AudioClip` 与降采样波形包络，时间轴需以 60fps 预算渲染对称波形、裁剪边缘与淡入淡出斜坡；
- **硬件 MIDI 录谱闭环**：Track A 提供 `MidiPortBackend`、虚拟回环与录谱事务，桌面端需提供音轨武装、端口选择、覆盖/过录切换、预备拍倒计时与实时输入脉冲反馈；
- **专业 DAW 全局快捷键**：当前 `app/events.rs` 仅硬编码了 `Space` 与 `Undo`/`Redo` 3 组快捷键，缺乏可测试、跨平台、防输入焦点冲突的声明式快捷键映射表；
- **原生系统文件对话框**：当前 `.udaw` / `.mid` / `.wav` 存取缺乏系统文件选择弹窗抽象，且直接调用弹窗库会阻断无头 CI 测试。

## Decision

### 1. 临界 UI 与控制面文件防膨胀拆分方案（A5-4 · 全员 `< 550` LOC）

严格按照 Wave 1C 与 Wave 2 互斥文件围栏分阶段拆分，各目录 `mod.rs` 通过 `pub use` 保持既有对外 `pub` 符号 100% 向后兼容。

#### A. Wave 1C 独占拆分（`crates/unbound-daw/src/views/**`）
1. **`views/layout/`**（替代原 `views/layout.rs`，524 LOC）：
   - `views/layout/mod.rs`（~110 LOC）：公开常量、`KEY_*`、`BottomDrawerTab` 与重导出；
   - `views/layout/state.rs`（~150 LOC）：`WorkspaceLayoutState`、`WorkspacePanelGeometry`、面板尺寸及 HiDPI/窄视口矩形计算；
   - `views/layout/chrome.rs`（~155 LOC）：底部抽屉拖拽手柄、抽屉页签顶栏、智能协同条与差异幽灵态徽标；
   - `views/layout/toast.rs`（~115 LOC）：`ToastNotice`、`compute_toast_max_chars`、`elide_middle_preserving_extension` 与胶囊构建；
   - `views/layout/recovery.rs`（~105 LOC）：自动保存崩溃恢复横幅（`< 1100px` 窄视口折行与 **立即恢复 / 保留备份 / 忽略** 三按钮，详见 `ADR-0030`）。
2. **`views/viewmodel/actions/`**（替代原 `views/viewmodel/actions.rs`，511 LOC）：
   - `views/viewmodel/actions/mod.rs`（~90 LOC）：`compile_workspace_action` 入口与共享事务辅助（`get_track`、`make_transaction`、`build_minimal_output_patch`）；
   - `views/viewmodel/actions/track_mixer.rs`（~185 LOC）：音轨增删、轨色、静音/独奏、音量/声像、发送与 FX 旁路事务编译；
   - `views/viewmodel/actions/clips_notes.rs`（~220 LOC）：循环区间、MIDI 片段与音符增删改切分复制事务编译；
   - `views/viewmodel/actions/audio_midi.rs`（~140 LOC）：`AudioClip` 增删移动裁剪淡入淡出与 MIDI 录谱武装/提交事务编译。
3. **`views/timeline/` 瘦身与扩展**（原 `canvas.rs` 493 LOC）：
   - 抽离 `views/timeline/ghost.rs`（~130 LOC）：承载 `push_clip_ghost_overlays`（覆盖 MIDI 片段与音频片段变更幽灵层）；
   - 新增 `views/timeline/waveform.rs`（~180 LOC）：承载音频片段波形包络、裁剪手柄与淡入/淡出斜坡渲染；
   - `views/timeline/canvas.rs` 收敛至 `~300` LOC，专注标尺、拍线、Loop Brace、轨道槽、MIDI 片段与播放头。

#### B. Wave 2 Consolidator 拆分（`crates/unbound-daw/src/control/actions/`）
Wave 1 严禁触碰 `control/**`；Wave 2 合龙时将 `control/actions.rs`（506 LOC）与 `control/e4_actions.rs`（530 LOC）按业务域重组为 6 个高内聚子文件（全员 `< 350` LOC）：
- `control/actions/mod.rs`（~95 LOC）：`ControlActionResult`、公共参数解析与统一分发入口；
- `control/actions/transport.rs`（~140 LOC）：走带、BPM、循环、主题、抽屉、历史撤销/重做与快捷键派发；
- `control/actions/edit.rs`（~210 LOC）：音轨、MIDI 片段、音符与自动化曲线控制命令；
- `control/actions/mix_collab.rs`（~220 LOC）：混音台、白盒合成器、FX、智能协同、音色匹配与 Auto-Mix 命令；
- `control/actions/midi_audio.rs`（~180 LOC）：SMF、硬件 MIDI 端口选择/录谱武装/虚拟回环录谱、AudioClip WAV 导入与裁剪命令；
- `control/actions/file_dialog.rs`（~110 LOC）：自动保存恢复与文件对话框触发命令。

### 2. 波形时间轴渲染（A5-2 UI · `views/timeline/waveform.rs`）

- **只读消费 Wave 0 共享契约**：视图层仅消费 `unbound-daw-core` 的 `AudioClip` 与 `WaveformPeaks`，不接触 `hound` 解码或 DSP 重采样实现。
- **视口裁剪与像素列自适应抽稀**：
  - 严格复用 `TimelineViewState::tick_to_x`、`visible_tick_range`、`scroll_y_px` 与 `track_height_px`；
  - 对可视区间内的每个音频片段，按当前缩放比将 `WaveformPeaks` 峰谷桶合并为步长 `>= 2.0px` 的垂直对称包络柱（单片段峰值柱上限受总图元预算 `MAX_FRAME_PRIMITIVES_BUDGET` 按可见片段数公平配额，保证 60fps 零爆预算）；
  - 片段顶边复用 `track_accent_bar_draw(track.color_index, is_dark)`，中心绘制低不透明度零线（`0 dB` 轴），静音轨统一降级为 `Token::DISABLED`。
- **起止裁剪边缘与淡入/淡出斜坡**：
  - 左右裁剪边缘绘制 `CLIP_RESIZE_HANDLE_PX`（`8.0px`）高亮可拖拽边界条；
  - 当 `fade_in_frames > 0` 或 `fade_out_frames > 0` 时，在片段左上/右上角以多段折线 + 半透明罩层绘制淡入/淡出斜坡与顶部小圆点手柄，方便制作人直觉辨识包络过渡。

### 3. 硬件 MIDI 录谱 UI（A5-1 UI · `views/tracks.rs` & `views/transport.rs`）

- **音轨头录谱武装（`views/tracks.rs`）**：
  - 在现有 `M`（静音）/ `S`（独奏）旁新增紧凑切换按钮 **「录」**（`ButtonDesc::toggle_button("录", track_armed)`，无障碍名 `录谱武装 <轨名>`），派发 `WorkspaceAction::ToggleTrackRecordArm { track_id }`；
  - 武装态采用高对比告警色高亮指示条，与静音/独奏状态视觉正交。
- **走带栏录谱控制区（`views/transport.rs`）**：
  - 消费 `MidiRecordingSnapshot` 只读投影，新增：
    1. **「录谱」** 主按钮（录谱中显示红点高亮与「停止录谱」无障碍语义）；
    2. **录谱模式切换胶囊**：**「覆盖」**（`Replace`）/ **「过录」**（`Overdub`）；
    3. **MIDI 输入端口选择按钮/胶囊**：展示当前端口友好名（如 `虚拟回环` 或硬件设备名，零内部 ID），支持循环切换可用端口列表；
    4. **预备拍倒计时与输入脉冲指示**：预备拍激活时显示高对比胶囊（如 `预备拍 2/4`）；实时收到 MIDI 短消息时在端口胶囊旁点亮短时脉冲指示灯（无阻塞、仅触发 `DirtyFlags::PAINT`）。

### 4. 专业 DAW 全局快捷键映射（A5-4 · `views/shortcuts.rs`）

新增纯逻辑模块 `crates/unbound-daw/src/views/shortcuts.rs`，将快捷键解析与动作映射完全解耦于平台事件循环，便于无头单测与 Wave 2 `app/events.rs` 直接接线：

- **统一修饰键归一化**：将 `Ctrl`（Windows/Linux）与 `Meta/Cmd`（macOS）统一归一化为 `ShortcutModifiers::primary`，消除双平台差异；
- **输入焦点保护**：`ShortcutContext { text_input_focused: bool, has_selected_clip: bool, has_selected_automation_point: bool, recording_active: bool }`；当 `text_input_focused == true` 时，自动放行单键字母/空格/退格输入，仅响应 `Escape` 与带 `Primary` 修饰的全局组合键；
- **默认专业 DAW 快捷键表（`DEFAULT_DAW_SHORTCUTS`）**：

| 快捷键 | 动作（`ShortcutCommand`） | 说明 |
| :--- | :--- | :--- |
| `Space` | `TogglePlayStop` | 播放 / 暂停切换 |
| `R` | `ToggleRecord` | 开始 / 停止 MIDI 录谱 |
| `L` | `ToggleLoop` | 开关循环区间 |
| `A` | `ToggleAutomationOverlay` | 显隐时间轴自动化曲线层 |
| `S` | `ToggleSnapToGrid` | 开关时间轴网格吸附 |
| `Ctrl/Cmd + Z` | `Undo` | 撤销上一笔事务 |
| `Ctrl/Cmd + Shift + Z` / `Ctrl/Cmd + Y` | `Redo` | 重做事务 |
| `1` / `2` / `3` / `4` | `SelectDrawerTab(0..3)` | 切换钢琴卷帘 / 混音台 / 白盒参数 / 音色匹配 |
| `Delete` / `Backspace` | `DeleteSelection` | 删除选中自动化节点或片段（按焦点优先级） |
| `Ctrl/Cmd + O` | `OpenProjectDialog` | 打开 `.udaw` 工程文件对话框 |
| `Ctrl/Cmd + S` | `SaveProjectDialog` | 保存 `.udaw` 工程文件对话框 |
| `Ctrl/Cmd + Shift + M` | `ImportMidiDialog` | 导入 `.mid` 标准 MIDI 文件 |
| `Ctrl/Cmd + Shift + I` | `ImportAudioDialog` | 导入 `.wav` 音频片段 |
| `Ctrl/Cmd + E` | `ExportWavDialog` | 导出 `.wav` 混音成品 |

### 5. 原生系统文件对话框抽象与 `rfd` 隔离（A5-4 · `views/file_dialog.rs`）

- **依赖隔离策略（Wave 0 冻结）**：
  - 仅在 `crates/unbound-daw/Cargo.toml` 添加可选依赖 `rfd = { version = "...", optional = true }` 与 feature `native-file-dialog = ["dep:rfd"]`（纯 Rust 封装系统原生文件对话框：Windows IFileDialog / Linux XDG Desktop Portal / macOS NSOpenPanel，零 WebView、零 C++ FFI）；
  - 默认无 feature 构建不链接系统对话框后端，`unbound-daw` 已被 `.config/hakari.toml` 排除，确保 `core`/`dsp`/`audio`/`mcp` 传递依赖绝对零污染。
- **端口抽象与无头测试桩（Wave 1C 落地）**：
  - 在 `crates/unbound-daw/src/views/file_dialog.rs` 定义：
    - `FileDialogKind`：`OpenProject`（`.udaw`）、`SaveProject`（`.udaw`）、`ImportMidi`（`.mid`）、`ExportMidi`（`.mid`）、`ImportAudio`（`.wav`）、`ExportWav`（`.wav`）；
    - `FileDialogFilter { label: &'static str, extensions: &'static [&'static str] }`（纯自然中文标签：`工程文件`、`MIDI 乐谱文件`、`WAV 音频文件`）；
    - `FileDialogOutcome`：`Selected(PathBuf)` / `Cancelled` / `Unavailable(String)`；
    - `trait FileDialogPort`：`fn pick_file(&mut self, req: &FileDialogRequest) -> FileDialogOutcome`；
    - `HeadlessFileDialogStub`：支持 FIFO 预置结果队列、默认回退 `Cancelled` 与调用历史记录，供无头集成测试与控制面确定性回放。
- **Wave 2 真机接入与落盘安全**：
  - Wave 2 在 `bridge/file_dialog.rs` 实现 `NativeRfdFileDialogAdapter`（`#[cfg(feature = "native-file-dialog")]`）；
  - 所有经对话框选定路径触发的落盘操作（`.udaw` / `.mid` / `.wav`）严格复用既有原子写流程并遵守 Windows `FlushFileBuffers` 写句柄规范（`OpenOptions::new().write(true)`，`#[cfg(unix)]` 同步父目录）。

### 6. `[ui_copy]` 零内部工程术语红线

`crates/unbound-daw/src` 中所有新增用户态文案严守 `.pengj-templates/gate.toml [ui_copy]`：全部采用自然中文（如「录谱」「过录」「覆盖」「虚拟回环」「预备拍」「音频片段」「导入音频」「打开工程」「保存工程」「吸附」），严禁出现 `rfd`、`FileDialogPort`、`AudioClip`、`WaveformPeaks`、`ADR`、`Issue`、`PR`、`MCP`、`FFI`、`Vulkan` 等任何内部标识符。

## Considered Options

- **继续在 `views/layout.rs`、`views/viewmodel/actions.rs` 与 `control/e4_actions.rs` 上直接追加 Epoch 5 代码**：这三个文件均已达 `511–530` LOC，新增功能必然突破 `550` LOC 红线并引发跨轨冲突；按职责拆分目录模块并严格对齐 Wave 1C / Wave 2 文件围栏是最稳健的长期治理路径。
- **在桌面主进程中直接调用 `rfd::FileDialog` 而不做 `FileDialogPort` 抽象**：会导致无头 CI 与集成测试因缺乏图形窗口会话而阻塞或必须跳过测试路径；端口抽象 + `HeadlessFileDialogStub` + 可选 `native-file-dialog` feature 可同时满足真机原生体验与 CI 100% 确定性验证。
- **在 `views/timeline/waveform.rs` 逐采样点绘制全量音频样本**：长音频会产生数万图元直接耗尽 `MAX_FRAME_PRIMITIVES_BUDGET` 导致掉帧；消费 `WaveformPeaks` 并按屏幕像素列宽自适应抽稀，既保证波形轮廓真实又锁定 60fps 帧预算。
- **在 `app/events.rs` 中继续通过嵌套 `match` 硬编码所有快捷键**：难以维护焦点冲突保护且无法在 Wave 1C 独立测试；抽离纯函数式 `views/shortcuts.rs` 可在 Wave 1C 完成全量单测，Wave 2 一行委托接线。

## Consequences

- `crates/unbound-daw/src/**/*.rs` 全部核心文件在接入 Epoch 5 新能力后仍稳定保持 `< 550` LOC，且 `views/` 与 `control/` 职责边界清晰。
- 波形时间轴、硬件 MIDI 录谱、专业 DAW 全局快捷键与原生系统文件对话框形成完整桌面创作闭环，且无头 CI 与真机路径 100% 确定性可测。
- Wave 0 / Wave 1C / Wave 2 文件围栏零重叠，保障 Epoch 5 三条并行轨道零合并冲突。
