// Split RGB is direct. For active distortion the original renderer
// supplies the geometry field on a calibration image. Motion of the
// artwork then only requires this one gather and tint pass.
__device__ float chan(const void *src, int x, int y, int w, int h, int bits, int component) {
    if (x < 0 || y < 0 || x >= w || y >= h)
        return 0.f;
    float4 s = load(src, y * w + x, bits);
    return component == 1 ? s.y : component == 2 ? s.z : s.w;
}
__device__ unsigned short add_tint(int value, int shift) {
    int z = value + shift;
    return (unsigned short)(z < 0 ? z + 1 : z);
}
FRAME {
    THREAD
    int variant = (int)p.v[0];
    if (variant <= 2) {
        float4 v = load(src, i, bits);
        if (variant == 1) {
            v.y = chan(src, x - (int)p.v[1], y - (int)p.v[2], w, h, bits, 1);
            v.z = chan(src, x - (int)p.v[3], y - (int)p.v[4], w, h, bits, 2);
            v.w = chan(src, x - (int)p.v[5], y - (int)p.v[6], w, h, bits, 3);
        }
        store(dst, i, bits, v);
        return;
    }
    ushort4 grid = ((const ushort4 *)tmp)[i];
    int ix = (int)grid.y - (int)grid.w, iy = (int)grid.z - (int)grid.w;
    if (!grid.x || ix < 0 || iy < 0 || ix >= w || iy >= h) {
        ((ushort4 *)dst)[i] = make_ushort4(0, 0, 0, 0);
        return;
    }
    ushort4 v = ((const ushort4 *)src)[iy * w + ix];
    int add = (int)grid.w - 24576;
    ((ushort4 *)dst)[i] =
        make_ushort4(v.x, add_tint(v.y, add), add_tint(v.z, add), add_tint(v.w, add));
}
