<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/icon-dark.png" />
    <img src=".github/assets/icon-light.png" alt="Nimbra" width="128" height="128" />
  </picture>

  <h1>Nimbra（中文定制版 Fork）</h1>

  <p><strong>极速邮件，毫无臃肿 · 内置收件箱折叠聚合与多维筛查</strong></p>

  <p>
    基于上游 <a href="https://github.com/nimbra-mail/desktop">nimbra-mail/desktop</a> 定制维护的原生邮件客户端，采用 Rust 与 <a href="https://www.gpui.rs">GPUI</a> 构建。<br />
    单键高效操作、邮件本地加密存储、不触发上游自动更新覆盖定制功能。
  </p>

  <p>
    <img src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4?style=flat" alt="Windows 10 和 11" />
    <img src="https://img.shields.io/badge/macOS-12%2B-black?style=flat&logo=apple" alt="macOS 12 或更高版本" />
    <img src="https://img.shields.io/badge/Linux-Ubuntu%2024.04%2B-e95420?style=flat&logo=linux&logoColor=white" alt="Linux：Ubuntu 24.04 或更高版本" />
    <img src="https://img.shields.io/badge/Rust-2024-b7410e?style=flat&logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/UI-GPUI-8b7cff?style=flat" alt="GPUI" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-3da639?style=flat" alt="GPL-3.0 许可证" /></a>
  </p>

  <p>
    <a href="https://github.com/Eay5/nimbra-desktop/releases"><strong>下载 Releases</strong></a> ·
    <a href="#fork-features">定制增强功能</a> ·
    <a href="#build-and-release">一键云端编译</a> ·
    <a href="#core-features">原生核心特性</a> ·
    <a href="docs/guide.md">使用指南</a> ·
    <a href="https://github.com/nimbra-mail/desktop">上游仓库</a>
  </p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/showcase-dark.png" />
    <img src=".github/assets/showcase-light.png" alt="Nimbra 界面预览" width="100%" />
  </picture>
</p>

<a id="fork-features"></a>

## 本 Fork 定制增强功能

1. **顶部多维「聚合筛查」面板（无需手敲搜索语法）**
   - 在邮件列表顶部 `全部 / 未读` 右侧新增聚合筛查入口，点击展开即可直观勾选：
     - **发件人地址**：自动统计当前邮箱高频发件人及未读/总数，按邮件量降序排列。
     - **发件人域名**：按 `@github.com`、`@company.com` 等域名一键聚类勾选。
     - **主题关键词**：自动提取主题中的 `[Tag]` / `【标签】` 供一键勾选。
     - **属性开关**：支持叠加「仅未读」「含附件」快捷筛选。
   - 勾选后实时过滤列表，并支持对筛查结果一键执行 **全部已读 / 全部归档**。
2. **收件箱内折叠聚合（参考网易邮箱大师）**
   - 在聚合筛查面板勾选好条件后，点击 **「存为聚合」** 即可保存为本地持久化规则（存储在应用数据目录 `aggregations.json`）。
   - 已启用的聚合规则会自动把收件箱/所有邮件中命中的多封会话**折叠为单行内联分组**，显示聚合名称、未读/总数角标与最新邮件预览。
   - 点击折叠行可原地展开/收起子会话，右侧提供一键 **全部已读** / **全部归档**（复用原生批量操作与 Undo 撤销）。
3. **独立 Windows 云端编译与自动发版（不触发官方覆盖更新）**
   - 编译产物不注入上游 `NIMBRA_UPDATE_FEED`，安装或运行后**绝不会被官方自动更新覆盖定制功能**。
   - 安装包保留相同 `AppId`，可直接平滑替换现有安装并保留 `%APPDATA%\Nimbra` 中的本地邮件与账号配置；便携版 Zip 解压即用。

<a id="build-and-release"></a>

## 下载安装与一键云端编译

### 直接下载
前往本仓库 [Releases 页面](https://github.com/Eay5/nimbra-desktop/releases) 下载最新 Windows 产物：
- `Nimbra-Portable-<tag>.zip`：便携版，解压后直接运行 `nimbra.exe`。
- `Nimbra-Setup-<tag>.exe`：Windows 安装程序，用户级安装无需管理员权限。

### GitHub Actions 一键触发编译发版
进入本仓库 **Actions → Fork Windows Release → Run workflow**（工作流定义见 [.github/workflows/fork-windows-release.yml](.github/workflows/fork-windows-release.yml)）：
- **分支**：选择需要编译的分支（如 `feat/mail-aggregation`）。
- **`tag`**：留空自动按 `v<Cargo.toml版本>-<分支名>-<日期>.<短SHA>` 生成，也可手动填写自定义版本号。
- **`prerelease`**：默认勾选为 Pre-release。
- **`run_checks`**：默认开启 `fmt` + `clippy` + `test`；小改动极速出包可取消勾选。
- **`build_installer`**：默认同时打包便携 Zip 与 Inno Setup 安装包；只要便携版可取消勾选。
- **`sync_upstream`**：默认关闭以保证构建稳定；勾选后会先尝试自动合并上游 `nimbra-mail/desktop` 最新 `main` 再编译（遇冲突自动中止并输出冲突文件）。

<a id="core-features"></a>

## 原生核心特性

- **极速流畅**：原生 Rust + GPUI GPU 渲染，非 Electron。
- **全键盘操作**：`E` 归档/完成，`H` 延后，`R` 回复，`S` 星标，`/` 搜索，`Z` 撤销，`⌘K` / `Ctrl+K` 命令面板。
- **多账号统一管理**：支持 Gmail、Microsoft、IMAP 与 JMAP，提供所有收件箱合并视图与 [Spaces 空间](https://nimbra.me/spaces) 分组。
- **本地加密离线可用**：邮件本地加密缓存，支持离线阅读、搜索、延后、提醒与定时发送。
- **多语言与主题**：十套浅色/深色配色与多种列表布局密度，支持简体中文等多国语言。

完整原生功能说明请参阅 [使用指南](docs/guide.md) 或 [上游中文说明](docs/readme/README.zh-Hans.md)。

## 许可证

本项目遵循上游 [GPL-3.0-or-later](LICENSE) 许可证与 [APP_STORE_EXCEPTION.md](APP_STORE_EXCEPTION.md)。
