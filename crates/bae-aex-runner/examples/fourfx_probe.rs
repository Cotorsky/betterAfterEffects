//! File-only test fixture for the Windows GPU adapters. Accepts JSON
//! input/output paths and a vector of typed parameter overrides. No UI.
use bae_aex_host::ipc::{
    CompInfo, CompLayer, Depth, FrameContext, FrameTime, IDENTITY, Kept, LayerFacts, LayerInfo,
    LayerKind, LayerStream, SourceItem, WORLD_SLACK,
};
use bae_aex_host::params::ParamValue;
use bae_aex_runner::host::{Module, When, World};
use serde_json::Value;
use std::{fs, path::Path};

fn main() {
    #[cfg(windows)]
    let _gdi = std::mem::ManuallyDrop::new(bae_aex_runner::gdiplus::GdiPlus::start());
    let args: Vec<_> = std::env::args().collect();
    let cases: Vec<Value> = serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
    let m = Module::load(Path::new(&args[1]), 0).unwrap();
    assert!(!m.caps().output_is_watermarked);
    for c in cases {
        let w = c["w"].as_u64().unwrap() as u32;
        let h = c["h"].as_u64().unwrap() as u32;
        assert!(w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 48_000_000);
        let depth = match c["bits"].as_i64().unwrap() {
            8 => Depth::Eight,
            16 => Depth::Sixteen,
            32 => Depth::Float,
            _ => panic!("depth"),
        };
        let mut when = When {
            at: FrameTime {
                time: c["at"].as_i64().unwrap_or(0) as i32,
                step: 1,
                scale: 24,
            },
            scale: c["scale"].as_f64().unwrap_or(1.0),
            layer: LayerInfo {
                start: 0.0,
                in_point: 0.0,
                out_point: 10.0,
                stretch: 1.0,
                draft: false,
                pixel_aspect: 1.0,
                duration: 10.0,
                adjustment: false,
                three_d: false,
                solid: false,
                bounds: [0., 0., f64::from(w), f64::from(h)],
                comp_background: [0.; 3],
                to_world: Some(IDENTITY),
                kind: LayerKind::Av,
                id: 1,
            },
            linear: false,
            asked: None,
        };
        let (mut comp, ctx) = one_layer(&when, m.descriptor.match_name.as_str(), [w, h]);
        bae_aex_runner::host::receive_effects(&mut comp);
        let mut instance = m
            .render_instance(0, &when, [w as i32, h as i32], &Kept::default())
            .unwrap();
        let mut vals = vec![ParamValue::None; m.params().len()];
        for (key, v) in c["params"].as_object().unwrap() {
            vals[key.parse::<usize>().unwrap() - 1] = serde_json::from_value(v.clone()).unwrap();
        }
        let mut src = with_slack(depth.world_bytes(w, h));
        let buf = fs::read(c["input"].as_str().unwrap()).unwrap();
        src.copy_from_slice(&buf);
        let [x, y, ow, oh]: [u32; 4] = if c["roi"].is_null() {
            [0, 0, w, h]
        } else {
            serde_json::from_value(c["roi"].clone()).unwrap()
        };
        assert!(x + ow <= w && y + oh <= h && ow > 0 && oh > 0);
        let mut dst = with_slack(depth.world_bytes(ow, oh));
        let mut ms = vec![];
        for _ in 0..c["repeat"].as_u64().unwrap_or(1) {
            let now = std::time::Instant::now();
            m.render(
                &mut instance,
                &when,
                &vals,
                &mut World {
                    width: w,
                    height: h,
                    depth,
                    origin: [0, 0],
                    pixels: &mut src,
                },
                &mut [],
                &mut [],
                &comp,
                &ctx,
                &mut World {
                    width: ow,
                    height: oh,
                    depth,
                    origin: [x as i32, y as i32],
                    pixels: &mut dst,
                },
            )
            .unwrap();
            ms.push(now.elapsed().as_secs_f64() * 1e3);
            when.at.time += 1;
        }
        fs::write(c["output"].as_str().unwrap(), dst).unwrap();
        println!("{} {:?}", c["label"], ms);
    }
}

fn with_slack(len: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(len + WORLD_SLACK);
    v.resize(len, 0);
    v
}
/// What BAE says of an untouched solid of that size (its AEGP layer streams).
fn solid_streams(size: [u32; 2]) -> Vec<LayerStream> {
    let [x, y] = size.map(|n| f64::from(n) / 2.0);
    let one = |v: f64| [v, 0.0, 0.0, 0.0];
    let transform = [
        (0, [x, y, 0.0, 0.0]),
        (1, [x, y, 0.0, 0.0]),
        (2, [100.0, 100.0, 100.0, 0.0]),
        (3, one(0.0)),
        (4, one(100.0)),
        (8, one(0.0)),
        (9, one(0.0)),
        (10, one(0.0)),
    ];
    // Accepts shadows, accepts lights, ambient … metal.
    let material = [1.0, 1.0, 100.0, 50.0, 50.0, 5.0, 0.0, 0.0, 100.0];
    let material = (22..).zip(material.map(one));
    (transform.into_iter().chain(material))
        .map(|(which, value)| LayerStream {
            which,
            value,
            animated: false,
            expression: None,
        })
        .collect()
}

/// The comp of `try`: one solid of the size of the picture with the effect, as
/// BAE says it, so that a plug-in that asks about its comp gets as far as in BAE.
fn one_layer(
    when: &When,
    effect: &str,
    [width, height]: [u32; 2],
) -> (Vec<CompLayer>, FrameContext) {
    let l = when.layer;
    let layer = CompLayer {
        id: l.id,
        start: l.start,
        in_point: l.in_point,
        out_point: l.out_point,
        stretch: l.stretch,
        adjustment: false,
        three_d: l.three_d,
        kind: l.kind,
        to_world: l.to_world,
        effects: vec![effect.to_owned()],
        streams: solid_streams([width, height]),
        facts: Some(LayerFacts {
            name: "solid".into(),
            blend: "normal".into(),
            enabled: true,
            active: true,
            audio: true,
            effects: true,
            frame_blending: "off".into(),
            auto_orient: "off".into(),
            quality: "best".into(),
            source: Some(SourceItem {
                id: 2,
                kind: "solid".into(),
                name: "solid".into(),
                size: [width, height],
                frame_rate: [when.at.scale, when.at.step.max(1) as u32],
                pixel_aspect: 1.0,
                has_video: true,
                ..SourceItem::default()
            }),
            ..LayerFacts::default()
        }),
        tree: None,
        text_outlines: Vec::new(),
        nested: None,
        definitions: Vec::new(),
        keys: None,
    };
    let comp = CompInfo {
        id: 3,
        name: "comp".into(),
        width,
        height,
        pixel_aspect: 1.0,
        frame_rate: [when.at.scale, when.at.step.max(1) as u32],
        duration: l.out_point,
        background: l.comp_background,
        work_area: [0.0, l.out_point],
        display_start: 0.0,
        shutter: [180.0, -90.0],
        motion_blur: false,
        motion_blur_samples: 16,
        motion_blur_adaptive_limit: 128,
        frame_blending: false,
        draft_3d: false,
        hide_shy_layers: false,
        preserve_resolution: false,
        preserve_frame_rate: false,
        downsample: 1,
        label: 15,
        comment: String::new(),
        ..CompInfo::default()
    };
    let context = FrameContext {
        comp: Some(comp),
        ..FrameContext::default()
    };
    (vec![layer], context)
}
