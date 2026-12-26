# 0007：多轨编曲时间轴与钢琴卷帘视图模型及事务命令映射

**Status**: accepted

我们决定在 `crates/unbound-daw/src/views/` 中为 Epoch 2 桌面工作区建立显式、纯数据驱动的**编曲时间轴（Arrangement Timeline）**与**钢琴卷帘（Piano Roll）**视图模型及事务命令映射层，严格遵循“读端单一事实源（`EngineSnapshot`）+ 写端统一事务总线（`TransactionBus`）”的单向数据流架构，绝不在视图层维护与工程模型脱节的旁路副本。所有连续几何视口（时间轴小节标尺、Loop Brace、多轨 Clip 画布、钢琴卷帘琴键导轨、音符网格与力度轨）均基于 `unbound-ui` 原生 `Draw2dCommand` / `emit_draw_list` 与 `unbound_theme::Token` 语义色板渲染，标准轨道头与工具栏控件复用 `unbound-widgets`（`Compact` 密度、零硬编码 RGB、零 `unbound-webview`）。

## 视图模型与交互契约

### 1. 多轨编曲时间轴（Arrangement Timeline）

- **轨道头控制（Track Header）**：每条音轨呈现语义轨色条（`color_index: 0..=11`，映射至 `unbound_theme::Token` 语义色阶，零硬编码 RGB）、轨名、静音（`M`）、独奏（`S`）、紧凑音量（`dB`）与声像（`L/C/R`）微调控件，以及顶部/工具栏的音轨新增与删除入口（删除前确保选中态平滑回退至邻近轨道）。
- **小节标尺与 Loop Brace**：顶部音乐标尺严格基于 `Timebase`（`PPQ = 960` 与当前拍号）绘制主小节线、拍线与小节号；标尺内嵌循环区间高亮条（Loop Brace），支持拖拽起止端点调整循环范围或点击定位播放头（`SeekTick`）。
- **Clip 编辑交互**：支持画布内多轨 Clip 选择、水平拖拽移动（含吸附到当前量化网格与同轨防重叠预检）、左右边缘裁剪时值、在播放头或光标处切分（Split）、复制（Duplicate）与删除（Delete）；拖拽与裁剪过程仅更新临时交互预览态（`TransientDragPreview`），释放指针（pointer-up）时一次性提交单笔原子 `Transaction`（`Actor::Human`），保证一次 `Ctrl+Z` 完整撤销整次拖拽或切分。
- **视口缩放与滚动画布**：维护独立于工程数据的纯视图状态 `TimelineViewState`（水平缩放 `pixels_per_tick`、垂直轨高 `track_height_px`、水平/垂直滚动偏移、当前选中的 `TrackId` / `ClipId` 集合与量化吸附开关），仅影响视图投影与命中测试，不触发工程 `ProjectRevision` 递增。

### 2. 钢琴卷帘（Piano Roll）

- **左侧琴键导轨与黑键底纹**：左侧绘制 88/128 键钢琴导轨（标注 `C0`–`C8` 八度标签），点击琴键触发实时试奏（`LiveNoteOn` / `LiveNoteOff`）；右侧主网格按黑键音高（`C#`, `D#`, `F#`, `G#`, `A#`）铺设低对比度横行底纹（`Token::SURFACE_SUNKEN` 混合层级），清晰区分白键/黑键行与小节/拍子纵向网格线。
- **MIDI 音符绘制与编辑**：支持点击/拖拽绘制新音符、单击与框选（Marquee）多选、选中态高对比度描边（`Token::PRIMARY` / `Token::ON_PRIMARY`）、整体拖拽移动音高与起始位置、右侧边缘拉伸调整时值，以及键盘 `Delete`/`Backspace` 删除选中音符。
- **量化体系（Quantization Grid）**：基于 `PPQ = 960` 的精确整除特性，内置标准与三连音两套量化档位：`1/4`（`960`）、`1/8`（`480`）、`1/16`（`240`）、`1/32`（`120`）以及三连音 `1/8T`（`320`）、`1/16T`（`160`），均为精确整数 Tick 零舍入漂移。支持对选中音符（或当前 Clip 全部音符）执行一键量化，并作为单笔原子 `Transaction` 入栈。
- **力度轨（Velocity Lane）**：底部联动展示与主网格水平对齐的音符力度柱状轨（`1..=127`），支持单音符垂直拖拽与多选斜坡刷绘（Velocity Ramp）批量调节，释放时汇总为单笔原子 `Transaction`。

### 3. 事务命令映射与 Wave 0 核心契约（Schema v1 严格兼容）

视图层只发射强类型 `DawAction`，经桥接层翻译为 `unbound-daw-core` 的 `Transaction`（`Actor::Human`）：

| 视图交互 | 事务映射策略 | 撤销粒度 |
| :--- | :--- | :--- |
| 音轨增删 / M / S / Vol / Pan / 轨色 | `AddTrack` / `RemoveTrack` / `SetTrackParams`（含可选 `color_index`） | 单笔原子 |
| Clip 移动 / 伸缩 / 重命名 / 删除 | `MoveMidiClip` / `RenameMidiClip` / `RemoveMidiClip` | 单笔原子 |
| Clip 切分（Split） | Wave 0 `SplitMidiClip`（或单笔多命令组合 `MoveMidiClip` + `AddMidiClip` + 跨切点音符拆分） | 单笔原子 |
| Clip 复制（Duplicate） | Wave 0 `DuplicateMidiClip`（或单笔多命令组合 `AddMidiClip` + 批量 `AddMidiNote`） | 单笔原子 |
| Loop Brace 起止区间修改 | Wave 0 `SetLoopRegion { enabled, range }` | 单笔原子 |
| 音符绘制 / 拖拽 / 伸缩 / 量化 / 力度调节 / 删除 | 单笔 `Transaction` 内打包 `AddMidiNote` / `UpdateMidiNote` / `RemoveMidiNote` | 单笔原子 |

**Wave 0 前置 PR 面向 `crates/unbound-daw-core` 的增量契约（全部向后兼容 Schema v1）**：
1. `Track` 新增 `#[serde(default)] pub color_index: u8`（旧 v1 JSON 缺失时默认确定性回退，绝不破坏未知字段保留策略）。
2. `Project` 新增 `#[serde(default)] pub loop_region: Option<TickRange>`（或配套 `#[serde(default)] pub loop_enabled: bool`），使 Loop Brace 随工程持久化并纳入事务历史。
3. `Command` 枚举增补 `SetLoopRegion`、`RenameMidiClip`，以及 `SetTrackParams` 新增可选字段 `#[serde(default)] color_index: Option<u8>`；推荐增补 `SplitMidiClip` 与 `DuplicateMidiClip` 以统一 UI 与 MCP 控制面语义（即使仅提供基础原语，视图层亦可由单笔复合 `Transaction` 无损降级）。

## Considered Options

- **在视图层直接持有可变 `Project` 克隆并定期回写核心**：交互原型快，但破坏单一事实源与 `TransactionBus` 事务边界，极易导致 UI 与 MCP/Agent 并发编辑冲突及 Undo 栈撕裂。
- **拖拽与力度调节每一帧（`pointer-move`）都提交一次 `Transaction`**：实现最直白，但一次 1 秒拖拽会产生 60 条撤销记录，彻底破坏创作者 `Ctrl+Z` 体验并放大音频线程 `CompiledRenderPlan` 热切换压力。
- **在 `Track` 中直接持久化十六进制 RGB 字符串（如 `#3A7AFE`）**：看似自由，但直接违背 `unbound-ui-design` 的“零硬编码 RGB、全走语义 `Token`”规范，且在深浅主题切换时造成对比度灾难。
- **将钢琴卷帘做成独立弹窗窗口**：偏离 Epoch 1/2 单主窗口骨架，引入跨平台多窗口焦点管理与视觉采图复杂度（已留存至 `Living Fog of War`）。

## Consequences

- 时间轴与钢琴卷帘的视图逻辑完全收敛于 `crates/unbound-daw/src/views/**`，可在 Step 3 Wave 1 与 `#5`（`unbound-daw-mcp`）、`#6`（`unbound-daw-dsp`/`audio`）零文件交集并行施工，由 Wave 2 `Consolidator` 统一完成 `app.rs`/`bridge.rs`/`control.rs` 接线。
- 所有人类编曲操作与 Agent/MCP 操控复用同一 `TransactionBus` 与 `PPQ = 960` 精确时基，天然兼容后续结构化 Diff、A/B 试听与一键回滚。
- 音频波形轨（`AudioClip`）、多拍号/变速曲线绘制与自动化包络手绘不在本 ADR 范围内，继续留存至 Goal Issue `#1` `Living Fog of War`。
