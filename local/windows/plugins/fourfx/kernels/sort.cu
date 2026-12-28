// Each block owns a scanline. Sort lexicographically by run, channel
// score and original column. Every source pixel is emitted exactly once.
using Word = unsigned long long;
__device__ float score(float4 c, int mode) {
    if (mode == 1)
        return c.y;
    if (mode == 2)
        return c.z;
    if (mode == 3)
        return c.w;
    if (mode == 4)
        return c.x;
    if (mode == 5)
        return fminf(fminf(c.y, c.z), c.w);
    if (mode == 6)
        return fmaxf(fmaxf(c.y, c.z), c.w);
    return __fmul_rn(__fadd_rn(__fadd_rn(c.y, c.z), c.w), 1.f / 3.f);
}
// The supported Windows build uses a median partition before ordering
// small runs. Reproduce its tie order so low thresholds and large flat
// areas do not shuffle unrelated colors. No CPU readback of run metadata.
__device__ __forceinline__ unsigned rank_of(Word x) { return (unsigned)(x >> 12); }
__device__ __forceinline__ void exchange(Word *q, int a, int b) {
    Word t = q[a];
    q[a] = q[b];
    q[b] = t;
}
__device__ void sample(Word *q, int a, int b, int c) {
    if (rank_of(q[a]) > rank_of(q[b]))
        exchange(q, a, b);
    if (rank_of(q[b]) > rank_of(q[c]))
        exchange(q, b, c);
    if (rank_of(q[a]) > rank_of(q[b]))
        exchange(q, a, b);
}
// Process the shorter child first. Every pending interval takes two
// 16-bit offsets and the stack depth is bounded by log2(4096).
__device__ void tie_order(Word *q, int lo, int hi) {
    unsigned stack[12];
    int depth = 0;
    for (;;) {
        int n = hi - lo;
        if (n <= 32) {
            if (!depth)
                return;
            unsigned work = stack[--depth];
            lo = work >> 16;
            hi = work & 65535;
            continue;
        }
        int center = lo + n / 2, step = n > 41 ? n / 8 : 0;
        if (step) {
            sample(q, lo, lo + step, lo + step * 2);
            sample(q, center - step, center, center + step);
            sample(q, hi - 1 - step * 2, hi - 1 - step, hi - 1);
        }
        sample(q, lo + step, center, hi - 1 - step);
        unsigned pivot = rank_of(q[center]);
        // Grow an equal-valued band [a,b) by scanning outwards. At the
        // ends use a three-slot rotation to retain the center's ordering.
        int a = center, b = center + 1, l = center - 1, r = center + 1;
        while (l >= lo || r < hi) {
            if (r < hi) {
                unsigned right = rank_of(q[r]);
                if (right >= pivot) {
                    if (right == pivot)
                        exchange(q, r, b++);
                    ++r;
                    continue;
                }
            }
            if (l >= lo) {
                unsigned left = rank_of(q[l]);
                if (left <= pivot) {
                    if (left == pivot)
                        exchange(q, l, --a);
                    --l;
                    continue;
                }
            }
            if (l >= lo && r < hi)
                exchange(q, l--, r++);
            else if (l < lo) {
                Word v = q[r];
                q[r] = q[b];
                q[b] = q[a];
                q[a] = v;
                ++a;
                ++b;
                ++r;
            } else {
                Word v = q[l];
                --a;
                --b;
                q[l] = q[a];
                q[a] = q[b];
                q[b] = v;
                --l;
            }
        }
        int left = a - lo, right = hi - b;
        if (left < right) {
            if (right > 32)
                stack[depth++] = (b << 16) | hi;
            hi = a;
        } else {
            if (left > 32)
                stack[depth++] = (lo << 16) | a;
            lo = b;
        }
    }
}
__device__ float4 input_color(const void *src, int i, int bits) {
    if (bits == 16)
        return load(src, i, bits);
    auto c = ((const uchar4 *)src)[i];
    const float div = 1.f / 255.f;
    return make_float4(c.x * div, c.y * div, c.z * div, c.w * div);
}
FRAME {
    __shared__ Word order[4096];
    __shared__ int ends[256];
    __shared__ unsigned short indices[4096];
    int y = blockIdx.x, tid = threadIdx.y * 32 + threadIdx.x;
    int n = 2;
    while (n < w)
        n *= 2;
    int start = y * w;
    int carry = 0;
    // Propagate the last break across a 256-pixel tile, then between tiles.
    // A qualifying pixel extends the interval starting at its left neighbor.
    for (int tile = 0; tile < n; tile += 256) {
        int x = tile + tid;
        float4 c = x < w ? input_color(src, start + x, bits) : make_float4(0, 0, 0, 0);
        float trigger = score(c, (int)p.v[1]);
        bool extend = p.v[4] == 1.f ? trigger >= p.v[0] : trigger <= p.v[0];
        int left = (!extend || x == 0) ? x : carry;
        ends[tid] = left;
        __syncthreads();
        for (int step = 1; step < 256; step *= 2) {
            if (tid >= step)
                left = max(left, ends[tid - step]);
            __syncthreads();
            ends[tid] = left;
            __syncthreads();
        }
        carry = ends[255];
        unsigned key = __float_as_uint(score(c, (int)p.v[2]));
        if (p.v[3] == 0.f)
            key = ~key;
        if (x < n)
            order[x] = x < w ? ((Word)left << 48) | ((Word)key << 12) | x : ~(Word)0;
        __syncthreads();
    }
    for (int x = tid; x < w; x += 256)
        indices[x] = 0;
    __syncthreads();
    for (int x = tid; x < w; x += 256) {
        int base = order[x] >> 48;
        if (x + 1 == w || base != (order[x + 1] >> 48))
            indices[base] = x + 1;
    }
    __syncthreads();
    for (int x = tid; x < w; x += 256) {
        int last = indices[x];
        if (last > x + 32)
            tie_order(order, x, last);
    }
    __syncthreads();
    for (int x = tid; x < w; x += 256) {
        indices[x] = order[x] & 4095;
        order[x] = (order[x] & ~(Word)4095) | x;
    }
    __syncthreads();
    for (int length = 2; length <= n; length *= 2) {
        for (int span = length >> 1; span; span >>= 1) {
            for (int j = tid; j < n / 2; j += 256) {
                int left = j + (j & ~(span - 1)), right = left + span;
                Word a = order[left], b = order[right];
                bool reverse = (left & length) != 0;
                if ((a > b) != reverse) {
                    order[left] = b;
                    order[right] = a;
                }
            }
            __syncthreads();
        }
    }
    for (int x = tid; x < w; x += 256) {
        int srcIdx = start + indices[order[x] & 4095];
        int outIdx = start + x;
        if (bits == 16) {
            ushort4 v = ((const ushort4 *)src)[srcIdx];
            if (p.v[5])
                v.x = ((const ushort4 *)src)[outIdx].x;
            ((ushort4 *)dst)[outIdx] = v;
        } else {
            uchar4 v = ((const uchar4 *)src)[srcIdx];
            if (p.v[5])
                v.x = ((const uchar4 *)src)[outIdx].x;
            ((uchar4 *)dst)[outIdx] = v;
        }
    }
}
