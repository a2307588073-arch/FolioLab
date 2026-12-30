# FolioLab

**v0.7.1 · Windows x64**　内置更新检查、备用订阅和下载已切换到 [a2307588073-arch/FolioLab](https://github.com/a2307588073-arch/FolioLab/releases)。从 v0.7.0 升级时，请先[手动下载一次新版](https://github.com/a2307588073-arch/FolioLab/releases/tag/v0.7.1)。详见 [v0.7.1 升级与验证说明](V0.7.1.md)。历史说明见 [v0.7.0](V0.7.0.md)、[v0.6.7](V0.6.7.md) 和 [v0.6.6](V0.6.6.md)。

> 本地优先、Rust 原生构建的科研文献阅读、管理与 AI 协作工作台。  
> A local-first, Rust-native academic paper reader, library manager, and AI research workbench.

[![Rust](https://img.shields.io/badge/Rust-egui%20%2B%20SQLite%20%2B%20PDFium-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg)](#快速开始--quick-start)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](./LICENSE)

---

## 核心功能 / Features

### 1. 沉浸式 PDF 文献精读与排版对照翻译
- **全文查找**　打开 PDF 后按 `Ctrl+F`，用 `Enter` / `Shift+Enter` 在命中处之间跳转。搜索高亮不会变成批注。扫描件需要已有文字层。
- **个人书签**　按 `Ctrl+B` 收藏当前页，点击顶栏书签图标跳转、改名或删除。群组文献的个人书签只保存在自己的文库。
- **阅读工作区**　启动时恢复标签顺序、活动文献、页内位置、适应宽度与侧栏。可在「设置 → 阅读与快捷键」关闭。
- **内置 PDFium 连续滚动阅读器**：支持多文献标签页切换、左侧文库快速直达、文档大纲跳转、同步缩放与流畅翻页。
- **完整批注系统**：支持浏览划词、高亮、下划线、删除线、框选与便利贴批注；支持自定义快捷键（默认 `Ctrl` 组合键）、自定义右键菜单、`Delete` 删除、`Esc` 返回浏览模式以及 `Ctrl+Z` / `Ctrl+Y` 撤销与重做。
- **保留排版的双语对照翻译**：支持 Google 翻译与自定义 AI 翻译，支持右侧栏划词译文以及「左右 / 上下」双语分屏对照，尽量保持原论文分栏与段落排版，且双侧均支持批注与同步滚动。

### 2. 联网一键补全元数据
- 基于 DOI 或论文标题自动联网检索 **OpenAlex** 与 **Crossref**，一键补全作者、期刊/会议、年份、卷期页码、DOI 与摘要信息。
- 导入 PDF 时保留原始中英文文件名，支持右键「打开所在文件夹」直接在资源管理器中定位选中原文件，便于快速分享。

### 3. 接入自定义 AI（OpenAI 兼容 API）
- **零绑定自由接入**：支持任意 OpenAI 兼容接口（填入自己的 Base URL、API Key 与模型即可），Windows 下支持本地加密保存 API Key。
- **论文上下文 AI 对话**　文库与阅读器均可问答。请求可包含论文内容、笔记、批注和当前对话最近 10 条消息。长论文在后台按页提取。针对性问题可从全文检索，概览及全文总结可能分批向所选模型发送整篇可读正文并产生多次请求。选中文本后按 `Ctrl+Q` 可引用片段。
- **AI 原文溯源**　点击回答、历史记录或 AI 总结笔记中的可核对页码，跳转到 PDF 原文并临时高亮。可复制原文或按 Esc 清除。扫描件需先做 OCR。
- **本机 AI 历史**　按文献和入口自动接续问答，支持检索、复制及清空。可在「设置 → AI 模型与 API」关闭新记录的保存。
- **模型筛选与推理强度**：支持从 API 刷新模型列表、关键词任意子串搜索、勾选「常用显示模型」白名单，并提供「推理等级」（`默认 / Low / Medium / High`）滑块，自动附带 `reasoning_effort` 参数。
- **自定义提示词 & 树状合集整理**：支持自定义「AI 总结全文」与「AI」系统提示词（自动保存）；支持树状嵌套「合集」（大合集 / 小合集、拖拽重组），AI 一键整理支持「智能二级树状 / 仅归入已有合集 / 指定树状合集」，进入合集后可逐篇点击 `✓` 接受或 `×` 退回。

### 4. 界面与个性化体验
- 无边框一体化图标顶栏，内置暖纸浅色与高对比度暖炭深色双主题。
- **内置壁纸与动态背景引擎**：支持原生 GPU 渲染的极光粒子、静谧星尘以及本地自定义壁纸导入，可自由勾选生效区域（左侧导航栏 / 中间文献列表 / 右侧工作区）并调节背景强度。

---

### 实验性功能（尚未完整测试 / Experimental & Untested）

以下功能已完成基础代码实现，但**尚未经过充分的真实环境端到端测试**，欢迎体验与反馈 Issue：

- **局域网群组共享与共读聊天室** *(未测试)*：支持局域网内创建/加入科研共读群组、共享文献目录与 PDF、同步批注、带读/跟随翻页与共读聊天室。
- **与 EndNote 共享与互导** *(未测试)*：支持导入/导出 EndNote（`.enw` / `.xml`）、RIS、BibTeX 与 CSV，以及复制 EndNote 临时引用标记。
- **Word / WordCraft 参考文献插入** *(未测试)*：支持 GB/T 7714 等引文格式预览、上标/非上标切换，以及向 Microsoft Word 光标处或 WordCraft `.docx` 文档自动插入引文并维护文末参考文献表。

---

## 技术栈 / Tech Stack

- **GUI**：`eframe` / `egui 0.31`（自定义矢量图标与无边框窗口）
- **PDF 引擎**：`pdfium-render`（独立工作线程渲染与文本排版提取）
- **本地存储**：`rusqlite`（SQLite 本地数据库，数据完全掌握在自己手中）
- **网络与协作**：`ureq` / `axum` / `tokio-tungstenite`

---

## 快速开始 / Quick Start

### Windows x64 单文件运行

双击 `FolioLab-v0.7.1-windows-x64.exe` 即可运行。程序内已包含 PDFium 和图标，无需手动放置 DLL。默认沿用原文库，首次用新版打开旧文库前建议备份。可通过 `LPV_DATA_DIR` 单独指定测试目录。

### 由本源码包构建

源码包包含 `Cargo.lock`、测试 PDF、`runtime/windows-x64/pdfium.dll` 及其许可文件。使用 Windows x64 Rust MSVC 工具链和 Visual Studio C++ 构建工具。在含 `Cargo.toml` 的目录运行 `.\verify-v071.ps1`，或依次执行下列命令。

```powershell
cargo check --all-targets --locked
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

默认发布文件为 `target\release\local-paper-vault.exe`。发布时可将它重命名为 `FolioLab-v0.7.1-windows-x64.exe`。从干净的 Git 仓库构建时需先准备与源码包一致的 PDFium，详见 [运行库说明](runtime/README.md)。

---

## 开源协议 / License

本项目基于 [MIT License](./LICENSE) 开源。
