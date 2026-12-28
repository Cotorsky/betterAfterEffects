// Directional stars: evaluate the convolution of one to three unit
// box filters analytically to keep the four borders correctly extended.
__device__ int triangle(int s) { return s < 0 ? 0 : (s + 1) * (s + 2) / 2; }
__device__ float lobe(const float *brightness, int start, int stride, int size, int center, int n,
                      int mode, bool modern) {
    if (n <= 0)
        return 0;
    bool gaussian = modern && mode == 3;
    if (modern && mode == 2)
        mode = 3;
    int radius = gaussian ? (3 * n + 1) / 2 : (n / 2) * mode;
    int left = center - radius,
        right = gaussian ? center + radius : center + mode * (n - 1) - radius;
    float total = 0, norm = 0;
    float divisor = mode == 1 ? n : mode == 2 ? n * n : n * n * n;
    for (int f = left; f <= right; f++) {
        int at = modern && stride == 1 ? (f < 0 ? -4 - f : f >= size ? 2 * size + 2 - f : f) : f;
        int k = f - left;
        int coeff = mode == 1   ? 1
                    : mode == 2 ? n - abs(k - n + 1)
                                : triangle(k) - 3 * triangle(k - n) + 3 * triangle(k - 2 * n);
        float val = gaussian ? __expf(-2.f * (f - center) * (f - center) / (n * n)) : (float)coeff;
        if (gaussian)
            norm += val;
        if (at >= 0 && at < size)
            total = fmaf(val, brightness[start + at * stride], total);
    }
    return total / (gaussian ? norm : divisor);
}
FRAME {
    THREAD
    float4 c = load(src, i, bits);
    int channel = (int)p.v[0], mode = (int)p.v[1];
    float threshold = p.v[2];
    int merge = (int)p.v[11];
    if (!pass) {
        float illum = channel == 1   ? c.x
                      : channel == 2 ? 0.299f * c.y + 0.587f * c.z + 0.114f * c.w
                                     : fmaxf(c.y, fmaxf(c.z, c.w));
        if (merge == 3) {
            if (channel != 1)
                illum *= c.x;
            tmp[i] = illum > threshold ? illum : 0.f;
        } else {
            if (channel == 2)
                illum = 0.2126f * c.y + 0.7152f * c.z + 0.0722f * c.w;
            float powered = powf(fmaxf(illum, 0.f), fmaxf(.001f, threshold));
            tmp[i] = channel == 1 ? powered : c.x * powered;
        }
        return;
    }
    float mult = p.v[3] * p.v[7];
    float v = lobe(tmp, x, w, h, y, (int)p.v[5], mode, merge != 3) * mult;
    float u = lobe(tmp, y * w, 1, w, x, (int)p.v[6], mode, merge != 3) * mult;
    float srcAmt = p.v[4];
    float a = sat(c.x * srcAmt + v + u);
    float4 o = make_float4(a, 0.f, 0.f, 0.f);
    if (merge != 3) {
        float opacity = c.x * srcAmt;
        v = fminf(v, p.v[3]);
        u = fminf(u, p.v[3]);
        float glow = p.v[3] > 0.f ? v + u - u * v / p.v[3] : 0.f;
        if (merge == 1 && glow > 1.f) {
            v /= glow;
            u /= glow;
        }
        float total = opacity + sat(glow);
        o.x = sat(total);
        float m = merge == 1 ? (total > 0.f ? 1.f / total : 0.f) : 1.f;
        o.y = (c.y * opacity + v * p.v[8] + u * p.v[12]) * m;
        o.z = (c.z * opacity + v * p.v[9] + u * p.v[13]) * m;
        o.w = (c.w * opacity + v * p.v[10] + u * p.v[14]) * m;
    } else if (channel == 1) {
        o.x = sat(c.x * srcAmt + 2 * (v + u));
        o.y = o.z = o.w = (v + u) > 0.f ? 1.f : 0.f;
    } else {
        o.y = c.y * srcAmt + v * p.v[8] + u * p.v[12];
        o.z = c.z * srcAmt + v * p.v[9] + u * p.v[13];
        o.w = c.w * srcAmt + v * p.v[10] + u * p.v[14];
    }
    store(dst, i, bits, o);
}
