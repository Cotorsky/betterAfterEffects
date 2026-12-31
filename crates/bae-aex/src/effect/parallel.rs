//! A second, independent Bokeh layer in the same render graph.
//! The plugin still receives the original frame, masks, values and scene.
//! The GPU transfers stay on the submission thread.
use super::*;
use bae_render::effect::PendingEffect;

struct Reservation(u64);
impl Drop for Reservation {
    fn drop(&mut self) {
        AHEAD_SLOTS.give(self.0);
    }
}

// An early return (cancel, device loss) must not detach native work.
struct Join<T>(Option<std::thread::JoinHandle<T>>);
impl<T> Drop for Join<T> {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            let _ = job.join();
        }
    }
}

impl AexEffect {
    pub(super) fn launch_pair(
        self: Arc<Self>,
        ctx: &mut EncodeContext<'_>,
        params: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<Option<PendingEffect>, String> {
        use std::sync::atomic::Ordering::Relaxed;
        let [w, h] = input.texel_size();
        if self.plugin.match_name != "CROSSPHERE_Bokeh"
            || temporal_cache::limited()
            || std::env::var_os("BAE_DISABLE_BOKEH_PAIR").is_some()
            || !self.cache_own_layer(params)
            || !self.caps.threaded_rendering
            || self.gave_up.load(Relaxed)
            || self.plugin.misplaced.load(Relaxed)
            || self.plugin.state.lock().disabled
            || self.plugin.ahead.lock().off
            || !params.history.is_empty()
            || params.translated_values.is_some()
            || w == 0
            || h == 0
            || roi.is_empty()
            || self.depth(params) != Depth::Sixteen
            || pool_size(self.frame_bytes(params)) < 2
            || !room_for_runner()
            || !card_has_room()
        {
            return Ok(None);
        }
        let depth = self.depth(params);
        let origin = Self::origin(input);
        // An expanded input uses the regular path, which pads it before delivery.
        if self.world(params, input) != (origin, [w, h]) {
            return Ok(None);
        }
        let bounds = IRect::new(
            origin[0],
            origin[1],
            origin[0] + w as i32,
            origin[1] + h as i32,
        );
        let pre = self.pre_render(params, bounds, None)?;
        if !pre.renders.is_empty()
            || !pre.times.is_empty()
            || !pre.values_at.is_empty()
            || !pre.moments_at.is_empty()
        {
            return Ok(None);
        }
        let s = input.pixel_scale;
        let out = roi_at_input_scale(roi, params.scale, s);
        let [ow, oh] = texels_for(space_rect(out, s), s);
        let frame = Frame {
            width: w,
            height: h,
            origin,
            depth,
            scale: 1.0 / s,
            output: Rect {
                left: out.x0,
                top: out.y0,
                right: out.x0 + ow as i32,
                bottom: out.y0 + oh as i32,
            },
            layer: Self::layer(params),
            linear: params.linear,
            asked: Self::asked(params, s),
        };
        let layout = FrameLayout::new(&frame, &[]);
        let charge = (layout.len as u64).saturating_mul(4).max(512 << 20);
        let free = free_for_runners();
        if too_large(layout.len, free).is_some()
            || free.is_none_or(|f| f < charge.saturating_mul(2))
            || charge > ahead_budget()
            || !AHEAD_SLOTS.take(charge, ahead_budget())
        {
            return Ok(None);
        }
        let reserved = Reservation(charge);
        let mut runner = self.plugin.start_runner().map_err(|e| e.to_string())?;
        runner
            .load(&self.plugin.path, self.plugin.effect)
            .map_err(|e| e.to_string())?;
        runner.watch_cpu(bae_platform::process::cpu_time);
        runner.set_wanted(bae_render::effect::frame_wanted());
        let mut cache = None;
        let (frames, mem) =
            memory_buffer(ctx, &mut runner, &mut cache, layout.len).map_err(|e| e.to_string())?;
        FramePasses::get(ctx.gpu).to_ae(
            ctx.gpu,
            ctx.encoder(),
            &input.texture,
            ([0, 0], [w, h]),
            [w, h],
            (input.alpha, params.hidden_colors),
            depth,
            frames.target(),
            layout.input.start as u64,
        );
        frames.record_written(ctx.encoder(), 0..layout.output.start);
        flush(ctx)?;
        frames.deliver(ctx.gpu, mem, std::iter::once(0..layout.output.start))?;
        let values = self.values(params, s);
        let at = Self::at(params);
        let seed = params.seed;
        let comp = self.comp(params, true);
        let context = self.context(params);
        let path = params.effect.path.clone();
        let time = params.comp_time.as_seconds();
        let offset = layout.output.start as u64;
        let job = std::thread::Builder::new()
            .name("bae-bokeh-pair".into())
            .spawn(move || {
                let began = Instant::now();
                tracing::debug!(target: "bae_aex::timing","Bokeh: parallel start {path} at {time} s ({w}x{h})");
                let ok = runner
                    .render_in_place(seed, at, &values, frame, &[], &comp, &context)
                    .is_ok()
                    && runner.take_asked().is_empty()
                    && runner.take_unheard().is_empty()
                    && runner.take_moments().is_empty()
                    && runner.alive();
                tracing::debug!(target: "bae_aex::timing",
                    "Bokeh: parallel end {path} at {time} s, worker {}, ok={ok}",
                    ms(began)
                );
                (runner, ok)
            })
            .map_err(|e| e.to_string())?;
        let mut joined = Join(Some(job));
        Ok(Some(Box::new(move |ctx| {
            let _reservation = reserved;
            let (mut runner, ok) = joined.0.take()?.join().ok()?;
            if !ok || self.plugin.misplaced.load(Relaxed) {
                tracing::debug!("Bokeh: parallel worker unavailable, drawing serially");
                return None;
            }
            let mem = runner.frame_memory(0).ok()?;
            let image = self
                .read_output(ctx, &frames, mem, offset, depth, out, frame)
                .ok()?;
            // The shared memory backing direct GPU reads belongs to runner.
            flush(ctx).ok()?;
            tracing::debug!(target: "bae_aex::timing","Bokeh: parallel result consumed at {time} s");
            Some(image)
        })))
    }
}
