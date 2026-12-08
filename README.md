<p align="center">
  <img src="app/resources/icon_128.png" width="88" height="88" alt="ReadWise 图标" />
</p>

<h1 align="center">ReadWise</h1>

<p align="center">
  专注英文原版阅读的跨平台注音阅读器 · 纯 Rust + Makepad 2.0 原生构建
</p>

<p align="center">
  支持 macOS · Windows · Linux · iOS · Android · Web
</p>

<p align="center">
  <img src="docs/screenshots/reader-ruby.png" width="100%" alt="ReadWise 双栏注音阅读界面" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/reader-customise.png" width="100%" alt="阅读主题、排版与注音配色定制" />
      <p align="center"><sub>主题、排版与注音配色实时定制</sub></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/bookshelf.png" width="100%" alt="书库与多格式书籍管理" />
      <p align="center"><sub>书库管理 · EPUB / PDF 多格式导入</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/vocabulary.png" width="100%" alt="生词本与上下文例句复习" />
      <p align="center"><sub>生词本 · 带回原句上下文与复习跟踪</sub></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/stats.png" width="100%" alt="阅读时长与词汇成长统计" />
      <p align="center"><sub>阅读统计 · 每日时长与词汇成长</sub></p>
    </td>
  </tr>
</table>

## 产品简介

**ReadWise** 是一款为中文母语者打造的英文原版阅读器。它把词典查词前移到正文中——只为超出你当前词汇水平的生词标注简洁的中文行内注音（Ruby Gloss），让阅读英文原版书像读母语一样流畅，不再被反复停顿查词打断。

所有书籍、阅读进度、笔记、生词本与内置离线词典全部保存在本地 SQLite 数据库中，零账号依赖、离线可用。

## 核心特性

- **分层智能注音**：按英语水平（`A1`–`C2`）或自定义词表（`C3`，支持导入有道生词本）精准标注超纲词；点击注音词即弹离线音标与释义词卡，一键「标为已认识」原地隐藏注音，正文零重排不闪烁。
- **纸本级阅读排版**：支持 **EPUB** 与 **PDF**（内置离线 Typst 引擎投影 PDF 数学公式与矢量插图）；提供 6 套护眼主题、单双栏切换、翻页 / 滚动模式、字号行距与注音配色实时自定义，以及多色高亮、书签与笔记。
- **生词本与 AI 伴读**：阅读时收藏的单词自动保留原句上下文，支持发音、筛选与复习；选中任意段落可一键 AI 解释、查词、追问或调用自定义 AI 技能，兼容 OpenAI 协议远程模型与本地模型。
- **跨平台原生 + 局域网传书**：一套纯 Rust 核心逻辑覆盖桌面端、移动端与本机 Web 客户端；手机端支持同一 Wi-Fi 下浏览器批量传书，无需数据线即可同步书库。

## 快速开始

### 桌面端（macOS / Windows / Linux）

```bash
cargo run -p readwise-app            # 开发运行
cargo run -p readwise-app -- --hot   # 热重载 Splash UI
cargo run -p readwise-app --release  # 发布模式运行
```

### Web 端（Topcoat，本机单用户）

```bash
cargo install topcoat-cli --version 0.12.1 --locked
scripts/run_web.sh                   # 启动后访问 http://127.0.0.1:3000
```

### 平台打包

| 平台 | 命令 | 输出 |
| --- | --- | --- |
| macOS | `scripts/package_macos.sh` | `target/dist/ReadWise.app` / `.zip` |
| Linux | `scripts/package_linux.sh` | `target/dist/ReadWise-linux-<arch>-<ver>.tar.gz` |
| Windows | `pwsh -File scripts/package_windows.ps1` | `target/dist/ReadWise-windows-<arch>-<ver>.zip` |
| Android | `scripts/package_android.sh` | `target/dist/ReadWise-android-<abi>-<ver>.apk`（配 keystore 可出 `.aab`） |
| iOS | `scripts/package_ios.sh` | `target/dist/ReadWise-iOS-arm64-<ver>-*.ipa` |

> 各平台代码签名、公证、iOS 真机部署及 GitHub Actions 自动发版说明见 [发布指南](docs/github-release.md) 与 [iOS 部署指南](docs/ios-deploy-guide.md)。

## 工程结构

```text
readwise-makepad/
├── app/          # Makepad 2.0 跨平台原生 UI 与资源
├── core/         # SQLite、EPUB / PDF 解析、注音词库、笔记与 AI 业务层
├── math/         # 离线 Typst PDF 数学公式与图形投影
├── web/          # Topcoat 本机 Web 客户端
├── scripts/      # 打包、字体子集化与图标生成脚本
└── docs/         # 产品文档、里程碑与开发日志
```

## 更多文档

- [里程碑与功能清单](docs/MILESTONES.md)
- [PDF 文本阅读与公式投影](docs/PDF_READING.md)
- [Web 客户端开发指南](docs/WEB.md)
- [有道 PDF 生词本导入](docs/IMPORT_YOUDAO_PDF.md)
- [开发日志](docs/DEVLOG.md)
