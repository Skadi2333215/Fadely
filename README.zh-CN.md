<div align="center">

<img src="assets/Fadely.png" width="96" alt="Fadely">

# Fadely

**Capture. Paste. Disappear.**

Windows 11 临时截图工具：截图进剪贴板，文件默认 60 秒后自动删除（可在 15 秒到 10 分钟之间调整）。

[English](README.md) · 简体中文

[![下载](https://img.shields.io/badge/下载-v1.2.6_x64-0078D4?logo=windows11)](https://github.com/Skadi2333215/Fadely/releases/latest)
![平台](https://img.shields.io/badge/平台-Windows_11_x64-informational)
![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)

<a href="https://cdn.jsdelivr.net/gh/Skadi2333215/Fadely@fbbff74ef5f345cb83d100b7ead4b819c13f786d/docs/demo/Fadely.mp4"><img src="docs/demo/preview.gif" width="720" alt="使用 Fadely 调用 Windows 原生截图并粘贴到 Agent 对话框"></a>

**[观看完整演示 · 39 秒 · 中文解说](https://cdn.jsdelivr.net/gh/Skadi2333215/Fadely@fbbff74ef5f345cb83d100b7ead4b819c13f786d/docs/demo/Fadely.mp4)** · [下载 MP4](https://github.com/Skadi2333215/Fadely/raw/main/docs/demo/Fadely.mp4)

</div>

---

给 Agent 发报错截图、界面细节或前后对比图，用完不用手动清理本地文件。

## 特性

- **系统原生截图**：调用 Windows 自带的截图界面，结果直接复制到剪贴板。
- **自动清理**：在系统「屏幕截图」目录保存一份 PNG，默认 60 秒后自动删除（可在 15 秒到 10 分钟之间调整）。
- **不干扰原有截图**：普通 Windows 截图照常工作，Fadely 只管理自己创建的文件。
- **安静**：没有主窗口，只有托盘图标；不扫描文件，不监听剪贴板历史。仅在手动检查更新时连接 GitHub。
- **跟随系统主题**：安装、卸载和托盘面板自动适配浅色和深色模式。

## 界面

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/zh-CN/install-dark.png">
    <img src="docs/v1.2.6/zh-CN/install.png" width="56%" align="middle" alt="安装窗口">
  </picture>
  &nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/zh-CN/tray-dark.png">
    <img src="docs/v1.2.6/zh-CN/tray.png" width="38%" align="middle" alt="托盘菜单与默认设置">
  </picture>
</p>

<details>
<summary>查看快捷键设置和卸载确认窗口</summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/zh-CN/shortcut-dark.png">
    <img src="docs/v1.2.6/zh-CN/shortcut.png" width="45%" align="middle" alt="修改快捷键">
  </picture>
  &nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/v1.2.6/zh-CN/uninstall-dark.png">
    <img src="docs/v1.2.6/zh-CN/uninstall.png" width="49%" align="middle" alt="卸载确认">
  </picture>
</p>

</details>

## 快速上手

1. 下载并运行 [安装包](https://github.com/Skadi2333215/Fadely/releases/latest)。按当前用户安装，默认开机自启，可在安装时关闭。
2. 按 **Ctrl + Shift + S** 框选，或从托盘菜单选「临时截图」。按 Esc 取消。
3. 按 **Ctrl + V** 粘贴截图。
4. 想保留图片？在到期前对文件改名、移动或编辑保存即可。复制一份也行，但原件仍会到期删除。

> [!TIP]
> 如果快捷键与其他应用冲突，可在托盘菜单中修改。

Fadely 默认跟随 Windows 显示语言。点击托盘菜单中的「语言」，可在跟随系统、简体中文和 English 之间循环切换，选择后立即生效并自动保存。

左键或右键点击托盘图标可修改快捷键、调整保留时长、开关截图通知、隐藏托盘图标、开关自启、检查更新或退出。修改快捷键时按下新组合后点「确认」保存，Esc 取消。修饰键可搭配任意键，F1–F24、PrintScreen、Pause、Scroll Lock 也可单独使用。托盘面板支持方向键、Tab、Enter 和 Esc 操作。更新会保留快捷键和自启设置。隐藏托盘图标后，从开始菜单再次启动 Fadely 即可打开菜单。卸载入口在「设置 → 应用 → 安装的应用」。

## 删除机制

<details>
<summary>Fadely 如何确保只删除自己的文件</summary>

- 每张图片单独计时。到期时只检查登记过的原路径，在同一个独占文件句柄上核对文件 ID、创建/写入时间和 SHA-256，匹配后直接删除（不经过回收站）。查看或其他仅修改元数据的操作不会取消自动清理；无法核实身份时保留文件。
- 文件被占用会重试。主动退出时立即尝试清除，仍被占用的留到下次启动。异常中断后会重新加载记录，按原期限处理。休眠时间计入保留时长。
- 临时记录位于 `%LOCALAPPDATA%\Fadely\Pending`，只含文件名、过期时间和校验信息。若退出时仍有文件被占用，卸载后将没有程序继续清理它们。

</details>

> [!IMPORTANT]
> 清理范围仅限本机受管文件。剪贴板、Win + V 历史、已粘贴的内容及云端副本不受 Fadely 管理。若截图目录开启了云同步，文件可能在删除前已上传。

## 系统要求

- 新版 Windows 11 x64
- 支持 `ms-screenclip` 1.2 返回结果的微软截图工具

已验证的环境和限制见[验证记录](验证记录.md)。本地安装包未签名，首次运行可能出现 SmartScreen 提示。

## 从源码构建

需要 Windows x64 Rust 稳定版、Windows SDK 的 `rc.exe` 和 Unicode NSIS 3。MSVC 工具链需要 C++ 构建工具，GNU 工具链需要 MinGW binutils。将工具加入 PATH 后在 PowerShell 中运行：

```powershell
./build.ps1
```

脚本会运行测试、构建 Release，并将安装包写入 `dist/`。更换图标 PNG 后运行 `./assets/icon.ps1` 重新生成 ICO。

| 源码 | 职责 |
| --- | --- |
| [main.rs](src/main.rs) | 消息循环、托盘、单实例与定时调度 |
| [capture.rs](src/capture.rs) | 原生截图请求、结果校验和剪贴板写入 |
| [lifetime.rs](src/lifetime.rs) | 文件创建、归属核验、删除重试与恢复 |
| [settings.rs](src/settings.rs) | 全局快捷键与登录启动设置 |
| [panel.rs](src/panel.rs) | 安装、更新、卸载、托盘、快捷键与提示面板 |
| [installer.nsi](installer.nsi) | 安装、更新与卸载脚本 |

## 反馈

[反馈问题](https://github.com/Skadi2333215/Fadely/issues/new?template=bug_report.md) · [提出功能建议](https://github.com/Skadi2333215/Fadely/issues/new?template=feature_request.md) · [私密报告安全漏洞](.github/SECURITY.md)

## 许可证

[MIT](LICENSE)
