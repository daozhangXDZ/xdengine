// Kulla–Conty directional albedo with the two-bounce Fresnel correction
// from Hill 2018, "A Multi-Faceted Exploration", part 2.
override integrated_ggx:bool=false;
@group(0) @binding(8) var<storage,read> ggx_lut:array<vec4f>;

fn directional(mu:f32,rough:f32)->vec3f {
    let xy=vec2f(sqrt(clamp(mu,0.001,1.)),rough)*48.;
    let ij=min(vec2u(xy),vec2u(47));
    let f=xy-vec2f(ij);
    let k=ij.x+ij.y*49u;
    return mix(mix(ggx_lut[k],ggx_lut[k+1u],f.x),
               mix(ggx_lut[k+49u],ggx_lut[k+50u],f.x),f.y).xyz;
}
struct Energy {
    single: vec3f,
    multiple: vec3f,
    brdf: vec3f,
}
fn reflectance(f0:vec3f,nv:f32,nl:f32,rough:f32)->Energy {
    let lut=directional(nv,rough);
    let single=f0*(lut.x-lut.y)+lut.y;
    let avg=lut.z;
    var extra=vec3f(0.);
    var brdf=vec3f(0.);
    if frame.style.x>0. {
        let fav=f0+(1.-f0)/21.;
        let tint=fav*fav*avg/(1.-fav*(1.-avg));
        extra=tint*(1.-lut.x);
        brdf=extra*(1.-directional(nl,rough).x)/(PI*max(1.-avg,1e-5));
    }
    return Energy(single,extra,brdf);
}
