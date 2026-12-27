//! A comp of the project while nothing of it is drawn ([`Scene`]): as a frame of it would have
//! it, so that the suites read it like one.

use bae_aex_host::ipc::{Scene, SceneMask};

use super::*;

/// What a frame has besides, when nothing is drawn.
pub(crate) struct Still {
    /// The comp's item.
    pub(crate) comp: u32,
    masks: Vec<(u32, Vec<SceneMask>)>,
}

/// So many other times of a comp are kept.
const MOST: usize = 40;

impl FrameCall {
    /// A frame of nothing: `comp` around a layer of its size that is no layer of it.
    pub(super) fn bare(when: When, comp: Vec<CompSlot>, layers: *const [CompLayer]) -> FrameCall {
        // SAFETY: all-zero is a valid PF_EffectWorld.
        let world = || unsafe { std::mem::zeroed::<ae::PF_EffectWorld>() };
        FrameCall {
            module: std::ptr::null(),
            when,
            instance: 0,
            animation: Animation::default(),
            curves: std::sync::OnceLock::new(),
            values: Vec::new(),
            comp_info: None,
            shutter: None,
            ocio: None,
            masks: Vec::new(),
            defs: Vec::new(),
            input: world(),
            output: world(),
            checkouts: Vec::new(),
            parts: Vec::new(),
            then: Vec::new(),
            whole: None,
            others: Vec::new(),
            layer_ids: Vec::new(),
            input_asked: None,
            asks_whole: false,
            wanted: Vec::new(),
            asked_values: std::sync::Mutex::default(),
            masks_move: false,
            moments: Vec::new(),
            moments_wanted: Vec::new(),
            arbitrary: Vec::new(),
            comp,
            default_camera: None,
            renders: Vec::new(),
            renders_wanted: Vec::new(),
            renders_read: Vec::new(),
            mixed: None,
            missed: 0,
            place: None,
            beside: Vec::new(),
            called: Vec::new(),
            layers,
            sounds: Vec::new(),
            heard: Vec::new(),
            handed: Vec::new(),
            sounds_wanted: Vec::new(),
            layers_wanted: None,
            ahead: false,
            told_old: false,
            rendering: false,
            read: Vec::new(),
            late: false,
            still: None,
        }
    }

    /// The comp `scene` says.
    pub(crate) fn of_scene(mut scene: Scene) -> FrameCall {
        tree::learn(&mut scene.layers);
        let info = &scene.comp;
        let [scale, step] = info.frame_rate.map(|n| n.max(1));
        let when = When {
            at: FrameTime {
                time: (scene.time * f64::from(scale)).round() as i32,
                step: step as i32,
                scale,
            },
            scale: 1.0,
            layer: LayerInfo {
                start: 0.0,
                in_point: 0.0,
                out_point: info.duration,
                stretch: 1.0,
                draft: false,
                pixel_aspect: info.pixel_aspect,
                duration: info.duration,
                adjustment: false,
                three_d: false,
                solid: false,
                bounds: [0.0, 0.0, f64::from(info.width), f64::from(info.height)],
                comp_background: info.background,
                to_world: None,
                kind: LayerKind::Av,
                // (No layer has it.)
                id: 0,
            },
            linear: false,
            asked: None,
        };
        let layers = scene.layers.iter();
        let slots = layers.map(|l| comp_slot_at(&when, scene.time, l)).collect();
        let none: &[CompLayer] = &[];
        let mut frame = FrameCall::bare(when, slots, none);
        frame.still = Some(Still {
            comp: info.id,
            masks: scene.masks,
        });
        frame.comp_info = Some(scene.comp);
        frame
    }

    /// Layer `id` is one of the comp itself, not of one in it.
    pub(crate) fn has(&self, id: u32) -> bool {
        self.comp.iter().any(|s| s.when.layer.id == id)
    }

    /// What the property tree does not say of the masks of layer `id`.
    pub(crate) fn mask_facts(&self, id: u32) -> &[SceneMask] {
        let still = self.still.as_ref();
        let masks = still.and_then(|s| s.masks.iter().find(|(layer, _)| *layer == id));
        masks.map_or(&[], |(_, masks)| masks)
    }

    /// The comp at second `t`, where nothing is drawn: BAE is asked for it at once.
    pub(super) fn moment_of_still(&mut self, t: f64) -> Option<()> {
        let comp = self.still.as_ref()?.comp;
        let mut scene = crate::aegp::scene_at(comp, t)?;
        tree::learn(&mut scene.layers);
        let layers = scene.layers.iter();
        let comp = layers.map(|l| comp_slot_at(&self.when, t, l)).collect();
        if self.moments.len() == MOST {
            self.moments.remove(0);
        }
        self.moments.push(Moment {
            time: t,
            comp,
            masks: Vec::new(),
        });
        Some(())
    }
}
