//! bae-color's OCIO subset against OpenColorIO 2.6 itself
//! (tools/gen_ocio_vectors.py): the ACES configs shipped with OCIO and a
//! hand-written config that uses every supported transform and LUT format.

#[path = "../tools/ae_ocio.rs"]
mod ae_ocio;

use std::collections::BTreeMap;
use std::path::PathBuf;

use bae_color::ColorError;
use bae_color::ocio::Config;
use serde_json::Value;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/ocio")
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

struct Report {
    compared: usize,
    worst: Vec<(f64, String)>,
    skipped: BTreeMap<String, usize>,
}

fn run(config: &str, tol: f64) -> Report {
    run_at(config, &data_dir().join(config), tol)
}

fn run_at(config: &str, path: &std::path::Path, tol: f64) -> Report {
    let text = std::fs::read_to_string(data_dir().join("vectors.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let cfg = Config::load(path).unwrap_or_else(|e| panic!("{config}: {e}"));
    let mut report = Report {
        compared: 0,
        worst: Vec::new(),
        skipped: BTreeMap::new(),
    };
    for case in data["configs"][config].as_array().unwrap() {
        let (label, result) = if case["kind"] == "cs" {
            let (s, d) = (case["src"].as_str().unwrap(), case["dst"].as_str().unwrap());
            (format!("{s} -> {d}"), cfg.processor(s, d))
        } else {
            let (s, d, v) = (
                case["src"].as_str().unwrap(),
                case["display"].as_str().unwrap(),
                case["view"].as_str().unwrap(),
            );
            (format!("{s} -> {d} / {v}"), cfg.display_view(s, d, v))
        };
        let t = match result {
            Ok(t) => t,
            Err(ColorError::Unsupported(what)) => {
                *report.skipped.entry(what).or_default() += 1;
                continue;
            }
            Err(ColorError::NotInvertible(what)) => {
                *report.skipped.entry(format!("inverse {what}")).or_default() += 1;
                continue;
            }
            Err(e) => panic!("{config}: {label}: {e}"),
        };
        // Display and log code values only exist in [0, 1] (OCIO bakes some
        // log curves into LUTs that clamp outside it).
        let src_display = cfg
            .space(case["src"].as_str().unwrap())
            .is_ok_and(|s| s.encoding.ends_with("-video") || s.encoding == "log");
        let mut worst = 0.0f64;
        for (i, o) in case["in"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["out"].as_array().unwrap())
        {
            let (i, o) = (floats(i), floats(o));
            if src_display && i.iter().any(|v| *v > 1.0) {
                continue;
            }
            let got = t.apply_f64([i[0], i[1], i[2]]);
            for c in 0..3 {
                let err = (got[c] - o[c]).abs() / o[c].abs().max(1.0);
                assert!(
                    err <= tol,
                    "{config}: {label}: in {i:?} got {got:?} expected {o:?} (err {err:e})"
                );
                worst = worst.max(err);
            }
        }
        report.compared += 1;
        report.worst.push((worst, label));
    }
    report.worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    eprintln!("{config}: {} conversions compared, worst:", report.compared);
    for (e, l) in report.worst.iter().take(5) {
        eprintln!("  {e:.2e}  {l}");
    }
    for (what, n) in &report.skipped {
        eprintln!("  skipped {n}× unsupported: {what}");
    }
    report
}

#[test]
fn handmade_config_matches_ocio() {
    let r = run("handmade.ocio", 1e-4);
    // Inverse 3D LUTs are the only gap (OCIO inverts them iteratively).
    assert!(
        r.skipped.keys().all(|k| k == "inverse 3D LUT"),
        "{:?}",
        r.skipped
    );
    assert!(r.compared >= 45, "{}", r.compared);
}

#[test]
fn aces_studio_config_matches_ocio() {
    let r = run("studio-config-v5.0.0_aces-v2.1_ocio-v2.6.ocio", 1e-4);
    assert!(r.compared >= 120, "{}", r.compared);
    // Only the documented gaps may be skipped.
    for what in r.skipped.keys() {
        assert!(
            what.contains("ACES-OUTPUT")
                || what.contains("CLOG2")
                || what.contains("APPLE_LOG")
                || what.contains("ADX")
                || what.contains("HLG-1000nit")
                || what.contains("ACES-LMT")
                || what.contains("NamedTransform"),
            "unexpected unsupported item: {what}"
        );
    }
}

#[test]
fn aces_cg_config_v13_matches_ocio() {
    let r = run("cg-config-v2.2.0_aces-v1.3_ocio-v2.4.ocio", 1e-4);
    assert!(r.compared >= 40, "{}", r.compared);
}

/// The configs After Effects 2026 ships (its OCIO engine uses exactly these),
/// read in place from the AE installation; skipped when AE is not installed.
fn ae_config(key: &str) -> Option<Report> {
    let text = std::fs::read_to_string(data_dir().join("vectors.json")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let rel = data["ae_configs"][key].as_str().expect("AE config path");
    let path = ae_ocio::directory().join(rel);
    if !path.try_exists().unwrap() {
        eprintln!("skipping {key}: missing {}", path.display());
        return None;
    }
    assert!(
        !data["configs"][key].is_null(),
        "no reference vectors for {key}"
    );
    Some(run_at(key, &path, 1e-4))
}

#[test]
fn after_effects_aces13_configs_match_ocio() {
    for key in ["ae:ACES 1.3 CG v1.0", "ae:ACES 1.3 Studio v1.0"] {
        if let Some(r) = ae_config(key) {
            assert!(r.compared >= 10, "{key}: {}", r.compared);
        }
    }
}

#[test]
fn after_effects_aces12_config_matches_ocio() {
    if let Some(r) = ae_config("ae:ACES 1.2") {
        assert!(r.compared >= 100, "{}", r.compared);
    }
}

/// What BAE computes for the tables of ACES 1.2, which it does not have, against After Effects'
/// own: how far apart they are, table by table. Skipped when After Effects is not installed.
#[test]
fn the_tables_of_aces12_are_computed() {
    let folder = ae_ocio::directory().join("ACES 1.2");
    if !folder.try_exists().unwrap() {
        return;
    }
    let own = Config::load(&folder.join("config.ocio")).unwrap();
    let computed = bae_color::ocio::config("ACES 1.2").unwrap();
    let levels = [0.002, 0.03, 0.18, 0.5, 1.0, 4.0];
    let mut missing = 0;
    let mut worst: Vec<(f64, String)> = Vec::new();
    // (Each is there again under a short name.)
    for space in own.colorspaces.iter().filter(|s| s.name.contains(" - ")) {
        for to in [true, false] {
            let pair = |config: &Config| match to {
                true => config.processor(&space.name, "ACES - ACES2065-1"),
                false => config.processor("ACES - ACES2065-1", &space.name),
            };
            let Ok(want) = pair(&own) else { continue };
            let Ok(got) = pair(&computed) else {
                missing += 1;
                if to {
                    eprintln!("  not computed: {}", space.name);
                }
                continue;
            };
            let mut most = 0.0f64;
            for r in levels {
                for g in levels {
                    for b in levels {
                        // (Numbers of pictures end at 1.)
                        let scale = if to { 0.25 } else { 1.0 };
                        let rgb = [r * scale, g * scale, b * scale];
                        let (w, g) = (want.apply_f64(rgb), got.apply_f64(rgb));
                        // A table has nothing beyond its ends: colours a space does not have.
                        if !to && w.iter().any(|v| *v < 1e-3 || *v > 0.999) {
                            continue;
                        }
                        for c in 0..3 {
                            most = most.max((w[c] - g[c]).abs() / w[c].abs().max(1.0));
                        }
                    }
                }
            }
            let way = if to { "to" } else { "from" };
            worst.push((most, format!("{way} {}", space.name)));
        }
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    eprintln!("{} compared, {missing} not computed", worst.len());
    for (most, name) in worst.iter().take(12) {
        eprintln!("  {most:.5}  {name}");
    }
    assert!(worst[0].0 < 0.001, "{:?}", worst[0]);
}

/// Colours of files as After Effects 26.2.1 has them in the working space, measured once
/// (`sampleImage` at 32 bits per channel): configuration, working space, the file's space (empty:
/// the one AE gives it), the file, eight colours.
#[test]
fn files_reach_the_working_space_as_in_after_effects() {
    use bae_color::interpret::Samples;
    use bae_color::{Interpretation, LinearLight, SourceTags, WorkingSpace};
    const WHOLE: [[f64; 3]; 8] = [
        [0.18, 0.18, 0.18],
        [1.0, 1.0, 1.0],
        [0.9, 0.2, 0.05],
        [0.05, 0.5, 0.8],
        [0.35, 0.6, 0.25],
        [0.0, 0.0, 0.0],
        [0.5, 0.5, 0.5],
        [1.0, 0.0, 0.0],
    ];
    const FLOAT: [[f64; 3]; 8] = [
        [0.18, 0.18, 0.18],
        [1.0, 1.0, 1.0],
        [4.0, 0.5, 0.1],
        [0.02, 0.3, 2.5],
        [0.35, 0.6, 0.25],
        [0.0, 0.0, 0.0],
        [-0.1, 0.5, 0.2],
        [16.0, 16.0, 16.0],
    ];
    let measured = std::fs::read_to_string(data_dir().join("ae.txt")).unwrap();
    let mut worst = (0.0, String::new());
    let mut not_drawn = Vec::new();
    for line in measured.lines() {
        let fields: Vec<&str> = line.split('|').collect();
        let [config, working, space, file, colours] = fields[..] else {
            panic!("{line}");
        };
        let working = WorkingSpace::of_ocio(config, working);
        let id = match working.is_managed() {
            true => bae_color::ocio::config(config)
                .unwrap()
                .id_of_file(space, file),
            false => String::new(),
        };
        let how = Interpretation::from_footage_attr(&id).with_linear_light(LinearLight::Off);
        let whole = matches!(file, "a.png" | "a.tif");
        let (inputs, samples) = match whole {
            true => (WHOLE, Samples::Whole),
            false => (FLOAT, Samples::Linear),
        };
        let resolve = bae_color::ae_working_space;
        let to = bae_color::interpret::input_transform(
            &SourceTags::srgb(),
            &how,
            &working,
            samples,
            resolve,
        );
        let Ok(to) = to else {
            not_drawn.push(space.to_owned());
            continue;
        };
        for (input, ae) in inputs.iter().zip(colours.split(';')) {
            let input = input.map(|v| match whole {
                true => (v * 255.0).round() / 255.0,
                false => v,
            });
            let got = to.apply_f64(input);
            for (got, ae) in got.iter().zip(ae.split(' ')) {
                let ae: f64 = ae.parse().unwrap();
                let off = (got - ae).abs() / ae.abs().max(1.0);
                if off > worst.0 {
                    worst = (off, format!("{line}: {input:?} is {got}, AE {ae}"));
                }
            }
        }
    }
    eprintln!("most {worst:?}, not drawn {not_drawn:?}");
    // (AE's PNG reader has 16 bits: 0.0005.)
    assert!(worst.0 < 0.0015, "{worst:?}");
    not_drawn.dedup();
    assert_eq!(not_drawn, ["Output - sRGB"]);
}
