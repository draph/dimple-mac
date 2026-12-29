# Dimple — Folder icons for Mac

[English](README.md) | 简体中文

一款 macOS 菜单栏工具，为文件夹添加具有原生凹陷质感的自定义图标。选中文件夹、选择徽标、应用，在同一个面板完成。

<p align="center">
  <img src="docs/images/dimple-zh-CN.png" width="490" alt="Dimple 主界面为两个文件夹预览代码括号徽标">
</p>

## 功能

- 为单个或每次最多 100 个文件夹应用图标，不修改文件夹正文。
- 选择内置徽标、导入 PNG、静态 SVG 或 JPG/JPEG，输入 1–4 个可见字符，或仅更改文件夹颜色。
- 实时预览，可按需调整缩放、位置和文件夹颜色。
- 通过菜单栏、全局快捷键（默认 **⌥F**）、Finder 服务或拖入文件夹打开面板。
- 确认后清除自定义图标、改用系统默认图标；覆盖和清除均不可撤销。
- 离线使用，无账号、遥测或上传。

<p align="center">
  <img src="docs/images/finder.png" width="640" alt="Finder 中的默认文件夹与带有调色板、音符、代码括号和 JP 文字徽标的彩色文件夹">
</p>

## 安装

Dimple 以面向 Apple Silicon 和 Intel Mac 的 Universal DMG 分发，需要 macOS 13.3 或更高版本。项目已在 macOS 26.6.2 Apple Silicon 上验证，并在 Intel Mac 上验证了 Universal 构建；其他 macOS 版本和硬件组合仍未测试。

### Homebrew

如果之前手动安装过 Dimple，请先退出应用，再将**应用程序**中的 `Dimple.app` 移至废纸篓，然后通过 Homebrew 安装。

```sh
brew install --cask draph/dimple/dimple
```

如出现信任提示，请确认信任 Dimple Cask。已通过 `draph/dimple-mac` 安装的用户可以继续使用原来的 Tap。

运行 `brew upgrade --cask draph/dimple/dimple` 安装更新版本。

### 手动安装

从 [GitHub Releases](https://github.com/draph/dimple-mac/releases) 下载 DMG，打开后将 **Dimple** 拖入**应用程序**。无需安装 Python、ImageMagick 或开发工具。
可对照 Release 页面公布的 SHA-256 核对下载文件。

### 首次启动

应用采用 ad-hoc 签名，未公证。如果首次启动被 macOS 阻止，请打开**系统设置 → 隐私与安全性**，找到 Dimple 的提示并选择**仍要打开**。较旧 macOS 可在 Finder 中按住 Control 点击 **Dimple**，再选择**打开**。不要关闭 Gatekeeper。

## 授权

首次读取 Finder 选中项时会请求 Finder 自动化权限；拒绝后仍可手动选择或拖入文件夹。应用不提权：目标须为可写文件夹，系统保护目录和应用包会被拒绝。

## 使用

1. 在 Finder 中选中文件夹，点击菜单栏图标或按 **⌥F** 打开面板。也可拖入文件夹、使用文件夹选择器或调用 Finder 服务。
2. 选择内置徽标、导入图片、输入文字，或在**调整**中仅更改文件夹颜色，预览会在目标卡片内更新。
3. 点击**应用**；如果会覆盖已有自定义图标，需先确认。

在输入框外按 **⌘V**，或点“图片”页签的**从剪贴板粘贴**，可导入单个 PNG、JPEG 或静态 SVG 文件、SVG 源码，以及 PNG、JPEG 或单帧 TIFF 图片数据（包括截图）。Dimple 仅在你粘贴时读取剪贴板。图片不能超过 10 MiB、单边 4096 像素、总像素 1600 万。

在**文字**页签输入 1–4 个字符，可选择常规、粗体、圆体、等宽或衬线。普通文字使用单色凹刻。含彩色 Emoji 的文字默认保留原色，也可切换为单色凹刻。

在**图片**页签勾选**移除纯色背景**，可将与边缘相连的纯色背景变为透明，并自动切换到单色凹刻。图案内部封闭的同色区域会保留。取消勾选即可恢复导入时的图片，原文件不受影响。

超过 100 个文件夹、目录与徽标混合或全部无效的输入会被整体拒绝，并保留之前的目标。批量部分结果提供**重试失败项**、**继续剩余项**和**停止剩余项**；超时不代表写入已取消，需等待结果。

**清除文件夹图标**让文件夹回到系统图标，不会找回之前的自定义图标。导入限制和被拒绝的 SVG 特性会在面板内提示，**调整**控制缩放、位置和文件夹颜色。

在已安装的 `Dimple.app` 中打开**设置 → 通用 → 登录时启动**，即可在登录 Mac 时自动启动 Dimple。如需批准，点击**打开登录项设置**，在**系统设置 → 通用 → 登录项**中允许 Dimple 启动。开发模式下此开关不可用。

**设置**包含外观（跟随系统／深色／浅色）、语言（跟随系统／简体中文／English，启动时解析）、全局快捷键、当前版本，以及仅在点击时执行的**检查更新**。

## 限制与隐私

Dimple 完全离线工作：无账号、遥测或上传。唯一的联网是主动点击**检查更新**，它查询公开的 GitHub Releases API 并打开 Release 页，不下载或安装任何内容。

- 仅面向 macOS；采用 ad-hoc 签名、未公证。已在 Apple Silicon 和 Intel Mac 上测试；其他 macOS 版本仍未测试（见安装）。
- 外接盘、网络盘和云同步目录取决于自身权限，图标可能不跨设备同步。
- 文件夹底图保持 Big Sur 浅色原生蓝，不随系统版本或界面深浅色变化；文件夹着色与深浅色相互独立。
- 写入使用 macOS 文件协调与身份复核；绕过协调的程序仍可能在事后替换路径。
- 不提供图标备份或撤销、PNG／ICNS 导出、编辑历史、预设管理、自动更新或插件市场。
- 目标路径、导入素材和编辑草稿不跨启动保存；快捷键、外观和语言偏好会保存。
- 本版本未做完整 VoiceOver 覆盖。

## 反馈

问题与功能建议请提交到 [GitHub Issues](https://github.com/draph/dimple-mac/issues)。报告时请附应用版本、macOS 版本和架构。

## 从源码构建

Dimple 使用 Tauri v2、Rust、React、TypeScript、Vite 和 Tailwind。

使用 Node.js 24、npm 12、`rust-toolchain.toml` 固定的 Rust 工具链，以及带 macOS SDK 的 Xcode 或 Command Line Tools。依赖由 npm 和 Cargo lockfile 固定。

```sh
git clone https://github.com/draph/dimple-mac.git
cd dimple-mac
source "$HOME/.cargo/env"
npm ci
npm run tauri:dev
```

执行检查并构建原生可执行文件（文件夹写入测试必须使用隔离临时目录）：

```sh
npm run typecheck
npm test
npm run build
npm run check:rust
npm run tauri build -- --no-bundle
```

构建 Universal 应用和 DMG：

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run build:universal
```

产物为 `src-tauri/target/universal-apple-darwin/release/bundle/` 下的 `macos/Dimple.app` 和 `dmg/Dimple_<version>_universal.dmg`。构建采用 ad-hoc 签名，不是 Developer ID 签名或公证：`codesign -dv` 显示 `Signature=adhoc`，`lipo -archs` 显示 `x86_64 arm64`。请从 Finder 或 `open path/to/Dimple.app` 启动，而不是直接运行 `Contents/MacOS` 内的可执行文件。应用标识为 `com.draph.dimple`。

发布正式版本时，为包含 Homebrew 工作流的提交打 `vX.Y.Z` 标签，并在发布前上传 `Dimple_X.Y.Z_universal.dmg`。补发旧版本时，取消勾选 **Set as the latest release**。若错过 Cask 更新，可在 GitHub Actions 中从默认分支运行 **Update Homebrew Cask**。

发布正式版后，工作流会同时更新原有 Tap 和[独立 Tap](https://github.com/draph/homebrew-dimple)。独立 Tap 使用 Actions 密钥 `DIMPLE_TAP_DEPLOY_KEY`，该部署密钥仅对独立 Tap 有写入权限。

## 卸载

如需系统默认图标，请先在应用中使用**清除文件夹图标**。关闭**登录时启动**，如仍待批准则点击**移除登录项**。从菜单栏退出 Dimple。通过 Homebrew 安装的用户可运行 `brew uninstall --cask dimple`。手动安装的用户可将 `Dimple.app` 移至废纸篓。删除应用不会影响已应用的图标，也不会恢复被覆盖的自定义图标。可选删除 `~/Library/Application Support/com.draph.dimple/shortcut.json` 和 `language.json`。

## 许可与上游

项目代码采用 [MIT 许可](LICENSE)。默认模板已内联到 `src/folder-templates/GenericFolderIcon.BigSur.iconset/`，逐字节来自固定的上游 `folderify` 提交 `16de35dd0ee94be4eae046dde709949b5d779e48`，逐文件哈希和来源记录在该目录。

该模板以上游固定仓库的 MIT 声明作为许可依据，项目对其保留的限制记录在[第三方声明](THIRD_PARTY_NOTICES.md)中；同一文件也随应用分发到 `Contents/Resources/THIRD_PARTY_NOTICES.md`。其他第三方素材保留各自许可。
