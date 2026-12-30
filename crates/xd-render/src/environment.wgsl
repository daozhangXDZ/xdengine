// Analytic sky, finite cloud slab and a band-limited deep-water wave field.
// The filmic fit and output transfer happen only after these linear contributions.
override outdoors:bool=false;
fn noise3(q:vec3f)->f32 {
    let cell=vec3i(floor(q));
    let f=fract(q);
    let t=f*f*(3.-2.*f);
    let cell_hash=dot(cell,vec3i(1,157,113));
    var v=vec4u(u32(cell_hash))+vec4u(0,157,113,270);
    var u=v+1u;
    v=((v^(v>>vec4u(16u)))*0x7feb352du);
    u=((u^(u>>vec4u(16u)))*0x7feb352du);
    let a=vec4f(((v^(v>>vec4u(15u)))*0x846ca68bu)>>vec4u(8u))/16777216.;
    let b=vec4f(((u^(u>>vec4u(15u)))*0x846ca68bu)>>vec4u(8u))/16777216.;
    let pair=mix(a,b,t.x);
    // Hash lanes are (y0z0, y1z0, y0z1, y1z1). Interpolate Z first.
    let column=mix(pair.xy,pair.zw,t.z);
    return mix(column.x,column.y,t.y);
}
fn solar_tint()->vec3f {
    return mix(vec3f(1.,0.36,0.105),vec3f(1.,0.965,0.9),smoothstep(0.02,0.48,frame.sun_power.y));
}
fn daylight()->f32 {return frame.sun_power.w*smoothstep(-0.07,0.09,frame.sun_power.y);}
fn air(ray:vec3f)->vec3f {
    let h=clamp(ray.y,0.,1.);
    let forward=max(0.,dot(ray,frame.sun_power.xyz));
    let low=1.-smoothstep(0.01,0.36,frame.sun_power.y);
    let tint=solar_tint();
    let scatter=mix(vec3f(0.045,0.135,0.305),vec3f(0.025,0.043,0.14),low);
    let horizon=mix(vec3f(0.43,0.57,0.69),vec3f(0.70,0.29,0.155),low);
    let radiance=mix(scatter,horizon,exp(-5.2*h))+
          tint*(0.13*pow(forward,6.)+0.65*pow(forward,82.)+2.7*pow(forward,720.));
    return vec3f(0.006,0.012,0.031)+radiance*daylight()*0.48;
}
fn haze(source:vec3f,ray:vec3f,distance:f32)->vec3f {
    return mix(air(ray),source,exp(-frame.weather.z*distance));
}
// Suppress octaves below the ray integration interval. Replacing them
// with their mean keeps the density threshold stable at low elevation.
fn cloud(p:vec3f,weights:vec4f)->f32 {
    let q=(p+vec3f(frame.weather.x*2.2,0.,frame.weather.x*0.67))*0.008;
    var n=0.5+(noise3(q)-0.5)*weights.x;
    if weights.y>0. {n+=(noise3(q*2.03)-0.5)*weights.y;}
    if weights.z>0. {n+=(noise3(q*4.13)-0.5)*weights.z;}
    if weights.w>0. {n+=(noise3(q*8.25)-0.5)*weights.w;}
    let edge=smoothstep(130.,155.,p.y)*(1.-smoothstep(192.,225.,p.y));
    return max(0.,n-0.89+frame.weather.y*0.66)*edge;
}
fn sky_radiance(origin:vec3f,ray:vec3f)->vec3f {
    let towards=max(0.,dot(ray,frame.sun_power.xyz));
    var light=air(ray)+solar_tint()*daylight()*140.*smoothstep(0.999983,0.999994,towards);
    let count=i32(frame.weather.w);
    if count==0 || frame.weather.y==0. || ray.y<=0.015 || origin.y>=225. {return light;}
    let start=max(0.,(130.-origin.y)/ray.y);
    let stop=(225.-origin.y)/ray.y;
    let step=(stop-start)/f32(count);
    // Fix the sampling shells in distance, not height. Adjacent rays near the
    // horizon then share the same shells instead of jumping along a cloud sheet.
    // The density vanishes smoothly at both ends of the integration interval.
    var distance_to_sample=start+step*0.5;
    var ratio=1.;
    var log_step=0.;
    if count>=5 && origin.y<110. {
        log_step=log((225.-origin.y)/(130.-origin.y))/f32(count);
        ratio=exp(log_step);
        distance_to_sample=exp(ceil(log(start)/log_step)*log_step);
    }
    let span=step*0.008*vec4f(1.,2.03,4.13,8.25);
    let weights=vec4f(0.58,0.26,0.12,0.04)*(1.-smoothstep(vec4f(0.23),vec4f(0.98),span));
    var sum=vec3f(0.);
    var trans=1.;
    for(var j=0;j<count;j++){
        let p=origin+ray*distance_to_sample;
        let ds=select(step,distance_to_sample*log_step,log_step>0.);
        distance_to_sample=select(distance_to_sample+step,distance_to_sample*ratio,log_step>0.);
        let density=cloud(p,weights);
        if density>0. {
            let sunlight=exp(-5.*cloud(p+frame.sun_power.xyz*20.,weights)-3.*cloud(p+frame.sun_power.xyz*54.,weights));
            let scatter=vec3f(0.062,0.082,0.132)+solar_tint()*sunlight*(0.31+1.47*pow(towards,14.));
            let weight=exp(-density*ds*0.069);
            sum+=trans*(1.-weight)*scatter*(daylight()+0.02);
            trans*=weight;
            if trans<0.004 {break;}
        }
    }
    return mix(light,sum+trans*light,smoothstep(0.015,0.13,ray.y));
}
// Height plus partial derivatives. Same six coefficients as Environment::height.
fn wave(xz:vec2f)->vec3f {
    var value=vec3f(frame.ocean.z,0.,0.);
    for(var i=0;i<6;i++){
        let w=frame.waves[i];
        let phase=dot(w.xy,xz)+w.w;
        value+=w.z*vec3f(sin(phase),cos(phase)*w.xy);
    }
    return value;
}
// Unpolarized air-to-water interface. Return reflectance and the cosine
// inside water, so attenuation and reflection use the same refracted angle.
fn water_interface(mu:f32)->vec2f {
    let eta=1.333;
    let c=saturate(mu);
    let ct=sqrt(1.-(1.-c*c)/(eta*eta));
    let rs=(c-eta*ct)/(c+eta*ct);
    let rp=(eta*c-ct)/(eta*c+ct);
    return vec2f(0.5*(rs*rs+rp*rp),ct);
}
fn landscape(eye:vec3f,ray:vec3f)->vec3f {
    if frame.ocean.y==0. || ray.y>=-0.0001 || eye.y<=frame.ocean.z {
        return sky_radiance(eye,ray);
    }
    // Intersect the height field iteratively, with a flat horizon in the far field.
    var t=(frame.ocean.z-eye.y)/ray.y;
    let detail=1.-smoothstep(35.,180.,t);
    var field=wave(eye.xz+t*ray.xz);
    for(var k=0;k<5;k++){
        let slope=ray.y-dot(field.yz,ray.xz);
        let delta=clamp((eye.y+ray.y*t-field.x)/min(-0.08,slope),-0.6,0.6);
        t=max(0.,t-detail*delta);
        field=wave(eye.xz+t*ray.xz);
    }
    let p=eye+t*ray;
    var slope=field.yz;
    let ripple=vec3f(p.x*1.9,p.z*2.6,frame.weather.x*1.9);
    slope+=frame.ocean.w*detail*0.28*(vec2f(noise3(ripple),noise3(ripple+vec3f(30.57,19.,12.)))-0.5);
    let n=normalize(vec3f(-slope.x,1.,-slope.y));
    let v=max(0.,-dot(ray,n));
    let boundary=water_interface(v);
    let r=reflect(ray,n);
    let reflection=air(r);
    let path=4.5/boundary.y;
    let body=vec3f(0.13,0.26,0.28)*exp(-frame.absorption.rgb*path)*(0.2+daylight()*0.3);
    let rough=mix(0.23,0.123,detail);
    let nl=max(dot(n,frame.sun_power.xyz),0.);
    let half_vector=frame.sun_power.xyz-ray;
    let h=half_vector*inverseSqrt(max(1e-8,dot(half_vector,half_vector)));
    let specular=ggx(saturate(dot(h,n)),max(v,0.005),nl,rough)*nl;
    let sun=solar_tint()*daylight()*specular*visibility(p,n);
    let direct_f=water_interface(dot(h,-ray)).x;
    return haze(mix(body,reflection,boundary.x)+sun*direct_f,ray,t);
}
@fragment fn atmosphere(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let clip=pixel.xy/frame.view.xy*vec2f(2.,-2.)+vec2f(-1.,1.);
    let q=frame.inv_projection*vec4f(clip,0.,1.);
    let ray=normalize(q.xyz);
    let color=landscape(frame.eye_ev.xyz,ray);
    return vec4f(select(vec3f(0.),min(vec3f(65000.),color),frame.info.x==0.),0.);
}
