// BAE works in premultiplied linear or project RGB. Convert at the
// same two quantization boundaries as a staged SmartFX pixel buffer.
struct Params {
    // Visible size and input offset (relative to the texture).
    region: vec4<u32>,
    // Layer origin, alpha convention and AE channel scale.
    raster: vec4<f32>,
    axis: vec4<f32>,
    flags: vec4<f32>,
    first: vec4<f32>,
    last: vec4<f32>,
};
@group(0) @binding(0) var from_layer: texture_2d<f32>;
@group(0) @binding(1) var to_layer: texture_storage_2d<FORMAT, write>;
@group(0) @binding(2) var<uniform> p: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>){
    if any(id.xy >= p.region.xy) { return; }
    let src = textureLoad(from_layer, vec2<i32>(id.xy+p.region.zw), 0);
    let levels=p.raster.w;
    let a=select(round(clamp(src.a,0.,1.)*levels)/levels,1.,p.raster.z==2.);
    var rgb=src.rgb;
    if p.raster.z==0. { rgb=select(vec3(0.),rgb/src.a,src.a>0.); }
    rgb=round(clamp(rgb,vec3(0.),vec3(1.))*levels)/levels;
    let delta=p.raster.xy+vec2<f32>(id.xy)-p.axis.xy;
    let axis=p.axis.zw;
    let length2=dot(axis,axis);
    var t=dot(delta,axis)/length2;
    if p.flags.z==2. { t=sqrt(dot(delta,delta)/length2); }
    if p.flags.z==4. { t=abs(t); }
    if p.flags.y>0. { t=1.-t; }
    let mid=p.flags.x;
    t=clamp(select(0.5+0.5*(t-mid)/(1.-mid),0.5*t/mid,t<mid),0.,1.);
    let g=floor(mix(p.first.rgb,p.last.rgb,t)*levels)/levels;
    var v=g;
    let mode=u32(p.flags.w);
    if mode==3u { v=rgb*g; }
    else if mode==4u { v=rgb+g; }
    else if mode==5u { v=1.-(1.-rgb)*(1.-g); }
    else if mode==6u { v=select(1.-2.*(1.-rgb)*(1.-g),2.*rgb*g,rgb<vec3(0.5)); }
    else if mode==12u { v=max(rgb,g); }
    let result=round(clamp(mix(g,v,a),vec3(0.),vec3(1.))*levels)/levels;
    textureStore(to_layer,vec2<i32>(id.xy),vec4(result*a,a));
}
