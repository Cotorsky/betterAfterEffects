// Separable per-channel box or Gaussian blur. Normalize for border
// truncation and keep channel-specific coverage through both axes.
__device__ float4 accum(float4 v, float4 c, float4 a) {
    return make_float4(fmaf(c.x, a.x, v.x), fmaf(c.y, a.y, v.y), fmaf(c.z, a.z, v.z),
                       fmaf(c.w, a.w, v.w));
}
__device__ float4 divide(float4 s, float4 wt) {
    return make_float4(wt.x > 0 ? s.x / wt.x : 0, wt.y > 0 ? s.y / wt.y : 0,
                       wt.z > 0 ? s.z / wt.z : 0, wt.w > 0 ? s.w / wt.w : 0);
}
__device__ float weight(int r, int k, bool gaussian, float sigma) {
    if (abs(k) > r)
        return 0.f;
    if (!gaussian)
        return 1.f;
    return __expf(-sigma * (k * k));
}
FRAME {
    THREAD
    int n = w * h, at = 4 + 4 * pass;
    bool gaussian = p.v[0] == 1.f;
    int ra = p.v[at], rr = p.v[at + 1], rg = p.v[at + 2], rb = p.v[at + 3];
    int reach = max(max(ra, rr), max(rg, rb));
    int axis = (pass & 1) ? y : x, extent = (pass & 1) ? h : w, stride = (pass & 1) ? w : 1;
    float4 *first = (float4 *)tmp, *second = first + n, *third = second + n;
    float4 val = make_float4(0, 0, 0, 0), norm = val, unit = make_float4(1, 1, 1, 1);
    for (int k = max(-axis, -reach); k <= min(reach, extent - 1 - axis); k++) {
        float4 f = make_float4(
            weight(ra, k, gaussian, p.v[at + 28]), weight(rr, k, gaussian, p.v[at + 29]),
            weight(rg, k, gaussian, p.v[at + 30]), weight(rb, k, gaussian, p.v[at + 31]));
        int j = i + k * stride;
        if (pass == 0) {
            float4 c = load(src, j, bits);
            val = accum(val, make_float4(c.x, c.x * c.y, c.x * c.z, c.x * c.w), f);
            norm = accum(norm, make_float4(1, c.x, c.x, c.x), f);
        } else if (pass == 1) {
            val = accum(val, first[j], f);
            norm = accum(norm, second[j], f);
        } else {
            val = accum(val, (pass & 1) ? first[j] : third[j], f);
            norm = accum(norm, unit, f);
        }
    }
    if (pass == 0) {
        first[i] = val;
        second[i] = norm;
    } else {
        float4 c = divide(val, norm);
        if (pass + 1 == (unsigned)p.v[1])
            store(dst, i, bits, c);
        else if (pass & 1)
            third[i] = c;
        else
            first[i] = c;
    }
}
