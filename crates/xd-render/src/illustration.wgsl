// Pigment in scene linear space. Only beauty receives the illustration treatment.
override illustrated:bool=false;

fn stripes(phase:vec2f,footprint:vec2f)->vec2f {
    let d=abs(fract(phase)-0.5);
    let aa=max(vec2f(0.006),footprint*0.5);
    // Converge to mean coverage instead of aliasing when lines become subpixel.
    let lines=1.-smoothstep(vec2f(0.096)-aa,vec2f(0.096)+aa,d);
    return mix(lines,vec2f(0.192),smoothstep(vec2f(0.32),vec2f(0.86),footprint));
}
fn illustrate(base:vec3f,cosine:f32,nh:f32,r:f32,metal:f32,shadow:f32,
              phase:vec2f,fw:vec2f)->vec3f {
    let lit=max(0.,cosine)*shadow;
    let t=saturate(0.5+0.5*(min(cosine,0.)+lit)-0.24*max(0.,cosine-lit));
    let cold=frame.cool.rgb+base*0.26;
    let hot=frame.warm.rgb+base*0.72;
    var pigment=mix(cold,hot,smoothstep(0.13,0.82,t));
    if frame.style.x>0. {
        let levels=frame.style.y-1.;
        let q=levels*saturate(0.22+0.83*lit+0.22*min(cosine,0.));
        let tone=(floor(q)+smoothstep(0.474,0.526,fract(q)))/levels;
        pigment=mix(base*vec3f(0.22,0.25,0.34)+frame.cool.rgb,base*1.15+frame.warm.rgb,tone);
    }
    let stripe=stripes(phase,fw)*vec2f(1.-smoothstep(0.39,0.72,t),1.-smoothstep(0.12,0.4,t));
    let density=(stripe.x+stripe.y-stripe.x*stripe.y)*frame.style.z;
    pigment=mix(pigment,frame.ink.rgb,density);
    let shine=smoothstep(0.994-r*0.061,0.998-r*0.061,nh)*shadow*smoothstep(0.,0.18,lit);
    return pigment+shine*(1.-r)*(0.19+0.58*metal)*vec3f(1.,0.89,0.68);
}

@group(0) @binding(9) var guide_normals:texture_2d<f32>;
fn edge_strength(p:vec2i,a:vec4f,radius:i32)->f32 {
    let hi=vec2i(textureDimensions(guide_normals))-1;
    let axis=vec2i(radius,0);
    let offsets=array<vec2i,4>(axis,-axis,axis.yx,-axis.yx);
    // MSAA resolve stores fractional coverage in surface.a. Normalising
    // by coverage prevents the silhouette from becoming a solid stair step.
    let ca=textureLoad(resolved,p,0).a;
    let na=a/max(0.25,ca);
    var edge=0.;
    for(var k=0;k<4;k++){
        let q=clamp(p+offsets[k],vec2i(0),hi);
        let cb=textureLoad(resolved,q,0).a;
        let nb=textureLoad(guide_normals,q,0)/max(0.25,cb);
        let delta=abs(na.w-nb.w)/max(0.001,max(na.w,nb.w));
        let crease=1.-dot(na.xyz,nb.xyz);
        let line=max(smoothstep(0.015,0.055,delta),smoothstep(0.12,0.48,crease));
        edge=max(edge,max(abs(ca-cb),min(ca,cb)*line));
    }
    // Preserve the apparent width through the SDR shoulder.
    let coverage=max(edge,4.*ca*(1.-ca));
    return 1.-(1.-coverage)*(1.-coverage);
}
fn ink_pixel(pixel:vec4f)->vec4f {
    let p=vec2i(pixel.xy);
    let color=textureLoad(resolved,p,0);
    let width=frame.ink.w;
    if frame.info.x!=0. || width<=0. {return color;}
    let a=textureLoad(guide_normals,p,0);
    let k=i32(width);
    var strength=0.;
    if k>0 {strength=edge_strength(p,a,k);}
    if fract(width)>0. {strength=mix(strength,edge_strength(p,a,k+1),fract(width));}
    return vec4f(mix(color.rgb,frame.ink.rgb,strength),0.);
}
@fragment fn contours(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    return ink_pixel(pixel);
}
fn screen_motion(i:Surface)->vec2f {
    if frame.view.w==0. || i.last.w<0.03 || i.params.w<0. {return vec2f(0.);}
    let old=(i.last.xy/i.last.w*vec2f(0.5,-0.5)+0.5)*frame.view.xy;
    return clamp(i.clip.xy-old,vec2f(-65000.),vec2f(65000.));
}
struct Guided {
    @location(0) pigment:vec4f,
    @location(1) geometry:vec4f,
    @location(2) flow:vec4f,
}
@fragment fn stroke_guides(i:Surface,@builtin(front_facing) front:bool)->Guided {
    let s=evaluate(i,front);
    return Guided(s.surface,s.scatter,vec4f(screen_motion(i),select(clamp(i.last.w,0.,65000.),0.,i.params.w<0.),abs(i.params.z)));
}
@group(0) @binding(10) var flow_map:texture_2d<f32>;
@group(0) @binding(11) var last_flow:texture_2d<f32>;
@group(0) @binding(12) var last_ink:texture_2d<f32>;
@fragment fn reproject(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let p=vec2i(pixel.xy);
    let now=ink_pixel(pixel);
    if frame.info.x!=0. && frame.info.x!=13. {return now;}
    let uv=textureLoad(flow_map,p,0);
    let full=textureLoad(resolved,p,0).w==1. && fract(uv.w)==0.;
    let depth=select(0.,textureLoad(guide_normals,p,0).w,full);
    let previous=vec2f(p)-uv.xy;
    let floor_pos=vec2i(floor(previous));
    var color=vec3f(0.);
    var support=0.;
    let high=vec2i(frame.view.xy)-1;
    if full && frame.view.w>0. && uv.z>=0.03 {
        for(var k=0;k<4;k++){
            let q=floor_pos+vec2i(k%2,k/2);
            if any(q<vec2i(0)) || any(q>high) {continue;}
            let id=textureLoad(last_flow,q,0).w;
            let old=textureLoad(last_ink,q,0);
            if id!=uv.w || abs(old.w-uv.z)>0.008*uv.z {continue;}
            let w=1.-abs(previous-vec2f(q));
            support+=w.x*w.y;
            color+=old.rgb*w.x*w.y;
        }
    }
    if frame.info.x==13. {
        return vec4f(support,select(0.,1.,full),textureLoad(resolved,p,0).w,depth);
    }
    if support<0.25 {return vec4f(now.rgb,depth);}
    var lo=now.rgb;
    var hi=lo;
    for(var k=0;k<9;k++){
        let q=clamp(p+vec2i(k%3,k/3)-1,vec2i(0),high);
        if textureLoad(flow_map,q,0).w==uv.w {
            let c=textureLoad(resolved,q,0).rgb;
            lo=min(lo,c);hi=max(hi,c);
        }
    }
    let prior=clamp(color/support,lo,hi);
    return vec4f(mix(now.rgb,prior,support*frame.view.z),depth);
}
