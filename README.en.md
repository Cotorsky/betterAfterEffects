<h1 align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae.svg" alt="" width="56" valign="middle"> BAE
</h1>

<p align="center">
  <!-- Add the star and download badges back once the numbers are worth showing. -->
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-3B6BFF?style=flat&labelColor=24292f" alt="License: Apache-2.0"></a>
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows-3B6BFF?style=flat" alt="Runs on macOS and Windows">
  <a href="https://www.bilibili.com/video/BV1cbSGz1EgS"><img src="https://img.shields.io/badge/Bilibili-watch%20the%20video-3B6BFF?style=flat&labelColor=24292f&logo=bilibili&logoColor=white" alt="The introduction video on Bilibili (in Chinese)"></a>
  <a href="https://rimlight.studio/"><img src="https://img.shields.io/badge/Website-rimlight.studio-3B6BFF?style=flat&labelColor=24292f&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyIj48Y2lyY2xlIGN4PSIxMiIgY3k9IjEyIiByPSIxMCIvPjxwYXRoIGQ9Ik0yIDEyaDIwTTEyIDJjMyAzIDQgNi41IDQgMTBzLTEgNy00IDEwYy0zLTMtNC02LjUtNC0xMHMxLTcgNC0xMHoiLz48L3N2Zz4%3D&logoColor=white" alt="The author's website, rimlight.studio"></a>
</p>

<p align="center"><sub><a href="README.md">中文</a> · English</sub></p>

## BetterEffects 0.2.10 · Cotorsky edition for Windows

This branch adds cross-frame caching, nested composition lookahead and optional GPU effect adapters for Windows. This update focuses on Twixtor Pro worker reuse and 4K frame transfers. It preserves the project's optical flow mode and sampling times.

**Branches**　`main` tracks upstream 0.2.10. The `cotorsky` branch distributes the Windows customizations as source on that same base. Official installers and in-app upstream updates do not include these changes.

| Goal | Where to start |
| --- | --- |
| Use the Windows customizations | Select `cotorsky` and build the app and plug-in runner together using the steps below |
| Install a prebuilt release | `main` tracks [upstream BetterEffects](https://github.com/FELIXDAD/BetterEffects). [Official releases](https://github.com/FELIXDAD/BetterEffects/releases) include Windows and macOS packages |
| Upgrade an earlier custom build | [Upgrade notes](#upgrading-a-custom-build) · [Windows build details](local/windows/README.md) |
| Use the separate AE 2027 tools | [Adapters, warm-up and restoration](local/windows/plugins/README.md) |

### Build and launch on Windows

Follow the [build guide](docs/BUILDING.md) to install Rust, MSVC and the Windows SDK on Windows x64. Run the following in PowerShell from the repository root. `BAE_AEX_STAGED` applies to that shell and its child processes.

~~~powershell
cargo build --release --locked -p bae -p bae-aex-runner
$env:BAE_AEX_STAGED = '1'
.\target\release\bae.exe --version
.\target\release\bae.exe gpu-info
.\target\release\bae.exe
~~~

Keep `bae.exe` and `bae-aex-runner.exe` from the same build together. The commands enable GPU buffer transfers for plug-in frames. [CUDA effect adapters](#nine-effect-adapters-for-ae-2027-and-bae) require a separate build and installation. For the optional built-in SM 120 bokeh kernel, see the [Windows instructions](local/windows/README.md#windows-构建).

### Render a test shot

Replace the sample project, composition and output path with your own. This example renders frames 0 through 11 inclusive at the composition’s full resolution. Choose an unused output filename.

~~~powershell
.\target\release\bae.exe render ".\project.aep" --comp "Main" --frames 0-11 --resolution full --format h264 --bitrate 15 --out ".\preview.mp4"
~~~

After checking media, fonts, effects and the rendered frames, replace `--frames 0-11` with `--frames all` for a full export. In the console, `eval` measures composition evaluation and `render` measures per-frame rendering. Add `--json` to inspect structured diagnostics for missing effects or footage.

### Upgrading a custom build

Back up the application folder and workspaces. Build the application and runner together from one commit and replace both. Keep the verified third-party plug-ins in place. Use the same project copy for a short PNG comparison of fonts, masks, retiming and transparent edges.

| Upstream version | Features provided by upstream |
| --- | --- |
| [0.2.8](docs/releases/0.2.8.md) | Expression references after renaming, deep Duik chains, Deep Glow 2 at zero exposure and project recovery after a Windows graphics driver failure |
| [0.2.9](docs/releases/0.2.9.md) | FX Console duplicate insertion fix, Chinese search and snapshots, legacy plug-in APIs, masked per-character 3D text and footage in/out points |
| [0.2.10](docs/releases/0.2.10.md) | Outlines for fonts with embedded bitmaps such as SimSun, plus fixes for saving AEP files with certain Roto Brush edits or variable font axes |

**AEP round trips**　Keep the original AEP and work on a copy. Version 0.2.10 improves saving, but some brush edits and repairs to older files still need verification in AE. Check Roto Brush strokes and variable font axis names. Round-tripping through .bae can still lose strokes. [Upstream limitations](docs/releases/0.2.10.md)

The workspace importer now preserves CEP tabs directly and includes the original textevo2 panel. Existing layouts need no reimport. Adjustment-layer blending, precomp boundaries and pre-render request reuse continue to use upstream code.

## What Cotorsky added

[Nine CUDA adapters](#nine-effect-adapters-for-ae-2027-and-bae) · [Multi-frame rendering and GPU warm-up](#multi-frame-rendering-and-revision-gpu-warm-up-in-ae-2027) · [Ignite presets](#legacy-ignite-projects-and-presets) · [Script panels and CEP](#script-panel-fixes-and-cep-compatibility)

### Rendering in BAE

- **Layer caching.** A camera move can change the framing of a background without changing its blur. When inputs, controls and dependencies match, BAE can reuse the blur and apply the new transform. Eligible Bokeh and Glitch layers use this [cache logic](crates/bae-aex/src/effect.rs).
- **Parallel rendering and nested compositions.** BAE can process two independent Bokeh layers in parallel when the plug-in supports threaded rendering and enough GPU memory is available. During export, BAE matches adjacent frames using the nested composition’s own time. [Layer scheduling](crates/bae-aex/src/effect/parallel.rs) · [Nested timing](crates/bae-render/src/export/nested.rs)
- **GPU buffers and on-device effects.** The launcher template sets `BAE_AEX_STAGED=1` to transfer plug-in frames through GPU buffers. BAE can generate supported YY_Ramp+ gradients directly in GPU memory, reducing transfers between the CPU and GPU. [Buffer setup](local/windows/gpu/README.md) · [Gradient shader](crates/bae-aex/src/effect/ramp.wgsl)

### Project fidelity and memory use in BAE

- **Twixtor Pro workers.** On Windows, verified plug-in builds reuse worker threads across iterations. Each batch keeps its original partitions, worker indices and synchronization points. [Worker scheduling](crates/bae-aex-runner/src/host/temporal_workers.rs)
- **4K inputs and temporal caching.** As the sampling window moves, matching converted inputs can shift within host memory, reducing GPU readback. Under VRAM pressure BAE reduces lookahead and can keep a few completed samples in RAM. [Input transfers](crates/bae-aex/src/effect/temporal_inputs.rs) · [Cache limits](crates/bae-aex/src/effect/temporal_cache.rs)
- **Optical flow mode.** `BAE_AEX_STAGED=1` controls host transfers. The project controls the plug-in's `Use GPU` setting. Switching CPU and GPU modes can change pixels. Individual optimizations fall back when versions, dependencies or memory conditions do not qualify.
- **Meshes and gradients.** Rectangular meshes use the correct row and column order. YY_Ramp+ preserves full layer bounds in AE. [Mesh Warp](crates/bae-model/src/mesh_warp.rs) · [Gradient bounds](local/windows/plugins/fourfx/src/ramp_bounds.rs)
- **Video decoding.** The Windows decoder corrects a late first frame in affected MP4 files and avoids applying the offset twice after a seek. [Media Foundation timestamps](crates/bae-media/src/media_foundation/mod.rs)

### Nine effect adapters for AE 2027 and BAE

| Effect | Examples of accelerated operations |
| --- | --- |
| Crossphere Bokeh | Polygonal aperture blur and highlight weighting |
| YY_Ramp+ | Linear, radial and reflected gradients |
| Glitch 7in1 | RGB channel offsets and reuse of distortion maps with fixed controls |
| OLM DirectionalBlur | One-way and two-way directional blur |
| OLM KiraKira | Horizontal and vertical star streaks |
| PSOFT P_Deband | Edge-preserving smoothing to reduce color banding |
| PSOFT P_BlurRGB | Per-channel box and Gaussian blur |
| EFX Chromatic Aberration | Per-channel scaling for color separation |
| AE Pixel Sorter 2 | Sorting pixel segments within rows in 90° mode |

**Requirements.** These nine adapters target Windows x64, CUDA 13.0 and NVIDIA GPUs with compute capability 12.0. Install licensed, matching versions of the original plug-ins separately. This repository excludes vendor binaries. Upstream BAE packages do not include these custom features.

**Image quality and compatibility.** The adapters accelerate selected 8-bit and 16-bit inputs. The original plug-ins handle 32-bit float and unsupported settings. Some kernels approximate the original effect. Check highlights, transparent edges and gradients before delivery. Verify plug-in paths and file hashes and back up the originals before building.

[Build BAE](docs/BUILDING.md) · [Build and restore Bokeh](local/windows/plugins/bokeh/README.md) · [Coverage and switches for the other eight effects](local/windows/plugins/fourfx/README.md)

### Multi-frame rendering and RE:Vision GPU warm-up in AE 2027

The [RE:Vision adapters](local/windows/plugins/revision/) stagger first-time initialization and limit concurrent render calls when RAM or VRAM runs low. They let calls run in parallel again as memory becomes available. Of the 66 effects covered by the queue scripts, 32 expose a GPU control and use the adapters. The vendor plug-ins still compute the images. The other 34 effects keep their original binaries.

| Task | Run from File → Scripts in AE |
| --- | --- |
| Move GPU setup ahead of an export | [RE:Vision GPU Warmup](local/windows/deploy/BAE%20-%20REVision%20GPU%20Warmup.jsx) scans the current composition and renders a temporary frame for each selected effect. Export in the same AE process. |
| Export a single movie with RE:Vision effects | [RE:Vision MFR](local/windows/deploy/BAE%20-%20REVision%20MFR.jsx) sets concurrency and cache purge intervals before rendering. Multi-Frame Rendering stays enabled. The script keeps existing CPU/GPU settings by default. |
| Export a single H.264 movie | [H.264 MFR](local/windows/deploy/BAE%20-%20MFR%20H264.jsx) adjusts render settings for this job based on available memory and checks the output for a video track. |

Choose one export script per job or use the standard AE render queue. Warm-up takes time and can increase total time for a short export. Restarting AE or changing settings may trigger initialization again. The memory checks do not enforce a hard VRAM cap. Verify vendor licenses and check representative frames for watermarks and visual differences before delivery.

### Legacy Ignite projects and presets

- The independent [Witness Protection and Dehaze implementations](local/windows/plugins/ignite/) retain effect identifiers and parameter indices. Images can differ from the originals. Compare frames on a project copy first.
- The [sequence cleanup adapter](local/windows/plugins/ignite-sequence/) handles empty data during teardown after applying an animation preset. It covers 51 legacy effects and leaves rendering to the original plug-ins.
- The [preset converter](local/windows/plugins/ignite/presets/make_scripts.py) generates a ScriptUI panel and an export script from local parameter data. AE saves the native `.ffx` files. The repository excludes preset content, third-party installers and license files.

[Adapter builds and script usage](local/windows/plugins/README.md) · [Windows setup](local/windows/README.md)

### Script Panel fixes and CEP compatibility

When BAE opens an AE script panel, missing APIs can leave buttons invisible, interrupt initialization or clip long text. The fork provides [compatibility loaders](local/windows/panels/loaders/) for three ScriptUI panels. Each loader supplies the missing behavior before running the original `.jsxbin` file from a local copy.

| ScriptUI panel | What changed |
| --- | --- |
| Explode Shape Layers | Supplies JSON, handles quoted commands and maps seven custom-drawn buttons to native BAE icon buttons while retaining hover images and click handlers. |
| TextExploder | Adds JSON parsing and serialization and handles quoted arguments for external commands so the character-splitting controls can appear. |
| textevo2 | Uses the native window bounds and layout implementation without a loader. |
| iExpressions 3 | Paginates the license text while retaining the original checkbox and confirmation controls. Open the panel manually. This fix covers only the license screen. |

**CEP extension panels.** BetterEffects handles child processes, host names and HTTP request timeouts through its [native CEP bridge](crates/bae-cep/src/node_more.js). The previous script injection is no longer needed.

**Scope.** These fixes cover panel startup and control display. Individual editing operations still need validation. Supply your own scripts, extensions and licenses. AutoSway and Universe Dashboard need further compatibility testing. Use Ctrl+Space for the resident FX Console plug-in. The legacy JSX panel is separate.

### Windows workspace

[Workspace import scripts](local/windows/workspace/import/) map AE panel groups and docking positions to BAE. The [layout repair script](local/windows/panels/apply_once.py) skips layouts you have rearranged and backs up the workspace before writing changes. See also the [launcher and MCP settings](local/windows/launch/).

---

## Original BAE overview

The overview, download links and benchmarks below come from [FELIXDAD’s upstream project](https://github.com/FELIXDAD/BetterEffects).

<h2 align="center">A free, open-source After Effects alternative.</h2>

<p align="center">
  Open your .aep directly and keep your AE plug-ins and scripts.<br>
  Several people can edit one project, and AI can lend a hand.
</p>

<p align="center"><sub>BAE is short for BetterEffects. Works with After Effects projects. BAE is an independent program and is not affiliated with Adobe. After Effects is a trademark of Adobe.</sub></p>

<!-- Point "See how it works" at the film once it is out. -->
<h3 align="center"><a href="https://github.com/FELIXDAD/BetterEffects/releases/tag/v0.2.10"><ins>Download BAE</ins></a> &nbsp;·&nbsp; <a href="#what-it-does"><ins>See how it works →</ins></a> &nbsp;·&nbsp; <a href="https://github.com/FELIXDAD/bae-promo-film"><ins>Promo film project</ins></a></h3>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae-hero.jpg" alt="BAE with the blue motion project: composition, timeline and Properties panel; bottom right, the real record of Claude's MCP calls that built this project" width="960">
</p>

## Eleven times After Effects' score

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/score-en-dark.svg">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/score-en-light.svg" alt="Overall score: BAE 0.2.4 302,976, After Effects 26.2.1 28,090. 2D: 3,408 against 409; 3D: 4,172 against 404; tracking: 1,956 against 134" width="960">
</picture>

<sub>Calculated with PugetBench's published formula, on scenes of our own, on the same Mac mini M6; higher is better. [Every test and how it is calculated](docs/performance.md#跑分) (in Chinese)</sub>

## Renders 4 to 14 times as fast

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/speed-en-dark.svg">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/speed-en-light.svg" alt="Seconds BAE and After Effects take to render the same project, eight scenes: shapes and text 0.48 against 6.9, blur and drop shadow 0.51 against 6.4, pre-comps four deep 0.73 against 8.2, 3D layers with lights 0.99 against 10.2, color correction 0.77 against 6.1, blending modes 2.4 against 16.2, blurred track mattes 1.1 against 7.1, Sapphire S_Glow 2.0 against 8.8" width="960">
</picture>

The same project on the same Mac mini M6, from starting the program to the last frame written, the median of three rounds; the pictures differ from AE's by 0.44 of 255 levels on average at most. BAE 0.2.4, measured on 2026-12-25. Other computers give other numbers.

<img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/export-en.webp" alt="Screen recordings of both programs exporting the same project, 60 times as fast: BAE 0.2.4 takes 1:13, After Effects 26.2.1 takes 20:30" width="960">

Adobe's multi-frame rendering benchmark project, enlarged to 4K at 60 fps, 1,033 frames, exported from both programs' own windows. BAE is version 0.2.4. [How it was recorded](docs/performance.md#导出-adobe-的基准工程) (in Chinese)

Preview playback, the numbers on Windows, what became slower since the last version and what was not compared: [performance](docs/performance.md) (in Chinese). The script and the scenes are public: [measure it yourself](tools/ae-compare/README.md).

## What it does

<table>
<tr>
<td width="50%" valign="middle">

### Open .aep, save .aep

Open your AE project in BAE with its layers, keyframes, expressions, masks and effects. Save back to .aep; a backup is kept before the original is overwritten.

[Docs →](docs/user/ae-interop.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.jpg" alt="An .aep made in AE opens in BAE; the title keyframes, a dot expression, the panel mask and the background effect are revealed one by one" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Your AE plug-ins and scripts

Third-party effect plug-ins in the AE plug-ins folder just work, and so do .jsx scripts, ScriptUI and CEP extension panels. Here a script colours 30 layers.

[Docs →](docs/user/ae-plugins.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-script.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-script.jpg" alt="After rainbow-labels.jsx runs, the layer bars change from one colour to a different colour per layer and the script reports what it did" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Graph Editor

Drag a keyframe's Bezier handle and the curve and the picture follow live.

[Docs →](docs/ui/motion-parity.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-graph.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-graph.jpg" alt="Dragging a keyframe's Bezier handle in the Graph Editor while the curve and the viewer follow" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 3D models

Use glTF, GLB, OBJ and FBX files as layers. They share one composition with text and lights, in front of or behind each other.

[Docs →](docs/releases/0.2.0.md#3d跟踪与视觉工具)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-model.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-model.jpg" alt="A marble bust turns in front of the big letters BAE while a line of text passes in front of it and turns black where it crosses the bust" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Edit together

Put the project in a shared folder (a NAS, for example) and open it: you see which layer others are changing and where their pointers are.

[Docs →](docs/user/collab.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-collab.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-collab.jpg" alt="In the viewer, the text someone else is editing carries their name" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Let AI do the work

BAE has an MCP endpoint. The clip shows Claude's MCP calls building this blue animation from an empty project, at 4× speed; every step can be seen and undone.

[Docs →](docs/agent-guide/connect-claude-code.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-agent.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-agent.jpg" alt="Claude adds tiles to the composition over MCP; a claude-code tag shows the step it is doing" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Versions and branches

Save named versions and restore one with a click; start a branch to try another direction without touching the main line.

[Docs →](docs/user/collab.md#版本和分支)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-history.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-history.jpg" alt="Restoring the version "初稿：宝蓝" turns the background from purple back to royal blue" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Pack only what is used

Collect the project and its footage into one .baez; with trimming on, long clips keep only the seconds used. A 344 MB video using 4 seconds packed to 23 MB.

[Docs →](docs/user/project-files.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-pack.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-pack.jpg" alt="The Pack Project dialog with trimming turned on, saving one .baez" width="100%"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Skins

Besides the AE look there are BAE, VS Code, Codex, Claude Code, Dracula and Nord style skins, and you can tune the colours.

[Docs →](docs/ui/skins.md)

</td>
<td width="50%">
<picture><source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-skins.webp" type="image/webp"><img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-skins.jpg" alt="The same corner of the window in the BAE, VS Code dark and light, Claude Code, Dracula and Nord skins" width="100%"></picture>
</td>
</tr>
</table>

### And also

- **AE animation presets**: with AE installed, its 621 `.ffx` presets are listed automatically; double-click to apply one.
- **Expressions**: common code is compiled, so projects full of expressions stay fast; error messages match AE.
- **3D**: 3D model layers with materials and textures, shadows, extruded and bevelled text and shapes, environment lighting.
- **Tracking and roto**: 3D Camera Tracker, Warp Stabilizer, Roto Brush and Refine Edge, Content-Aware Fill, Puppet pins.
- **Text**: vertical text, per-character 3D, text animators and selectors; newly installed fonts work right away.
- **Render Queue**: AE 26's layout, H.264, HEVC and image sequences; `bae render` on the command line for batches.
- **MCP tools**: assistants can read the project, create comps and layers, add effects, set keyframes, save versions and undo.
- **A complete example**: the project of the promo film is public at [bae-promo-film](https://github.com/FELIXDAD/bae-promo-film): 2:41, 4K 60 fps, animated by Claude inside BAE. Open it and look at every keyframe.
- **Chinese and English UI**: AE's official Chinese terms; switch languages without restarting.

## What it opens

- Projects　`.aep` `.bae` `.baez`, and Motion Graphics templates made in AE (`.mogrt`)
- Scripts and extensions　`.jsx` `.jsxbin`　CEP panels
- Plug-ins　`.aex` (Windows)　`.plugin` (Mac)
- Video　`.mov` `.mp4` `.m4v` (ProRes, H.264, HEVC, QuickTime Animation); with the optional decoder component also AV1, VP9, CineForm, DNxHD, MXF, WMV and GIF
- Images　`.png` `.jpg` `.tif` `.exr` `.dpx` `.psd` `.psb` `.webp` `.bmp` `.tga`
- Vector　`.ai` `.pdf`
- 3D models　`.gltf` `.glb` `.obj` `.fbx`
- Audio　`.wav` `.aif` `.mp3` `.m4a` `.aac` `.flac`
- Data　`.json` `.csv`

Export: MP4 and MOV (H.264, HEVC, plus ProRes on the Mac), PNG / JPEG / TIFF / TGA / EXR sequences, WAV, and AE scripts (`.jsx`) and Lottie (`.json`).

## Install

Download the file for your system from the [0.2.10 release page](https://github.com/FELIXDAD/BetterEffects/releases/tag/v0.2.10).

- **Mac**: `aarch64-macos.dmg`, Apple silicon, macOS 12 or later. Drag BAE into Applications.
- **Windows**: `x86_64-windows.zip`, Windows 10 / 11, 64-bit. Unzip everything and run `bae.exe`.

<details>
<summary>Mac blocks the first launch? Read this</summary>

The app is not notarized by Apple, so allow it once:

1. Open BAE. When macOS says it cannot verify the app, close the message.
2. Open System Settings → Privacy & Security, scroll to the message about BAE and click Open Anyway.
3. Confirm with Open. From then on BAE opens normally.

On Windows, if you see "Windows protected your PC", click More info, then Run anyway.

</details>

## Not there yet

- Saving `.aep` has only been checked with AE 2026: 159 real projects written again by BAE all open in it. Only a few things cannot be written yet: the effects Numbers, Apply Color LUT and Object Matte when they were added in BAE, film and log colour profiles, and `.spi1d` and `.spi3d` LUTs. BAE lists them before it saves.
- Cineware and mocha shape are not supported; other third-party plug-ins are being checked one by one.
- Some CC effects match AE only when AE is installed, because BAE then renders them with AE's own plug-ins. Without AE, BAE's own versions look noticeably different.
- `wiggle()` and `random()` move by the same amount and at the same pace as in AE, but the exact value on a given frame differs.
- Floating panels on Windows are still drawn inside the main window.
- No Intel Mac or Linux builds yet.

## Reporting a problem

[Open an issue](https://github.com/FELIXDAD/BetterEffects/issues/new) with your OS and BAE version (About BAE), the steps, a screenshot or recording, the log (Mac: `~/Library/Logs/BAE/`, Windows: `%LOCALAPPDATA%\BAE\Logs\`), and if you can, a small project that shows the problem.

## For developers

[Building and running](docs/BUILDING.md) · [Vision](docs/VISION.md) · [Architecture](docs/ARCHITECTURE.md) · [Workstreams](docs/WORKSTREAMS.md) · [Rules for agents](AGENTS.md) (in Chinese)

## License

[Apache License 2.0](LICENSE). After Effects is a trademark of Adobe. BAE is an independent open-source project, not affiliated with or endorsed by Adobe.

## Star History

<a href="https://star-history.com/#FELIXDAD/BetterEffects&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=FELIXDAD/BetterEffects&type=Date&theme=dark">
    <img src="https://api.star-history.com/svg?repos=FELIXDAD/BetterEffects&type=Date" alt="Star History curve: how many stars BetterEffects has had on GitHub over time" width="800">
  </picture>
</a>
