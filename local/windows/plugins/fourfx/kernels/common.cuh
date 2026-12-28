// Standalone CUDA 13 kernels. The host supplies tightly packed ARGB rows.
struct Params {
    float v[128];
};
__device__ __forceinline__ float sat(float v) { return fminf(1.f, fmaxf(0.f, v)); }
__device__ __forceinline__ float mixf(float a, float b, float r) { return fmaf(r, b - a, a); }
__device__ __forceinline__ float4 load(const void *p, int i, int bits) {
    if (bits == 16) {
        ushort4 v = ((const ushort4 *)p)[i];
        return make_float4(v.x / 32768.f, v.y / 32768.f, v.z / 32768.f, v.w / 32768.f);
    }
    uchar4 v = ((const uchar4 *)p)[i];
    return make_float4(v.x / 255.f, v.y / 255.f, v.z / 255.f, v.w / 255.f);
}
__device__ __forceinline__ int quant(float v, float levels) {
    return __float2int_rn(sat(v) * levels);
}
__device__ __forceinline__ void store(void *p, int i, int bits, float4 c) {
    if (bits == 16) {
        ((ushort4 *)p)[i] = make_ushort4(quant(c.x, 32768.f), quant(c.y, 32768.f),
                                         quant(c.z, 32768.f), quant(c.w, 32768.f));
    } else {
        ((uchar4 *)p)[i] =
            make_uchar4(quant(c.x, 255.f), quant(c.y, 255.f), quant(c.z, 255.f), quant(c.w, 255.f));
    }
}
#define FRAME                                                                                      \
    extern "C" __global__ void process(const void *src, void *dst, float *tmp, int w, int h,       \
                                       int ox, int oy, int bits, Params p, unsigned pass)
#define THREAD                                                                                     \
    int x = blockIdx.x * blockDim.x + threadIdx.x, y = blockIdx.y * blockDim.y + threadIdx.y;      \
    if (x >= w || y >= h)                                                                          \
        return;                                                                                    \
    int i = y * w + x;
