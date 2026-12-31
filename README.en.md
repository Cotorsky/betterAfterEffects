<div align="center">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/bae.svg" width="56" alt="">
  <h1>BetterEffects · Cotorsky edition for Windows</h1>
  <p><strong>Based on BAE 0.2.14</strong> · Windows x64 · Apache 2.0</p>
  <p><a href="README.md">简体中文</a> · English · <a href="https://github.com/FELIXDAD/BetterEffects">Upstream project</a> · <a href="docs/user/README.md">User guide</a></p>
</div>

This fork helps Windows users keep working on After Effects projects. It reduces repeated work in retimed and defocused shots, supports older effects and panels, and preserves more information when saving AEP files.

[Choose a version](#choose-a-version) · [Version and compatibility](#version-and-compatibility) · [Rendering](#rendering) · [Plug-in adapters](#plug-in-adapters) · [Workspaces and panels](#workspaces-and-panels) · [Build and test](#build-and-test) · [Troubleshooting](#troubleshooting)

## Choose a version

| Goal | Start here | How to get it |
| --- | --- | --- |
| Use the Windows customizations | `cotorsky` branch | Build from source with the commands below |
| Use the original release | `main` branch | Download an [official installer](https://github.com/FELIXDAD/BetterEffects/releases) |
| Add tools to Adobe AE only | [Standalone plug-ins and scripts](local/windows/plugins/README.md) | Build and install the pieces you need separately |

**Upstream BAE** provides AEP import and export, compositions, timeline editing, animation curves, expressions, text, masks, 3D, plug-in hosting, collaboration, version history and MCP. See the [original overview](https://github.com/FELIXDAD/BetterEffects/blob/v0.2.14/README.en.md), [0.2.14 release notes](docs/releases/0.2.14.md) and [changelog](CHANGELOG.md).

<picture>
  <source srcset="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.webp" type="image/webp">
  <img src="https://cdn.jsdelivr.net/gh/FELIXDAD/BetterEffects@readme-pictures/feat-aep.jpg" alt="AEP project and timeline in upstream BAE" width="100%">
</picture>

*Interface shown by the upstream project. Official installers and in-app upstream updates do not include this fork’s customizations.*

## Version and compatibility

### Upgrading from 0.2.11 to 0.2.14

[0.2.12](docs/releases/0.2.12.md) improves extension panels and prompts before replacing a modified installation. [0.2.13](docs/releases/0.2.13.md) adds quick search and improves AEP round trips. [0.2.14](docs/releases/0.2.14.md) saves AEPs in the background, keeps render queues and can unpack precompositions. Check embedded color profiles, Lumetri, translucent edges and audio effects when revisiting older projects.

The fork now relies on upstream for these features.

| Area | Implementation |
| --- | --- |
| Roto Brush | [#3164](https://github.com/FELIXDAD/BetterEffects/pull/3164) and [#3145](https://github.com/FELIXDAD/BetterEffects/pull/3145) cover incremental saves and retain effect text and stroke groups through AEP → `.bae` → AEP. |
| Animated variable font axes | Upstream merged [#3163](https://github.com/FELIXDAD/BetterEffects/pull/3163). The [writer](crates/bae-interop-ae/src/aep/update.rs) recovers missing tags such as `wght` from complete keyframe records. |
| Temporal plug-in inputs | The [upstream implementation](crates/bae-aex/src/input_reuse.rs) keeps overlapping images in their slots and updates only dirty ranges. This replaces the custom frame mover. |
| Mesh Warp | The [upstream reader and writer](crates/bae-interop-ae/src/aep/mesh_warp.rs) handle the different row and column order in AE and BAE. The legacy fix is limited to verifiable, unedited static rectangular grids in older `.bae` files. |
| MP4 and MOV | Use [upstream Media Foundation timing](crates/bae-media/src/media_foundation/mod.rs). The extra first-frame correction has been removed. Recheck any clips whose synchronization you previously adjusted by hand. |
| Effect Opacity | Follow upstream effect blending. Held-frame pruning requires full opacity, no mask blend and the existing dependency checks. |

### Retained in this fork

| Scenario | What changed here | What was checked |
| --- | --- | --- |
| [Saving unnamed font axes](crates/bae-host/src/aep.rs) | Only generate a localized title for a named axis. When both fields are empty, the writer can fall back to the four-character tag. | Check `wght` fallback and preservation of existing English and Chinese titles. |
| [Rendering AE Roto Brush strokes](crates/bae-vision/src/ae.rs) | Build a matte from preserved AE selections for both preview and export. | Checked against unfrozen Classic foreground selections. See below. |
| [AE 2027 parameters](crates/bae-interop-ae/src/aep/roto.rs) | Map `/mk_quality` and five group terminators without colliding with the Strokes display row. | [Regression tests](crates/bae-interop-ae/tests/import.rs) check names and records in newly exported AEP files. |
| [Fonts with monochrome bitmaps](crates/bae-text/src/render.rs) | Use Vello’s outline resolver for glyphs with outlines. This keeps placement, strokes, faux bold and slant consistent. Color glyphs keep their picture path. | Use a 2/255 alpha tolerance including combined faux bold and italic and check missing glyph positions and Windows fonts. |

### Previewing, rendering and returning AE Roto Brush projects

Open an AEP with native strokes or a `.bae` that already preserves them. Enable the layer and its effect, then choose **Full** in the Composition panel. Preview and export share GPU segmentation and temporal tracking. Neither requires After Effects to run or a matte to be rendered beforehand.

- The [stroke decoder](crates/bae-vision/src/ae.rs) converts supported selections into layer coordinates, brush radii and seed times. Its bounded cache distinguishes stroke data, source dimensions and frame rate. Existing BAE selection edits take precedence.
- The [renderer](crates/bae-effects/src/categories/matte/roto.rs) grows the selection across the connected subject and removes isolated regions without foreground seeds. Imported Classic selections apply feather before contrast. The project retains the original AE stroke data.
- **Validation covers unfrozen Classic foreground strokes in AE 2027.** Full-resolution checks compare foreground contours, color and alpha frame by frame. Independent matte calculations can produce small edge differences. Mixed pixels at half resolution may shift the contour by about one preview pixel. Review at Full before delivery.
- Verify frozen caches, fine hair, Refine Edge strokes and newer model output separately. If an older `.bae` already lost the strokes, import the original AEP again. For handoff, save a new AEP and check the strokes and algorithm version in the AE Layer panel.

See [#3180](https://github.com/FELIXDAD/BetterEffects/pull/3180) and the follow-up [#3310](https://github.com/FELIXDAD/BetterEffects/pull/3310). Upstream 0.2.14 preserves AE strokes. This fork also renders them in preview and export. See [AE interoperability](docs/user/ae-interop.md).

## Rendering

| Workload | What the fork does | Source |
| --- | --- | --- |
| Optical flow and slow motion | Verified Twixtor Pro builds reuse worker threads while keeping each batch’s partitions, worker indices and synchronization points. | [Scheduling](crates/bae-aex-runner/src/host/temporal_workers.rs) |
| Temporal sampling and 4K inputs | Check input texture dimensions, cache Twixtor samples and submit staged work asynchronously. Prune unused dependencies when a downstream hold selects a resolved frame. | [Sample cache](crates/bae-aex/src/effect/temporal_cache.rs) · [Render graph](crates/bae-render/src/graph.rs) |
| Bokeh and static effects | Run two independent Bokeh layers in parallel when eligible. Reuse Bokeh and Glitch results while inputs and parameters match. | [Layer scheduling](crates/bae-aex/src/effect/parallel.rs) · [Cache](crates/bae-aex/src/effect.rs) |
| Nested compositions and export | Prepare work at each child composition’s actual time, reuse evaluations and prepare independent dependencies in parallel. | [Nested timing](crates/bae-render/src/export/nested.rs) · [Dependencies](crates/bae-render/src/export/dependencies.rs) |
| Low VRAM | Reduce lookahead and keep a few completed samples in system RAM. Trim the cache when host memory runs low. | [Cache limits](crates/bae-aex/src/effect/temporal_cache.rs) |
| Legacy projects | Correct legacy rectangular grids when their original data still matches. Resolve pseudo-effect parameters from each instance. | [Mesh Warp](crates/bae-model/src/mesh_warp.rs) · [Expressions](crates/bae-anim/src/expr/mod.rs) |

### Which GPU setting does what?

- **BAE staging** uses `BAE_AEX_STAGED=1` for frame transfers between the application and plug-in process. Independent CPU and GPU work can overlap.
- **Use GPU in a plug-in** follows the project setting. Twixtor Pro can compute optical flow on the CPU while BAE stages frames on the GPU. Changing the plug-in mode can change pixels.
- **Optional CUDA kernels** handle supported effects and parameters only. The embedded Bokeh kernel, standalone adapters and staging are configured separately. [Buffer and kernel notes](local/windows/gpu/README.md)

## Plug-in adapters

### Nine optional effect adapters

| Effect | Examples of supported work |
| --- | --- |
| Crossphere Bokeh | Polygonal apertures and highlight weighting |
| YY_Ramp+ | Linear, radial and reflected gradients. Eligible gradients stay on the GPU in BAE. |
| Glitch 7in1 | RGB shifts and reuse of static distortion maps |
| OLM DirectionalBlur and OLM KiraKira | Directional blur and horizontal or vertical star streaks |
| PSOFT P_Deband and P_BlurRGB | Edge-preserving smoothing and per-channel blur |
| EFX Chromatic Aberration and AE Pixel Sorter 2 | Channel scaling and row sorting at supported angles |

These adapters target Windows x64, CUDA 13 and SM 120. They require matching, licensed vendor plug-ins. Selected 8- and 16-bit combinations can be accelerated. Unsupported settings and 32-bit floating-point inputs fall back to the vendor. Some kernels approximate the original effect. Check highlights, alpha edges and gradients. Restore the originals if a companion file is missing or incompatible.

[Bokeh](local/windows/plugins/bokeh/README.md) · [Coverage and switches for the other eight](local/windows/plugins/fourfx/README.md) · [Installation and recovery](local/windows/plugins/README.md)

### AE 2027 queues and older projects

| Tool | When to use it |
| --- | --- |
| [RE:Vision GPU warm-up](local/windows/deploy/BAE%20-%20REVision%20GPU%20Warmup.jsx) | Move first-use initialization earlier in the same AE process. Include warm-up in the total time. |
| [RE:Vision multi-frame export](local/windows/deploy/BAE%20-%20REVision%20MFR.jsx) | Recognizes 66 effects and adjusts concurrency to available RAM and VRAM. [Initialization scheduling](local/windows/plugins/revision/) covers 32 effects with GPU controls. |
| [H.264 multi-frame export](local/windows/deploy/BAE%20-%20MFR%20H264.jsx) | Process one new output and restore temporary settings. Choose one of the two export scripts. |
| [Ignite support](local/windows/plugins/ignite/) | Independent implementations of Witness Protection and Dehaze may differ visually. Also includes [empty-sequence cleanup guards for 51 effects](local/windows/plugins/ignite-sequence/) and [preset conversion](local/windows/plugins/ignite/presets/make_scripts.py). |

## Workspaces and panels

[Workspace import](local/windows/workspace/import/) preserves groups, docking and CEP tabs. [Layout repair](local/windows/panels/apply_once.py) backs up the layout and skips groups you have rearranged. Existing layouts need no reimport.

| Panel | Support |
| --- | --- |
| Explode Shape Layers | JSON, quoted external commands and seven native icon buttons |
| TextExploder | JSON and argument handling for external commands |
| iExpressions 3 | Open manually. Pagination covers the license dialog only. |
| textevo2, CEP and FX Console | Upstream layout support, the [native CEP bridge](crates/bae-cep/src/node_more.js) and Ctrl+Space for the resident plug-in |

[ScriptUI loaders](local/windows/panels/loaders/) use your local original files. Startup checks cover only part of a panel’s behavior. Check AutoSway and Universe Dashboard with your installed versions. [Launcher and MCP configuration](local/windows/launch/)

## Build and test

Follow the [build guide](docs/BUILDING.md) for Rust, MSVC and the Windows SDK on Windows x64. In the `cotorsky` branch, open PowerShell in the repository root.

~~~powershell
cargo build --locked --release -p bae -p bae-aex-runner
$env:BAE_AEX_STAGED = '1'
.\target\release\bae.exe --version
.\target\release\bae.exe gpu-info
.\target\release\bae.exe
~~~

Keep `bae.exe` and `bae-aex-runner.exe` from the same build together. The default Windows build includes the worker pool. For embedded SM 120 Bokeh, also run `.\crates\bae-aex-runner\cuda\build.ps1`. Install standalone AE adapters separately. See [Windows packaging](local/windows/README.md) for shaders and bundled effects.

Replace the project path and composition name below. Use an empty output directory. This renders the first 12 frames at the composition’s full resolution.

~~~powershell
New-Item -ItemType Directory -Path .\preview
.\target\release\bae.exe render .\project.aep --comp "Main" --frames 0-11 --resolution full --out ".\preview\frame_####.png" --json
~~~

## Troubleshooting

Set one variable at a time, then launch BAE from that terminal. Export the same PNG range with the same composition, bit depth and plug-in versions. Compare pixels and frame times.

| Temporary setting | What it disables |
| --- | --- |
| `BAE_DISABLE_TWIXTOR_WORKERS=1` | Dedicated iteration workers |
| `BAE_DISABLE_TWIXTOR_CACHE=1` | Specialized Twixtor caching and optimizations gated by the same check |
| `BAE_DISABLE_TEMPORAL_SLIDE=1` | Asynchronous staged submission for supported plug-ins. Upstream temporal reuse stays enabled. |
| `BAE_DISABLE_TEMPORAL_INPUT=1` | Both cross-time input reuse and that asynchronous submission. Ordinary single-frame reuse stays enabled. |
| `BAE_DISABLE_CUDA_BOKEH=1` | Embedded CUDA Bokeh. Standalone adapters have separate switches. |

~~~powershell
$env:BAE_DISABLE_TWIXTOR_WORKERS = '1'
.\target\release\bae.exe
Remove-Item Env:\BAE_DISABLE_TWIXTOR_WORKERS
~~~

## Project and license

Thanks to [FELIXDAD and the upstream contributors](https://github.com/FELIXDAD/BetterEffects/graphs/contributors). This repository uses the [Apache License 2.0](LICENSE). After Effects is an Adobe trademark. BAE is an independent project. Supply your own commercial plug-ins, scripts, project assets and licenses.

[Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)
