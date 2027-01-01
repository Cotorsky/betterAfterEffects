<div align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae.svg" width="56" alt="">
  <h1>BetterEffects · Cotorsky Windows 定制版<br>BetterEffects · Cotorsky Edition for Windows</h1>
  <p><strong>基于 BAE 0.2.14</strong> · Windows x64 · Apache 2.0</p>
  <p>简体中文 · <a href="README.en.md">English</a> · <a href="https://github.com/FELIXDAD/BetterEffects">上游项目</a> · <a href="docs/user/README.md">使用手册</a></p>
</div>

这个分支面向在 Windows 上继续制作 After Effects 工程的用户。主要改进包括减少变速和散景镜头的重复计算，让旧工程、脚本面板和第三方效果能继续使用，以及在 AE 与 BAE 之间保存工程时保留更多原始信息。

[选择版本](#选择版本) · [版本与兼容性](#版本与兼容性) · [渲染优化](#渲染优化) · [插件适配](#插件适配) · [工作区与面板](#工作区与面板) · [编译与试渲染](#编译与试渲染) · [排查与回退](#排查与回退)

## 选择版本

| 你需要什么 | 入口 | 获取方式 |
| --- | --- | --- |
| 使用 Cotorsky 的定制功能 | `cotorsky` 分支 | 从源码编译。下文的命令适用于这个分支 |
| 使用原作者发布的版本 | `main` 分支 | 下载[官方安装包](https://github.com/FELIXDAD/BetterEffects/releases) |
| 只给 Adobe AE 添加工具 | [独立插件与脚本](local/windows/plugins/README.md) | 按需选择，单独构建和部署 |

**上游 BAE 提供的基础能力**包括 AEP 读写、合成和时间轴、关键帧曲线、表达式、文字与蒙版、3D、插件宿主、多人协作、版本历史和 MCP。详见[原版介绍](https://github.com/FELIXDAD/BetterEffects/blob/v0.2.14/README.md)、[0.2.14 说明](docs/releases/0.2.14.md)和[更新记录](CHANGELOG.md)。

<picture>
  <source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.webp" type="image/webp">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.jpg" alt="上游 BAE 的 AEP 工程与时间轴界面" width="100%">
</picture>

*界面示例来自上游项目。官方安装包和应用内官方更新不包含本分支的定制改动。*

## 版本与兼容性

### 从 0.2.11 升级到 0.2.14

[0.2.12](docs/releases/0.2.12.md) 改进了扩展面板，并在更新定制安装前提供选择。[0.2.13](docs/releases/0.2.13.md) 增加快速搜索，改进 AEP 往返保存。[0.2.14](docs/releases/0.2.14.md) 支持后台保存 AEP、保留渲染队列和解开预合成。使用旧工程时，建议复核嵌入色彩配置、Lumetri、半透明边缘和音频效果。

以下功能已交给上游，定制分支只补充仍有差异的部分。

| 功能 | 当前实现 |
| --- | --- |
| Roto 笔刷 | [#3164](https://github.com/FELIXDAD/BetterEffects/pull/3164) 和 [#3145](https://github.com/FELIXDAD/BetterEffects/pull/3145) 负责增量保存、效果文字和笔触组在 AEP → `.bae` → AEP 之间的保留 |
| 带关键帧的可变字体轴 | [#3163](https://github.com/FELIXDAD/BetterEffects/pull/3163) 已合入上游。[写回逻辑](crates/bae-interop-ae/src/aep/update.rs)从完整的关键帧记录恢复 `wght` 等轴标识 |
| 插件的跨帧输入 | [官方复用机制](crates/bae-aex/src/input_reuse.rs)让重合的画面留在原位置，只更新变化区域。已删除定制版的逐段搬移模块 |
| 网格变形 | [官方导入导出](crates/bae-interop-ae/src/aep/mesh_warp.rs)处理 AE 和 BAE 的行列顺序差异。旧 `.bae` 只对可核实且未编辑的静态矩形网格启用兼容修正 |
| MP4 与 MOV | 采用官方的 [Media Foundation 时间校正](crates/bae-media/src/media_foundation/mod.rs)，移除定制的首帧补偿。升级后建议复核曾经手工补偿过的音画同步点 |
| 效果不透明度 | 采用官方的效果混合逻辑。保留帧优化仅在效果完全不透明、无需蒙版混合且其余条件满足时跳过原始输入 |

### 定制分支继续提供的功能

| 场景 | 此分支做了什么 | 验证范围 |
| --- | --- | --- |
| [保存缺少标签的字体轴](crates/bae-host/src/aep.rs) | 只为有名称的轴生成本地化标题。轴名称和标题都缺失时，保留官方写入器使用四字符标识的机会 | 检查无标题时的 `wght` 回退，以及已有中文和英文字段的保留 |
| [原生 Roto 笔触渲染](crates/bae-vision/src/ae.rs) | 从保存的 AE 选择笔触生成遮罩，让合成预览和导出使用同一套计算 | 对照未冻结的 Classic 前景笔触，详见下节 |
| [AE 2027 参数](crates/bae-interop-ae/src/aep/roto.rs) | 扩展映射，保留 `/mk_quality` 和五个组结束标识，避开笔触显示项 | [回归测试](crates/bae-interop-ae/tests/import.rs)检查新写入 AEP 的参数名称及记录 |
| [带黑白点阵的字体](crates/bae-text/src/render.rs) | 把有轮廓的字形交给 Vello 统一解算，保持字形位置、描边与粗斜体变换一致。彩色字形继续走图片路径 | 保留定制版的 2/255 透明度差上限，同时测试仿粗和仿斜，另测缺字位置和 Windows 字体 |

### 用 AE 的 Roto 笔触预览、渲染和交回工程

用本分支打开带有原生笔触的 AEP，或打开已经保留这些数据的 `.bae`。保持图层和效果开关开启，在合成面板选择**完整分辨率**。预览和导出共用同一条 GPU 分割和跨帧跟踪路径，不需要运行 AE 或先导出遮罩。

- [笔触解码](crates/bae-vision/src/ae.rs)把受支持的选择笔触转换为图层坐标、笔径和起始时间。解码缓存按原始笔触、素材尺寸和帧率区分。已有的 BAE 选择笔触优先。
- [渲染器](crates/bae-effects/src/categories/matte/roto.rs)允许选区沿相连主体生长，剔除没有前景笔触的独立区域。导入的 Classic 模式先做羽化，再调对比度。原始 AE 笔触仍随工程保存。
- **验证范围**为 AE 2027 中未冻结的 Classic 前景笔触。完整分辨率逐帧检查了前景轮廓、颜色和透明度。两款软件各自计算遮罩，边缘数值可能略有不同。半分辨率下，混色边缘可能偏移约一个预览像素。交付前请以完整分辨率复核。
- 冻结缓存、复杂毛发、调整边缘笔触和新版模型的画面仍需单独核对。旧版 `.bae` 若已丢失笔触，请从保留笔触的原始 AEP 重新导入。交回 AE 时另存新的 AEP，并在图层面板核对笔触与算法版本。

渲染实现见 [#3180](https://github.com/FELIXDAD/BetterEffects/pull/3180) 和后续的 [#3310](https://github.com/FELIXDAD/BetterEffects/pull/3310)。官方 0.2.14 已能保留笔触，定制分支仍负责把这些笔触用于预览与导出。另见 [AE 互操作说明](docs/user/ae-interop.md)。

## 渲染优化

| 场景 | 处理方式 | 代码 |
| --- | --- | --- |
| 变速、慢动作 | 对已校验的 Twixtor Pro 组合复用工作线程，每批迭代保持原来的分块、线程编号和同步点 | [单帧调度](crates/bae-aex-runner/src/host/temporal_workers.rs) |
| 时间采样与 4K 输入 | 区分输入纹理尺寸，保留 Twixtor 采样结果和 GPU 缓冲异步提交。下游只读取已解析的保持帧时，跳过无贡献的分支 | [采样缓存](crates/bae-aex/src/effect/temporal_cache.rs) · [渲染图](crates/bae-render/src/graph.rs) |
| 多层散景和静态效果 | 对相互独立的两层 Bokeh 并行计算。输入和参数未变时可复用 Bokeh、Glitch 处理结果 | [双层调度](crates/bae-aex/src/effect/parallel.rs) · [效果缓存](crates/bae-aex/src/effect.rs) |
| 嵌套合成与导出 | 按子合成实际时间准备后续帧，跨帧复用求值结果，并行准备可安全并行的依赖 | [嵌套时间](crates/bae-render/src/export/nested.rs) · [依赖准备](crates/bae-render/src/export/dependencies.rs) |
| 显存不足 | 收缩提前计算的窗口。可将少量已完成的时间样本保存在系统内存，内存紧张时回收 | [缓存预算](crates/bae-aex/src/effect/temporal_cache.rs) |
| 旧工程画面 | 兼容未修改的旧矩形网格，按当前伪效果实例的定义查找参数 | [网格](crates/bae-model/src/mesh_warp.rs) · [表达式](crates/bae-anim/src/expr/mod.rs) |

### 三个容易混淆的 GPU 选项

- **BAE 的 GPU 缓冲**由 `BAE_AEX_STAGED=1` 控制。它负责主程序与插件进程之间的图像传输，允许独立的 CPU 和 GPU 工作重叠。
- **插件自身的 Use GPU** 沿用工程设置。以 Twixtor Pro 为例，开启 BAE 缓冲后，插件仍可使用 CPU 计算光流。切换插件的计算模式可能改变像素。
- **可选 CUDA 内核**只处理适配器支持的效果和参数。内置 Bokeh、独立插件和 GPU 缓冲可分别启用。[缓冲与内核说明](local/windows/gpu/README.md)

## 插件适配

### 可选的九款效果适配器

| 效果 | 加速范围举例 |
| --- | --- |
| Crossphere Bokeh | 多边形光圈散景、高光加权 |
| YY_Ramp+ | 线性、径向、反射渐变。BAE 可直接在显存中生成符合条件的渐变 |
| Glitch 7in1 | RGB 位移和静态扭曲映射复用 |
| OLM DirectionalBlur、OLM KiraKira | 定向模糊和水平、垂直星芒 |
| PSOFT P_Deband、P_BlurRGB | 边缘保护平滑和分通道模糊 |
| EFX Chromatic Aberration、AE Pixel Sorter 2 | 分通道缩放和特定角度的行内排序 |

这些独立适配器面向 Windows x64、CUDA 13 和 SM 120。需要版本匹配且有许可的原厂插件。部分 8/16 位参数组合可加速，未覆盖的参数和 32 位浮点输入交回原厂。部分算法使用近似计算，请检查高光、透明边缘和渐变。原厂配套文件缺失或版本不匹配时，按说明恢复原件。

[散景适配器](local/windows/plugins/bokeh/README.md) · [其余八款的参数范围和回退开关](local/windows/plugins/fourfx/README.md) · [构建与还原](local/windows/plugins/README.md)

### AE 2027 队列与旧工程

| 工具 | 适用情况 |
| --- | --- |
| [RE:Vision GPU 预热](local/windows/deploy/BAE%20-%20REVision%20GPU%20Warmup.jsx) | 在同一个 AE 进程里提前初始化。预热也要计入总耗时 |
| [RE:Vision 多帧导出](local/windows/deploy/BAE%20-%20REVision%20MFR.jsx) | 识别 66 个效果，按可用内存和显存限制并发。32 个带 GPU 开关的效果有[初始化调度适配](local/windows/plugins/revision/) |
| [H.264 多帧导出](local/windows/deploy/BAE%20-%20MFR%20H264.jsx) | 处理单个新输出，结束后恢复临时设置。两个导出脚本选用一个即可 |
| [Ignite 兼容](local/windows/plugins/ignite/) | Witness Protection 和 Dehaze 的独立实现可能有画面差异。另提供 [51 个效果的空序列释放保护](local/windows/plugins/ignite-sequence/)及[预设转换](local/windows/plugins/ignite/presets/make_scripts.py) |

## 工作区与面板

[工作区转换](local/windows/workspace/import/)保留分组、停靠关系和 CEP 标签。[布局修复](local/windows/panels/apply_once.py)先备份，跳过用户已重新排列的布局。已有工作区无需重新导入。

| 面板 | 当前支持 |
| --- | --- |
| Explode Shape Layers | 补齐 JSON、带引号的外部命令和 7 个原生图标按钮 |
| TextExploder | 补齐 JSON 与外部命令参数处理 |
| iExpressions 3 | 手动打开，长许可文本分页。只覆盖许可界面的显示 |
| textevo2、CEP、FX Console | 沿用上游窗口布局、[CEP 主机接口](crates/bae-cep/src/node_more.js)和常驻插件的 Ctrl+空格入口 |

[ScriptUI 加载脚本](local/windows/panels/loaders/)调用用户本机的原始脚本。初始化通过不代表所有编辑操作都已验证。AutoSway 和 Universe Dashboard 仍需按安装版本检查。[启动器与 MCP](local/windows/launch/)

## 编译与试渲染

在 Windows x64 上按[构建指南](docs/BUILDING.md)准备 Rust、MSVC 和 Windows SDK。使用 `cotorsky` 分支，在仓库根目录打开 PowerShell。

~~~powershell
cargo build --locked --release -p bae -p bae-aex-runner
$env:BAE_AEX_STAGED = '1'
.\target\release\bae.exe --version
.\target\release\bae.exe gpu-info
.\target\release\bae.exe
~~~

保持 `bae.exe` 与 `bae-aex-runner.exe` 来自同一构建并放在一起。普通构建已包含 Windows 线程池。内置 SM 120 散景内核需要额外运行 `.\crates\bae-aex-runner\cuda\build.ps1`。独立 AE 适配器另行部署。打包时请参考 [Windows 说明](local/windows/README.md)中的着色器和内置效果目录。

把路径和合成名替换为自己的，使用空输出目录。以下命令按合成原始分辨率渲染前 12 帧。

~~~powershell
New-Item -ItemType Directory -Path .\preview
.\target\release\bae.exe render .\project.aep --comp "Main" --frames 0-11 --resolution full --out ".\preview\frame_####.png" --json
~~~

## 排查与回退

每次只设置一个开关，然后从该终端重新启动 BAE。用相同的合成、时间范围、位深和插件版本导出 PNG，比较画面及逐帧耗时。

| 临时设置 | 检查内容 |
| --- | --- |
| `BAE_DISABLE_TWIXTOR_WORKERS=1` | 停用专用工作线程池 |
| `BAE_DISABLE_TWIXTOR_CACHE=1` | 停用 Twixtor 专用缓存及依赖该校验的优化 |
| `BAE_DISABLE_TEMPORAL_SLIDE=1` | 停用已适配插件的缓冲异步提交，保留官方采样复用 |
| `BAE_DISABLE_TEMPORAL_INPUT=1` | 同时停用跨时间点输入复用与上述异步提交，保留普通单帧输入缓存 |
| `BAE_DISABLE_CUDA_BOKEH=1` | 停用内置 CUDA 散景，独立适配器有各自的开关 |

~~~powershell
$env:BAE_DISABLE_TWIXTOR_WORKERS = '1'
.\target\release\bae.exe
Remove-Item Env:\BAE_DISABLE_TWIXTOR_WORKERS
~~~

## 项目与许可

感谢 [FELIXDAD 和上游贡献者](https://github.com/FELIXDAD/BetterEffects/graphs/contributors)。本仓库遵循 [Apache License 2.0](LICENSE)。After Effects 是 Adobe 的商标，BAE 是独立项目。商业插件、脚本原件、工程素材和授权文件需自行准备。

[架构](docs/ARCHITECTURE.md) · [贡献指南](CONTRIBUTING.md) · [更新记录](CHANGELOG.md)
