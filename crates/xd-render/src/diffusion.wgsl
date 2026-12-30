// Separable, depth-aware, per-profile screen-space diffusion. Unscattered
// light (including specular) is kept in a separate HDR buffer until the end.
@group(0) @binding(6) var guide: texture_multisampled_2d<f32>;
@group(0) @binding(7) var incident: texture_2d<f32>;
// Never average profile indices. A 2:2 mix of 1 and 3 must not become 2.
fn same_profile(p:vec2i,id:f32)->bool {
    return textureLoad(guide,p,0).a==id && textureLoad(guide,p,1).a==id &&
           textureLoad(guide,p,2).a==id && textureLoad(guide,p,3).a==id;
}
fn diffuse_axis(p:vec2i,axis:vec2i)->vec4f {
    let id=textureLoad(guide,p,0).a;
    let center=textureLoad(incident,p,0);
    if center.a<=0. || id==0. || !same_profile(p,id) {return center;}
    let slot=u32(id);
    let support=finishes[slot].cloth.w;
    let radius=min(80.,support*frame.extra.z/center.a);
    if radius<0.5 {return center;}
    let end=vec2i(textureDimensions(guide))-1;
    var sum=finishes[slot].kernel[0].rgb*center.rgb;
    for (var j=1u;j<7u;j++) {
        let bin=finishes[slot].kernel[j];
        let offset=axis*i32(round(radius*bin.w));
        for(var side=-1;side<=1;side+=2) {
            let q=clamp(p+side*offset,vec2i(0),end);
            let neighbor=textureLoad(incident,q,0);
            let dz=abs(neighbor.a-center.a);
            let depth=1.-smoothstep(0.15*support,support,dz);
            let valid=same_profile(q,id);
            sum+=bin.rgb*mix(center.rgb,neighbor.rgb,select(0.,depth,valid));
        }
    }
    return vec4f(sum,center.a);
}
@fragment fn horizontal(@builtin(position) coord:vec4f)->@location(0) vec4f {
    return diffuse_axis(vec2i(coord.xy),vec2i(1,0));
}
@fragment fn vertical(@builtin(position) coord:vec4f)->@location(0) vec4f {
    let p=vec2i(coord.xy);
    let other=0.25*(textureLoad(guide,p,0).rgb+textureLoad(guide,p,1).rgb+
                    textureLoad(guide,p,2).rgb+textureLoad(guide,p,3).rgb);
    return vec4f(other+diffuse_axis(p,vec2i(0,1)).rgb,1.);
}
