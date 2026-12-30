# Cotorsky 的 Windows 定制版

基于 BetterEffects 0.2.10。本分支提供源代码及适配脚本，未附带原厂插件、工程素材或本机测试报告。使用第三方效果需自行安装相应版本并取得使用许可。部署脚本依赖本机目录布局及文件指纹，请先核对路径并备份。

- 启动和面板适配见 launch、panels 和 workspace。启动器为当前进程树设置 BAE_AEX_STAGED=1。
- 渲染调度和缓存逻辑见 crates/bae-render，效果处理见 crates/bae-aex 和 crates/bae-aex-runner。
- GPU 缓冲与内置 CUDA Bokeh 见 gpu。仅在输入和参数受支持时走加速路径，其他情况由原厂处理。
- 缓存复用还需匹配已识别的 Bokeh 适配器及其模式标识。
- [Bokeh 适配器](plugins/bokeh/README.md)与[八款效果适配器](plugins/fourfx/README.md)分别提供构建和恢复说明。运行 Bokeh 测试脚本时可通过 BAE_TEST_COMP 指定合成名，默认为 Main。

## 新增的多帧与插件兼容功能

- 增加导出求值复用、静止输入筛选、跨帧依赖准备和 Twixtor 样本缓存，资源紧张时回收空闲工作进程。
- 修正矩形网格的行列解释和部分 Windows 视频的首帧时间戳。仅在公共参数表无法解析实例定义时使用实例内的伪效果参数名。
- [效果适配、GPU 预热和预设转换](plugins/README.md)包含独立的 Ignite 效果实现、空序列保护、RE:Vision 首次渲染调度及 AE 2027 队列脚本。

## Twixtor Pro 单帧调度

- 在 Windows 上，插件进程默认编译 temporal-workers。只为已验证的 Twixtor Pro 文件和配套文件启用。常规构建仍需带上 cuda-bokeh 以保留散景加速。
- 效果需要并行迭代时，每个插件执行线程按需创建独立工作线程池。每批保留相同的编号、分块和同步点。嵌套回调、线程数不匹配或线程池创建失败时沿用原路径。
- GPU 缓冲模式下，连续的采样窗口可以直接在内存里搬移仍有效的图像，同时提交 GPU 上的新图像。输入内容、转换参数、缓冲区代次或范围不符合条件时重新读取。直接映射模式沿用原同步方式。
- 保留工程里的 Use GPU 数值。切换原厂光流的 CPU 和 GPU 模式可能改变输出像素。仅切换 BAE 的传输缓冲不会替用户改动插件选项。
- 排查时可在启动前单独设置 BAE_DISABLE_TWIXTOR_WORKERS=1 或 BAE_DISABLE_TEMPORAL_SLIDE=1，分别停用线程池或停用跨位置输入搬移及异步提交。删除相应进程环境变量并重启即可恢复。两项都不修改工程。

## 0.2.10 合并说明

0.2.8 到 0.2.10 的时间轴、字体、AEP 读写、蒙版和 FX Console 改动沿用上游。初次导入和布局修复共用同一套转换逻辑。删除了在 CEP 组前面添加替代标签的旧处理，恢复导入原版 textevo2。已有布局可以原样保留。其余兼容加载脚本见 [ScriptUI](panels/loaders/)。

| 功能 | 当前处理方式 |
| --- | --- |
| 调整图层混合 | 由上游合成器统一处理，包括滤色和不透明度。移除单独的滤色路径。 |
| 预合成与时间映射 | 使用上游时长边界和可见性检查，保留定格、蒙版、显式跨帧读取等依赖。 |
| 预渲染请求 | 由上游缓存完整请求，移除原来按场景层数分配的限制。 |
| 伪效果 | 由上游注册通用定义。同一标识出现不同参数编号时，优先使用实例内的名称映射。 |
| CEP | 直接使用上游子进程、主机名和网络请求接口。旧版安装若注入过脚本，只还原 BAE 副本的页面入口。 |
| Windows 渲染 | 继续使用双层散景并行、嵌套提前计算、显存内渐变、跨帧依赖和 Twixtor 内存缓存。需要额外时刻的合成数据时走常规渲染。 |

## Windows 构建

在安装 Rust、MSVC 和 Windows SDK 的环境中运行以下命令。可选的内置散景内核需要 CUDA 13、Python 以及与 SM 120 兼容的显卡。未启用时沿用原插件。

~~~powershell
cargo build --release --locked -p bae -p bae-aex-runner
# Optional SM 120 kernel
.\crates\bae-aex-runner\cuda\build.ps1
~~~

升级时配套更换主程序和插件进程，并重建 Windows 的 FXC 着色器包。制作分发包时按 [上游打包逻辑](../../xtask/src/dist.rs) 将内置效果及预设展开到 market/built-in，保留签名目录和其余本地包。保留独立的 BAE 用户目录、工作区和解码组件。版本验证清单仅针对对应构建。
