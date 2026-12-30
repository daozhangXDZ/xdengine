@group(0) @binding(13) var<storage,read> rig:Rig;
@group(0) @binding(14) var<storage,read> bins:array<u32>;
@group(0) @binding(15) var local_depth:texture_depth_2d_array;

fn lamp_shadow(p:vec3f,n:vec3f,light:Lamp)->f32 {
    if light.cone.y<0.{return 1.;}
    var face=u32(light.cone.y);
    if light.axis.w<0. {
        let d=p-light.origin.xyz;
        let a=abs(d);
        let i=select(select(2u,1u,a.y>=a.z),0u,a.x>=max(a.y,a.z));
        face+=2u*i+select(0u,1u,d[i]<0.);
    }
    let q=rig.projections[face]*vec4f(p+n*0.003,1.);
    if q.w<=0. {return 1.;}
    let uv=q.xy/q.w*vec2f(.5,-.5)+.5;
    let z=q.z/q.w;
    if any(uv<vec2f(0.)) || any(uv>vec2f(1.)) || z<=0. || z>1. {return 1.;}
    let half_texel=.5/f32(textureDimensions(local_depth).x);
    let o=vec2f(half_texel);
    let d=z-.000015;
    let k=i32(face);
    return .25*(textureSampleCompareLevel(local_depth,shadow_sampler,uv+o,k,d)+
                textureSampleCompareLevel(local_depth,shadow_sampler,uv-o,k,d)+
                textureSampleCompareLevel(local_depth,shadow_sampler,uv+vec2f(o.x,-o.y),k,d)+
                textureSampleCompareLevel(local_depth,shadow_sampler,uv+vec2f(-o.x,o.y),k,d));
}
fn local_energy(i:Surface,n:vec3f,ng:vec3f,v:vec3f,base:vec3f,metal:f32,rough:f32,f0:vec3f,mode:u32)->vec3f {
    if mode==15u {
        if rig.setup.x==0u {return vec3f(1.);}
        return vec3f(lamp_shadow(i.world,ng,rig.lamps[0]));
    }
    var first=0u;
    var count=rig.setup.x;
    var listed=rig.setup.w>0u;
    var overflow=false;
    if listed {
        let xy=min(vec2u(i.clip.xy)/rig.setup.y,rig.dims.xy-1u);
        let z=z_layer(1./i.clip.w,rig.scale,rig.dims.z);
        first=(xy.x+rig.dims.x*(xy.y+rig.dims.y*z))*(rig.setup.z+1u);
        count=bins[first];
        overflow=count>rig.setup.z;
        listed=!overflow;
    }
    if mode==14u {return vec3f(f32(count),select(0.,1.,overflow),1.);}
    if overflow {count=rig.setup.x;}
    var sum=vec3f(0.);
    let nv=clamp(dot(n,v),.001,1.);
    let normal=select(n,ng,mode==16u);
    for(var j=0u;j<count;j++){
        var k=j;
        if listed {k=bins[first+1u+j];}
        let light=rig.lamps[k];
        let delta=light.origin.xyz-i.world;
        let d2=dot(delta,delta);
        let limit=light.origin.w;
        if d2>=limit*limit || d2<=1e-12 || light.energy.w<=0. {continue;}
        let distance=sqrt(d2);
        let l=delta/distance;
        let nl=saturate(dot(normal,l));
        if nl<=0. {continue;}
        var window=1.-smoothstep(.8*limit,limit,distance);
        if light.axis.w>=0. {
            window*=smoothstep(light.axis.w,light.cone.x,dot(-l,light.axis.xyz));
        }
        if window<=0. {continue;}
        let visibility=lamp_shadow(i.world,ng,light);
        let e=light.energy.rgb*(light.energy.w*nl*window*visibility/max(.0001,d2));
        if mode==16u {
            // Lux on a neutral receiver, independent of the surface BRDF.
            sum+=vec3f(dot(e,vec3f(.2126,.7152,.0722)));
            continue;
        }
        let h=(l+v)*inverseSqrt(max(1e-12,dot(l+v,l+v)));
        let f=f0+(1.-f0)*pow5(1.-saturate(dot(v,h)));
        let spec=f*ggx(saturate(dot(n,h)),nv,nl,rough);
        sum+=e*(spec+(1.-metal)*base*(1.-f)/PI);
    }
    return min(sum,vec3f(65000.));
}
