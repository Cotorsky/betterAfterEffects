// CUDA C++ compiled offline by NVRTC. Full, opaque, 8/16-bit AE worlds.
// Rows of 128 samples bound cancellation in the horizontal prefix sums.
__device__ float to_linear(float x, int curve) {
    if(curve==0)return powf(x,2.4f);
    return x<=0.04045f ? x/12.92f : powf((x+0.055f)/1.055f,2.4f);
}
__device__ float display(float x, int curve) {
    if(curve==0)return powf(x,1.f/2.4f);
    return x<=0.0031308f ? x*12.92f : 1.055f*powf(x,1.f/2.4f)-0.055f;
}
__device__ float4 add4(float4 a,float4 b) {
    return make_float4(a.x+b.x,a.y+b.y,a.z+b.z,a.w+b.w);
}
__device__ float4 sub4(float4 a,float4 b) {
    return make_float4(a.x-b.x,a.y-b.y,a.z-b.z,a.w-b.w);
}
__device__ float4 mul4(float4 a,float b) {
    return make_float4(a.x*b,a.y*b,a.z*b,a.w*b);
}

extern "C" __global__ void prefix(const unsigned char *pixels, float4 *sums,
    int w,int h,int stride,int bits,int linear,float gain,float threshold,unsigned int *reject) {
    __shared__ float4 line[128];
    int t=threadIdx.x;
    int x=blockIdx.x*128+t, y=blockIdx.y;
    float4 v=make_float4(0,0,0,0);
    if(x<w && y<h){
        const unsigned char *row=pixels+y*stride;
        if(bits==16){
            ushort4 p=((const ushort4*)row)[x];
            if(p.x!=32768 || p.y>32768 || p.z>32768 || p.w>32768) atomicOr(reject,1u);
            v=make_float4(p.y/32768.f,p.z/32768.f,p.w/32768.f,1.f);
        }else{
            uchar4 p=((const uchar4*)row)[x];
            if(p.x!=255) atomicOr(reject,1u);
            v=make_float4(p.y/255.f,p.z/255.f,p.w/255.f,1.f);
        }
        if(linear!=1){
            v.x=to_linear(v.x,linear); v.y=to_linear(v.y,linear); v.z=to_linear(v.z,linear);
        }
        float brightness=fmaxf(v.x,fmaxf(v.y,v.z));
        float weight=exp2f(fminf(12.f,fmaxf(-12.f,gain*fmaxf(0.f,brightness-threshold))));
        v=mul4(v,weight);
    }
    line[t]=v;
    __syncthreads();
    #pragma unroll
    for(int distance=1;distance<128;distance*=2){
        float4 prev=t>=distance ? line[t-distance] : make_float4(0,0,0,0);
        __syncthreads();
        v=add4(v,prev);
        line[t]=v;
        __syncthreads();
    }
    if(x<w && y<h) sums[y*w+x]=v;
}
struct Span { int first,last,dy; float weight; };
__device__ float4 one(const float4 *row,int x){
    return (x&127) ? sub4(row[x],row[x-1]) : row[x];
}
// Inclusive interval of at most 127 samples. Repeat the outermost pixel.
__device__ float4 run(const float4 *row,int w,int a,int b){
    float4 edge=make_float4(0,0,0,0);
    if(a<0){
        edge=mul4(row[0],float(min(b+1,0)-a)); a=0;
    }
    if(b>=w){
        edge=add4(edge,mul4(one(row,w-1),float(b-max(w,a)+1))); b=w-1;
    }
    if(b<a)return edge;
    float4 result=row[b];
    if((a>>7)!=(b>>7)) result=add4(result,row[a|127]);
    if(a&127) result=sub4(result,row[a-1]);
    return add4(result,edge);
}
extern "C" __global__ void aperture(const float4 *sums, unsigned char *pixels,
    int w,int h,int stride,int bits,int linear,const Span *spans,int count,unsigned int *reject,
    int x0,int y0,int width,int height){
    int x=blockIdx.x*blockDim.x+threadIdx.x,y=blockIdx.y*blockDim.y+threadIdx.y;
    if(x>=width||y>=height||*reject)return;
    float4 v=make_float4(0,0,0,0);
    for(int i=0;i<count;++i){
        Span s=spans[i];
        const float4 *row=sums+w*min(h-1,max(0,y0+y+s.dy));
        v=add4(v,mul4(run(row,w,x0+x+s.first,x0+x+s.last),s.weight));
    }
    float factor=1.f/fmaxf(v.w,1e-7f);
    float r=__saturatef(v.x*factor),g=__saturatef(v.y*factor),b=__saturatef(v.z*factor);
    if(linear!=1){r=display(r,linear);g=display(g,linear);b=display(b,linear);}
    unsigned char *row=pixels+y*stride;
    if(bits==16) ((ushort4*)row)[x]=make_ushort4(32768,__float2uint_rn(r*32768.f),__float2uint_rn(g*32768.f),__float2uint_rn(b*32768.f));
    else ((uchar4*)row)[x]=make_uchar4(255,__float2uint_rn(r*255.f),__float2uint_rn(g*255.f),__float2uint_rn(b*255.f));
}
