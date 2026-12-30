<h1 align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae.svg" alt="" width="56" valign="middle"> BAE
</h1>

<p align="center">
  <!-- 星标和下载量等数字好看了再加回来：shields.io 的 github/stars 和 github/downloads/total。 -->
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-3B6BFF?style=flat&labelColor=24292f" alt="许可证 Apache-2.0"></a>
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows-3B6BFF?style=flat" alt="支持 macOS 和 Windows">
  <a href="https://www.bilibili.com/video/BV1cbSGz1EgS"><img src="https://img.shields.io/badge/B%20%E7%AB%99-%E8%A7%86%E9%A2%91%E4%BB%8B%E7%BB%8D-3B6BFF?style=flat&labelColor=24292f&logo=bilibili&logoColor=white" alt="B 站上的视频介绍"></a>
  <a href="https://rimlight.studio/"><img src="https://img.shields.io/badge/%E4%B8%AA%E4%BA%BA%E4%B8%BB%E9%A1%B5-rimlight.studio-3B6BFF?style=flat&labelColor=24292f&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyIj48Y2lyY2xlIGN4PSIxMiIgY3k9IjEyIiByPSIxMCIvPjxwYXRoIGQ9Ik0yIDEyaDIwTTEyIDJjMyAzIDQgNi41IDQgMTBzLTEgNy00IDEwYy0zLTMtNC02LjUtNC0xMHMxLTcgNC0xMHoiLz48L3N2Zz4%3D&logoColor=white" alt="作者的个人主页 rimlight.studio"></a>
  <a href="https://qm.qq.com/q/wgpptdayJM"><img src="https://img.shields.io/badge/QQ%20%E7%BE%A4-1141870662-3B6BFF?style=flat&labelColor=24292f&logo=qq&logoColor=white" alt="BAE 交流 1 群，QQ 群号 1141870662，点开加入"></a>
</p>

<p align="center"><sub>中文 · <a href="README.en.md">English</a></sub></p>

## BetterEffects 0.2.10 · Cotorsky Windows 定制版

这个分支为 Windows 上的 AE 工程增加了跨帧缓存、嵌套合成预计算和可选的 GPU 效果适配器。本次重点优化 Twixtor Pro 的单帧计算与 4K 输入传输，保留工程中的光流模式和原始采样时间。

**当前版本**　`main` 与官方 0.2.10 同步。`cotorsky` 在相同版本上维护定制代码，以源码发布。官方安装包和应用内官方更新不包含这里的定制功能。

| 我想做什么 | 从这里开始 |
| --- | --- |
| 使用 Windows 定制功能 | 选择 `cotorsky` 分支，按下方步骤编译主程序和插件进程 |
| 直接安装官方版 | `main` 跟踪[上游项目](https://github.com/FELIXDAD/BetterEffects)。[官方下载](https://github.com/FELIXDAD/BetterEffects/releases)提供 Windows 和 macOS 安装包 |
| 从旧定制版升级 | [查看本次合并与升级说明](#从旧定制版升级) · [Windows 构建细节](local/windows/README.md) |
| 在 AE 2027 中使用独立插件和脚本 | [查看适配器、预热与还原步骤](local/windows/plugins/README.md) |

### 从源码启动

在 Windows x64 上按[编译指南](docs/BUILDING.md)准备 Rust、MSVC 和 Windows SDK。在仓库根目录打开 PowerShell，执行以下命令。`BAE_AEX_STAGED` 只对当前终端及其子进程生效。

~~~powershell
cargo build --release --locked -p bae -p bae-aex-runner
$env:BAE_AEX_STAGED = '1'
.\target\release\bae.exe --version
.\target\release\bae.exe gpu-info
.\target\release\bae.exe
~~~

主程序和 `bae-aex-runner.exe` 需要使用同一版本并放在同一目录。以上命令构建 BAE 并启用插件帧的 GPU 缓冲传输。CUDA 效果适配器需要[另行构建和部署](#ae-2027-与-bae-共用的-9-款效果适配器)。如需内置的 SM 120 散景内核，请参阅 [Windows 构建说明](local/windows/README.md#windows-构建)。

### 试渲染一个镜头

将示例中的工程、合成名称和输出路径换成自己的。下面从第 0 帧渲染到第 11 帧，包含两个端点，使用合成原始分辨率。选择尚不存在的输出文件。

~~~powershell
.\target\release\bae.exe render ".\project.aep" --comp "Main" --frames 0-11 --resolution full --format h264 --bitrate 15 --out ".\preview.mp4"
~~~

确认素材、字体、插件和画面后，可将 `--frames 0-11` 换成 `--frames all`。终端中的 `eval` 表示合成求值时间，`render` 表示单帧渲染时间。排查缺失效果或离线素材时可加 `--json` 查看结构化报告。

### 从旧定制版升级

先备份程序目录和工作区，再从同一提交构建并更换主程序与插件进程。第三方插件沿用已验证的安装。升级前后可用同一份工程副本导出短 PNG 序列，对比字体、遮罩、光流和透明边缘。

| 上游版本 | 此分支直接使用的官方实现 |
| --- | --- |
| [0.2.8](docs/releases/0.2.8.md) | 重命名时更新表达式引用，支持更深的 Duik 依赖链，修正 Deep Glow 2 零曝光，改善 Windows 显卡异常后的工程恢复 |
| [0.2.9](docs/releases/0.2.9.md) | 修正 FX Console 重复加效果，支持中文搜索和快照，补齐旧插件接口，改善逐字 3D 蒙版与素材入出点保存 |
| [0.2.10](docs/releases/0.2.10.md) | 修复宋体等含位图字体的轮廓绘制，以及部分 Roto 笔刷和可变字体轴导致的 AEP 保存问题 |

**AEP 往返限制**　请保留原始 AEP，先在副本上操作。0.2.10 改进了保存流程，但部分笔刷修改和旧文件修复仍需在 AE 里复核。尤其要检查 Roto 笔触和可变字体轴名称。含笔触的工程从 .bae 存回 .aep 仍有丢失风险。[上游限制](docs/releases/0.2.10.md)

工作区导入现在直接保留 CEP 标签和原版 textevo2。升级现有工作区无需重新导入。调整图层混合、预合成边界和预渲染请求复用继续由上游负责。

## Cotorsky 的开发内容

[9 款 CUDA 适配器](#ae-2027-与-bae-共用的-9-款效果适配器) · [多帧渲染与 GPU 预热](#ae-2027-多帧渲染与-revision-gpu-预热) · [Ignite 预设](#ignite-旧工程与预设) · [脚本和面板](#script-panel-修复与-cep-扩展兼容)

### BAE 渲染优化

- **静态图层缓存**　例如，镜头在移动，背景图上的散景却没有变化。只要输入、参数和依赖仍然匹配，BAE 就能复用上一帧的散景结果，再计算这一帧的图层变换。支持符合条件的 Bokeh 和 Glitch 图层。[缓存判断](crates/bae-aex/src/effect.rs)
- **并行渲染与嵌套合成**　当两层 Bokeh 互不依赖、插件支持多线程且显存充足时，BAE 可以并行处理两层。导出嵌套合成时，BAE 根据子合成的实际时间匹配相邻帧，避免直接套用父合成时间。[双层调度](crates/bae-aex/src/effect/parallel.rs) · [嵌套合成](crates/bae-render/src/export/nested.rs)
- **GPU 缓冲与显存内计算**　启动模板通过 `BAE_AEX_STAGED=1` 启用 GPU 缓冲传输。符合条件的 YY_Ramp+ 渐变可直接在显存中生成，减少图像在 CPU 和 GPU 之间的往返。[GPU 缓冲](local/windows/gpu/README.md) · [渐变着色器](crates/bae-aex/src/effect/ramp.wgsl)

### BAE 工程还原与资源管理

- **Twixtor Pro 单帧计算**　在通过版本校验的 Windows 插件进程内复用工作线程，保留每批任务的分块、编号及同步顺序。[线程调度](crates/bae-aex-runner/src/host/temporal_workers.rs)
- **4K 输入与跨帧缓存**　当采样时间窗口移动时，复用内容和转换方式都一致的输入。有效图像可以在内存中移位，减少 GPU 回读。显存紧张时缩减提前计算，并可将少量已完成的结果暂存在系统内存。[输入传输](crates/bae-aex/src/effect/temporal_inputs.rs) · [缓存与内存限制](crates/bae-aex/src/effect/temporal_cache.rs)
- **光流模式**　`BAE_AEX_STAGED=1` 控制宿主的图像传输。插件内的 `Use GPU` 由工程决定。切换插件的 CPU 与 GPU 路径可能改变像素。未知版本、依赖不明确或资源不足时相应优化会停用。
- **网格与渐变**　修正非方形网格的行列顺序，保留 YY_Ramp+ 在 AE 中的完整图层边界。[网格变形](crates/bae-model/src/mesh_warp.rs) · [渐变边界](local/windows/plugins/fourfx/src/ramp_bounds.rs)
- **视频解码**　修正 Windows 读取部分 MP4 时首帧偏晚的问题，避免跳转后重复扣除时间偏移。[Media Foundation 时间戳处理](crates/bae-media/src/media_foundation/mod.rs)

### AE 2027 与 BAE 共用的 9 款效果适配器

| 效果 | 可加速的操作举例 |
| --- | --- |
| Crossphere Bokeh | 多边形光圈散景、高光加权 |
| YY_Ramp+ | 线性、径向和反射渐变 |
| Glitch 7in1 | RGB 通道位移、固定参数下的扭曲映射复用 |
| OLM DirectionalBlur | 单向和双向模糊 |
| OLM KiraKira | 水平和垂直星芒 |
| PSOFT P_Deband | 保留边缘的色带平滑 |
| PSOFT P_BlurRGB | 分通道方框模糊和高斯模糊 |
| EFX Chromatic Aberration | 分通道缩放产生的色差 |
| AE Pixel Sorter 2 | 90° 模式下的行内分段像素排序 |

**使用条件**　以上 9 款适配器面向 Windows x64、CUDA 13.0 和计算能力 12.0 的 NVIDIA 显卡。请自行安装有使用许可且版本匹配的原厂插件。仓库不附带原厂插件，原版 BAE 安装包也不包含这些定制功能。

**画面与兼容性**　适配器仅加速部分 8 位和 16 位输入。32 位浮点、不支持的参数组合等交给原厂处理。部分算法采用近似计算，交付前请检查高光、透明边缘和渐变纹理。构建前请核对插件路径和文件指纹，备份原件。

[BAE 编译指南](docs/BUILDING.md) · [Bokeh 构建与恢复](local/windows/plugins/bokeh/README.md) · [其余 8 款效果的支持范围与开关](local/windows/plugins/fourfx/README.md)

### AE 2027 多帧渲染与 RE:Vision GPU 预热

队列脚本可识别 66 个 RE:Vision 效果。其中 32 个带 GPU 开关，[调度适配器](local/windows/plugins/revision/)会错开它们的首次初始化，在内存或显存紧张时减少并发请求，余量恢复后再放开并发。其余 34 个保留原插件文件。所有效果仍由原厂插件计算。

| 使用场景 | 在 AE 的「文件 → 脚本」中运行 |
| --- | --- |
| 希望提前完成首次 GPU 初始化 | [RE:Vision GPU 预热](local/windows/deploy/BAE%20-%20REVision%20GPU%20Warmup.jsx) 扫描当前合成，按选择渲染临时测试帧。预热后请在同一 AE 进程导出。 |
| 使用 RE:Vision 效果导出单个视频 | [RE:Vision 多帧导出](local/windows/deploy/BAE%20-%20REVision%20MFR.jsx) 在渲染开始前按可用资源设置并发上限和缓存清理间隔，保留多帧渲染，默认沿用原效果的 CPU/GPU 设置。 |
| 普通 H.264 队列导出 | [H.264 多帧导出](local/windows/deploy/BAE%20-%20MFR%20H264.jsx) 根据可用资源调整本次任务的渲染设置，并检查输出的视频轨。 |

两个导出脚本任选其一，也可以直接使用 AE 渲染队列。预热会把初始化时间提前，单次短片的总耗时可能增加。重启 AE 或变更参数后可能再次初始化。并发控制无法保证显存占用的硬上限。请核对原厂授权，并在交付前抽查水印和画面。

### Ignite 旧工程与预设

- [Witness Protection 和 Dehaze](local/windows/plugins/ignite/) 提供独立实现，沿用原效果的内部标识和参数编号，画面可能有差异。请先用工程副本对照。
- [序列清理保护](local/windows/plugins/ignite-sequence/) 处理旧版 Ignite 应用动画预设后释放空数据时的崩溃。覆盖 51 个效果，渲染仍交给原插件。
- [预设转换工具](local/windows/plugins/ignite/presets/make_scripts.py) 从本地参数数据生成 ScriptUI 面板和导出脚本，再由 AE 保存原生 `.ffx`。仓库不含预设内容、第三方安装包或授权文件。

[适配器构建和脚本用法](local/windows/plugins/README.md) · [Windows 部署说明](local/windows/README.md)

### Script Panel 修复与 CEP 扩展兼容

在 BAE 中打开 AE 脚本面板时，可能遇到按钮不显示、脚本初始化失败或长文本超出窗口等问题。这个分支为 3 个 ScriptUI 面板提供了[兼容加载脚本](local/windows/panels/loaders/)，由加载脚本补齐缺失的接口，再调用用户本机保留的原始 `.jsxbin` 文件。

| ScriptUI 面板 | 修复内容 |
| --- | --- |
| Explode Shape Layers | 补齐 JSON 接口，处理带引号的命令调用。将 7 个自绘按钮映射为 BAE 原生图标按钮，保留悬停图标和点击操作。 |
| TextExploder | 补齐 JSON 解析与序列化，修正带引号的外部命令参数，让字符拆分控件正常显示。 |
| textevo2 | 使用原生窗口边界和布局接口，无需加载脚本。 |
| iExpressions 3 | 将许可页的长文本分页，保留原有勾选与确认操作。面板需手动打开，修复范围仅限许可页显示。 |

**CEP 扩展面板**　BAE 内置子进程调用、主机名读取和 HTTP 请求超时支持。扩展使用 [BAE 的原生接口](crates/bae-cep/src/node_more.js)，无需向页面注入旧版兼容脚本。

**使用范围**　面板修复覆盖启动和控件显示，未逐项验证编辑功能。请自行准备第三方脚本、扩展和许可。AutoSway 和 Universe Dashboard 的兼容性仍需复核。FX Console 使用常驻插件的 Ctrl+空格入口，旧版 JSX 面板独立处理。

### Windows 工作环境

[工作区导入脚本](local/windows/workspace/import/)将 AE 面板分组和停靠位置映射到 BAE。[布局修复脚本](local/windows/panels/apply_once.py)会跳过用户已调整的布局，并在写入前备份工作区。另见[启动器与 MCP 连接配置](local/windows/launch/)。

---

## BAE 原版介绍

以下为 [FELIXDAD 的 BAE 项目](https://github.com/FELIXDAD/BetterEffects) 原版说明。下载链接和性能数据均来自上游项目。

<h2 align="center">开源、免费的 AE 替代品。</h2>

<p align="center">
  直接打开你的 .aep，AE 的插件和脚本接着用。<br>
  几个人能一起改同一个项目，AI 也能动手帮忙。
</p>

<p align="center"><sub>BAE 是 BetterEffects 的简称。兼容 After Effects 工程。BAE 是独立的软件，与 Adobe 没有关系；After Effects 是 Adobe 的商标。</sub></p>

<!-- 宣传片上线后，“看看它怎么工作”换成视频链接。 -->
<h3 align="center"><a href="https://github.com/FELIXDAD/BetterEffects/releases/tag/v0.2.10"><ins>下载 BAE</ins></a> &nbsp;·&nbsp; <a href="#能做什么"><ins>看看它怎么工作 →</ins></a> &nbsp;·&nbsp; <a href="https://github.com/FELIXDAD/bae-promo-film"><ins>宣传片工程</ins></a></h3>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae-hero.jpg" alt="BAE 的主界面：蓝色动效工程的合成、时间轴和属性面板；右下是 Claude 通过 MCP 搭这个工程时的真实调用记录" width="960">
</p>

## 跑分是 AE 的 11 倍

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/score-zh-dark.svg">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/score-zh-light.svg" alt="总分：BAE 0.2.4 是 302976，After Effects 26.2.1 是 28090。2D：3408 对 409；3D：4172 对 404；跟踪：1956 对 134" width="960">
</picture>

<sub>按 PugetBench 公开的公式计算，场景是我们自己的，同一台 Mac mini M6，越高越好。[每一项和怎么算的](docs/performance.md#跑分)</sub>

## 同一个工程，AE 渲染用时是 BAE 的 4 到 14 倍

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/speed-zh-dark.svg">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/speed-zh-light.svg" alt="BAE 和 After Effects 渲染同一个工程用的秒数，八个场景：形状和文字 0.48 对 6.9，模糊加投影 0.51 对 6.4，预合成套四层 0.73 对 8.2，三维图层加灯光 0.99 对 10.2，影片调色 0.77 对 6.1，混合模式 2.4 对 16.2，模糊过的轨道遮罩 1.1 对 7.1，蓝宝石 S_Glow 2.0 对 8.8" width="960">
</picture>

同一台 Mac mini M6、同一个工程，从启动程序算到最后一帧写完，各渲三遍取中间那一遍；画面和 AE 平均差最多 0.44 级（满分 255）。BAE 0.2.4，2026-12-25 量的，换一台电脑数字会不同。

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/export-zh.webp" alt="两边同时导出同一个工程的录屏，60 倍速：BAE 0.2.4 用 1 分 13 秒，After Effects 26.2.1 用 20 分 30 秒" width="960">

Adobe 的多帧渲染基准工程，放大到 4K 60 帧，1033 帧，在两边的窗口里点“渲染”，录屏加速 60 倍。右边是 0.2.4。[怎么录的](docs/performance.md#导出-adobe-的基准工程)

预览播放、Windows 上的数字、比上一版变慢的地方、哪些没比，都在[性能对比](docs/performance.md)；脚本和场景也公开，[可以自己量](tools/ae-compare/README.md)。

## 能做什么

<table>
<tr>
<td width="50%" valign="middle">

### 打开 .aep，存回 .aep

用 BAE 打开你的 AE 工程，图层、关键帧、表达式、蒙版和效果都在。改完存回 .aep，覆盖前自动留一份备份。

[文档 →](docs/user/ae-interop.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.jpg" alt="打开一个 AE 做的 .aep，依次展开标题的关键帧、圆点的表达式、面板的蒙版和背景的效果" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### AE 插件和脚本接着用

AE 插件文件夹里的第三方效果插件直接能用；.jsx 脚本、ScriptUI 和 CEP 扩展面板也能跑。动图里一个脚本给 30 个图层上了色。

[文档 →](docs/user/ae-plugins.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-script.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-script.jpg" alt="运行 rainbow-labels.jsx 之后，时间轴上的图层条从一种颜色变成一层层不同的颜色，弹出脚本的结果" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 图表编辑器

拖关键帧的贝塞尔手柄，速度曲线和画面实时跟着变。

[文档 →](docs/ui/motion-parity.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-graph.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-graph.jpg" alt="在图表编辑器里拖关键帧的贝塞尔手柄，曲线和查看器里的画面跟着变" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 三维模型

glTF、GLB、OBJ、FBX 直接当图层用，和文字、灯光在同一个合成里，前后互相遮挡。

[文档 →](docs/releases/0.2.0.md#3d跟踪与视觉工具)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-model.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-model.jpg" alt="大理石胸像在“BAE”大字前面慢慢转动，一行“同一个合成”从胸像前面经过，压在胸像上的部分变成黑字" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 几个人一起改

项目放在共享文件夹里（比如 NAS），各自打开就是一起改：看得到别人在改哪个图层、鼠标在哪。

[文档 →](docs/user/collab.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-collab.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-collab.jpg" alt="查看器里，别人正在改的文字上标着他的名字" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 让 AI 动手

BAE 自带 MCP 接口。动图是 Claude 写的 MCP 调用从空工程一步步搭出这段蓝色动效（4 倍速），每一步都能看、能撤。

[文档 →](docs/agent-guide/connect-claude-code.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-agent.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-agent.jpg" alt="Claude 通过 MCP 往合成里一层层加瓷砖，画面上标着 claude-code 正在做的那一步" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 版本历史和分支

随时存一个有名字的版本，选中就能恢复；想试新方向就开个分支，不影响主线。

[文档 →](docs/user/collab.md#版本和分支)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-history.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-history.jpg" alt="在版本历史里选中“初稿：宝蓝”，恢复后画面的底色从紫色变回宝蓝" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 打包只带用到的片段

“打包项目”把工程和素材收成一个 .baez；勾上“整合并修剪”，长素材只留用到的几秒。例如 344 MB 的视频只用了 4 秒，打包后 23 MB。

[文档 →](docs/user/project-files.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-pack.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-pack.jpg" alt="打包项目对话框：勾上“整合并修剪”，存成单个 .baez" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 换一身界面

除了 AE 原来的样子，还有 BAE、VS Code、Codex、Claude Code、Dracula、Nord 等风格的皮肤，也能自己调颜色。

[文档 →](docs/ui/skins.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-skins.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-skins.jpg" alt="同一处界面在 BAE、VS Code 深色和浅色、Claude Code、Dracula、Nord 皮肤下的样子" width="100%"></picture>
</td>
</tr>
</table>

### 还有这些

- **AE 动画预设**：装了 AE，它自带的 621 个 `.ffx` 预设会自动列出来，双击就能用。
- **表达式**：常见写法编译执行，表达式多的工程也快；报错文字和 AE 一样。
- **三维**：3D 模型图层带材质和贴图，还有阴影、文字和形状的挤出与斜面、环境光照明。
- **跟踪和抠像**：3D 摄像机跟踪器、变形稳定器、Roto 笔刷和调整边缘、内容识别填充、操控点工具。
- **文字**：直排文字、逐字 3D、文字动画器和选择器，新装的字体马上能用。
- **渲染队列**：AE 26 的布局，导出 H.264、HEVC 和图片序列；命令行 `bae render` 能批量渲染。
- **MCP 工具**：AI 助手能读工程、建合成和图层、加效果、设关键帧、存版本、撤回。
- **一个完整的例子**：宣传片的工程公开在 [bae-promo-film](https://github.com/FELIXDAD/bae-promo-film)，2 分 41 秒，4K 60 帧，动画都是 Claude 在 BAE 里搭的，打开就能看每个关键帧。
- **中文界面**：菜单和术语按 AE 官方中文版，中英文随时切换，不用重启。

## 能打开什么

- 工程　`.aep` `.bae` `.baez`，还有 AE 做的动态图形模板 `.mogrt`
- 脚本和扩展　`.jsx` `.jsxbin`　CEP 扩展面板
- 插件　`.aex`（Windows）　`.plugin`（Mac）
- 视频　`.mov` `.mp4` `.m4v`（ProRes、H.264、HEVC、QuickTime Animation）；装上解码组件还能读 AV1、VP9、CineForm、DNxHD、MXF、WMV。Windows 上读 H.265（HEVC）也要它，BAE 会提示，点一下就下载，见[说明](docs/user/h265.md)
- 图片　`.png` `.jpg` `.tif` `.exr` `.dpx` `.psd` `.psb` `.webp` `.bmp` `.tga` `.gif`（动画也行）
- 矢量　`.ai` `.pdf`
- 三维模型　`.gltf` `.glb` `.obj` `.fbx`
- 声音　`.wav` `.aif` `.mp3` `.m4a` `.aac` `.flac`
- 数据　`.json` `.csv`

导出：MP4 和 MOV（H.264、HEVC、ProRes）、PNG / JPEG / TIFF / TGA / EXR 序列、WAV，另外能导出 AE 脚本 `.jsx` 和 Lottie `.json`。

## 安装

到 [0.2.10 发布页](https://github.com/FELIXDAD/BetterEffects/releases/tag/v0.2.10) 下载和你的系统对应的文件。

- **Mac**：`aarch64-macos.dmg`，Apple 芯片，macOS 12 及以上。打开后把 BAE 拖进“应用程序”。
- **Windows**：`x86_64-windows.zip`，Windows 10 / 11，64 位。完整解压后双击 `bae.exe`。

<details>
<summary>Mac 第一次打开被拦住？看这里</summary>

安装包没有经过苹果公证，要放行一次：

1. 双击打开 BAE。系统说无法验证这个应用时，先关掉提示。
2. 打开“系统设置 → 隐私与安全性”，往下找到关于 BAE 的提示，点“仍要打开”。
3. 再确认一次“打开”。之后就能直接打开了。

Windows 上如果出现“Windows 已保护你的电脑”，点“更多信息”，再点“仍要运行”。

</details>

详细步骤见 [安装和第一次打开](docs/user/install.md)；改了什么见 [0.2.10](docs/releases/0.2.10.md)、[0.2.9](docs/releases/0.2.9.md)、[0.2.8](docs/releases/0.2.8.md)、[0.2.7](docs/releases/0.2.7.md)、[0.2.6](docs/releases/0.2.6.md)、[0.2.5](docs/releases/0.2.5.md)、[0.2.4](docs/releases/0.2.4.md)、[0.2.3](docs/releases/0.2.3.md)、[0.2.2](docs/releases/0.2.2.md)、[0.2.1](docs/releases/0.2.1.md)、[0.2.0](docs/releases/0.2.0.md) 的发布说明和[更新记录](CHANGELOG.md)。

## 还不行的

- 存回 `.aep` 只在 AE 2026 上验证过：159 个真实工程由 BAE 重新写出，全部能打开。还写不进去的不多：在 BAE 里新加的编号、应用颜色 LUT、旧版对象遮罩这三个效果，胶片和对数的颜色配置文件，`.spi1d`、`.spi3d` 格式的 LUT。保存之前会列出来。
- 不支持 Cineware 和 mocha shape，其他第三方插件还在一款一款地试。
- `wiggle()` 和 `random()` 晃动的幅度、快慢和 AE 一样，但同一帧的具体数值不同。
- 浮动面板在 Windows 上还画在主窗口里，独立窗口目前只有 Mac 版。
- 还没有 Intel Mac 和 Linux 的安装包。

## 遇到问题

点“帮助 ▸ 报告问题...”，会打开新建问题的网页，BAE 版本、系统和显卡已经填好；也可以自己到 [Issues](https://github.com/FELIXDAD/BetterEffects/issues/new) 提。再写上：怎么做会出问题、截图或录屏、日志（Mac 在 `~/Library/Logs/BAE/`，Windows 在 `%LOCALAPPDATA%\BAE\Logs\`），能的话再附一个能复现问题的小工程。

## 给开发者

[编译和运行](docs/BUILDING.md) · [产品愿景](docs/VISION.md) · [技术架构](docs/ARCHITECTURE.md) · [工作流](docs/WORKSTREAMS.md) · [给开发 Agent 的规则](AGENTS.md) · [用户文档](docs/user/README.md)

## 许可证

[Apache License 2.0](LICENSE)。After Effects 是 Adobe 的商标；BAE 是独立的开源项目，和 Adobe 没有关系，也没有得到 Adobe 的认可。

## Star History

<a href="https://star-history.com/#FELIXDAD/BetterEffects&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=FELIXDAD/BetterEffects&type=Date&theme=dark">
    <img src="https://api.star-history.com/svg?repos=FELIXDAD/BetterEffects&type=Date" alt="Star History 曲线：BetterEffects 在 GitHub 上的 star 数随时间的变化" width="800">
  </picture>
</a>
