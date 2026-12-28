//! Match unique occurrences of a precomp across two already evaluated frames.
//! This never evaluates another frame and never substitutes parent time.
use super::{Arc, PrimPath, RenderComp, Time};
use crate::{LayerContent, RenderEffect, RenderLayer};
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct Next(FxHashMap<PrimPath, Option<(Time, Arc<RenderComp>)>>);

impl Next {
    pub(super) fn between(now: &RenderComp, then: Option<&RenderComp>) -> Self {
        let mut map = Self::default();
        if let Some(then) = then
            && now.path == then.path
            && then.time > now.time
        {
            let mut left = 24000usize;
            if !map.visit(now, then, 0, &mut left) {
                map.0.clear();
            }
        }
        map
    }

    fn visit(
        &mut self,
        now: &RenderComp,
        then: &RenderComp,
        depth: usize,
        left: &mut usize,
    ) -> bool {
        if depth >= 32 || *left < now.layers.len() {
            return false;
        }
        *left -= now.layers.len();
        // Stable topology only. A change of structure is left to the regular path.
        if now.layers.len() != then.layers.len() {
            return false;
        }
        for (a, b) in now.layers.iter().zip(&then.layers) {
            let LayerContent::Comp(child) = &a.content else {
                continue;
            };
            let LayerContent::Comp(next) = &b.content else {
                return false;
            };
            if a.path != b.path || child.path != next.path {
                return false;
            }
            let eligible = a.active
                && b.active
                && a.visible
                && b.visible
                && !a.continuous
                && !b.continuous
                && !child.placed
                && !next.placed
                && a.read_precomps.is_empty()
                && b.read_precomps.is_empty()
                && child.time < next.time
                && child.width == next.width
                && child.height == next.height;
            let slot = self.0.entry(child.path.clone());
            match slot {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(eligible.then(|| (child.time, next.clone())));
                }
                // Multiple instances can have different Essential Properties.
                std::collections::hash_map::Entry::Occupied(_) => return false,
            }
            if eligible && !self.visit(child, next, depth + 1, left) {
                return false;
            }
        }
        true
    }

    pub(super) fn next(
        &self,
        comp: &RenderComp,
        layer: &RenderLayer,
        fx: &RenderEffect,
    ) -> Option<Time> {
        let (time, then) = self.0.get(&comp.path)?.as_ref()?;
        if comp.time != *time || comp.placed || !layer.active || !layer.visible {
            return None;
        }
        let next = then
            .layers
            .iter()
            .find(|l| l.path == layer.path && l.active && l.visible)?;
        if next.start_time != layer.start_time || next.time_scale != layer.time_scale {
            return None;
        }
        let sample = next
            .effects
            .iter()
            .find(|f| f.path == fx.path && f.enabled && f.effect == fx.effect)?;
        // A held effect on a held source gets more from the layer cache.
        // Compare only the portion upstream of this effect.
        let prefix = layer.effects.iter().position(|f| f.path == fx.path)?;
        let next_prefix = next.effects.iter().position(|f| f.path == fx.path)?;
        let source_changes = match (&layer.content, &next.content) {
            (LayerContent::Comp(a), LayerContent::Comp(b)) => {
                a.path == b.path && a.time != b.time && a.content_hash() != b.content_hash()
            }
            (LayerContent::Footage(a), LayerContent::Footage(b)) => {
                a.sequence.is_some() && a.source_time != b.source_time
            }
            _ => false,
        };
        (fx.params != sample.params
            || layer.effects[..prefix] != next.effects[..next_prefix]
            || source_changes)
            .then_some(then.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(parent: i64, child: i64) -> RenderComp {
        let mut root = RenderComp::new(PrimPath::new("/root").unwrap(), 16, 16);
        let mut inner = RenderComp::new(PrimPath::new("/inner").unwrap(), 16, 16);
        root.time = Time::from_flicks(parent);
        inner.time = Time::from_flicks(child);
        root.layers.push(RenderLayer::new(
            PrimPath::new("/root/layers/a").unwrap(),
            LayerContent::Comp(Arc::new(inner)),
        ));
        root
    }
    #[test]
    fn nested_mfr_uses_evaluated_offset_and_skips_holds() {
        let path = PrimPath::new("/inner").unwrap();
        let a = pair(0, 12);
        let b = pair(1, 16);
        let map = Next::between(&a, Some(&b));
        let (at, then) = map.0[&path].as_ref().unwrap();
        assert_eq!(
            (*at, then.time),
            (Time::from_flicks(12), Time::from_flicks(16))
        );
        assert!(Next::between(&a, Some(&pair(1, 12))).0[&path].is_none());
        assert!(Next::between(&a, Some(&pair(1, 10))).0[&path].is_none());
    }
    #[test]
    fn nested_mfr_ignores_ambiguous_occurrences() {
        let mut a = pair(0, 12);
        let mut b = pair(1, 13);
        a.layers.push(a.layers[0].clone());
        b.layers.push(b.layers[0].clone());
        assert!(Next::between(&a, Some(&b)).0.is_empty());
    }
}
