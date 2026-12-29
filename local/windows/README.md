# Cotorsky 的 Windows 定制版

基于 BAE 0.2.6。本分支提供源代码及适配脚本，未附带原厂插件、工程素材或本机测试报告。使用第三方效果需自行安装相应版本并取得使用许可。部署脚本依赖本机目录布局及文件指纹，请先核对路径并备份。

- 启动和面板适配见 launch、panels 和 workspace。启动器为当前进程树设置 BAE_AEX_STAGED=1。
- 渲染调度和缓存逻辑见 crates/bae-render，效果处理见 crates/bae-aex 和 crates/bae-aex-runner。
- GPU 缓冲与内置 CUDA Bokeh 见 gpu。仅在输入和参数受支持时走加速路径，其他情况由原厂处理。
- 缓存复用还需匹配已识别的 Bokeh 适配器及其模式标识。
- [Bokeh 适配器](plugins/bokeh/README.md)与[八款效果适配器](plugins/fourfx/README.md)分别提供构建和恢复说明。运行 Bokeh 测试脚本时可通过 BAE_TEST_COMP 指定合成名，默认为 Main。

## 新增的多帧与插件兼容功能

- 增加导出求值复用、静止输入筛选、跨帧依赖准备和 Twixtor 样本缓存，资源紧张时回收空闲工作进程。
- 修正矩形网格的行列解释、嵌套合成时段、调整图层混合、伪效果控件和 Windows 视频时间戳对齐。
- [效果适配、GPU 预热和预设转换](plugins/README.md)包含独立的 Ignite 效果实现、空序列保护、RE:Vision 首次渲染调度及 AE 2027 队列脚本。
