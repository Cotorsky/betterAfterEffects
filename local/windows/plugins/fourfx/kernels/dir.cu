// Anisotropic exposure. Directional half-Gaussians, normalized color,
// and a maximum of weighted coverages instead of blurring opacity.
__device__ float4 vmix(float4 a, float4 b, float t) {
    return make_float4(mixf(a.x, b.x, t), mixf(a.y, b.y, t), mixf(a.z, b.z, t), mixf(a.w, b.w, t));
}
__device__ float4 get(const void *q, int x, int y, int w, int h, int bits) {
    if (x < 0 || x >= w || y < 0 || y >= h)
        return make_float4(0, 0, 0, 0);
    return bits ? load(q, y * w + x, bits) : ((const float4 *)q)[y * w + x];
}
__device__ float4 bilinear(const void *q, float x, float y, int w, int h, int bits) {
    int ix = __float2int_rd(x), iy = __float2int_rd(y);
    float4 parts[4] = {get(q, ix, iy, w, h, bits), get(q, ix + 1, iy, w, h, bits),
                       get(q, ix, iy + 1, w, h, bits), get(q, ix + 1, iy + 1, w, h, bits)};
#pragma unroll
    for (int j = 0; j < 4; j++) {
        parts[j].y *= parts[j].x;
        parts[j].z *= parts[j].x;
        parts[j].w *= parts[j].x;
    }
    float4 r = vmix(vmix(parts[0], parts[1], x - ix), vmix(parts[2], parts[3], x - ix), y - iy);
    if (r.x > 0) {
        float k = 1.f / r.x;
        r.y *= k;
        r.z *= k;
        r.w *= k;
    }
    return r;
}
__device__ float4 filter(const void *src, int w, int h, int bits, int x, int y, int dx, int dy,
                         int front, int back, float gain) {
    float sa = 0, ar = 0, ag = 0, ab = 0, maximum = 0;
    float invb = -4.5f / fmaxf(1, back * back), invf = -4.5f / fmaxf(1, front * front);
    for (int k = 1 - max(back, 1); k < max(front, 1); k++) {
        float4 c = get(src, x + k * dx, y + k * dy, w, h, bits);
        float wt = __expf((k * k) * (k < 0 ? invb : invf)) * c.x;
        maximum = fmaxf(maximum, wt);
        sa += wt;
        ar = fmaf(wt, c.y, ar);
        ag = fmaf(wt, c.z, ag);
        ab = fmaf(wt, c.w, ab);
    }
    float scale = sa > 0 ? gain / sa : 0;
    return make_float4(maximum, ar * scale, ag * scale, ab * scale);
}
FRAME {
    THREAD
    float u = p.v[0], v = p.v[1], gain = p.v[4];
    int front = (int)p.v[2], back = (int)p.v[3];
    if (p.v[5] > 0) {
        store(dst, i, bits, filter(src, w, h, bits, x, y, -(int)v, (int)u, front, back, gain));
        return;
    }
    int rw = (int)p.v[6], rh = (int)p.v[7];
    float4 *r = (float4 *)tmp, *out = r + rw * rh;
    if (pass == 2) {
        float a = x - w / 2, b = y - h / 2;
        store(dst, i, bits,
              bilinear(out, a * u + b * v + rw / 2, b * u - a * v + rh / 2, rw, rh, 0));
        return;
    }
    for (int j = i; j < rw * rh; j += w * h) {
        int rx = j % rw, ry = j / rw;
        if (pass == 0) {
            float a = rx - rw / 2, b = ry - rh / 2;
            r[j] = bilinear(src, a * u - b * v + w / 2, a * v + b * u + h / 2, w, h, bits);
        } else if (rx - rw / 2 < (int)p.v[8]) {
            float4 c = r[j];
            out[j] = make_float4(c.x, c.y * gain, c.z * gain, c.w * gain);
        } else
            out[j] = filter(r, rw, rh, 0, rx, ry, 0, 1, front, back, gain);
    }
}
