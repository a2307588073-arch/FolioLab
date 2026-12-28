# FolioLab

> 本地优先、Rust 原生构建的科研文献阅读、管理与 AI 协作工作台。  
> A local-first, Rust-native academic paper reader, library manager, and AI research workbench.

[![Rust](https://img.shields.io/badge/Rust-egui%20%2B%20SQLite%20%2B%20PDFium-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-blue.svg)](#快速开始--quick-start)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](./LICENSE)

---

## 核心功能 / Features

### 1. 沉浸式 PDF 文献精读与排版对照翻译
- **内置 PDFium 连续滚动阅读器**：支持多文献标签页切换、左侧文库快速直达、文档大纲跳转、同步缩放与流畅翻页。
- **完整批注系统**：支持浏览划词、高亮、下划线、删除线、框选与便利贴批注；支持自定义快捷键（默认 `Ctrl` 组合键）、自定义右键菜单、`Delete` 删除、`Esc` 返回浏览模式以及 `Ctrl+Z` / `Ctrl+Y` 撤销与重做。
- **保留排版的双语对照翻译**：支持 Google 翻译与自定义 AI 翻译，支持右侧栏划词译文以及「左右 / 上下」双语分屏对照，尽量保持原论文分栏与段落排版，且双侧均支持批注与同步滚动。

### 2. 联网一键补全元数据
- 基于 DOI、arXiv ID 或论文标题自动联网检索 **Semantic Scholar / DBLP / OpenAlex / Crossref / arXiv**，一键补全并清洗标题、作者、期刊/会议、年份、卷期页码、DOI 与摘要信息（自动解码 HTML 实体并过滤无效 PDF 对象标题）。
- 支持表格列宽自由拖拽、自定义显示/隐藏列、列表内一键切换阅读状态，以及右键快速重命名、加入合集、打开原文件所在文件夹与删除。

### 3. 接入自定义 AI（OpenAI 兼容 API）
- **零绑定自由接入**：支持任意 OpenAI 兼容接口（填入自己的 Base URL、API Key 与模型即可），Windows 下支持本地加密保存 API Key。
- **全论文上下文 AI 对话**：阅读器与主界面均内置 AI 对话面板，自动读取整篇 PDF 正文、元数据与个人批注；支持划词 `Ctrl+Q` 引用片段到输入框再追问。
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

### 直接下载运行（Windows x64 推荐）
前往右侧 **[Releases](https://github.com/shiscool/FolioLab/releases)** 直接下载单个 `FolioLab.exe`（已内嵌 `pdfium.dll` 与图标，免安装、免解压，双击即可使用，支持应用内一键自动更新）。

### 从源码编译与运行
- 环境要求：Rust 工具链（推荐 1.80+）；若需内置 PDF 渲染，可将 `pdfium.dll`（来自 [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)）放在 `runtime/windows-x64/pdfium.dll` 后再编译。

```bash
git clone https://github.com/shiscool/FolioLab.git
cd FolioLab
cargo test
cargo build --release
```

---

## 开源协议 / License

本项目基于 [MIT License](./LICENSE) 开源。
