# Windows 效果适配与多帧调度

本目录提供独立的 Windows x64 构建目标和 AE 脚本。先安装具有合法授权、版本匹配的原效果。仓库不包含厂商二进制、授权信息、预设内容、测试项目或驱动缓存。这里的程序沿用旧效果的内部标识，避免在同一个扫描目录注册第二个同名入口。

## 适配范围

| 目录 | 用途 |
|---|---|
| ignite | 独立实现 Witness Protection 和 Dehaze，保持旧参数编号，支持常规渲染、SmartFX、8/16/32 bpc 及多帧渲染。算法允许近似，使用旧项目时先对照画面。 |
| ignite-sequence | 兼容某些老版 Ignite 在导入动画预设后收到的空序列释放请求。已分配的句柄、注册、界面、授权和所有图像操作仍交给原插件。 |
| revision | 限制同一进程中多个 RE:Vision 效果的首次 GPU 初始化并发。测量系统物理内存、可提交内存和可用 NVIDIA 显存，内存紧张时限制同时进入的渲染调用，恢复后允许并行。保持原有算法、授权、渲染模式和线程安全声明。 |
| bokeh、fourfx | 已有的 CUDA 路径共用内存余量判断。YY_Ramp+ 在 AE 中保留完整图层边界，BAE 保留已验证的常驻路径。 |

revision 不替第三方编译或提取专有内核。它按进程协调首次调用，NVML 不可用时仍检查系统内存。驱动首次编译可能耗时较长，遇到超时或驱动失败仍须检查渲染结果。原有 GPU 和 CPU 路径的输出可能不同。厂商资料见 [GPU 要求](https://revisionfx.com/faq/gpu-info/) 和 [AE 多帧说明](https://revisionfx.com/faq/after-effects-and-mfr/)。

## 从本地原件构建

需要 Windows、x64 MSVC 工具链、Rust、Windows SDK、Python 3 和 Python 的 blake3 包。进入本目录，以 JSON 数组提供你自行核对过的原始文件清单。每条记录包含相对路径 file、64 位十六进制 sha256、PiPL 的完整 match 标识，以及 revision 使用的唯一非负整数 index。原件目录必须与输出目录分开。指纹用于识别版本，不能替代发行方验证。

    python build_adapters.py revision manifest.json vendor-root output-revision
    python build_adapters.py ignite-sequence manifest.json vendor-root output-sequence
    python build_adapters.py ignite manifest.json vendor-root output-native

各自使用独立清单和新的输出目录。构建器只生成 adapters 子目录，不写安装目录。前两种适配器需在同一目录保留完整原件，以文件原名追加 .vendor 为后缀，包括原有的 .aex。构建器会生成本地的 inputs/files.tsv 文件并校验实际文件。不要将 inputs 提交给仓库。新的构建哈希若与已验证版本不同，BAE 会保守停用 Twixtor 的专用跨帧缓存。只有原件和适配器同时通过指纹检查，才应启用这条路径。

ignite 可选的 inputs/witness.tsv 使用制表符分列。每行依次为预设标题、区域大小、羽化、中心偏移 X 和 Y、方法编号、模糊半径、块大小和随机强度。省略文件时隐藏预设菜单，保留手动控件。Use Layer 使用输入图层的透明度重心，Dehaze 根据局部暗通道估算雾度。

## 本地预设转换

在 ignite/presets 下运行以下命令。values.json 由本机合法预设读回，不随仓库分发。

    python make_scripts.py values.json output

外层数组每项包含分类、显示名、完整 matchName、预设名和参数列表。每个参数依次包含从 1 计的属性下标、属性 matchName、数值或向量、是否按 1920×1080 换算点坐标，以及时间和数值组成的关键帧数组。工具会校验属性身份和时间顺序。

生成的 panel.jsx 作为 ScriptUI 面板使用。export.jsx 在空工程生成预设图层，第二次对单个选中图层执行时调用 AE 原生预设保存命令。带有延迟开始的动画会在零时刻补一个同值保持关键帧。保存的 .ffx 需要用相同版本的效果验证参数、加载、渲染和正常退出。

## AE 2027 的脚本

从相邻 deploy 目录选用脚本。先保留现有安装和工程备份。

- BAE - REVision GPU Warmup.jsx 在当前合成或唯一队列项中寻找已启用的目标 GPU 效果。它渲染小型临时测试帧并清理临时项目，恢复勾选状态。继续在同一个 AE 进程渲染。驱动磁盘缓存不能取代每个进程的初始化。预热本身也耗时，合计时间应另外测量。
- BAE - REVision MFR.jsx 在单个已排队的单文件导出前，根据当前可用内存、主卡余量、跨帧效果及 GPU 类型数量设置临时上限。默认保留渲染模式。短段模式仅适用于脚本名单内的默认设置，可能改变画面。原始队列、参数和首选项应在任务结束后复核。
- BAE - MFR H264.jsx 适用于单个新的 H.264 输出。保持多帧开启，导出后复原临时设置。

## 验证建议

先在独立 AE 实例依次测单效果、混合效果、应用动画预设和关闭工程。区分冷启动、同进程后续渲染及另一进程复用驱动缓存。检查每帧时间、CPU 私有内存、整卡用量、绿帧、透明度和许可警告。遇到不一致时保留原来的计算路径，避免在同一次输出中逐帧切换。
