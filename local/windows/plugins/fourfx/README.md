# AE 2027 和 BAE 的八款本机 CUDA 适配器

用于 Windows x64、CUDA 13.0 和计算能力 12.0 的 NVIDIA 显卡。宿主仍按 SmartFX 请求 CPU 像素缓冲，适配器通过 CUDA 驱动上传、处理并回传。这个实现不会在 AE 中将插件声明为支持 Adobe 的 32 位 GPU Smart Render，效果面板的 GPU 图标不能用于判断这条路径。查看 GPU 调用日志可以确认实际执行情况。

每个效果保留自己的文件名、显示名、分类、版本、matchName 和参数编号。适配器只接受 builds.json 记录的原厂版本，负责加载相邻的 `.aex.vendor` 文件。原厂继续处理注册、界面、参数、许可、序列状态和预渲染。原厂报告水印、无兼容显卡、显存不足、参数超出覆盖范围和不支持的像素布局时交回原厂渲染。原厂文件缺失或内容与登记值不符时拒绝加载。没有可用的原厂版本时须恢复安装。

## 覆盖范围

| 批次 | 名称与开关 | 已实现的路径 | 回到原厂的例子 |
|---|---|---|---|
| 1 | YY_Ramp+ `yy` | 线性、径向和反射渐变，模式 2 至 6 及 12，支持部分中点与反转组合。BAE 可将符合条件的渐变直接留在显卡上计算 | 散射、部分透明度设置、其他插值及混合模式 |
| 2 | Glitch 7in1 `g` | 整像素 RGB 位移、无变化帧、16 位固定参数下可复用的基础方块、噪声及扭曲 | 组合特效、半透明方块、变化的映射和不支持的着色 |
| 3 | OLM DirectionalBlur `dir` | 单向或双向衰减，按原版取整角度，轴向和旋转采样 | 大半径、随机变化、拖尾及透明度控制 |
| 3 | OLM KiraKira `kira` | 水平及垂直星芒，透明度、亮度和明度通道，多种模糊和叠加模式 | 自定义渐变、旋转、斜向星芒、极宽或极高的图层、8 位旧版混合 |
| 3 | PSOFT P_Deband `db` | 边缘保护平滑，以及可复用扩散映射的 16 位模式。平滑核为近似实现 | 重新播种、添加噪声、预览模式、较大的半径 |
| 4 | PSOFT P_BlurRGB `rgb` | 分通道方框和高斯模糊，1 至 4 次重复，自动或手动 Alpha | 键色、额外亮度、非默认宽高比、半径大于 96 |
| 4 | EFX Chromatic Aberration `efx` | 线性和居中非线性缩放，可按红、绿、蓝分离通道 | 偏心的平方或立方缩放、部分单独显示模式 |
| 4 | AE Pixel Sorter 2 `sort` | 90 度、块宽 1、完整长度的行内分段排序，最多 4096 列，支持高光、阴影、反向和保留 Alpha | 外部源图层、非 90 度角、羽化、循环和其他输出模式 |

32 位浮点走原厂。其余效果视设置和图像尺寸支持 8 位或 16 位。所有精确条件见 src/controls.rs、src/lib.rs 和 src/field.rs。结果按视觉近似验收，锐边、透明边缘和去色带的纹理可能有差异。

固定参数的 Glitch 和扩散效果先使用原厂渲染，在相同参数再次出现时对合成坐标图采样。仅在能恢复有效映射时复用该映射。缓存只保存映射，不保存工程画面。参数频繁改变时可能几乎没有收益。首次计算包含驱动启动和缓冲区分配。每款插件的常驻分配限制在 1 GiB 内，分配时保留至少 1536 MiB 可用显存。未改系统默认显卡。

## 本机构建

在已配置 Rust MSVC、Windows SDK、CUDA_PATH、Python 3.12 以上、blake3、numpy、psutil、opencv-python 以及所需 Cargo 离线缓存的环境运行。以下 PowerShell 命令从 BAE 源码根目录开始。构建输出必须与 AE 的插件目录分开。使用本机已有的合法原厂安装及其备份，仓库不附带第三方文件。

~~~powershell
$project = (Get-Location).Path
$fx = Join-Path $project 'local\windows\plugins\fourfx'
$work = Join-Path $env:TEMP ("FourFX-" + [guid]::NewGuid().ToString('N'))
$plug = Join-Path $env:ProgramFiles 'Adobe\Adobe After Effects 2027\Support Files\Plug-ins'
$record = Get-Content -Raw -LiteralPath (Join-Path $project 'local\windows\deploy\fourfx.json') | ConvertFrom-Json
foreach ($entry in $record.files.PSObject.Properties) {
    if ($entry.Name -eq 'host') { continue }
    $original = Join-Path $plug $entry.Value.file
    if (Test-Path -LiteralPath ($original + '.vendor')) { $original += '.vendor' }
    $out = Join-Path $work $entry.Name
    python "$fx\tools\build.py" $entry.Name $original $out
    if ($LASTEXITCODE) { throw $entry.Name }
    python "$fx\tools\build.py" $entry.Name $original $out --mode clippy
    if ($LASTEXITCODE) { throw $entry.Name }
    if ($entry.Name -eq 'dir') {
        python "$fx\tools\build.py" $entry.Name $original $out --mode test
        if ($LASTEXITCODE) { throw $entry.Name }
    }
}
cargo build --offline --locked --release -p bae-aex-runner --example fourfx_probe
python "$fx\validation\measure.py" --probe "$project\target\release\examples\fourfx_probe.exe" --built $work --output "$work\metrics.json" --repeat 24
~~~

原厂原件通过完整文件校验后，只读取 PiPL 注册信息。CUDA 代码由 NVRTC 在构建时生成，运行时加载内嵌的 cubin。修改内核或代码会产生新的缓存标识。BAE 为 YY_Ramp+ 和 Glitch 额外锁定适配器及后端的文件指纹，见 crates/bae-aex/src/effect/fourfx.rs。改版后先完成同输入对照，再更新指纹和构建主程序。指纹不匹配时继续使用常规插件管线。

## 在两个宿主复测

安装好适配器后关闭 AE，选择一个全新的测试目录。以下命令在单独的无界面 AE 进程里创建合成图和 AEP，分别在关闭和开启适配器的状态下用 aerender 与 BAE 命令行渲染。BAE 使用独立的测试配置。手动打开的工程不会传入测试。每次测试将输入、结果、逐帧差异和设备记录保存在指定的目录。

~~~powershell
$testFolder = Join-Path $env:TEMP ("FourFX-pair-" + [guid]::NewGuid().ToString('N'))
python "$fx\validation\hosts.py" $testFolder --frames 6
~~~

逐款的单独测速使用相同的 ARGB 输入和固定参数，记录首次调用、去掉最初两帧后的中位数以及全部帧的总耗时。单项测试含主机缓冲区往返，没有工程解码和磁盘编码。双宿主测试包含运动、合成和编码。计时条件不同，两组倍率不能相乘。

## 控制及恢复

- 只在将要启动宿主的进程环境中设置 `FOURFX_TRACE`，其值为可写目录中的绝对 .log 路径。检查以效果代号、进程编号和 CUDA 加尺寸开头的记录。包含 native 的行属于回退。BAE 的显存内渐变和无变化帧另见 bae_aex::timing 日志。
- `FOURFX_DISABLE=all` 全部回到原版，逗号分隔的代号可以只停用部分效果。`FOURFX_DISABLE=resident` 只停用 BAE 的额外显存内处理。设置后重新启动相关进程。Bokeh 使用独立的 COTORSKY_BOKEH_STOCK 开关。
- 本机包在 `%LOCALAPPDATA%\CotorskyFourFX\releases\20261228-rc2`。包内 check.cmd 校验，restore.cmd 恢复 8 款原厂插件与整合前的 BAE，install.cmd 可恢复加速版。更改前关闭 AE 和 BAE。恢复保留已有的 Bokeh 和 6b8a385 缓存改动。发布包只在本机使用。
- 安装器在切换前核对全部文件，遇到未知版本直接停止。切换中断时先检查状态，确认宿主已经关闭后重新执行所需的切换。更新厂商插件前先恢复原件，不要在扫描目录另放原名副本。
- 适配器为本机未签名构建。文件哈希不能证明发行方身份，请自行验证原件签名。
