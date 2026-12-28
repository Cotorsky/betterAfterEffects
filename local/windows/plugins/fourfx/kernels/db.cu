__device__ __forceinline__ float max4(float4 a) { return fmaxf(fmaxf(a.x, a.y), fmaxf(a.z, a.w)); }
__device__ __forceinline__ float delta(float4 a, float4 b) {
    return fmaxf(fmaxf(fabsf(a.x - b.x), fabsf(a.y - b.y)),
                 fmaxf(fabsf(a.z - b.z), fabsf(a.w - b.w)));
}
__device__ __forceinline__ float4 plus(float4 a, float4 b, float t) {
    return make_float4(fmaf(b.x, t, a.x), fmaf(b.y, t, a.y), fmaf(b.z, t, a.z), fmaf(b.w, t, a.w));
}
__device__ __forceinline__ float4 scale4(float4 a, float v) {
    return make_float4(a.x * v, a.y * v, a.z * v, a.w * v);
}
__device__ float4 smoothLine(const float4 *src, const float *edge, int i, int axis, int lim,
                             int step, float radius) {
    float4 c = src[i];
    if (radius < .2f || edge[i] >= .59f)
        return c;
    float decay = __expf(-3.6f / radius);
    float center = 1.0f + 4.8f / radius;
    float4 total = scale4(c, center);
    float sum = center;
    int reach = __float2int_ru(1.55f * radius);
    for (int sign = -1; sign <= 1; sign += 2) {
        float wt = 1;
        int k = i;
        int last = min(reach, sign < 0 ? axis : lim - axis - 1);
        for (int j = 1; j <= last; j++) {
            int n = k + sign * step;
            float mask = fmaxf(edge[n], edge[k]);
            float keep = sat(1.f - mask * 1.57f);
            wt *= decay * keep;
            if (wt < .001f)
                break;
            total = plus(total, src[n], wt);
            sum += wt;
            k = n;
        }
    }
    return scale4(total, 1.f / sum);
}
FRAME {
    THREAD
    int n = w * h;
    float *edge = tmp + 2 * n;
    float4 *a = (float4 *)(tmp + 4 * n), *b = a + n;
    if (pass == 0) {
        float4 c = load(src, i, bits);
        float amount = delta(c, load(src, i - (x > 0), bits)) +
                       delta(c, load(src, i + (x + 1 < w), bits)) +
                       delta(c, load(src, i - (y > 0 ? w : 0), bits)) +
                       delta(c, load(src, i + (y + 1 < h ? w : 0), bits));
        float cutoff = .10f * __expf((p.v[1] - 50) * .042f);
        float e = sat((amount / cutoff - .21f) / .81f);
        edge[i] = e * e * (3.f - 2.f * e);
        a[i] = c;
    } else if (pass == 1)
        b[i] = smoothLine(a, edge, i, x, w, 1, p.v[2]);
    else if (pass == 2)
        a[i] = smoothLine(b, edge, i, y, h, w, p.v[2]);
    else {
        int k = i;
        if (p.v[3] > 0.f && edge[i] < .54f) {
            uint2 uv = ((const uint2 *)tmp)[i];
            int dx = (int)uv.x - x, dy = (int)uv.y - y;
            int len = max(abs(dx), abs(dy));
            float maxedge = edge[i];
            for (int j = 1; j <= len; j++) {
                int px = x + __float2int_rn((float)(dx * j) / len),
                    py = y + __float2int_rn((float)(dy * j) / len);
                maxedge = fmaxf(maxedge, edge[py * w + px]);
            }
            if (maxedge < .20f)
                k = (int)uv.y * w + (int)uv.x;
        }
        store(dst, i, bits, a[k]);
    }
}
