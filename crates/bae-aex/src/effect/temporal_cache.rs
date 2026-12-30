//! Two-tier memoization for expensive retimed frames. Normal playback uses
//! the graph's existing byte-limited GPU cache. Under VRAM pressure keep only
//! a short ring of completed host outputs, already present in shared memory.
use super::*;
use bae_gpu::BufferInit;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const BUILD: &str = "9e496f10285c67cecc955d35f4c1933c11d3272d95cefce5d140e9f5921119c8";
// The coordinator preserves all image and parameter callbacks. Both its
// full file and the original companion must match a validated build.
const COORDINATED: &str = "5d0167af1373f3caca8ca5370db562e592734f36a6d689c9e3e0eec8f933dea4";
// A pair is a unit. Never accept a mixed coordinator and companion, or
// infer compatibility from the effect name or version string alone.
const CURRENT: (&str, &str) = (
    "3f4172167ea522b69db9b0432c7fb286b3ad5b0d7b246f4da1048de4ad814967",
    "569c636c3a1435b81239d3cbaa27eea688e1d5e36ddca31a74350a0517670fdd",
);
fn digest(path: &std::path::Path) -> Option<blake3::Hash> {
    if path.is_symlink() || !path.is_file() {
        return None;
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(std::fs::File::open(path).ok()?).ok()?;
    Some(hasher.finalize())
}

fn compatible(host: &str, companion: Option<&str>) -> bool {
    matches!(
        (host, companion),
        (BUILD, None) | (COORDINATED, Some(BUILD))
    ) || (host, companion) == (CURRENT.0, Some(CURRENT.1))
}

fn verified_effect(path: &std::path::Path) -> bool {
    if path.file_name().is_none_or(|v| v != "TwixtorPro_64.aex") {
        return false;
    }
    let Some(hash) = digest(path) else {
        return false;
    };
    let host = hash.to_hex();
    if host.as_str() == BUILD {
        return compatible(host.as_str(), None);
    }
    if host.as_str() != COORDINATED && host.as_str() != CURRENT.0 {
        return false;
    }
    let other = digest(&path.with_extension("aex.vendor")).map(|h| h.to_hex());
    compatible(host.as_str(), other.as_ref().map(|h| h.as_str()))
}

const WINDOW: usize = 4;
const BYTES: usize = 256 << 20;
const RESERVE: u64 = 4 << 30;
const EXPIRE: Duration = Duration::from_secs(45);
static PRESSURE: AtomicBool = AtomicBool::new(false);
static LOW_RAM: AtomicBool = AtomicBool::new(false);

fn ram_pressure(left: u64, total: u64, already: bool) -> bool {
    let low = (total / 8).clamp(RESERVE, 24 << 30);
    left < low + if already { low / 8 } else { 0 }
}

pub(super) fn host_low() -> bool {
    cfg!(windows) && (LOW_RAM.load(Relaxed) || std::env::var_os("BAE_TEST_LOW_RAM").is_some())
}

fn should_throttle(left: u64, total: u64, already: bool) -> bool {
    // Hysteresis prevents a new process from being spawned immediately
    // after one has been released. Do not reduce the native driver reserve.
    let low = (total / 4).max(4 << 30);
    total >= 2 << 30
        && left
            < low.saturating_add(if already {
                (total / 32).max(512 << 20)
            } else {
                0
            })
}

pub(super) fn observe(left: Option<u64>) {
    if !cfg!(windows) {
        return;
    }
    // Windows reports the smaller of physical and commit headroom.
    let ram = bae_platform::memory::available_bytes()
        .zip(bae_platform::memory::total_bytes())
        .is_some_and(|(free, total)| ram_pressure(free, total, LOW_RAM.load(Relaxed)));
    if LOW_RAM.swap(ram, Relaxed) != ram {
        tracing::debug!(target: "bae_aex::timing", "Temporal memory: low RAM={ram}");
    }
    let old = PRESSURE.load(Relaxed);
    let low = left
        .zip(bae_render::effect::graphics_card_total())
        .is_some_and(|(available, total)| should_throttle(available, total, old));
    let active = low || bae_render::effect::frame_memory_pressure();
    if PRESSURE.swap(active, Relaxed) != active {
        tracing::debug!(target: "bae_aex::timing",
            "Temporal memory: limited={active}, free_mib={:?}",
            left.map(|v| v >> 20)
        );
    }
}

pub(super) fn limited() -> bool {
    cfg!(windows)
        && (host_low()
            || PRESSURE.load(Relaxed)
            || bae_render::effect::frame_memory_pressure()
            || std::env::var_os("BAE_P0_TEST_PRESSURE").is_some())
}

pub(super) fn ahead_limit(name: &str, requested: usize, tight: bool) -> usize {
    if tight {
        requested.min(1)
    } else if name == "S_Flicker" {
        requested.min(2)
    } else {
        requested
    }
}

#[derive(PartialEq)]
pub(super) struct Request {
    of: OfFrame,
    frame: Frame,
    now: FrameTime,
    seed: u64,
    input: u64,
    others: Vec<(OtherFrame, Option<u64>)>,
    values: Vec<ParamValue>,
    comp: Vec<CompLayer>,
    context: FrameContext,
    mode: (bool, Option<u64>),
    runner: u32,
}

// Keep ownership of the fallibly allocated buffer. Promoting a Vec to
// an Arc slice would copy every finished 4K frame a second time.
// Count every live pixel allocation, including copies in flight and evicted
// entries whose consumers still hold an Arc. Never wait for cache space.
use std::sync::atomic::AtomicUsize;
const ALL_SAMPLES: usize = 512 << 20;
static USED: AtomicUsize = AtomicUsize::new(0);

struct Charge<'a>(&'a AtomicUsize, usize);
impl<'a> Charge<'a> {
    fn take(counter: &'a AtomicUsize, len: usize) -> Option<Self> {
        counter
            .try_update(Relaxed, Relaxed, |used| {
                used.checked_add(len).filter(|&n| n <= ALL_SAMPLES)
            })
            .ok()?;
        Some(Self(counter, len))
    }
}
impl Drop for Charge<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Relaxed);
    }
}
pub(super) struct Pixels {
    data: Vec<u8>,
    _charge: Charge<'static>,
}
impl std::ops::Deref for Pixels {
    type Target = Vec<u8>;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}
pub(super) struct Entry {
    key: Request,
    pub(super) pixels: Pixels,
}

#[derive(Default)]
pub(super) struct Samples {
    items: VecDeque<(Arc<Entry>, Instant)>,
}
impl Samples {
    pub(super) fn prune(&mut self, now: Instant, low_ram: bool) {
        self.items
            .retain(|(_, t)| !low_ram && now.saturating_duration_since(*t) < EXPIRE);
    }
    pub(super) fn lookup(&mut self, key: &Request) -> Option<Arc<Entry>> {
        self.prune(Instant::now(), false);
        let i = self.items.iter().position(|(e, _)| &e.key == key)?;
        let (v, _) = self.items.remove(i)?;
        self.items.push_back((v.clone(), Instant::now()));
        Some(v)
    }
    pub(super) fn record(&mut self, key: Request, bytes: Pixels) {
        self.items.retain(|(e, _)| e.key != key);
        while !self.items.is_empty()
            && (self.items.len() >= WINDOW
                || self
                    .items
                    .iter()
                    .map(|(e, _)| e.pixels.len())
                    .sum::<usize>()
                    + bytes.len()
                    > BYTES)
        {
            self.items.pop_front();
        }
        if bytes.len() <= BYTES {
            self.items
                .push_back((Arc::new(Entry { key, pixels: bytes }), Instant::now()));
        }
    }
}

impl AexEffect {
    pub(super) fn exact_build(&self, p: &EffectParams<'_>) -> bool {
        self.plugin.match_name == "Twixtor 45"
            && p.moments.is_empty()
            && !self.moments.lock().any(&p.effect.path)
            && *self.plugin.time_build.get_or_init(|| {
                let path = &self.plugin.path;
                std::env::var_os("BAE_DISABLE_TWIXTOR_CACHE").is_none() && verified_effect(path)
            })
            && !self.caps.output_is_watermarked
            && !self.caps.writes_input_buffer
            && !self.plugin.writes_input.load(Relaxed)
            && !self.caps.has_external_dependencies
            && !self.caps.non_param_vary
            && !self.listens()
            && !self.gave_up.load(Relaxed)
            && !p.layer_adjustment
            && !Self::has_expression(p)
            && self.layer_inputs(p.effect).next().is_none()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn host_request(
        &self,
        p: &EffectParams<'_>,
        frame: Frame,
        input: &GpuImage,
        others: &[(OtherFrame, Option<GpuImage>)],
        values: &[ParamValue],
        comp: &[CompLayer],
        context: &FrameContext,
        bytes: usize,
    ) -> Option<Request> {
        if !self.exact_build(p)
            || !limited()
            || host_low()
            || bytes == 0
            || bytes > BYTES / 2
            || !context.sounds.is_empty()
            || !context.masks.is_empty()
            || free_for_runners().is_none_or(|free| free < RESERVE + BYTES as u64)
        {
            return None;
        }
        let of = Said::of(p);
        let mode = self
            .said
            .lock()
            .iter()
            .find(|s| s.of == of)
            .map(|s| (s.varies, s.mixed))?;
        let input = input.content_key()?;
        let mut sources = Vec::with_capacity(others.len());
        for (desc, image) in others {
            let id = match image {
                Some(i) => Some(i.content_key()?),
                None => None,
            };
            sources.push((*desc, id));
        }
        let runner = self.plugin.pid.load(Relaxed);
        if runner == NO_PROCESS || runner == 0 {
            return None;
        }
        Some(Request {
            of,
            frame,
            now: Self::at(p),
            seed: p.seed,
            input,
            others: sources,
            values: values.to_vec(),
            comp: comp.to_vec(),
            context: context.clone(),
            mode,
            runner,
        })
    }
}

/// Copy only the output region without adding a GPU readback.
///
/// # Safety
/// The runner has finished writing the mapped frame. The caller must hold
/// its state lock until the copy is done and supply the live mapping.
pub(super) unsafe fn snapshot(
    memory: FrameMemory,
    range: std::ops::Range<usize>,
) -> Option<Pixels> {
    if range.is_empty() || range.end > memory.len || range.len() > BYTES / 2 || memory.ptr.is_null()
    {
        return None;
    }
    let charge = Charge::take(&USED, range.len())?;
    let mut out = Vec::new();
    out.try_reserve_exact(range.len()).ok()?;
    // SAFETY: FrameLayout and the checked mapped size bound this initialized
    // output. The mapping stays live and exclusive until the lock is released.
    unsafe {
        let src = std::slice::from_raw_parts(memory.ptr.add(range.start), range.len());
        crate::gpu_frame::copy_parallel(out.as_mut_ptr(), src);
        out.set_len(range.len());
    }
    Some(Pixels {
        data: out,
        _charge: charge,
    })
}
pub(super) fn restore(
    ctx: &mut EncodeContext<'_>,
    bytes: &[u8],
    frame: Frame,
    out: IRect,
) -> Result<GpuImage, String> {
    let s = 1.0 / frame.scale;
    let mut image = ctx
        .allocate(space_rect(out, s), s)
        .map_err(|e| e.to_string())?;
    let size = image.texel_size();
    let src = ctx
        .gpu
        .device()
        .buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bae.temporal.host-hit"),
            contents: bytes,
            usage: wgpu::BufferUsages::STORAGE,
        });
    FramePasses::get(ctx.gpu).from_ae(
        ctx.gpu,
        ctx.encoder(),
        &src,
        0,
        size,
        frame.depth,
        &image.texture,
        [0, 0],
    );
    image.alpha = ImageAlpha::Premultiplied;
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_hysteresis_and_optional_workers() {
        let total = 32u64 << 30;
        assert!(should_throttle(7 << 30, total, false));
        assert!(should_throttle(8 << 30, total, true));
        assert!(!should_throttle(8 << 30, total, false));
        assert!(!should_throttle(9 << 30, total, true));
        assert!(!should_throttle(100, 512 << 20, false));
        assert_eq!(ahead_limit("S_Flicker", 7, false), 2);
        assert_eq!(ahead_limit("S_Flicker", 7, true), 1);
        assert_eq!(ahead_limit("Other", 7, false), 7);
        assert_eq!(ahead_limit("Other", 7, true), 1);
        assert_eq!(ahead_limit("Other", 0, true), 0);
    }

    fn pixels(data: Vec<u8>) -> Pixels {
        Pixels {
            _charge: Charge::take(&USED, data.len()).unwrap(),
            data,
        }
    }

    #[test]
    fn budget_tracks_last_owner_and_ram_hysteresis() {
        let counter = AtomicUsize::new(0);
        let entry = Arc::new(Charge::take(&counter, ALL_SAMPLES).unwrap());
        let reader = entry.clone();
        drop(entry);
        assert!(Charge::take(&counter, 1).is_none());
        assert!(Charge::take(&counter, usize::MAX).is_none());
        drop(reader);
        assert_eq!(counter.load(Relaxed), 0);
        assert!(Charge::take(&counter, ALL_SAMPLES).is_some());
        assert!(ram_pressure(23 << 30, 192 << 30, false));
        assert!(ram_pressure(26 << 30, 192 << 30, true));
        assert!(!ram_pressure(27 << 30, 192 << 30, true));
    }

    fn key(id: i32) -> Request {
        let instance = bae_render::RenderEffect {
            path: PrimPath::new("/comp/layers/paper/effects/retime").unwrap(),
            effect: "Twixtor 45".into(),
            enabled: true,
            params: vec![],
        };
        let p = EffectParams {
            comp_time: Time::from_seconds(f64::from(id) / 24.),
            document: 3,
            ..EffectParams::new(&instance)
        };
        let frame = Frame {
            width: 64,
            height: 32,
            origin: [0, 0],
            depth: Depth::Sixteen,
            scale: 1.,
            output: Rect {
                left: 0,
                top: 0,
                right: 64,
                bottom: 32,
            },
            asked: None,
            layer: AexEffect::layer(&p),
            linear: false,
        };
        Request {
            of: Said::of(&p),
            frame,
            now: FrameTime {
                time: id,
                step: 1,
                scale: 24,
            },
            seed: 0,
            input: 7,
            others: vec![],
            values: vec![ParamValue::Int(1)],
            comp: vec![],
            context: Default::default(),
            mode: (true, Some(17)),
            runner: 42,
        }
    }

    #[test]
    fn only_the_identical_temporal_request_hits() {
        let mut samples = Samples::default();
        samples.record(key(1), pixels(vec![1, 2, 3, 4]));
        let mut changed = key(1);
        changed.of.document += 1;
        assert!(samples.lookup(&changed).is_none());
        changed = key(1);
        changed.frame.output.right -= 1;
        assert!(samples.lookup(&changed).is_none());
        changed = key(1);
        changed.values[0] = ParamValue::Int(2);
        assert!(samples.lookup(&changed).is_none());
        changed = key(1);
        changed.mode.1 = Some(18);
        assert!(samples.lookup(&changed).is_none());
        changed = key(1);
        changed.runner += 1;
        assert!(samples.lookup(&changed).is_none());
        changed = key(1);
        changed.input += 1;
        assert!(samples.lookup(&changed).is_none());
        assert!(samples.lookup(&key(2)).is_none());
        assert_eq!(
            samples.lookup(&key(1)).unwrap().pixels.as_slice(),
            &[1, 2, 3, 4]
        );
    }

    #[test]
    fn bound_and_reclaim_host_results() {
        let mut samples = Samples::default();
        for i in 0..5 {
            samples.record(key(i), pixels(vec![i as u8]));
        }
        assert_eq!(samples.items.len(), WINDOW);
        assert!(samples.lookup(&key(0)).is_none());
        assert!(samples.lookup(&key(1)).is_some());
        samples.record(key(5), pixels(vec![5]));
        assert!(samples.lookup(&key(2)).is_none());
        samples.prune(Instant::now() + EXPIRE, false);
        assert!(samples.items.is_empty());
        samples.record(key(7), pixels(vec![7]));
        samples.prune(Instant::now(), true);
        assert!(samples.items.is_empty());
    }

    #[test]
    fn copy_only_completed_rows() {
        let mut frame = vec![9u8; 3 * 1024 * 1024 + 17];
        let n = frame.len();
        frame[4] = 1;
        frame[n - 3] = 5;
        let memory = FrameMemory {
            ptr: frame.as_mut_ptr(),
            len: n,
            id: 1,
            #[cfg(windows)]
            mapping: std::ptr::null_mut(),
        };
        // SAFETY: the local allocation covers all admitted bytes and stays live.
        let data = unsafe { snapshot(memory, 4..n - 2) }.unwrap();
        assert_eq!(data.as_slice(), &frame[4..n - 2]);
        // SAFETY: out-of-bounds and empty ranges must be rejected.
        assert!(unsafe { snapshot(memory, 4..n + 1) }.is_none());
        // SAFETY: same live mapping as above.
        assert!(unsafe { snapshot(memory, 4..4) }.is_none());
    }

    #[test]
    fn pairs_need_both_matching_files() {
        assert!(compatible(BUILD, None));
        assert!(compatible(COORDINATED, Some(BUILD)));
        assert!(compatible(CURRENT.0, Some(CURRENT.1)));
        for pair in [
            (CURRENT.0, Some(BUILD)),
            (COORDINATED, Some(CURRENT.1)),
            (CURRENT.0, None),
            (CURRENT.1, None),
            ("", Some(CURRENT.1)),
            (CURRENT.0, Some("")),
        ] {
            assert!(!compatible(pair.0, pair.1));
        }
    }
}
