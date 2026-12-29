//! Evaluations requested by temporal effects. Local to one continuous export.
//! We never retain images, plug-in handles, GPU resources or a mutable graph.
use super::{CompEvaluator, Instant, PrimPath, RenderComp, RenderError, Stage, Time, VecDeque};
use crate::eval::EvaluatorFrames;
use std::thread;

#[derive(Clone, PartialEq, Eq)]
struct Key(PrimPath, Time, Option<PrimPath>);

impl Key {
    fn read(&self, stage: &Stage, ev: &mut dyn CompEvaluator) -> Result<RenderComp, RenderError> {
        match self.2.as_ref() {
            Some(layer) => ev.evaluate_beyond(stage, &self.0, self.1, layer),
            None => ev.evaluate(stage, &self.0, self.1),
        }
    }
    fn ordinary(mut self, c: &RenderComp) -> Self {
        // Extending an already active layer changes nothing.
        if let Some(p) = &self.2
            && c.layers.iter().any(|l| l.active && l.path == *p)
        {
            // A forced layer may look active even outside its normal interval!
            // Only use this direction with a normally evaluated comp.
            self.2 = None;
        }
        self
    }
}

type Worker = Box<dyn CompEvaluator + Send>;
const LIMIT: usize = 32;
const LAYERS: usize = 16000;

#[derive(Default)]
pub(super) struct Plan {
    enabled: bool,
    lanes: usize,
    workers: Vec<Worker>,
    saved: VecDeque<(Key, RenderComp, usize, usize)>,
    pub(super) frame: usize,
    reused_frames: usize,
    tables: std::cell::Cell<usize>,
    weight: usize,
    version: Option<(u64, u64)>,
    hits: usize,
    misses: usize,
    parallel: usize,
    micros: u128,
    pub(super) warnings: Vec<String>,
}

impl Plan {
    pub(super) fn new(stage: &Stage, ev: &dyn CompEvaluator) -> Self {
        let enabled = ev.dependency_epoch().is_some()
            && std::env::var_os("BAE_DISABLE_DEP_CACHE").is_none()
            && !stage.traverse().into_iter().any(|p| {
                stage.prim(&p).is_some_and(|v| {
                    v.attr_names().into_iter().any(|n| {
                        v.attr(n).is_some_and(|a| {
                            a.expression
                                .as_ref()
                                .is_some_and(|x| x.enabled && x.source.contains("sampleImage"))
                        })
                    })
                })
            });
        let lanes = if enabled && std::env::var_os("BAE_DISABLE_DEP_THREADS").is_none() {
            thread::available_parallelism()
                .map_or(1, usize::from)
                .saturating_sub(2)
                .min(6)
        } else {
            0
        };
        Self {
            enabled,
            lanes,
            workers: Vec::new(),
            saved: VecDeque::new(),
            weight: 0,
            version: None,
            hits: 0,
            frame: 0,
            reused_frames: 0,
            tables: std::cell::Cell::new(0),
            misses: 0,
            parallel: 0,
            micros: 0,
            warnings: Vec::new(),
        }
    }
    // Only collect read-only properties here. Scene mutation, effect dispatch,
    // and all GPU operations remain on the submission thread.
    pub(super) fn properties(
        &self,
        stage: &Stage,
        layers: &mut [crate::effect::SceneLayer],
        time: Time,
    ) -> bool {
        if self.lanes < 2 || layers.len() < 192 {
            return false;
        }
        let width = layers.len().div_ceil(self.lanes.min(4)).max(64);
        let fill = |part: &mut [crate::effect::SceneLayer]| {
            for l in part {
                l.properties = crate::eval::layer_properties(stage, &l.path, time);
                l.ae_id = u32::try_from(stage.persistent_id(&l.path)).ok();
            }
        };
        let (head, rest) = layers.split_at_mut(width);
        let complete = thread::scope(|scope| {
            for chunk in rest.chunks_mut(width) {
                if thread::Builder::new()
                    .name("bae-scene".into())
                    .spawn_scoped(scope, move || fill(chunk))
                    .is_err()
                {
                    return false;
                }
            }
            fill(head);
            true
        });
        if complete {
            self.tables.set(self.tables.get() + 1);
        }
        complete
    }
    fn valid(&mut self, inner: &EvaluatorFrames<'_>) -> bool {
        if !self.enabled {
            return false;
        }
        let Some(epoch) = inner.evaluator.dependency_epoch() else {
            return false;
        };
        let v = (inner.stage.revision(), epoch);
        if self.version.replace(v) != Some(v) {
            self.saved.clear();
            self.workers.clear();
            self.weight = 0;
        }
        true
    }
    fn find(&self, k: &Key) -> Option<(&RenderComp, usize)> {
        self.saved
            .iter()
            .rev()
            .find(|(prev, c, _, _)| {
                prev == k
                    || (prev.2.is_none()
                        && k.2.is_some()
                        && prev.0 == k.0
                        && prev.1 == k.1
                        && k.clone().ordinary(c) == *prev)
            })
            .map(|(_, c, _, i)| (c, *i))
    }
    fn store(&mut self, k: Key, c: RenderComp) {
        let n = super::prepare::layers(&c);
        if n > LAYERS {
            return;
        }
        while self.saved.len() >= LIMIT || self.weight + n > LAYERS {
            self.weight -= self.saved.pop_front().unwrap().2;
        }
        self.saved.push_back((k, c, n, self.frame));
        self.weight += n;
    }
    pub(super) fn get(
        &mut self,
        inner: &mut EvaluatorFrames<'_>,
        p: &PrimPath,
        t: Time,
        extended: Option<&PrimPath>,
    ) -> Result<Option<RenderComp>, RenderError> {
        let k = Key(p.clone(), t, extended.cloned());
        let save = self.valid(inner);
        let start = Instant::now();
        if save && let Some((c, origin)) = self.find(&k) {
            let c = c.clone();
            self.reused_frames += usize::from(origin != self.frame);
            self.hits += 1;
            self.micros += start.elapsed().as_micros();
            return Ok(Some(c));
        }
        self.misses += 1;
        let c = k.read(inner.stage, inner.evaluator)?;
        if save {
            self.store(k, c.clone());
        }
        self.micros += start.elapsed().as_micros();
        Ok(Some(c))
    }

    // CPU workers only prepare independent, explicitly requested dependency
    // snapshots. The original thread builds nodes and issues GPU work in order.
    pub(super) fn batch(
        &mut self,
        inner: &EvaluatorFrames<'_>,
        p: &PrimPath,
        times: &[(Time, Option<&PrimPath>)],
    ) {
        if self.lanes < 2 || times.len() < 2 || !self.valid(inner) {
            return;
        }
        let mut work = Vec::new();
        for &(t, l) in times {
            let key = Key(p.clone(), t, l.cloned());
            if self.find(&key).is_none() && !work.contains(&key) {
                work.push(key);
            }
            if work.len() == self.lanes {
                break;
            }
        }
        if work.len() < 2 {
            return;
        }
        while self.workers.len() < work.len() {
            let Some(w) = inner.evaluator.worker() else {
                self.lanes = 0;
                return;
            };
            self.workers.push(w);
        }
        let stage = inner.stage;
        let start = Instant::now();
        let ready = thread::scope(|scope| {
            let mut handles = Vec::new();
            for (w, k) in self.workers.iter_mut().zip(work) {
                if let Ok(handle) = thread::Builder::new()
                    .name("bae-dependency".into())
                    .spawn_scoped(scope, move || {
                        let result = k.read(stage, w.as_mut());
                        (k, result, w.take_warnings())
                    })
                {
                    handles.push(handle);
                }
            }
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>()
        });
        for (k, result, warnings) in ready {
            if let Ok(c) = result {
                self.parallel += 1;
                self.store(k, c);
                self.warnings.extend(warnings);
            }
        }
        self.micros += start.elapsed().as_micros();
    }
}
impl Drop for Plan {
    fn drop(&mut self) {
        if self.hits + self.misses + self.parallel + self.tables.get() > 0
            && std::env::var_os("BAE_DEP_STATS").is_some()
        {
            tracing::warn!(
                "BAE_DEP hits={} serial={} parallel={} eval_us={} layers={} cross={} tables={}",
                self.hits,
                self.misses,
                self.parallel,
                self.micros,
                self.weight,
                self.reused_frames,
                self.tables.get()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AnimEvaluator;
    use crate::fixture::SceneBuilder;
    use bae_model::FrameRate;

    #[test]
    fn job_scoped_snapshots_distinguish_extension_time_and_comp() {
        let mut s = SceneBuilder::new();
        let comp = s
            .comp("demo", 24, 24, FrameRate::FPS_30, Time::ONE_SECOND)
            .unwrap();
        let other = s
            .comp("alt", 24, 24, FrameRate::FPS_30, Time::ONE_SECOND)
            .unwrap();
        let l = s
            .solid_layer(&comp, "base", [1.; 4], [24, 24], [0.; 2])
            .unwrap();
        let stage = s.into_stage();
        let mut ev = AnimEvaluator::new(None);
        let mut inner = EvaluatorFrames {
            stage: &stage,
            evaluator: &mut ev,
        };
        let mut plan = Plan::new(&stage, inner.evaluator);
        plan.enabled = true;
        plan.lanes = 2;
        let end = Time::ONE_SECOND;
        plan.batch(
            &inner,
            &comp,
            &[(Time::ZERO, None), (end, None), (end, None)],
        );
        assert_eq!(plan.parallel, 2);
        let at = plan.get(&mut inner, &comp, end, None).unwrap().unwrap();
        assert!(!at.layers[0].active);
        let beyond = plan.get(&mut inner, &comp, end, Some(&l)).unwrap().unwrap();
        assert!(beyond.layers[0].active);
        assert!(
            plan.get(&mut inner, &other, end, None)
                .unwrap()
                .unwrap()
                .layers
                .is_empty()
        );
        let first = plan
            .get(&mut inner, &comp, Time::ZERO, Some(&l))
            .unwrap()
            .unwrap();
        assert!(first.layers[0].active);
        assert_eq!((plan.hits, plan.misses), (2, 2));
        plan.version = None;
        plan.get(&mut inner, &comp, end, None).unwrap();
        assert_eq!((plan.hits, plan.misses), (2, 3));
    }
}
