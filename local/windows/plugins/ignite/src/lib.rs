use after_effects_sys as ae;
use std::{
    ffi::{CStr, c_void},
    mem::zeroed,
    ptr::null_mut,
};
mod pixels;
type Style = (f64, f64, f64, f64, i32, f64, f64, f64);
include!(concat!(env!("OUT_DIR"), "/styles.rs"));
const BAD: i32 = ae::PF_Err_BAD_CALLBACK_PARAM;
const FLAGS: i32 = ae::PF_OutFlag_DEEP_COLOR_AWARE;
const FLAGS2: i32 = ae::PF_OutFlag2_SUPPORTS_SMART_RENDER
    | ae::PF_OutFlag2_FLOAT_COLOR_AWARE
    | ae::PF_OutFlag2_SUPPORTS_THREADED_RENDERING
    | ae::PF_OutFlag2_PARAM_GROUP_START_COLLAPSED_FLAG;
const VERSION: u32 = 0x0011_8001;
type Res<T> = Result<T, i32>;
fn ok(x: i32) -> Res<()> {
    if x == 0 { Ok(()) } else { Err(x) }
}
fn name(dst: &mut [i8], s: &str) {
    let n = s.len().min(dst.len() - 1);
    for (a, b) in dst.iter_mut().zip(s.bytes()).take(n) {
        *a = b as i8;
    }
    dst[n] = 0;
}
fn setup(w: bool, i: &ae::PF_InData, o: &mut ae::PF_OutData) -> Res<()> {
    let push = i.inter.add_param.ok_or(BAD)?;
    let mut count = 1;
    let mut add = |id: i32,
                   kind: i32,
                   s: &str,
                   fl: i32,
                   ui: i32,
                   sl: Option<(f32, f32, f32, i16)>,
                   menu: Option<(&'static CStr, i16, i16)>|
     -> Res<()> {
        // A ParamDef is zero-initialized as required by AE and its active union is filled below.
        let mut p: ae::PF_ParamDef = unsafe { zeroed() };
        p.uu.id = id;
        p.param_type = kind;
        p.flags = fl;
        p.ui_flags = ui;
        name(&mut p.name_do_not_use_directly, s);
        if let Some((lo, hi, v, precision)) = sl {
            let mut x: ae::PF_FloatSliderDef = unsafe { zeroed() };
            x.valid_min = lo;
            x.valid_max = hi;
            x.slider_min = lo;
            x.slider_max = hi;
            x.value = v as f64;
            x.dephault = v;
            x.precision = precision as _;
            x.curve_tolerance = 0.05;
            if id == 21 {
                x.display_flags = ae::PF_ValueDisplayFlag_PERCENT as _;
            }
            p.u.fs_d = x;
        }
        if let Some((names, n, v)) = menu {
            p.u.pd = ae::PF_PopupDef {
                value: v as i32,
                num_choices: n,
                dephault: v,
                u: ae::PF_PopupDef__bindgen_ty_1 {
                    namesptr: names.as_ptr(),
                },
            };
        }
        if kind == ae::PF_Param_POINT {
            p.u.td.x_dephault = 50 << 16;
            p.u.td.y_dephault = 50 << 16;
        }
        if kind == ae::PF_Param_POINT_3D {
            p.u.point3d_d.x_dephault = 1.;
            p.u.point3d_d.y_dephault = 1.;
            p.u.point3d_d.z_dephault = 1.;
        }
        if kind == ae::PF_Param_LAYER {
            p.u.ld.dephault = ae::PF_LayerDefault_NONE;
        }
        // The host copies the parameter synchronously. Strings for popups are static.
        ok(unsafe { push(i.effect_ref, -1, &mut p) })?;
        count += 1;
        Ok(())
    };
    let preset = if w {
        (ENTRIES, (STYLES.len() + 1) as i16, 1)
    } else {
        (c"Preset", 1, 1)
    };
    add(
        1985,
        ae::PF_Param_POPUP,
        "",
        ae::PF_ParamFlag_CANNOT_TIME_VARY | ae::PF_ParamFlag_SUPERVISE,
        if w && !STYLES.is_empty() {
            0
        } else {
            ae::PF_PUI_INVISIBLE
        },
        None,
        Some(preset),
    )?;
    macro_rules! f {
        ($id:expr,$s:expr,$lo:expr,$hi:expr,$v:expr,$p:expr) => {
            add(
                $id,
                ae::PF_Param_FLOAT_SLIDER,
                $s,
                0,
                0,
                Some(($lo, $hi, $v, $p)),
                None,
            )?
        };
    }
    macro_rules! g {
        ($id:expr,$s:expr) => {
            add($id, ae::PF_Param_GROUP_START, $s, 0, 0, None, None)?
        };
        ($id:expr) => {
            add($id, ae::PF_Param_GROUP_END, "", 0, 0, None, None)?
        };
    }
    if w {
        f!(1, "Size", 1., 1000., 100., 1);
        f!(2, "Edge Softness", 0.01, 1., 0.1, 2);
        g!(3, "Shape");
        f!(4, "Scale X", 0.1, 10., 1., 2);
        f!(5, "Scale Y", 0.1, 10., 1., 2);
        add(6, ae::PF_Param_ANGLE, "Rotation", 0, 0, None, None)?;
        g!(7);
        g!(8, "Position");
        add(9, ae::PF_Param_POINT, "Center", 0, 0, None, None)?;
        add(10, ae::PF_Param_LAYER, "Use Layer", 0, 0, None, None)?;
        for id in 11..=13 {
            add(
                id,
                ae::PF_Param_POINT_3D,
                "Hidden Param",
                0,
                ae::PF_PUI_INVISIBLE,
                None,
                None,
            )?;
        }
        g!(14);
        add(
            15,
            ae::PF_Param_POPUP,
            "Method",
            0,
            0,
            None,
            Some((c"Blur|Pixelate", 2, 2)),
        )?;
        g!(16, "Blur");
        f!(17, "Radius", 0., 1024., 20., 2);
        g!(18);
        g!(19, "Pixelate");
        f!(20, "Block Size", 1., 100., 10., 2);
        f!(21, "Randomize Source", 0., 500., 100., 1);
        g!(22);
    } else {
        f!(1, "Amount", -100., 100., 0., 1);
        f!(2, "Offset", -50., 50., 0., 1);
    }
    o.num_params = count;
    Ok(())
}
#[derive(Clone, Copy)]
struct Settings {
    w: bool,
    v: [f32; 25],
    sx: f32,
    sy: f32,
}
fn scale(k: ae::PF_RationalScale) -> f32 {
    if k.num > 0 && k.den > 0 {
        k.num as f32 / k.den as f32
    } else {
        1.
    }
}
impl Settings {
    fn new(w: bool, i: &ae::PF_InData) -> Self {
        Self {
            w,
            v: [0.; 25],
            sx: scale(i.downsample_x),
            sy: scale(i.downsample_y),
        }
    }
    fn decode(&mut self, n: usize, p: &ae::PF_ParamDef) -> Res<()> {
        // AE tags the union and owns each checked-out parameter.
        unsafe {
            self.v[n] = match p.param_type {
                ae::PF_Param_FLOAT_SLIDER => p.u.fs_d.value as f32,
                ae::PF_Param_POPUP => p.u.pd.value as f32,
                ae::PF_Param_ANGLE => p.u.ad.value as f32 / 65536.,
                ae::PF_Param_POINT => {
                    self.v[24] = p.u.td.y_value as f32 / 65536.;
                    p.u.td.x_value as f32 / 65536.
                }
                _ => return Err(BAD),
            }
        }
        if self.v[n].is_finite() {
            Ok(())
        } else {
            Err(BAD)
        }
    }
    fn collect(&mut self, i: &ae::PF_InData, params: ae::PF_ParamList) -> Res<()> {
        let slots: &[usize] = if self.w {
            &[2, 3, 5, 6, 7, 10, 16, 18, 21, 22]
        } else {
            &[2, 3]
        };
        for &n in slots {
            if params.is_null() {
                let get = i.inter.checkout_param.ok_or(BAD)?;
                let put = i.inter.checkin_param.ok_or(BAD)?;
                let mut p = unsafe { zeroed() };
                ok(unsafe {
                    get(
                        i.effect_ref,
                        n as i32,
                        i.current_time,
                        i.time_step,
                        i.time_scale,
                        &mut p,
                    )
                })?;
                let r = self.decode(n, &p);
                ok(unsafe { put(i.effect_ref, &mut p) })?;
                r?;
            } else {
                self.decode(n, unsafe { (*params.add(n)).as_ref() }.ok_or(BAD)?)?;
            }
        }
        Ok(())
    }
}
unsafe extern "C" fn drop_plan(p: *mut c_void) {
    if !p.is_null() {
        unsafe { drop(Box::from_raw(p.cast::<Settings>())) }
    }
}
fn pre(w: bool, i: &ae::PF_InData, ex: &mut ae::PF_PreRenderExtra) -> Res<()> {
    let mut plan = Settings::new(w, i);
    plan.collect(i, null_mut())?;
    // Both effects sample neighbours. Request the source layer but only return the requested output tile.
    let input = unsafe { ex.input.as_ref() }.ok_or(BAD)?;
    let out = unsafe { ex.output.as_mut() }.ok_or(BAD)?;
    let cb = unsafe { ex.cb.as_ref() }
        .ok_or(BAD)?
        .checkout_layer
        .ok_or(BAD)?;
    let mut req = input.output_request;
    req.rect = ae::PF_LRect {
        left: 0,
        top: 0,
        right: i.width,
        bottom: i.height,
    };
    let mut result: ae::PF_CheckoutResult = unsafe { zeroed() };
    ok(unsafe {
        cb(
            i.effect_ref,
            0,
            0,
            &req,
            i.current_time,
            i.time_step,
            i.time_scale,
            &mut result,
        )
    })?;
    if w {
        let mut track: ae::PF_CheckoutResult = unsafe { zeroed() };
        ok(unsafe {
            cb(
                i.effect_ref,
                11,
                11,
                &req,
                i.current_time,
                i.time_step,
                i.time_scale,
                &mut track,
            )
        })?;
        if track.result_rect.right > track.result_rect.left
            && track.result_rect.bottom > track.result_rect.top
        {
            plan.v[11] = 1.;
        }
    }
    let a = result.result_rect;
    let b = input.output_request.rect;
    let mut r = ae::PF_LRect {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    };
    if r.right <= r.left || r.bottom <= r.top {
        r = unsafe { zeroed() };
    }
    out.result_rect = r;
    out.max_result_rect = result.max_result_rect;
    out.pre_render_data = Box::into_raw(Box::new(plan)).cast();
    out.delete_pre_render_data_func = Some(drop_plan);
    Ok(())
}
fn smart(er: ae::PF_ProgPtr, ex: &ae::PF_SmartRenderExtra) -> Res<()> {
    let req = unsafe { ex.input.as_ref() }.ok_or(BAD)?;
    let plan = unsafe { req.pre_render_data.cast::<Settings>().as_ref() }.ok_or(BAD)?;
    let cb = unsafe { ex.cb.as_ref() }.ok_or(BAD)?;
    let get = cb.checkout_layer_pixels.ok_or(BAD)?;
    let put = cb.checkin_layer_pixels.ok_or(BAD)?;
    let dst = cb.checkout_output.ok_or(BAD)?;
    let mut a = null_mut();
    let mut b = null_mut();
    let mut aux = null_mut();

    ok(unsafe { get(er, 0, &mut a) })?;
    let mut used = false;
    let ret = (|| {
        if plan.v[11] > 0. {
            ok(unsafe { get(er, 11, &mut aux) })?;
            used = true;
        }
        ok(unsafe { dst(er, &mut b) })?;
        if a.is_null() || b.is_null() {
            return Ok(());
        }
        pixels::draw(
            plan,
            unsafe { &*a },
            unsafe { &mut *b },
            unsafe { aux.as_ref() },
            req.bitdepth,
        )
    })();
    let end = if used {
        ok(unsafe { put(er, 11) })
    } else {
        Ok(())
    };
    let finish = ok(unsafe { put(er, 0) });
    ret.and(end).and(finish)
}
fn preset(i: &ae::PF_InData, params: ae::PF_ParamList, extra: *mut c_void) -> Res<()> {
    if params.is_null() || extra.is_null() {
        return Ok(());
    }
    unsafe {
        if (*extra.cast::<ae::PF_UserChangedParamExtra>()).param_index != 1 {
            return Ok(());
        }
        let n = (**params.add(1)).u.pd.value;
        let Some(&(sz, fe, x, y, method, blur, bs, jitter)) =
            STYLES.get(n.saturating_sub(2) as usize)
        else {
            return Ok(());
        };
        let ky = i.height as f64 / 1080.;
        for (idx, v) in [
            (2, sz * ky),
            (3, fe),
            (5, 1.),
            (6, 1.4),
            (18, blur * ky),
            (21, bs * ky),
            (22, jitter),
        ] {
            let p = &mut **params.add(idx);
            p.u.fs_d.value = v.clamp(p.u.fs_d.valid_min as f64, p.u.fs_d.valid_max as f64);
            p.uu.change_flags = ae::PF_ChangeFlag_CHANGED_VALUE;
        }
        let pt = &mut **params.add(10);
        pt.u.td.x_value = ((i.width as f64 * 0.5 + x * ky) * 65536.) as i32;
        pt.u.td.y_value = ((i.height as f64 * 0.5 - y * ky) * 65536.) as i32;
        pt.uu.change_flags = ae::PF_ChangeFlag_CHANGED_VALUE;
        let m = &mut **params.add(16);
        m.u.pd.value = method;
        m.uu.change_flags = ae::PF_ChangeFlag_CHANGED_VALUE;
        let rot = &mut **params.add(7);
        rot.u.ad.value = 0;
        rot.uu.change_flags = ae::PF_ChangeFlag_CHANGED_VALUE;
    }
    Ok(())
}
fn dispatch(
    w: bool,
    cmd: i32,
    ip: *mut ae::PF_InData,
    op: *mut ae::PF_OutData,
    p: ae::PF_ParamList,
    out: *mut ae::PF_LayerDef,
    extra: *mut c_void,
) -> Res<()> {
    let i = unsafe { ip.as_ref() }.ok_or(BAD)?;
    match cmd {
        ae::PF_Cmd_ABOUT => {
            let o = unsafe { op.as_mut() }.ok_or(BAD)?;
            name(
                &mut o.return_msg,
                "BAE compatible implementation 1.0. Independent CPU renderer with 8/16/32 bpc and multi-frame support. Separate from FXhome.",
            );
            Ok(())
        }
        ae::PF_Cmd_GLOBAL_SETUP => {
            let o = unsafe { op.as_mut() }.ok_or(BAD)?;
            o.my_version = VERSION;
            o.out_flags = FLAGS;
            o.out_flags2 = FLAGS2;
            Ok(())
        }
        ae::PF_Cmd_PARAMS_SETUP => setup(w, i, unsafe { op.as_mut() }.ok_or(BAD)?),
        ae::PF_Cmd_USER_CHANGED_PARAM if w => preset(i, p, extra),
        ae::PF_Cmd_SMART_PRE_RENDER => pre(
            w,
            i,
            unsafe { extra.cast::<ae::PF_PreRenderExtra>().as_mut() }.ok_or(BAD)?,
        ),
        ae::PF_Cmd_SMART_RENDER => smart(
            i.effect_ref,
            unsafe { extra.cast::<ae::PF_SmartRenderExtra>().as_ref() }.ok_or(BAD)?,
        ),
        ae::PF_Cmd_RENDER => {
            if p.is_null() {
                return Err(BAD);
            }
            let mut settings = Settings::new(w, i);
            settings.collect(i, p)?;
            let input = unsafe { &(**p).u.ld };
            let track = if w && !unsafe { *p.add(11) }.is_null() {
                Some(unsafe { &(**p.add(11)).u.ld })
            } else {
                None
            };
            let target = unsafe { out.as_mut() }.ok_or(BAD)?;
            pixels::draw(
                &settings,
                input,
                target,
                track,
                if target.world_flags & ae::PF_WorldFlag_DEEP != 0 {
                    16
                } else {
                    8
                },
            )
        }
        _ => Ok(()),
    }
}
macro_rules! effect {
    ($n:ident,$w:expr) => {
        /// # Safety
        /// AE supplies valid pointers as specified by the active PF_Cmd. All checkouts
        /// and world pointers must belong to this invocation on a Windows x64 host.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $n(
            cmd: i32,
            i: *mut ae::PF_InData,
            o: *mut ae::PF_OutData,
            p: ae::PF_ParamList,
            out: *mut ae::PF_LayerDef,
            extra: *mut c_void,
        ) -> i32 {
            std::panic::catch_unwind(|| dispatch($w, cmd, i, o, p, out, extra))
                .map(|r| r.err().unwrap_or(0))
                .unwrap_or(BAD)
        }
    };
}
effect!(BaeWitness, true);
effect!(BaeDehaze, false);
