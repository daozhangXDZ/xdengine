// The frame's weather/ocean lanes are shared by mutually exclusive sky models.
struct Occluder {origin:vec4f, extent:vec4f, tint:vec4f}
struct Harmonics { c:array<vec4f,9>, shapes:array<Occluder,32> }
@group(0) @binding(16) var specular_map:texture_cube<f32>;
@group(0) @binding(17) var radiance_sampler:sampler;
@group(0) @binding(18) var<uniform> diffuse_sh:Harmonics;
@group(0) @binding(19) var cosine_map:texture_cube<f32>;

fn to_environment(w:vec3f)->vec3f {
    let c=frame.weather.x;
    let s=frame.weather.y;
    return vec3f(c*w.x-s*w.z,w.y,s*w.x+c*w.z);
}
fn cosine_mean(d:vec3f)->vec3f {
    if frame.ocean.y>0. {
        return textureSampleLevel(cosine_map,radiance_sampler,d,0.).rgb;
    }
    return max(vec3f(0.),evaluate_sh(d,diffuse_sh.c));
}
fn evaluate_sh(d:vec3f,a:array<vec4f,9>)->vec3f {
    let color=a[0]+a[1]*d.x+a[2]*d.y+a[3]*d.z+
        a[4]*(d.x*d.y)+a[5]*(d.y*d.z)+a[6]*(d.z*d.x)+
        a[7]*(d.x*d.x-d.y*d.y)+a[8]*(3.*d.z*d.z-1.);
    return color.rgb;
}
@fragment fn panorama_sky(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    if frame.weather.w==0. || frame.info.x!=0. {discard;}
    let clip=pixel.xy/frame.view.xy*vec2f(2.,-2.)+vec2f(-1.,1.);
    let q=frame.inv_projection*vec4f(clip,0.,1.);
    let radiance=textureSampleLevel(specular_map,radiance_sampler,to_environment(normalize(q.xyz)),0.);
    return vec4f(min(vec3f(65000.),radiance.rgb*(frame.weather.z/frame.ocean.w)),0.);
}

struct NearField { visibility:f32, reflected:vec3f }
fn near_field(p:vec3f,n:vec3f,ray:vec3f,uid:u32,rough:f32,incident:vec3f)->NearField {
    var visibility=1.;
    var nearest=1e9;
    var normal=vec3f(0.);
    var hit=0u;
    let inv=1./select(ray,vec3f(1e-8),abs(ray)<vec3f(1e-8));
    for(var index=0u;index<u32(frame.ocean.z);index++){
        if index+1u==uid {continue;}
        let shape=diffuse_sh.shapes[index];
        let delta=shape.origin.xyz-p;
        let r=shape.origin.w;
        if r>0. {
            let distance2=max(1e-10,dot(delta,delta));
            let invd=inverseSqrt(distance2);
            let q=min(1.,r*invd);
            let c=dot(delta,n)*invd;
            // Exact projected sphere above the tangent plane. Smooth the partial cap.
            let half_cap=max(0.,q+c);
            let effective=select(half_cap*half_cap/(4.*max(q,1e-8)),c,c>=q);
            visibility*=1.-saturate(q*q*effective);
            let along=dot(ray,delta);
            let disc=r*r-(distance2-along*along);
            if disc>0. {
                let t=along-sqrt(disc);
                if t>0.0001 && t<nearest {
                    nearest=t;
                    normal=normalize(ray*t-delta);
                    hit=index;
                }
            }
        } else {
            let a=(delta-shape.extent.xyz)*inv;
            let b=(delta+shape.extent.xyz)*inv;
            let lo=min(a,b);
            let hi=max(a,b);
            let t=max(lo.x,max(lo.y,lo.z));
            if t>0.0001 && t<nearest && t<min(hi.x,min(hi.y,hi.z)){
                nearest=t;
                let axis=select(select(2u,1u,lo.y>=lo.z),0u,lo.x>=max(lo.y,lo.z));
                normal=vec3f(0.);
                normal[axis]=select(1.,-1.,ray[axis]>0.);
                hit=index;
            }
        }
    }
    var reflected=incident;
    if nearest<1e9 {
        let obj=diffuse_sh.shapes[hit];
        let tint=obj.tint.rgb;
        let metal=obj.tint.w;
        let r=max(.06,obj.extent.w);
        let f0=mix(vec3f(.04),tint,metal);
        let e=reflectance(f0,clamp(-dot(normal,ray),.001,1.),1.,r);
        let bounced=textureSampleLevel(specular_map,radiance_sampler,to_environment(reflect(ray,normal)),max(r,rough)*frame.ocean.x).rgb;
        let diffuse=cosine_mean(to_environment(normal));
        let energy=(1.-metal)*tint*max(vec3f(0.),1.-e.single-e.multiple)+e.multiple;
        reflected=mix(bounced*e.single+diffuse*energy,incident,smoothstep(.08,.46,rough));
    }
    return NearField(visibility,reflected);
}
