// Forward opaque material pass, cached directional shadow and linear HDR resolve.
struct Frame {
    view_projection: mat4x4f,
    sun_projection: mat4x4f,
    eye_ev: vec4f,
    sun_power: vec4f,
    info: vec4f, // debug channel, camera distance, shadow texel size, world-space bias
    extra: vec4f, // reflection pass, clip height, vertical focal length in pixels, reserved
    proxies: array<vec4f,8>,
    style: vec4f, // GGX: multi, furnace. Illustration: cel, bands, hatch, frequency
    cool: vec4f,
    warm: vec4f,
    ink: vec4f, // ink RGB, screen radius
    previous: mat4x4f,
    view: vec4f, // size, history weight, prior pose valid
    inv_projection:mat4x4f,
    weather:vec4f,
    ocean:vec4f,
    absorption:vec4f,
    waves:array<vec4f,6>,

}
@group(0) @binding(0) var<uniform> frame: Frame;
const use_ibl=false;
const irradiance_mode=17u;
const ibl_diffuse_mode=18u;
const ibl_specular_mode=19u;
fn environment_channel(mode:u32)->bool {
    return mode==irradiance_mode || mode==ibl_diffuse_mode || mode==ibl_specular_mode;
}
// IBL_DEFINITIONS
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(1) @binding(0) var color_map: texture_2d<f32>;
@group(1) @binding(1) var mr_map: texture_2d<f32>;
@group(1) @binding(2) var normal_map: texture_2d<f32>;
@group(1) @binding(4) var varnish_map: texture_2d<f32>;
@group(1) @binding(3) var surface_sampler: sampler;
@group(1) @binding(5) var mr_sampler: sampler;
@group(1) @binding(6) var normal_sampler: sampler;
@group(1) @binding(7) var varnish_sampler: sampler;

struct Input {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tangent: vec4f,
    @location(4) m0: vec4f, @location(5) m1: vec4f,
    @location(6) m2: vec4f, @location(7) m3: vec4f,
    @location(8) n0: vec4f, @location(9) n1: vec4f, @location(10) n2: vec4f,
    @location(11) color_metal: vec4f,
    @location(12) params: vec4f, // roughness, normal scale, signed ID (negative unlit), double sided
    @location(13) prev_x:vec4f, @location(14) prev_y:vec4f, @location(15) prev_z:vec4f,
}
struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tangent: vec4f,
    @location(4) color_metal: vec4f,
    @location(5) params: vec4f,
    @location(6) @interpolate(flat) instance: vec3f, // handedness, finish, proxy depth
    @location(7) local: vec3f,
    @location(8) last:vec4f,
}
@vertex fn shadow(v: Input) -> @builtin(position) vec4f {
    return frame.sun_projection * mat4x4f(v.m0,v.m1,v.m2,v.m3) * vec4f(v.position,1.);
}
@vertex fn geometry(v: Input) -> Surface {
    let m = mat4x4f(v.m0,v.m1,v.m2,v.m3);
    let p = m * vec4f(v.position,1.);
    let n = normalize(mat3x3f(v.n0.xyz,v.n1.xyz,v.n2.xyz) * v.normal);
    let t = (m * vec4f(v.tangent.xyz,0.)).xyz;
    // The two broad faces of a box stand in for a sheet. Its rim is opaque.
    var depth = v.n2.w;
    if depth > 0. && 2.*abs(dot(v.normal,vec3f(v.m0.x,v.m1.y,v.m2.z))) > depth {
        depth = -1.;
    }
    let local=vec4f(v.position,1.);
    let old=vec4f(dot(v.prev_x,local),dot(v.prev_y,local),dot(v.prev_z,local),1.);
    return Surface(frame.view_projection*p,p.xyz,n,v.uv,vec4f(t,v.tangent.w*v.n0.w),
                   v.color_metal,v.params,vec3f(v.n0.w,v.n1.w,depth),v.position,frame.previous*old);
}
fn visibility(p: vec3f, n: vec3f) -> f32 {
    let q = frame.sun_projection * vec4f(p+n*frame.info.w,1.);
    let uv = q.xy * vec2f(0.5,-0.5) + 0.5;
    let d = q.z - 0.00008;
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) || d<0. || d>1. { return 1.; }
    let a = frame.info.z * vec2f(0.43,1.13);
    let b = vec2f(-a.y,a.x);
    return 0.25 * (
        textureSampleCompareLevel(shadow_map,shadow_sampler,uv+a,d) +
        textureSampleCompareLevel(shadow_map,shadow_sampler,uv-a,d) +
        textureSampleCompareLevel(shadow_map,shadow_sampler,uv+b,d) +
        textureSampleCompareLevel(shadow_map,shadow_sampler,uv-b,d));
}

// Analytic light cards with roughness-dependent lobes. No secondary rays.
fn studio(r: vec3f, rough: f32) -> vec3f {
    let blur = rough*rough;
    let band = 0.038+blur*1.6;
    let horizon = smoothstep(-band,band,r.y+0.13);
    let base = mix(vec3f(0.29,0.24,0.21)*(1.5+r.y), vec3f(0.14,0.23,0.32) + max(r.y,0.)*0.54, horizon);
    let key = max(abs(dot(r,normalize(vec3f(0.52,0.,0.85))))-0.39,abs(r.y-0.49)-0.29);
    let rim = max(abs(dot(r,normalize(vec3f(-0.61,0.,0.79))))-0.095,abs(r.y-0.24)-0.47);
    let cards = (1.-smoothstep(-band,band,key))*4.5*smoothstep(0.,0.55,-r.x)
              + (1.-smoothstep(-band,band,rim))*2.6*smoothstep(0.,0.55,r.z);
    return base + vec3f(1.,0.97,0.91)*cards/(1.+14.*blur);
}
struct Split {
    @location(0) surface: vec4f,
    @location(1) scatter: vec4f,
}
fn opaque(c:vec3f)->Split {return Split(vec4f(c,0.),vec4f(0.));}
// LOCAL_DEFINITIONS
fn evaluate(i:Surface,front:bool)->Split {
    let rgba=textureSample(color_map,surface_sampler,i.uv);
    var base = i.color_metal.rgb * rgba.rgb;
    let mr = textureSample(mr_map,mr_sampler,i.uv).gb;
    let normal_texel = textureSample(normal_map,normal_sampler,i.uv).xyz*2.-1.;
    let rough = clamp(mr.x*i.params.x,0.06,1.);
    let metal = mr.y*i.color_metal.w;
    let mirrored=frame.extra.x>0.;
    let back = (front != mirrored) != (i.instance.x > 0.);
    let dx = dpdx(i.world);
    let dy = dpdy(i.world);
    let ux = dpdx(i.uv);
    let uy = dpdy(i.uv);
    var pen=vec2f(0.);
    var pen_width=vec2f(0.);
    if illustrated {
        pen=vec2f(dot(i.local,vec3f(0.79,0.56,0.25)),dot(i.local,vec3f(-0.36,0.8,0.48)))*frame.style.w;
        pen_width=fwidth(pen);
    }
    if i.instance.z<=-2. && i.instance.z> -5. && rgba.a< -i.instance.z-2. {discard;}
    if mirrored && i.world.y<=frame.extra.y+0.0001 { discard; }
    if back && i.params.w<0.5 { discard; }
    let ng = normalize(i.normal);
    let slot=u32(i.instance.y);
    let active_layer=layered && slot!=0u;
    var mat=finishes[0];
    if active_layer {mat=finishes[slot];}
    let coated=active_layer && mat.varnish.x>0.;
    let mapped=coated && mat.varnish.y>0.;
    var layer_texel=vec4f(0.5,0.5,1.,1.);
    if mapped {
        layer_texel=textureSampleGrad(varnish_map,varnish_sampler,i.uv,ux,uy);
    }
    let masks=mix(vec2f(1.),layer_texel.ba,mat.varnish.z);
    let area=mat.coat.x*masks.x;
    let thickness=mat.optics.w*masks.y;
    var nc=ng;
    var n = ng;
    if i.params.y != 0. || mapped {
        // Use authored tangents first. UV derivatives handle missing tangents and mirrored islands.
        let det = ux.x*uy.y-ux.y*uy.x;
        let t = select((dx*uy.y-dy*ux.y)*sign(det),i.tangent.xyz,abs(i.tangent.w)>0.5);
        let t0 = t-ng*dot(t,ng);
        if dot(t0,t0)>1e-16 {
            let tangent = normalize(t0);
            let cross_b = cross(ng,tangent);
            let hand = select(sign(dot(cross_b,(dy*ux.x-dx*uy.x)*sign(det))),i.tangent.w,abs(i.tangent.w)>0.5);
            if i.params.y != 0. {
                let xy=twist(normal_texel.xy,mat.axes.zw)*i.params.y;
                let q=ng*normal_texel.z+xy.x*tangent+xy.y*cross_b*hand;
                if dot(q,q)>1e-12 {n=normalize(q);}
            }
            if mapped {
                let raw=layer_texel.rg*2.-1.;
                let xy=twist(raw,mat.axes.xy);
                let z=sqrt(max(1e-6,1.-dot(raw,raw)));
                nc=normalize(ng*z+tangent*xy.x+cross_b*hand*xy.y);
            }
        }
    }
    n = select(n,-n,back);
    nc=select(nc,-nc,back);
    let mode = u32(frame.info.x);
    var t=vec3f(1.,0.,0.);
    var b=vec3f(0.,0.,1.);
    let footprint=max(length(ux),length(uy));
    let strength=mat.base.y;
    let special=specialized_surface && active_layer && mat.optics.x>0.;
    let hair=special && mat.sheet.w==HAIR;
    let skin=special && mat.sheet.w==SKIN;
    let eye=special && mat.sheet.w==CORNEA;
    if active_layer && (strength>0. || mat.cloth.x>0. || mat.coat.z>0. || hair || eye) {
        let det=ux.x*uy.y-ux.y*uy.x;
        let raw=select((dx*uy.y-dy*ux.y)*sign(det),i.tangent.xyz,abs(i.tangent.w)>0.5);
        var axis=raw-n*dot(n,raw);
        if dot(axis,axis)<1e-12 {
            axis=cross(n,select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(n.y)>0.95));
        }
        t=normalize(axis);
        let hand=select(select(-1.,1.,dot(cross(ng,t),(dy*ux.x-dx*uy.x)*sign(det))>=0.),
                        i.tangent.w,abs(i.tangent.w)>0.5);
        b=cross(n,t)*hand;
        t=t*mat.base.z+b*mat.base.w;
        b=cross(n,t)*hand;
        if mat.cloth.x>0. {
            let uv=i.uv*mat.cloth.y;
            let cover=mat.cloth.x*(1.-smoothstep(0.19,0.68,footprint*mat.cloth.y));
            let warp=fract(0.5*(floor(uv.x)+floor(uv.y)))<0.25;
            let across=select(fract(uv.x),fract(uv.y),warp);
            let ridge=sin(PI*across);
            let axis_w=select(t,b,warp);
            n=normalize(n-0.68*cover*axis_w*cos(PI*across));
            base*=mix(1.,mix(0.47,1.,ridge)*select(0.79,1.,warp),cover);
            t=normalize(mix(t,select(b,t,warp),cover));
            t=normalize(t-n*dot(n,t));
            b=cross(n,t);
        }
    }
    if outdoors && frame.ocean.y>0. && i.world.y < wave(i.world.xz).x {discard;}
    // PROBE_WEIGHT
    if mode==10u {
        let uid=u32(abs(i.params.z));
        return opaque(vec3f(f32(uid&255u),f32(uid>>8u),1.));
    }
    if mode==11u {return opaque(vec3f(screen_motion(i),1.));}
    if mode==12u {return opaque(vec3f(min(65000.,1./i.clip.w)));}
    let v=normalize(frame.eye_ev.xyz-i.world);
    if eye && !back && (mode<=2u || mode==9u) {
        let view=transpose(mat3x3f(t,b,n))*v;
        let iris=iris_sample(i.uv,ux,uy,view,mat.optics.y,mat.sheet.x,mat.sheet.y);
        base=mix(base,i.color_metal.rgb*iris,mat.optics.x);
    }
    if mode==2u {return opaque(base);}
    if mode==3u {return opaque(n*0.5+0.5);}
    if mode==4u {return opaque(vec3f(rough));}
    if mode==5u {return opaque(vec3f(clamp(1.5 - 1./(i.clip.w*frame.info.y),0.,1.)));}
    if mode==6u {return opaque(nc*0.5+0.5);}
    if mode==7u {return opaque(vec3f(area));}
    if mode==8u {return opaque(vec3f(thickness));}
    if i.params.z<0. {
        if use_ibl && mode==0u {return opaque(base/frame.ocean.w);}
        return opaque(select(base,vec3f(0.),mode==9u || mode>=14u));
    }
    let l=frame.sun_power.xyz;
    let h=(l+v)*inverseSqrt(max(1e-12,dot(l+v,l+v)));
    let nl=max(dot(n,l),0.);
    let nv=clamp(dot(n,v),0.001,1.);
    let cl=saturate(dot(nc,l));
    let cv=saturate(dot(nc,v));
    var response=DiffuseResponse(base,base);
    if active_layer && mat.varnish.w>0. && metal<1. {
        response=rough_diffuse(base,mat.varnish.w,min(nl,1.),nv,dot(l,v));
    }
    if mode==9u {return opaque((1.-metal)*response.hemisphere);}
    let nh=saturate(dot(n,h));
    let vh=saturate(dot(v,h));
    let f0=mix(vec3f(mat.base.x),base,metal);
    // LOCAL_PROBE
    if mode==14u {return opaque(vec3f(0.,0.,1.));}
    if mode==15u {return opaque(vec3f(1.));}
    if mode==16u {return opaque(vec3f(0.));}
    let f=fresnel(f0,vh,mat.film);
    var d=ggx(nh,nv,nl,rough);
    if skin {
        d=mix(d,ggx(nh,nv,nl,mat.axes.x),mat.optics.x*mat.optics.z);
        let depth=skin_path(mat.sheet.rgb,mat.optics.y,nl,nv);
        response.directional*=mix(vec3f(1.),depth,mat.optics.x);
        if mode==0u {
            let hemi=skin_path(mat.sheet.rgb,mat.optics.y,2./3.,nv);
            response.hemisphere*=mix(vec3f(1.),hemi,mat.optics.x);
        }
    }
    if active_layer && strength>0. { d=brushed(t,b,n,v,l,h,rough,strength); }
    var key=frame.sun_power.w*vec3f(1.,0.92,0.83);
    if outdoors {key=solar_tint()*daylight();}
    var shadow=0.;
    if nl>0. || (coated && area*cl>0.) {shadow=visibility(i.world,ng);}
    if illustrated && (mode==0u || mode==13u) {
        let pigment=illustrate(base,dot(n,l),nh,rough,metal,shadow,pen,pen_width);
        return Split(vec4f(pigment,1.),vec4f(n,min(65000.,1./i.clip.w)));
    }
    let light=key*shadow;
    var direct_path=vec3f(1.);
    var ambient_path=vec3f(1.);
    if coated && area>0. {
        let depth=thickness*mat.optics.xyz;
        direct_path=transmission(cl,cv,depth,area);
        // Representative incoming cosine for the analytic studio hemisphere.
        if mode==0u {ambient_path=transmission(2./3.,cv,depth,area);}
    }
    var diffuse=(1.-metal)*response.directional*(1.-f)*(nl/PI)*light;
    if active_layer && mat.film.x>0. && mat.film.z>0. {
        diffuse=(1.-metal)*response.directional*(1.-peak(f))*(nl/PI)*light;
    }
    var spec=f*d*nl*light;
    var energy=Energy(vec3f(0.),vec3f(0.),vec3f(0.));
    if integrated_ggx {
        energy=reflectance(f0,nv,nl,rough);
        if frame.style.y>0. && mode==0u {
            let total=energy.single+energy.multiple;
            return opaque(total+(1.-metal)*base*(1.-total));
        }
        spec+=energy.brdf*nl*light;
    }
    diffuse*=direct_path;
    spec*=direct_path;
    if active_layer && mat.sheet.w>0. && i.instance.z>=0. && nl==0. {
        // Flat unperturbed normal, facing the incident side. Shadow the
        // opposite face of the proxy, independently of optical thickness.
        let mu=saturate(dot(-n,l));
        if mu>0. {
            let incoming=visibility(i.world-n*i.instance.z,-n);
            let interface_t=1.-mat.base.x;
            let weight=mat.sheet.w*interface_t*interface_t*(1.-pow5(1.-mu));
            let through=exp(-mat.sheet.rgb/max(mu,0.001));
            diffuse+=key*base*through*(incoming*mu*weight/PI);
        }
    }
    var ao=1.;
    var sky=vec3f(0.);
    let ray=reflect(-v,n);
    if mode==0u && !use_ibl {
        sky=mix(vec3f(0.19,0.14,0.11),vec3f(0.53,0.62,0.77),0.5+0.5*n.y);
        var env_f=f0+(max(vec3f(1.-rough),f0)-f0)*pow5(1.-nv);
        var attenuation=1.-f0;
        if active_layer && mat.film.x>0. && mat.film.z>0. {
            let film=thin_film(f0,mat.film.y,mat.film.z,nv);
            let blend=mat.film.x*smoothstep(0.,4.,mat.film.z);
            env_f=mix(env_f,film,blend);
            attenuation=mix(attenuation,vec3f(1.-peak(film)),blend);
        }
        var env=studio(ray,rough);
        if outdoors {
            env=air(ray);
            sky=mix(vec3f(0.037,0.058,0.08),air(n)*0.61,0.5+0.5*n.y);
        }
        if active_layer && strength>0. {
            let spread=t*strength*strength*0.55;
            env=(studio(normalize(ray+spread),rough)+studio(normalize(ray-spread),rough)+env)/3.;
        }
        var nearest=1e8;
        for (var k=0; k<8; k+=2) {
            let sphere=frame.proxies[k];
            if sphere.w<=0. {break;}
            let delta=sphere.xyz-i.world;
            let d2=max(dot(delta,delta),0.00001);
            let ratio=sphere.w*sphere.w/d2;
            ao *= 1. - 0.92*clamp(ratio*max(0.,dot(delta,n))*inverseSqrt(d2),0.,1.);
            let dist=dot(delta,ray);
            let miss2=d2-dist*dist;
            if metal>0.2 && dist>0. && dist<nearest && miss2<sphere.w*sphere.w {
                let normal=normalize(dist*ray-delta-ray*sqrt(max(0.,sphere.w*sphere.w-miss2)));
                let proxy=frame.proxies[k+1].rgb*(0.26+max(0.,dot(normal,l))*1.5);
                env=mix(env,proxy,1.-smoothstep(0.08,0.42,rough));
                nearest=dist;
            }
        }
        env*=frame.extra.w;
        sky*=frame.extra.w;
        if skin {
            let r=mat.axes.x;
            let fres=f0+(max(vec3f(1.-r),f0)-f0)*pow5(1.-nv);
            let broad=env*env_f*(1.-0.6*rough);
            let narrow=studio(ray,r)*fres*(1.-0.6*r);
            spec+=mix(broad,narrow,mat.optics.x*mat.optics.z)*ao;
        } else if integrated_ggx {
            spec+=ambient_path*ao*(env*energy.single+sky*energy.multiple);
            attenuation=1.-energy.single-energy.multiple;
        } else {
            spec+=ambient_path*env*env_f*(1.-0.6*rough)*ao;
        }
        diffuse+=ambient_path*(1.-metal)*response.hemisphere*sky*attenuation*ao;
    }
    if hair {
        // Offset towards the incident direction even on a backlit fibre.
        let incident_light=key*visibility(i.world,l);
        let fibre=hair_response(t,v,l,rough,mat.sheet.rgb,mat.kernel[0].rgb,
            mat.optics.y,mat.axes.x,mat.optics.z,incident_light,sky*ao);
        spec=mix(spec,fibre,mat.optics.x);
        diffuse*=1.-mat.optics.x;
    }
    if active_layer && mat.coat.z>0. {
        let cells=i.uv*mat.coat.w;
        let seed=cell_random(cells);
        let amount=mat.coat.z*(1.-smoothstep(0.46,1.25,footprint*mat.coat.w));
        let coverage=amount*smoothstep(0.48,0.64,seed.z)*(1.-smoothstep(0.28,0.54,length(fract(cells)-0.5)));
        let facet=normalize(n+0.8*((seed.x-0.5)*t+(seed.y-0.5)*b));
        let glow=pow(saturate(dot(facet,h)),340.)*light*nl*5.;
        var flake=glow*direct_path;
        if mode==0u {flake+=ambient_path*ao*studio(reflect(-v,facet),0.12);}
        spec=mix(spec,(0.24+base*0.76)*flake,coverage);
        diffuse*=1.-coverage;
    }
    if active_layer && peak(mat.velvet.rgb)>0. {
        let r=mat.velvet.w;
        let energy=fibre_albedo(nv,r);
        let weight=1.-peak(mat.velvet.rgb)*max(energy,fibre_albedo(nl,r));
        diffuse*=weight;
        spec=spec*weight+mat.velvet.rgb*(direct_path*nl*light*charlie(nh,nv,nl,r)+ambient_path*sky*energy*ao);
    }
    if active_layer && area>0. {
        let cr=max(0.065,mat.coat.y);
        let top=area*(0.04+0.96*pow5(1.-vh));
        let outside=area*(0.04+0.96*pow5(1.-cv));
        let weight=select(1.-select(top,outside,mode==0u),1.,coated);
        diffuse*=weight;
        spec=spec*weight+top*ggx(saturate(dot(nc,h)),max(0.001,cv),cl,cr)*cl*light;
        if mode==0u {spec+=outside*studio(reflect(-v,nc),cr)*ao;}
    }
    if mode==0u {
        let falloff=max(0.,1./i.clip.w-frame.info.y);
        let fade=select(1./(1.+0.022*falloff*falloff),1.,outdoors);
        diffuse*=fade;
        spec*=fade;
        if active_layer && mat.film.w>0. && ng.y>0.999 && !mirrored {
            let image=textureLoad(reflected,vec2i(i.clip.xy),0).rgb;
            spec=mix(spec,image,mat.film.w);
            diffuse*=1.-mat.film.w;
        }
    }
    if !environment_channel(mode) {
        // LOCAL_COLOR
    }
    // Preserve the original direct highlight limit in physical units. A
    // brighter environment must never change the direct component.
    spec=min(spec,vec3f(65000.));
    // The legacy distance fade only belongs to the existing lighting. Scale
    // it into the target's units before adding the already scaled IBL terms.
    if use_ibl && mode==0u {
        diffuse/=frame.ocean.w;
        spec/=frame.ocean.w;
    }
    // IBL_CONTRIBUTION
    if use_ibl && mode==0u {return opaque(min(spec+diffuse,vec3f(65000.)));}
    if active_layer && mat.cloth.z>0. && !mirrored {
        // The filter checks all four samples before using the profile ID.
        return Split(vec4f(spec+diffuse*(1.-mat.cloth.z),f32(slot)),
                     vec4f(diffuse*mat.cloth.z,min(65000.,1./i.clip.w)));
    }
    if outdoors && mode==0u {return opaque(haze(spec+diffuse,-v,distance(frame.eye_ev.xyz,i.world)));}
    return opaque(spec+diffuse);
}
@fragment fn shade(i:Surface,@builtin(front_facing) front:bool)->@location(0) vec4f {
    return evaluate(i,front).surface;
}
@fragment fn split_light(i:Surface,@builtin(front_facing) front:bool)->Split {
    return evaluate(i,front);
}

@group(0) @binding(3) var resolved: texture_2d<f32>;
@vertex fn fullscreen(@builtin(vertex_index) id: u32) -> @builtin(position) vec4f {
    let uv=vec2f(f32((id << 1u)&2u), f32(id&2u));
    return vec4f(uv*2.-1.,0.,1.);
}
@fragment fn display(@builtin(position) p: vec4f) -> @location(0) vec4f {
    var x=textureLoad(resolved,vec2i(p.xy),0).rgb;
    if frame.info.x==10. {x=fract((x.x+256.*x.y)*vec3f(0.618,0.381,0.763));}
    if frame.info.x==11. {x=vec3f(x.xy/64.+0.5,x.z*0.25);}
    if frame.info.x==12. {x=vec3f(1./(1.+x.x));}
    if frame.info.x==16. {
        let stops=array<vec3f,5>(vec3f(.013,.006,.064),vec3f(.026,.13,.92),
            vec3f(.018,.69,.48),vec3f(1.,.8,.06),vec3f(1.,.044,.012));
        let scale=clamp(log2(max(.1,x.x))*0.30102999566+1.,0.,4.);
        let j=min(u32(scale),3u);
        x=mix(stops[j],stops[j+1u],scale-f32(j))*saturate(x.x*10.);
    }
    if frame.info.x==14. {
        let t=saturate(log2(1.+x.x)/7.);
        x=select(vec3f(t*t,t,1.-t)*x.z,vec3f(1.,.02,.01),x.y>.0);
    }
    if use_ibl {x*=frame.ocean.w;}
    if frame.info.x < 2. || environment_channel(u32(frame.info.x)) {
        x *= exp2(frame.eye_ev.w);
        x = (x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14);
    }
    x=clamp(x,vec3f(0.),vec3f(1.));
    let codes=select(1.055*pow(x,vec3f(1./2.4))-0.055,12.92*x,x<=vec3f(0.0031308));
    return vec4f(codes,1.);
}

struct Cutout {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) threshold:f32,
}
@vertex fn mask_vertex(v:Input)->Cutout{
    return Cutout(frame.sun_projection*mat4x4f(v.m0,v.m1,v.m2,v.m3)*vec4f(v.position,1.),v.uv,-v.n2.w-2.);
}
@fragment fn mask_shadow(i:Cutout){
    if textureSample(color_map,surface_sampler,i.uv).a < i.threshold {discard;}
}
@fragment fn transparent(i:Surface,@builtin(front_facing) front:bool)->@location(0) vec4f{
    let alpha=saturate((-i.instance.z-5.)*textureSample(color_map,surface_sampler,i.uv).a);
    let color=evaluate(i,front).surface.rgb;
    // Do not mix unrelated motion, identity or depth signals.
    if frame.info.x>=10. && !environment_channel(u32(frame.info.x)) {
        if alpha<0.5 {discard;}
        return vec4f(color,1.);
    }
    return vec4f(color*alpha,alpha);
}
