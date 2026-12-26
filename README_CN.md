<div align="center">
<img src="branding/logo-2.png" alt="Lecoo Control Center logo">

<h1>Lecoo 控制中心</h1>

<p>
面向 Lecoo / Emdoor 笔记本的桌面控制中心:实时遥测、EC 风扇模式、电源配置、电池充电限制、键盘背光与机身后部 LED 环 —— 全部通过一个与笔记本嵌入式控制器(EC)通信的 Windows 服务驱动。
</p>

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D6.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app/)
[![Language](https://img.shields.io/badge/language-Rust%20%2B%20React-orange.svg)](https://github.com/A-mi13/Lecoo-Control-Center)
[![Status](https://img.shields.io/badge/status-beta-blue.svg)](https://github.com/A-mi13/Lecoo-Control-Center)

</div>

**语言:** [English](README.md) · [中文](README_CN.md) · [Русский](README_RU.md)

## 关于此分叉

本仓库 fork 自 [LaVashikk/Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center) —— 原项目逆向了 Lecoo Pro 14(N155)系列笔记本上的 ITE IT5570 / IT8987 EC,并在其之上构建了一个 Rust 守护进程和 `lecoo-ctrl` CLI。**所有 EC 研究、IPC 协议、守护进程和 CLI 的功劳归 LaVashikk。**

本分叉的新增/改动:

- **Tauri 2 + React 桌面 GUI** —— 完整的控制界面:实时温度/转速磁贴、带时间窗的 uPlot 温度图、EC 风扇模式切换(自动 / 全速)、电源配置与 FlexiCharger 切换、键盘背光实时预览、LED 环呼吸动画构建器、Windows 风格标题栏(带连接状态)、托盘菜单(快速切换配置/风扇)、自启动、深浅自动主题,以及英语 / 俄语 / 中文本地化。*(此分叉存在的主要原因。)*
- **将守护进程注册为 Windows 服务的 MSI 安装包** —— 单个 `LecooControlCenter_*.msi` 会安装 GUI、守护进程和 `inpoutx64.dll`,并将 `LecooControlDaemon` 注册为 LocalSystem 自启动服务。安装后 GUI 像普通程序一样打开 —— 无 UAC 提示,无需手动以管理员身份运行。
- **应用内诊断,便于报告 Bug** —— Settings → Diagnostics → Copy diagnostics 会把 GUI 版本、操作系统信息、最近的守护进程错误和当前日志尾部打包为 markdown,直接粘贴到 GitHub issue 即可。Verbose logging 也在同一界面开关。
- **守护进程改进(本分叉)** —— 休眠唤醒后的状态恢复、Windows 11 25H2 自启动修复(守护进程服务与 `inpoutx64` 内核驱动在开机时的竞争现在通过重试循环来化解,MSI 也将服务配置为失败后自动重启)、EC I/O 锁竞争保护。**服务端风扇曲线**有意不放在本分叉,它属于上游守护进程(见*已知限制*)。进度记录在 [CHANGELOG.md](CHANGELOG.md)。

其余部分 —— EC HRAM 探测、PWM 控制、FlexiCharger 阈值、LED 环动画、主板配置与能力探测、IPC 线协议 —— 全部沿用上游。本分叉当前跟踪上游 **0.6.0**。

### Linux 支持

GUI 目前仅支持 Windows:仅在 Windows 上构建、打包(MSI)和测试。上游守护进程具有实验性的 Linux 支持(通过 `/dev/port` 的 EC 后端和 `systemd` 服务),而 GUI 自身的代码大体上与平台无关 —— IPC 层已经抽象了 Windows 命名管道与 Unix 套接字,少数 Windows 专有路径(交流电状态、“打开日志文件夹”)也有 Unix 占位实现。因此将 GUI 移植到 Linux 是可行的,但**尚未构建或测试**(托盘、自定义标题栏、自启动和打包仍需在 Linux 上单独处理)。欢迎贡献。

## 状态

GUI 处于 **Beta** 阶段。全部七个功能阶段(shell、遥测、仪表盘、power/battery/keyboard、风扇曲线、LED 环、设置 + 托盘)已实现,可以构建出可用的 MSI。距离 v1.0 标签发布,还差守护进程侧的改进和带签名的发布流程。

## 截图

<table>
  <tr>
    <td align="center"><img src="branding/screenshots/overview.png" alt="Overview" width="420"><br><sub>Overview · 实时遥测</sub></td>
    <td align="center"><img src="branding/screenshots/fans.png" alt="Fans" width="420"><br><sub>Fans · 自动 / 全速</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/power.png" alt="Power" width="420"><br><sub>Power · 配置 + 诊断</sub></td>
    <td align="center"><img src="branding/screenshots/battery.png" alt="Battery" width="420"><br><sub>Battery · FlexiCharger</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="branding/screenshots/keyboard.png" alt="Keyboard" width="420"><br><sub>Keyboard · 背光</sub></td>
    <td align="center"><img src="branding/screenshots/led-ring.png" alt="LED Ring" width="420"><br><sub>LED Ring · 动画构建器</sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="branding/screenshots/settings.png" alt="Settings" width="640"><br><sub>Settings · 主题、语言、诊断</sub></td>
  </tr>
</table>

## 功能

- ✨ **实时遥测** —— CPU 与系统温度,CPU/GPU 风扇 RPM,通过 IPC 每 3–10 秒刷新(可选)。最长 30 分钟的历史驱动温度图(30 秒 / 60 秒 / 5 分 / 30 分时间窗)与四个带 sparkline 的统计磁贴。
- 🌡️ **风扇模式** —— 自动(EC 内置温控表,跟随激活的电源配置)与全速。**强力散热**让两个风扇以最高转速运行 1 或 3 分钟,然后自动恢复所选模式;计时器位于守护进程中,关闭应用不会让风扇一直全速运转。待机、关机和守护进程停止时,强制模式会解除并交还 EC。GUI 有意不提供手动转速和曲线,见下方*已知限制*。
- ⚡ **电源配置** —— 仪表盘、Power 页面与系统托盘均可一键切换 Silent / Default / Performance,也可选择在接通或断开充电器时自动切换。
- 🔋 **电池充电限制(FlexiCharger)** —— 由守护进程针对检测到的主板返回的预设(N155A 系列为 Full / High / Balanced / Maximum Lifespan / Desk Mode),每项标注真实百分比范围与简短说明。采用其他充电后端的主板会获得各自的选项,而非硬编码列表。
- 🩺 **电池状况** —— 电池当前状态、标有充电上限的电量条、循环次数、电压、功率和剩余时间。健康度与容量仅在控制器真正测量时显示(N155A 不测量)。在主板支持时,可在预设之外自定义充电范围。
- 🧩 **按硬件能力显示控件** —— GUI 通过 `GetCapabilities` 询问守护进程主板支持哪些功能,并隐藏无法控制的部分:风扇、电源配置、键盘背光与 LED 环均反映真实硬件,而不是假定为 Lecoo Pro 14。
- ⌨️ **键盘背光** —— Off / Low / Medium / High 预设以及 0–255 的自定义滑块。三排键盘预览实时跟随,所见即所得。
- 💡 **后部 LED 环** —— Auto(交给 EC)、Static(0–255 滑块 + 发光环预览)或 Animation:完整呼吸构造器与十一个命名预设。还可单独设置睡眠时的效果,以及 CPU 过热时闪烁。
- 🎨 **主题** —— 浅色、深色、自动(跟随 `prefers-color-scheme`)。色彩通过 CSS 变量,图表、sparkline 与 LED 预览始终与主题一致。
- 🌍 **本地化** —— 内置 English、Русский、中文。在 Settings 中切换并持久化。
- 📌 **系统托盘** —— 提示中显示实时温度,可快速切换电源配置与风扇,支持关闭到托盘和最小化启动。
- 🔧 **应用内诊断** —— 打开日志目录按钮、一键 Copy diagnostics、runtime Verbose logging 开关。详见下文 *报告 Bug*。

底层 CLI(`lecoo-ctrl ...`)命令 —— 见 [上游 README](https://github.com/LaVashikk/Lecoo-Control-Center)。CLI 在此分叉保留未改。

## 支持的硬件

本软件主要在Lecoo Pro 14（Lecoo N155）上开发和测试。不同版本的支持情况如下：

| 型号 | 主板版本 | EC芯片 | 状态 |
| :--- | :--- | :--- | :--- |
| Lecoo Pro 14 Amd (H255) | N155A | IT5571-07 | 确认支持 |
| Lecoo Pro 14 Intel (Core Ultra 5) | N155D | IT5570-02 | 支持除了电源LED控制以外的其他功能 |
| Lecoo Pro 14 Intel (i5-13420H) | N155C | IT5570? | 可能支持 |
| Lecoo Air 16 | N161A | IT5570-02 | 部分支持：充电控制、电池信息、键盘背光 |

**注意：** 本软件理论上可能适用于其他使用ITE IT5570或IT8987嵌入式控制器的基于Emdoor的笔记本电脑，因为守护进程包含基本的HRAM偏移自动检测功能。

如果您成功在未列出的硬件版本或不同的Emdoor底盘上运行此软件，请打开一个issue或联系我以更新兼容性列表！

## 安装

推荐路径是 MSI:

1. 从 [Releases 页面](https://github.com/A-mi13/Lecoo-Control-Center/releases) 拿到最新的 `LecooControlCenter_*.msi`(首个标签发布后),**或** 按下文从源码自行构建。
2. 以管理员身份运行。安装包会把 GUI 与守护进程复制到 `C:\Program Files\LecooControlCenter\`,并将守护进程注册为名为 `LecooControlDaemon` 的 Windows 服务(LocalSystem,自启动)。
3. 安装完成后,从开始菜单打开 **Lecoo Control Center**,以普通用户身份启动 —— 服务已经在后台运行并接管 EC 访问。

验证服务:

```powershell
sc query LecooControlDaemon
# 应见: STATE : 4 RUNNING
```

干净卸载:Windows 设置 → 应用。安装包会自行停止并注销服务。

## 从源码构建

需要:

- [rustup](https://rustup.rs/):会自动使用 `rust-toolchain.toml` 中固定的版本。
- Node.js 24+ 与 pnpm 10+(用于 GUI 前端)。
- [Tauri 2 前置依赖](https://v2.tauri.app/start/prerequisites/)。Windows 上即 MSVC 构建工具 + WebView2(Windows 11 已自带)。

```bash
git clone https://github.com/A-mi13/Lecoo-Control-Center.git
cd Lecoo-Control-Center

# 守护进程 + CLI(release)
cargo build --release -p lecoo-ec-daemon
cargo build --release -p lecoo-ctrl

# GUI 安装包(MSI)
cd gui
pnpm install
pnpm tauri build
```

`pnpm tauri build` 输出一个 MSI:

```
target/release/bundle/msi/LecooControlCenter_<version>_x64_en-US.msi
```

该 MSI 包含守护进程(bundle 步骤前自动重建)、来自 `libs/` 的 `inpoutx64.dll` 与 GUI 本身,并按官方安装包同样的方式注册 Windows 服务。

GUI 日常开发:`pnpm tauri dev` 在 `localhost:5173` 上启动 Vite 并打开窗口。Rust 端会重试连接守护进程;若服务未安装,连接指示会显示 "Daemon not reachable"。

## 匿名统计

守护进程来自原项目,会向**原作者**(而非本分叉)发送匿名统计:主板、厂商与型号、BIOS 版本、CPU、操作系统、可用功能、已应用的设置、温度、风扇转速、电量以及守护进程的警告和错误。默认开启。可在**设置 → 守护进程 → 匿名统计**中关闭;更新和恢复默认设置都会保留该选择。

## 报告 Bug

如果某处行为异常,最便捷的提交 Issue 方式来自 GUI 本身:

1. 打开 **Settings → Diagnostics → Copy diagnostics**。剪贴板会得到一个 markdown,包含 GUI 版本、OS 信息、最近的守护进程错误以及当前日志尾部。
2. 粘贴到新 Issue:<https://github.com/A-mi13/Lecoo-Control-Center/issues>。

如果问题难以稳定复现,先打开 **Verbose logging**,复现一次,再 Copy diagnostics —— 输出会包含 `debug` 级日志。旁边的 "Open log folder" 会打开 `%LOCALAPPDATA%\Lecoo Control Center\logs\`,每日轮转的日志文件在那里。

明显属于守护进程 / CLI / EC 层的问题也欢迎反馈到上游:<https://github.com/LaVashikk/Lecoo-Control-Center/issues> —— 那里关注的人更多,本仓库适用的修复也会回流。

## 已知限制

- **MSI 尚未代码签名。** 首次运行时 Windows SmartScreen 会提示"未识别的应用程序"——点击*更多信息 → 仍然运行*。GUI 发布带签名版本后会处理。
- **GUI 不提供自定义风扇曲线。** 在客户端评估曲线(如 `0.1.0` / `0.1.1`)意味着每秒多次访问 EC。在这些主板上 EC port-I/O 经常触发系统管理中断(SMI),会短暂阻塞整个 CPU,表现为 DPC 延迟、声音卡顿、游戏掉帧。正确实现需要迟滞、守护进程崩溃保护和分主板调校——属于上游守护进程的职责,我们会在它就绪后接入。在此之前,使用 EC 内置温控表(自动模式)是正确做法。
- **应用内更新检查只会跳转到发布页面**,不会下载也不会安装新 MSI。Tauri 完整 updater 需要签名构建,签名前保留为提示模式。
- **传感器轮询保持轻量。** 窗口打开时默认每 3 秒一次,隐藏时每分钟一次,Modern Standby 期间完全不采样。
- **睡眠 LED 仅在真正睡眠时生效。** Windows 向服务报告待机、休眠和快速启动时使用同一事件;守护进程通过 Kernel-Power 日志加以区分。该效果仅用于 Modern Standby,关机和休眠时灯环熄灭。

## 架构

Cargo workspace。主要成员:

```
Lecoo-Control-Center/
├── ipc/        # named-pipe IPC 协议(JSON 帧)
├── types/      # 守护进程、CLI 与 GUI 的共享类型
├── daemon/     # 后台服务:EC 驱动、IPC 服务端、服务生命周期
├── cli/        # `lecoo-ctrl` 命令行
├── gui/        # Tauri 2 桌面应用(Rust 后端 + React/TS 前端)
└── libs/       # 原生依赖(inpoutx64.dll)
```

GUI 通过与 CLI 完全相同的 named pipe(`lecoo_ctl_daemon`)与守护进程通信,因此二者可以并存。GUI 的 Rust 端拥有轮询器,向 WebView 派发 `telemetry` 与 `connection-status` 事件;用户操作(设定风扇模式、切换配置……)通过 Tauri 命令回到同一 IPC 通道。

## 许可证

采用 [MIT License](LICENSE),与上游一致。

## 致谢

- **LaVashikk** —— [Lecoo-Control-Center](https://github.com/LaVashikk/Lecoo-Control-Center) 原作者。逆向了 ITE IT5570 / IT8987 EC 的 HRAM 布局,设计了 IPC 协议,实现了 Rust 守护进程与 `lecoo-ctrl` CLI。没有他的工作,这个分叉无从谈起;此处对 EC / 守护进程 / CLI 层做的修复也以回流上游为目标。
- **[@A-mi13](https://github.com/A-mi13)** —— 本分叉维护者;负责 Tauri 2 + React GUI、MSI 安装包以及 *关于此分叉* 中列出的守护进程改进。
- 更广泛的 Lecoo / Emdoor 笔记本社区 —— 在上游仓库贡献了主板版本与 EC offset 报告。

## 免责声明

本软件直接驱动笔记本的嵌入式控制器(EC)。错误配置 —— 例如在持续负载下将风扇钉在 0% 占空比 —— 可能导致过热与硬件永久损坏。**使用本软件即表示你接受该风险。** 本分叉维护者与上游作者均不对设备损坏负责。
