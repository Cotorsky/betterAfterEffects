//! Pictures larger than a graphics card makes them.
//!
//! The effects of a layer draw in the layer's own pixels, and a pre-comp with Collapse
//! Transformations is one picture of all that shows: at 9 % of its size a layer with tiles
//! around it needs eleven times the comp's width. After Effects draws up to 30000 pixels to a
//! side, cards 16384. Such a layer is drawn once more in pixels twice, three times … as
//! large, all of its pictures alike; where it lies in the comp stays as it was. Most are shown
//! much smaller anyway, and look the same.
use super::*;

/// How large a picture of a frame may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Texels to a side: what the graphics card makes.
    pub side: u32,
    /// Texels in all: what a picture may take of its memory.
    pub texels: u64,
    /// The same where a coarser picture looks no different, as the layer is shown smaller:
    /// a blur and an effect's opacity have four pictures of a layer at the same time.
    pub unseen: u64,
    /// The whole frame is drawn so many times coarser and enlarged: something on the way was
    /// too large all the same.
    pub coarser: u32,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            side: u32::MAX,
            texels: u64::MAX,
            unseen: u64::MAX,
            coarser: 1,
        }
    }
}

/// So many times coarser at most: a picture that is still too large then is not worth it.
pub(crate) const COARSEST: u32 = 64;

impl Room {
    /// How many times as wide as it may be the picture of `node` is: up to 1 there is room.
    fn needed_by(&self, node: &Node) -> f64 {
        let side = f64::from(self.side.max(1));
        let [w, h] = match &node.kind {
            NodeKind::Source(source) => {
                let asked = &source.request;
                [asked.roi.width(), asked.roi.height()].map(|n| f64::from(n) * asked.scale)
            }
            // (No more than what is drawn of it, in a quarter of the bytes. An atlas has a
            // texel around each.)
            NodeKind::Mask(mask) => {
                let [x0, y0, x1, y1] = mask.window;
                let merged = (!mask.is_single()).then_some([x1 - x0, y1 - y0]);
                let sizes = mask.rasters.iter().map(MaskRaster::texels).chain(merged);
                let most = sizes.flatten().max().unwrap_or(0);
                return f64::from(most + 2) / side;
            }
            // (These make theirs as large as they like.)
            NodeKind::ShadowMap(_) => return 0.0,
            _ => [node.rect.width(), node.rect.height()].map(f64::from),
        };
        (w.max(h) / side).max((w * h / self.texels.max(1) as f64).sqrt())
    }

    /// Whether the picture of `node` may be too large.
    pub(super) fn lacks(&self, node: &Node) -> bool {
        self.where_nobody_sees_it().needed_by(node) > 1.0
    }

    fn where_nobody_sees_it(&self) -> Room {
        Room {
            texels: self.texels.min(self.unseen),
            ..*self
        }
    }

    /// The next try after one `times` as coarse whose pictures were `over` times too large.
    fn next(times: f64, over: f64) -> Option<f64> {
        let next = (times * over).ceil().max(times + 1.0);
        (next <= f64::from(COARSEST)).then_some(next)
    }
}

/// `rect` in units `times` as large.
fn coarser(rect: IRect, times: f64) -> IRect {
    units(&rect.to_rect(), times)
}

/// Where `node` is, in units of `scale`.
pub(super) fn rect_at(node: &Node, scale: f64) -> IRect {
    match node.pixel_scale == scale {
        true => node.rect,
        false => coarser(node.rect, scale / node.pixel_scale),
    }
}

impl Builder<'_, '_> {
    /// How many times too large for `room` the largest picture is that `from` are made of, and
    /// which one that is.
    fn needs(&self, room: &Room, from: &[NodeId]) -> (f64, Option<NodeId>) {
        let mut seen = FxHashSet::default();
        let mut next = from.to_vec();
        let mut most = (0.0, None);
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            let node = &self.nodes[id.index()];
            let over = room.needed_by(node);
            if over > most.0 {
                most = (over, Some(id));
            }
            node.kind.for_each_input(|id| next.push(id));
        }
        most
    }

    /// How many times too large for `room` what `op` is drawn from is (its matte is another
    /// layer's).
    fn op_needs(&self, room: &Room, op: &LayerOp) -> f64 {
        let mut from = Vec::new();
        let picture = LayerOp {
            matte: None,
            ..op.clone()
        };
        picture.for_each_input(&mut |id| from.push(id));
        self.needs(room, &from).0
    }

    /// Plans layer `index` of `comp` ([`Self::plan_layer_at`]), in coarser pixels where a
    /// picture of it would be too large.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_layer(
        &mut self,
        comp: &RenderComp,
        index: usize,
        canvas: IRect,
        scale: f64,
        depth: usize,
        visiting: &mut Vec<usize>,
        pass: LayerPass,
    ) -> Result<Option<LayerOp>, RenderError> {
        let (outer, cut) = (std::mem::take(&mut self.crowded), self.cut);
        let planned = self.plan_layer_at(comp, index, canvas, scale, depth, visiting, pass);
        let crowded = std::mem::replace(&mut self.crowded, outer);
        let first = match planned {
            Ok(Some(op)) if crowded => op,
            planned => {
                // (What is planned up to an effect is an input of whoever asked.)
                self.crowded |= crowded;
                return planned;
            }
        };
        let reach = self.reach;
        let mut times = 1.0;
        let mut op = first.clone();
        loop {
            let over = self.op_needs(&self.room, &op);
            times = if over > 1.0 {
                let Some(next) = Room::next(times, over) else {
                    // The effects that have no room are left out.
                    self.crowded = true;
                    return Ok(Some(first));
                };
                next
            } else {
                let over = self.op_needs(&self.room.where_nobody_sees_it(), &op);
                let next = Room::next(times, over).unwrap_or(times);
                // (No more than a pixel of the frame from each of its pixels.)
                let next = next.min((1.0 / self.magnified + 1e-6).floor());
                if over <= 1.0 || next <= times || pass == LayerPass::Shadow {
                    break;
                }
                next
            };
            self.cut = cut.map(|cut| Cut {
                drawn: coarser(cut.drawn, times),
                canvas: coarser(cut.canvas, times),
                ..cut
            });
            let seen = coarser(canvas, times);
            let again =
                self.plan_layer_at(comp, index, seen, scale * times, depth, visiting, pass)?;
            self.crowded = outer;
            self.reach = reach;
            match again {
                Some(again) => op = again,
                None => return Ok(None),
            }
        }
        // More than one pixel of the frame from each of its pixels.
        if times * self.magnified > 1.0 + 1e-6
            && pass != LayerPass::Shadow
            && let OpInput::Image(picture) = op.input
        {
            self.coarse.insert(picture, comp.layers[index].path.clone());
        }
        // How it lies in the comp and what of it shows are as they were.
        Ok(Some(LayerOp {
            bounds: first.bounds,
            matte: first.matte,
            ..op
        }))
    }

    /// [`Self::layer_image`], in coarser pixels where a picture of it would be too large.
    pub(super) fn layer_image_in_room(
        &mut self,
        comp: &RenderComp,
        layer: &RenderLayer,
        stage: &LayerStage,
        scale: f64,
        depth: usize,
    ) -> Result<Option<NodeId>, RenderError> {
        let outer = std::mem::take(&mut self.crowded);
        let planned = self.layer_image(comp, layer, stage.clone(), scale, depth);
        let crowded = std::mem::replace(&mut self.crowded, outer);
        let first = match planned {
            Ok(Some(node)) if crowded => node,
            planned => return planned,
        };
        let (mut times, mut node) = (1.0, first);
        loop {
            let (over, _) = self.needs(&self.room, &[node]);
            if over <= 1.0 {
                break;
            }
            let Some(next) = Room::next(times, over) else {
                self.crowded = true;
                return Ok(Some(first));
            };
            times = next;
            let again = self.layer_image(comp, layer, stage.clone(), scale * times, depth)?;
            self.crowded = outer;
            match again {
                Some(again) => node = again,
                None => return Ok(None),
            }
        }
        if times > 1.0 {
            self.coarse.insert(node, layer.path.clone());
        }
        Ok(Some(node))
    }

    /// The frame, `rect` of `comp`, `times` as coarse and enlarged.
    pub(super) fn coarser_frame(
        &mut self,
        comp: &RenderComp,
        rect: IRect,
        scale: f64,
        times: u32,
    ) -> Result<NodeId, RenderError> {
        if times <= 1 {
            return self.composite(comp, rect, scale, 0, false);
        }
        let times = f64::from(times);
        let picture = self.composite(comp, coarser(rect, times), scale * times, 0, false)?;
        let key = self.nodes[picture.index()].key;
        let key = hash_of(&("coarser frame", key, rect, scale.to_bits()));
        let op = LayerOp::canvas(comp.path.clone(), picture, rect, scale);
        Ok(self.push(Node {
            kind: NodeKind::Composite(CompositeNode {
                prim: comp.path.clone(),
                time: comp.time,
                ops: vec![op],
                clamp: self.clamp,
            }),
            rect,
            pixel_scale: scale,
            key,
            cacheable: false,
        }))
    }

    /// How much coarser than `times` the frame `output` has to be drawn for all of its
    /// pictures to have room, and the layer that needs it: the graphics card does not make one
    /// of them that is no layer's own, as what an adjustment layer reads. `None`: it is good,
    /// or nothing helps.
    pub(super) fn too_large(
        &self,
        output: NodeId,
        times: u32,
        comp: &RenderComp,
    ) -> Option<(u32, PrimPath)> {
        let room = Room {
            texels: u64::MAX,
            ..self.room
        };
        if !self.crowded || room.lacks(&self.nodes[output.index()]) {
            return None;
        }
        let (over, which) = self.needs(&room, &[output]);
        let which = which.filter(|_| over > 1.0)?;
        let times = Room::next(f64::from(times), over)?;
        let layer = self.owners[which.index()].clone();
        Some((times as u32, layer.unwrap_or_else(|| comp.path.clone())))
    }

    /// The layers in the frame `output` that are visibly coarser than they would be.
    pub(super) fn drawn_coarser(&self, output: NodeId) -> Vec<PrimPath> {
        if self.coarse.is_empty() {
            return Vec::new();
        }
        let mut seen = FxHashSet::default();
        let mut next = vec![output];
        let mut layers = std::collections::BTreeSet::new();
        while let Some(id) = next.pop() {
            if seen.insert(id) {
                layers.extend(self.coarse.get(&id).cloned());
                self.nodes[id.index()]
                    .kind
                    .for_each_input(|id| next.push(id));
            }
        }
        layers.into_iter().collect()
    }
}
