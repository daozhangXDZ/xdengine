// One invocation owns one output texel. Frame rendering only reads the finished cubes.
@group(0) @binding(0) var panorama:texture_2d<f32>;
@group(0) @binding(1) var linear_wrap:sampler;
@group(0) @binding(2) var output_cube:texture_storage_2d_array<rgba16float,write>;
@group(0) @binding(3) var<uniform> settings:vec4f; // roughness, samples, diffuse, reserved
const PI=3.141592653589793;

fn cube_dir(face:u32, p:vec2f)->vec3f {
    switch face {
        case 0u: {return vec3f(1.,-p.y,-p.x);}
        case 1u: {return vec3f(-1.,-p.y,p.x);}
        case 2u: {return vec3f(p.x,1.,p.y);}
        case 3u: {return vec3f(p.x,-1.,-p.y);}
        case 4u: {return vec3f(p.x,-p.y,1.);}
        default: {return vec3f(-p.x,-p.y,-1.);}
    }
}

fn sample_radiance(w:vec3f, area:f32)->vec3f {
    let extent=vec2f(textureDimensions(panorama));
    let radius=length(w.xz);
    let longitude=atan2(w.x,select(w.z,1.,radius<1e-7));
    let uv=vec2f(.5+longitude/(2.*PI),atan2(radius,w.y)/PI);
    let pixel=2.*PI*PI*max(radius,1./extent.y)/(extent.x*extent.y);
    let level=max(0.,.5*log2(max(1.,area/pixel)));
    return textureSampleLevel(panorama,linear_wrap,uv,level).rgb;
}

@compute @workgroup_size(8,8)
fn filter_environment(@builtin(global_invocation_id) pos:vec3u) {
    let size=textureDimensions(output_cube);
    if any(pos.xy>=size){return;}
    let n=normalize(cube_dir(pos.z,(vec2f(pos.xy)+.5)*2./vec2f(size)-1.));
    let rough=settings.x;
    let count=u32(settings.y);
    let cosine=settings.z>0.;
    var radiance=vec3f(0.);
    if count==1u {
        radiance=sample_radiance(n,0.);
    } else {
        let axis=select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(n.y)>.999);
        let t=normalize(cross(axis,n));
        let b=cross(n,t);
        let a2=rough*rough*rough*rough;
        var total=0.;
        for(var j=0u;j<count;j++){
            let u=(f32(j)+.5)/f32(count);
            let phi=2.*PI*f32(reverseBits(j))*2.3283064365386963e-10;
            // With N=V, reflecting about a GGX half vector gives cos(theta_L)=2 NoH²-1.
            let h2=(1.-u)/(1.+(a2-1.)*u);
            let z=select(2.*h2-1.,sqrt(1.-u),cosine);
            if z<=0. {break;}
            let w=n*z+(t*cos(phi)+b*sin(phi))*sqrt(max(0.,1.-z*z));
            let d=1.+(a2-1.)*h2;
            let pdf=select(a2/(4.*PI*d*d),z/PI,cosine);
            // N=V and p(L)=D/4. The white-conductor BRDF times NoL divided
            // by this PDF leaves Smith G1(L), not another Lambertian cosine.
            let smith=2.*z/(z+sqrt(a2+(1.-a2)*z*z));
            let weight=select(smith,1.,cosine);
            radiance+=sample_radiance(w,1./(settings.y*pdf))*weight;
            total+=weight;
        }
        radiance/=total;
    }
    textureStore(output_cube,vec2i(pos.xy),i32(pos.z),vec4f(clamp(radiance,vec3f(0.),vec3f(65504.)),1.));
}
