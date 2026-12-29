//! Resident, single-pass rendering for the verified YY_Ramp+ build.
//! All misses use the unchanged plug-in pipeline, including its pre-render.
use super::*;
use bae_gpu::{GpuContext, wgpu::util::DeviceExt};
use std::sync::{OnceLock, Weak};

const RAMP: &str = "YY_Ramp+/2/AndrewYY's _3ECF151";
const RAMP_ORIGINAL: &str = "75758d618ec8eec6818e9c8fad39f180cbae2a8a43b33a5d0ce9e10d53af3a77";
const IDS: [u32; 14] = [
    3699, 1465, 3882, 7650, 230, 5769, 6469, 7693, 5625, 1, 552, 5267, 6566, 6328,
];
fn disabled(key: &str) -> bool {
    std::env::var("FOURFX_DISABLE").is_ok_and(|s| {
        s.split(',')
            .any(|k| matches!(k.trim(), "1" | "all" | "resident") || k.trim() == key)
    })
}
fn fingerprint(path: &std::path::Path) -> Option<String> {
    let mut digest = blake3::Hasher::new();
    digest.update_reader(std::fs::File::open(path).ok()?).ok()?;
    Some(digest.finalize().to_hex().to_string())
}
// Local adapter fingerprints. Refresh only after paired validation.
const RAMP_ADAPTER: &str = "f39328bbb4ba9e0917608c23f54337a9dda5eb5529c8836f93a307bd21c4a9d4";
const RAMP_BOUNDS_ADAPTER: &str =
    "97082e1733936d53b10837df5c04ff087e93e483314019103efd53b9ccdac1ff";
const GLITCH_ADAPTER: &str = "5a2a59436ddd3f57a783bfb88a648c8ab27309e67c68ba54f7efeff571772513";
fn verified(path: &std::path::Path, original: &str, adapters: &[&str]) -> bool {
    let mut backend = path.as_os_str().to_os_string();
    backend.push(".vendor");
    let backend = std::path::Path::new(&backend);
    !path.is_symlink()
        && !backend.is_symlink()
        && fingerprint(path).is_some_and(|a| adapters.contains(&a.as_str()))
        && fingerprint(backend).as_deref() == Some(original)
}
impl AexEffect {
    pub(super) fn ramp_build(&self) -> bool {
        self.plugin.match_name == RAMP
            && *self.plugin.fourfx_build.get_or_init(|| {
                !disabled("yy")
                    && self.caps.mix_guid_dependencies
                    && local_caps(EffectCaps {
                        mix_guid_dependencies: false,
                        ..self.caps
                    })
                    && self.params.iter().map(|v| v.disk_id.0).eq(IDS)
                    && verified(
                        &self.plugin.path,
                        RAMP_ORIGINAL,
                        &[RAMP_ADAPTER, RAMP_BOUNDS_ADAPTER],
                    )
            })
    }
    pub(super) fn resident(
        &self,
        ctx: &mut EncodeContext<'_>,
        params: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Option<Result<GpuImage, RenderError>> {
        if self.unchanged_glitch(params)
            && input.rect == space_rect(roi, input.pixel_scale)
            && input.pixel_scale == 1.
            && params.scale == 1.
        {
            tracing::debug!(target:"bae_aex::timing","FourFX Glitch 7in1 identity: staying on GPU");
            return Some(Ok(input.clone()));
        }
        if !self.ramp_build()
            || params.float
            || params.layer_adjustment
            || (params.layer_pixel_aspect - 1.).abs() > 1e-6
            || roi.is_empty()
            || !params.mask_paths.is_empty()
            || Self::has_expression(params)
        {
            return None;
        }
        let scale = input.pixel_scale;
        if !scale.is_finite() || scale <= 0. || (params.scale * scale - 1.).abs() > 1e-6 {
            return None;
        }
        let controls = controls(&self.values(params, scale))?;
        let out = roi_at_input_scale(roi, params.scale, scale);
        let origin = Self::origin(input);
        let area = space_rect(out, scale);
        let [w, h] = texels_for(area, scale);
        let [iw, ih] = input.texel_size();
        let x = u32::try_from(out.x0.checked_sub(origin[0])?).ok()?;
        let y = u32::try_from(out.y0.checked_sub(origin[1])?).ok()?;
        if w == 0 || h == 0 || x.checked_add(w)? > iw || y.checked_add(h)? > ih {
            return None;
        }
        let alpha = match input.alpha {
            ImageAlpha::Premultiplied => 0f32,
            ImageAlpha::Straight => 1.,
            ImageAlpha::Opaque => 2.,
        };
        let levels = if params.sixteen_bpc { 32768f32 } else { 255. };
        let mut uni = Vec::with_capacity(96);
        for n in [w, h, input.origin[0] + x, input.origin[1] + y] {
            uni.extend(n.to_le_bytes());
        }
        for value in [out.x0 as f32, out.y0 as f32, alpha, levels]
            .into_iter()
            .chain(controls)
        {
            uni.extend(value.to_le_bytes());
        }
        let mut image = match ctx.allocate(area, scale) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let format = image.texture.format();
        let pipe = pipeline(ctx.gpu, format)?;
        let device = ctx.gpu.device();
        let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fourfx.ramp"),
            contents: &uni,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fourfx.ramp"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&input.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&image.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buf.as_entire_binding(),
                },
            ],
        });
        let pass = ctx.compute_pass();
        pass.set_pipeline(&pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(w.div_ceil(16), h.div_ceil(16), 1);
        image.alpha = ImageAlpha::Premultiplied;
        tracing::debug!(target:"bae_aex::timing","FourFX YY_Ramp+ resident {w}x{h} roi=({},{}) input={iw}x{ih}",out.x0,out.y0);
        Some(Ok(image))
    }
}
fn controls(v: &[ParamValue]) -> Option<[f32; 16]> {
    use ParamValue as V;
    if v.len() != 14 {
        return None;
    }
    let number = |i: usize, d: f64| match v[i] {
        V::None => Some(d),
        V::Float(x) if x.is_finite() => Some(x),
        _ => None,
    };
    let point = |i: usize| match v[i] {
        V::Point(p) if p.iter().all(|n| n.is_finite() && n.abs() < 32767.) => Some(p),
        _ => None,
    };
    let menu = |i: usize, d: u32| match v[i] {
        V::None => Some(d),
        V::Choice(n) => Some(n),
        _ => None,
    };
    let color = |i: usize, d: f64| match v[i] {
        V::Color([r, g, b, _]) if [r, g, b].iter().all(|v| (0.0..=1.0).contains(v)) => {
            Some([r, g, b].map(|x| ((x * 255.).round() / 255.) as f32))
        }
        V::None => Some([d as f32; 3]),
        _ => None,
    };
    let (a, b) = (point(0)?, point(3)?);
    let inv = match v[8] {
        V::None | V::Bool(false) => false,
        V::Bool(true) => true,
        _ => return None,
    };
    let mid = number(6, 50.)?;
    let shape = menu(10, 1)?;
    let mode = menu(12, 2)?;
    if a == b
        || !(5.0..=95.0).contains(&mid)
        || number(2, 100.)? != 100.
        || number(5, 100.)? != 100.
        || number(7, 100.)? != 100.
        || number(9, 0.)? != 0.
        || !matches!(shape, 1 | 2 | 4)
        || menu(11, 1)? != 1
        || !matches!(mode, 2..=6 | 12)
        || !matches!(v[13], V::None | V::Bool(true))
        || inv && (shape != 1 || mid != 50.)
    {
        return None;
    }
    let [r, g, b0] = color(1, 0.)?;
    let [x, y, z] = color(4, 1.)?;
    Some([
        a[0] as f32,
        a[1] as f32,
        (b[0] - a[0]) as f32,
        (b[1] - a[1]) as f32,
        mid as f32 / 100.,
        if inv { 1. } else { 0. },
        shape as f32,
        mode as f32,
        r,
        g,
        b0,
        0.,
        x,
        y,
        z,
        0.,
    ])
}
type Built = Vec<(Weak<GpuContext>, wgpu::TextureFormat, wgpu::ComputePipeline)>;
fn pipeline(gpu: &Arc<GpuContext>, format: wgpu::TextureFormat) -> Option<wgpu::ComputePipeline> {
    static BUILT: OnceLock<Mutex<Built>> = OnceLock::new();
    let mut all = BUILT.get_or_init(Default::default).lock();
    all.retain(|(weak, _, _)| weak.strong_count() != 0);
    if let Some((_, _, pipe)) = all
        .iter()
        .find(|(weak, f, _)| *f == format && std::ptr::eq(weak.as_ptr(), Arc::as_ptr(gpu)))
    {
        return Some(pipe.clone());
    }
    let fmt = match format {
        wgpu::TextureFormat::Rgba16Float => "rgba16float",
        wgpu::TextureFormat::Rgba32Float => "rgba32float",
        _ => return None,
    };
    let d = gpu.device();
    let sh = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fourfx.ramp"),
        source: wgpu::ShaderSource::Wgsl(include_str!("ramp.wgsl").replace("FORMAT", fmt).into()),
    });
    let bind = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let group = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fourfx.ramp"),
        entries: &[
            bind(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            bind(
                1,
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
            ),
            bind(
                2,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fourfx.ramp"),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    let p = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("fourfx.ramp"),
        layout: Some(&layout),
        module: &sh,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    all.push((Arc::downgrade(gpu), format, p.clone()));
    Some(p)
}
const GLITCH: &str = "AESweetsGlitch7in1";
const GLITCH_ORIGINAL: &str = "58632ec25ecf12dae9cd642e0f7ffdb08834c82dcdb81c2bcfd329c919439541";
impl AexEffect {
    pub(super) fn glitch_build(&self) -> bool {
        self.plugin.match_name == GLITCH
            && *self.plugin.fourfx_build.get_or_init(|| {
                !disabled("g")
                    && self.caps.mix_guid_dependencies
                    && local_caps(EffectCaps {
                        mix_guid_dependencies: false,
                        ..self.caps
                    })
                    && self.params.len() == 212
                    && [
                        (2, 2),
                        (18, 18),
                        (40, 38),
                        (157, 155),
                        (171, 169),
                        (178, 176),
                        (181, 179),
                        (183, 181),
                        (187, 185),
                    ]
                    .iter()
                    .all(|&(i, d)| self.params[i - 1].disk_id.0 == d)
                    && verified(&self.plugin.path, GLITCH_ORIGINAL, &[GLITCH_ADAPTER])
            })
    }
    fn unchanged_glitch(&self, params: &EffectParams<'_>) -> bool {
        if !self.glitch_build()
            || Self::has_expression(params)
            || params.float
            || params.layer_adjustment
        {
            return false;
        }
        // Match by disk ID, not the localized label or group position.
        let disabled = |id| matches!(params.value(id), None | Some(Value::Bool(false)));
        let zero = |id| matches!(params.value(id), Some(Value::Float(0.0)));
        // Basic Blocks defaults to *on* and can alter alpha even with zero offsets.
        matches!(params.value(2), Some(Value::Bool(false)))
            && [18, 38, 155, 185].into_iter().all(disabled)
            && (disabled(169) || zero(176))
            && (disabled(179) || zero(181))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_files_must_match_the_validated_pair() {
        let file = std::env::temp_dir().join(format!("fourfx-{}-test.aex", std::process::id()));
        let vendor = file.with_extension("aex.vendor");
        let write = |p: &std::path::Path, data: &[u8]| {
            use std::io::Write;
            std::fs::File::create_new(p)
                .unwrap()
                .write_all(data)
                .unwrap();
        };
        write(&file, b"front");
        let a = fingerprint(&file).unwrap();
        let b = blake3::hash(b"back").to_hex().to_string();
        assert!(!verified(&file, &b, &[&a]));
        write(&vendor, b"back");
        assert!(verified(&file, &b, &[&a]));
        // A second known adapter for the same original is allowed. A different
        // original, an empty list, or an unknown adapter must still fail.
        assert!(verified(&file, &b, &[&b, &a]));
        assert!(!verified(&file, &a, &[&a, &b]));
        assert!(!verified(&file, &b, &[]));
        assert!(!verified(&file, &b, &[RAMP_ADAPTER, RAMP_BOUNDS_ADAPTER]));
        assert_ne!(RAMP_ADAPTER, RAMP_BOUNDS_ADAPTER);
        assert!(!verified(&file, &a, &[&a]));
        assert!(!verified(&file, &b, &[&b]));
        std::fs::remove_file(file).unwrap();
        std::fs::remove_file(vendor).unwrap();
    }
    #[test]
    fn eligible_controls() {
        let mut v = vec![ParamValue::None; 14];
        assert!(controls(&v).is_none());
        v[0] = ParamValue::Point([0., 0.]);
        v[3] = ParamValue::Point([960., 540.]);
        for mode in [2, 3, 4, 5, 6, 12] {
            v[12] = ParamValue::Choice(mode);
            assert!(controls(&v).is_some());
        }
        for (k, bad) in [
            (9, ParamValue::Float(20.)),
            (10, ParamValue::Choice(3)),
            (7, ParamValue::Float(75.)),
            (13, ParamValue::Bool(false)),
            (12, ParamValue::Choice(26)),
            (3, ParamValue::Point([0., 0.])),
            (1, ParamValue::Color([1.5, 0., 0., 1.])),
        ] {
            let mut a = v.clone();
            a[k] = bad;
            assert!(controls(&a).is_none());
        }
    }
}
