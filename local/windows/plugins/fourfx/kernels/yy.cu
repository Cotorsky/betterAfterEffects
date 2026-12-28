__device__ __forceinline__ float blend(float base, float g, float alpha, int mode) {
    float v = g;
    if (mode == 3)
        v = base * g;
    else if (mode == 4)
        v = base + g;
    else if (mode == 5)
        v = 1 - (1 - base) * (1 - g);
    else if (mode == 6)
        v = base < 0.5f ? 2 * base * g : 1 - 2 * (1 - base) * (1 - g);
    else if (mode == 12)
        v = fmaxf(base, g);
    return mixf(g, v, alpha);
}
FRAME {
    THREAD
    float4 c = load(src, i, bits);
    float dx = (x + ox) - p.v[0], dy = (y + oy) - p.v[1], u = p.v[2], v = p.v[3];
    float d = u * u + v * v;
    float t = (dx * u + dy * v) / d;
    int style = (int)p.v[6];
    if (style == 2)
        t = sqrtf((dx * dx + dy * dy) / d);
    if (style == 4)
        t = fabsf(t);
    if (p.v[5] > 0)
        t = 1 - t;
    float mid = p.v[4];
    t = sat(t < mid ? 0.5f * t / mid : 0.5f + 0.5f * (t - mid) / (1 - mid));
    int mode = (int)p.v[7];
    c.y = blend(c.y, mixf(p.v[8], p.v[12], t), c.x, mode);
    c.z = blend(c.z, mixf(p.v[9], p.v[13], t), c.x, mode);
    c.w = blend(c.w, mixf(p.v[10], p.v[14], t), c.x, mode);
    store(dst, i, bits, c);
}
