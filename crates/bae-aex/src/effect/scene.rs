//! A comp as plug-ins are told of it while nothing of it is drawn: in idle time, for a command
//! of theirs in the menus, and once they changed the project while the user works with them.
//! It is asked for with a script ([`Scene`]), and is what an effect in the comp is told.

use std::path::PathBuf;
use std::sync::OnceLock;

use bae_aex_host::definitions::{each, param_streams};
use bae_aex_host::ipc::{MASK_MODES, Scene, SceneMask};
use bae_model::{PrimPath, PrimType, Stage, Time, Value};
use bae_plugin::AppEffectRegistries;
use bae_render::AnimEvaluator;
use bae_render::effect::LayerDetail;
use bae_render::graph::CompFrames;

use super::{comp_info, told_layers};

/// What the effects of a project are.
static REGISTRIES: OnceLock<AppEffectRegistries> = OnceLock::new();

pub(crate) fn knows(registries: &AppEffectRegistries) {
    let _ = REGISTRIES.set(registries.clone());
}

/// Comp `comp` at `time`, all of it but its pictures. `base`: the project's folder.
pub fn of(
    stage: &Stage,
    comp: &PrimPath,
    time: Time,
    base: Option<PathBuf>,
) -> Result<Scene, String> {
    let mut evaluator = AnimEvaluator::new(base);
    // (No layer of it needs a picture.)
    let drawn = evaluator.evaluate_around(stage, comp, time, comp);
    let drawn = drawn.map_err(|e| e.to_string())?;
    let mut frames = bae_render::eval::EvaluatorFrames {
        stage,
        evaluator: &mut evaluator,
    };
    let mut layers = bae_render::graph::scene_layers(&drawn, Some(&frames), LayerDetail::Trees);
    for l in &mut layers {
        l.active = (l.in_point..l.out_point).contains(&time);
        for p in &mut l.properties {
            if let Some(e) = &mut p.expression {
                e.value = frames.expressed(&l.path, p.attr, time);
            }
        }
    }
    let facts = frames.comp_facts(comp).ok_or("no such composition")?;
    let mut told = told_layers(REGISTRIES.get(), 1.0, &layers, true);
    // (Who asks may not have been told of them in a frame.)
    each(&mut told, &mut |d| {
        d.params = d.effect.as_deref().map(param_streams);
    });
    let masks = told.iter().zip(&layers);
    let masks = masks.map(|(told, l)| (told.id, masks_of(stage, &l.path)));
    let masks = masks.filter(|(_, masks)| !masks.is_empty()).collect();
    Ok(Scene {
        comp: comp_info(&facts, 1.0),
        time: time.as_seconds(),
        masks,
        layers: told,
    })
}

/// What the property tree of `layer` does not say of its masks, in its order.
fn masks_of(stage: &Stage, layer: &PrimPath) -> Vec<SceneMask> {
    let Ok(folder) = layer.child("masks") else {
        return Vec::new();
    };
    let one = |path: PrimPath| {
        let view = stage.prim(&path)?;
        if !view.is_a(&PrimType::MASK) {
            return None;
        }
        let token = |attr: &str| {
            let value = view.value(attr);
            value.and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        let on = |attr: &str| view.value(attr).and_then(Value::as_bool) == Some(true);
        let place = |token: String, all: &[&str], other: usize| {
            all.iter().position(|t| *t == token).unwrap_or(other) as u8
        };
        Some(SceneMask {
            name: match token("name") {
                name if name.is_empty() => path.name().to_owned(),
                name => name,
            },
            mode: place(token("mode"), &MASK_MODES, 1),
            inverted: on("inverted"),
            locked: on("locked"),
            roto_bezier: on("roto_bezier"),
            linear_falloff: token("feather_falloff") == "linear",
            blur: place(token("motion_blur"), &["same_as_layer", "off", "on"], 0),
            color: match view.value("color") {
                Some(Value::Color([r, g, b, _])) => [*r, *g, *b],
                _ => [1.0, 1.0, 0.0],
            },
        })
    };
    stage
        .children(&folder)
        .into_iter()
        .filter_map(one)
        .collect()
}
