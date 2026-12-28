# Cotorsky Bokeh · AE 2027 与 BAE

此目录仅提供适配器源码、构建和验证脚本。单独声明 Cargo 工作区以支持从 BAE 库内编译。验证脚本按本库的部署清单核对当前 BAE 主程序。未纳入第三方插件、许可、工程、素材或渲染帧。

## 已部署的版本

- AE 2027 27.0.1x10 与当前 BAE 共用 AE 2027 的插件目录。AE 2026 和 Adobe 公共 MediaCore 目录保持原样。现有桌面、开始菜单和资源管理器入口保持原样。
- 扫描入口位于 AE 2027 的 `Support Files/Plug-ins/Crossphere Bokeh v1.4.0/CotorskyBokeh.aex`。原厂运行文件保存在同一 Support Files 下的 CotorskyBokehStore/Bokeh.native。内置 BLAKE3 校验仅接受已测试的原厂版本。禁止同时把第二份 Bokeh.aex 放进扫描目录。
- 原厂负责界面、参数、序列状态、预渲染和回退。沿用 CROSSPHERE_Bokeh 标识。旧工程无须执行替换脚本。
- 适配器 SHA-256 为 39ba4b54b5a9af5314af9c22f8cdc3ed3209901e7767c211d9acfc7b111b46a3。原厂及离线备份为 f07b52f025c9500a1ea37b7d8568a9cae567b31bfa68a68e84475d1a062150b1。

## 实现与边界

默认在普通 SmartFX 渲染回调中执行 CUDA，供预览和输出共用。由插件管理本机 SM 120 设备，最多保留两个私有上下文。AE 的 GPU 特效徽标或 BAE 内置加速器的开关不能证明本适配器是否运行。测试时将环境变量 COTORSKY_BOKEH_LOG 指向绝对路径的 .tsv 文件，查阅 cuda 和 original 行。默认关闭日志。

内核使用水平前缀和、多边形光圈采样及高光加权。支持常规 8/16 位不透明、等比缩放、方形像素的完整输入。按当前渲染分辨率计算的半径在 0.25 至 48 像素之间，叶片数 3 至 10，曝光 0 至 16。未支持的形变、圆度、浓度、非默认阈值、自定义光圈、深度图、32 位浮点、透明输入、几何不兼容和 CUDA 不可用等交给原厂。常规曲线按 gamma 2.4 处理，可显式指定 BAE_CUDA_BOKEH_CURVE=srgb。没有验证线性、OCIO 或任意色彩管理工作流，需严格复刻的任务建议指定原厂。两种模式的 SmartFX 缓存使用不同标识。GPU 路径为近似实现，高光与边缘有差异。

静态缓存需匹配适配器和原厂文件指纹，并核对渲染模式。AE 使用 [SmartFX 缓存依赖接口](https://ae-plugins.docsforadobe.dev/intro/whats-new/) 隔离运行模式，无需清空全局缓存。

## 备份与恢复

备份目录在 %LOCALAPPDATA%\CotorskyBokeh\backup-20261228 下。AE2027\Bokeh.aex 为独立原件，BAE 下有运行器和参数描述的备份，before.json 保留安装前校验值。原厂运行文件及离线备份均须保留。原厂文件缺失或被其他版本覆盖时，适配器会拒绝加载。

临时核对时，在新进程设置 COTORSKY_BOKEH_STOCK=1 即可强制使用原厂。恢复前先关闭这两个宿主及其渲染进程。用管理员 PowerShell 在此仓库执行以下命令。

~~~powershell
.\tools\deploy.ps1 -Action Check
.\tools\deploy.ps1 -Action Restore
~~~

Restore 将适配器移出扫描目录，并把哈希核对过的原厂移回原位置。这会恢复 AE 2027 的原厂插件。BAE 将回到安装本适配器之前的状态，原有 BAE 内置 CUDA 仍可能生效。若需在恢复后的 BAE 中强制使用原厂，启动前指定 BAE_DISABLE_CUDA_BOKEH=1。

## 构建与验收

使用 Rust MSVC 工具链、Windows SDK 的 rc.exe、Python 3 和 CUDA 13.0 NVRTC。已安装的本机环境可先加载 BAE-dev\026\env.ps1。首次部署必须先按上方目录保留原厂原件。

~~~powershell
cargo build --release --locked
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --release --locked --test gpu -- --include-ignored
$hash = (Get-FileHash -LiteralPath .\target\release\cotorsky_bokeh.dll).Hash
.\tools\deploy.ps1 -Action Install -Expected $hash
~~~

验证脚本见 validation，复核本机安装使用 python validation\verify.py。渲染工具应复制到独立验证目录执行，使用 old.aep 与 old.bae 副本，并保证其相对素材路径可解析。fixture.py 以新进程生成专用测试工程。AE 对照在同一 AEP 上分别使用默认和 COTORSKY_BOKEH_STOCK=1。BAE 原厂基线将已备份的原厂文件夹排在插件路径首位，同时禁用旧内置 CUDA。BAE 默认组使用已安装的正常扫描路径。测量脚本需要 Pillow、NumPy 及验证目录，读取已生成的帧和日志。原始报告仅保存在本机。
