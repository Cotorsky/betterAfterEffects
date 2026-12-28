// Layer-space channel scaling. Preserve the plug-in's bottom-up point
// convention and integer sample locations, including negative amounts.
FRAME {
    THREAD
    float cx = p.v[0], cy = h - p.v[1];
    int m = (int)p.v[2], curve = (int)p.v[3], show = (int)p.v[5];
    float amount = p.v[4], dx = x - cx, dy = y - cy;
    float mx = fmaxf(cx, w - cx), my = fmaxf(cy, h - cy);
    float r2 = (dx * dx + dy * dy) / (mx * mx + my * my);
    float r = curve == 1 ? 1.f : curve == 2 ? sqrtf(r2) : r2;
    float ratio = 1.f / __fadd_rn(1.f, __fmul_rn(fabsf(amount) * .02f, r));
    int sx = min(w - 1, max(0, (int)__fadd_rn(cx, __fmul_rn(dx, ratio))));
    int sy = min(h - 1, max(0, (int)__fadd_rn(cy, __fmul_rn(dy, ratio))));
    float4 a = load(src, i, bits), b = load(src, sy * w + sx, bits);
    if (a.x <= 0)
        a = make_float4(0, 0, 0, 0);
    if (b.x <= 0)
        b = make_float4(0, 0, 0, 0);
    float cover = fmaxf(a.x, b.x);
    bool positive = amount > 0 || m == 0;
    float4 z = make_float4(cover, (m == 1) == positive ? b.y : a.y,
                           (m == 2) == positive ? b.z : a.z, (m == 3) == positive ? b.w : a.w);
    if (show == 4 || show == 5) {
        float v = show == 4 ? cover : (cover > 0 ? 1.f : 0.f);
        z = make_float4(v, v, v, v);
    }
    store(dst, i, bits, z);
}
