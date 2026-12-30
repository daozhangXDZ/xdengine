// Extended opaque lobes. Defaults are filled in by the scene layer.
// The override is fixed at pipeline creation, not a per-fragment feature switch.
override layered: bool = false;
struct Finish {
    base: vec4f, // dielectric F0, anisotropy, cos and sin of tangent rotation
    coat: vec4f, // intensity, roughness, flake weight, cells/UV
    film: vec4f, // intensity, IOR, thickness in nm, mirror
    velvet: vec4f, // linear sheen tint, perceptual roughness
    cloth: vec4f, // weave, threads/UV, diffusion strength, kernel support in metres
    varnish: vec4f, // optical coat, map present, mask strength, EON roughness
    optics: vec4f, // absorption in inverse millimetres, thickness in mm
    axes: vec4f, // complex rotations scaled by normal strength, top + base
    sheet: vec4f, // normal-incidence optical depth RGB, backlight weight
    kernel: array<vec4f,7>, // RGB weights, distance / support
}
@group(0) @binding(4) var<storage,read> finishes: array<Finish>;
@group(0) @binding(5) var reflected: texture_2d<f32>;
const PI=3.14159265;
fn pow5(x:f32)->f32 { return x*x*x*x*x; }
fn peak(x:vec3f)->f32 { return max(x.x,max(x.y,x.z)); }

// Belcour & Barla 2017, §4. Gaussian fits to CIE sensitivities are evaluated
// with optical path length in micrometres. Normalization folded into the fit.
fn spectrum(opd:f32, offset:vec3f)->vec3f {
    let p=2.*PI*opd;
    let waves=p*vec4f(1.681,1.7953,2.2084,2.2399)+offset.xyzx;
    let decay=exp(-p*p*vec4f(0.0043278,0.0093046,0.0066121,0.0045282));
    let response=vec4f(0.846590,1.000222,1.001122,0.153868)*cos(waves)*decay;
    let xyz=response.xyz+vec3f(response.w,0.,0.);
    return mat3x3f(vec3f(3.240454,-0.969266,0.055643),
                   vec3f(-1.537139,1.876011,-0.204026),
                   vec3f(-0.498531,0.041556,1.057225))*xyz;
}
fn thin_film(f0:vec3f, eta:f32, nm:f32, cosine:f32)->vec3f {
    let inside=sqrt(max(0.,1.-(1.-cosine*cosine)/(eta*eta)));
    let amplitude=(eta-1.)/(eta+1.);
    let top=mix(amplitude*amplitude,1.,pow5(1.-cosine));
    let a=sqrt(min(f0,vec3f(0.9999)));
    let substrate=(1.+a)/(1.-a);
    let b=(substrate-eta)/(substrate+eta);
    let bottom=mix(b*b,vec3f(1.),pow5(1.-inside));
    let bounce=min(vec3f(0.99999),bottom*top);
    let transmitted=(1.-top)*(1.-top)*bottom/(1.-bounce);
    let phase=select(vec3f(PI),vec3f(0.),substrate<vec3f(eta));
    let opd=0.002*eta*nm*inside;
    let ac=sqrt(bounce)*spectrum(opd,phase)+bounce*spectrum(2.*opd,2.*phase);
    return saturate(top+transmitted+2.*(transmitted-(1.-top))*ac);
}
fn fresnel(f0:vec3f, cosine:f32, film:vec4f)->vec3f {
    let plain=mix(f0,vec3f(1.),pow5(1.-cosine));
    if layered && film.x>0. && film.z>0. {
        return mix(plain,thin_film(f0,film.y,film.z,cosine),film.x*smoothstep(0.,4.,film.z));
    }
    return plain;
}

// GGX D * height-correlated Smith visibility. Only the specular term.
fn ggx(nh:f32,nv:f32,nl:f32,r:f32)->f32 {
    let a2=r*r*r*r;
    let q=1.-nh*nh+nh*nh*a2;
    let vis=nl*sqrt(nv*nv*(1.-a2)+a2)+nv*sqrt(nl*nl*(1.-a2)+a2);
    return a2/(PI*q*q)*0.5/max(1e-5,vis);
}
fn brushed(t:vec3f,b:vec3f,n:vec3f,v:vec3f,l:vec3f,h:vec3f,r:f32,s:f32)->f32 {
    let y=r*r;
    let x=mix(y,1.,s*s);
    let basis=transpose(mat3x3f(t,b,n));
    let scale=vec3f(x,y,1.);
    let half_local=(basis*h)/scale;
    let q=dot(half_local,half_local);
    let mask=max(0.,dot(n,l))*length(scale*(basis*v))+
             max(0.001,dot(n,v))*length(scale*(basis*l));
    return 0.5/(PI*x*y*q*q*max(mask,1e-5));
}
// Charlie NDF with Neubelt visibility. The directional albedo fit in the
// environment term is an approximation, not a measured fibre response.
fn charlie(nh:f32,nv:f32,nl:f32,r:f32)->f32 {
    let e=1./max(0.01,r*r);
    let d=(2.+e)*pow(max(0.,1.-nh*nh),0.5*e)/(2.*PI);
    return d/max(1e-4,4.*(nl+nv-nl*nv));
}
fn fibre_albedo(nv:f32,r:f32)->f32 {
    return mix(0.55*pow5(1.-nv),0.32-0.19*nv,r*r);
}
fn cell_random(p:vec2f)->vec3f {
    var h=vec3u(bitcast<vec2u>(vec2i(floor(p))),2027u);
    h=h*1664525u+1013904223u;
    h.x+=h.y*h.z;
    h.y+=h.x*h.z;
    h.z+=h.x*h.y;
    h=h^(h>>vec3u(16u));
    return vec3f(h+h.yzx*h.zxy)/4294967296.;
}

// The sign of sheet.w selects a disjoint use of the sheet/varnish slots.
// optics.xy are the blend weight and the external-interface IOR.
// Eliminate all three paths at pipeline creation for existing scenes.
override specialized_surface: bool = false;
const SKIN = -1.;
const HAIR = -2.;
const CORNEA = -3.;

fn skin_path(tau:vec3f,eta:f32,mu:f32,nv:f32)->vec3f {
    let cosines=vec2f(mu,nv);
    let secants=inverseSqrt(max(vec2f(1e-6),1.-(1.-cosines*cosines)/(eta*eta)));
    return exp(-tau*(secants.x+secants.y));
}

// I0(x) exp(-x) for x >= 0. A convergent power series near zero and
// the asymptotic expansion beyond 8 keep narrow longitudinal lobes finite.
fn scaled_i0(x:f32)->f32 {
    if x>=8. {
        let t=1./x;
        return (1.+t*(0.125+t*(0.0703125+t*(0.07324219+t*0.1121521))))*
               inverseSqrt(2.*PI*x);
    }
    var term=1.;
    var sum=1.;
    for (var k=1; k<=13; k++) {
        term*=0.25*x*x/f32(k*k);
        sum+=term;
    }
    return sum*exp(-x);
}

// d'Eon longitudinal distribution relative to the plane normal to the fibre.
fn hair_longitudinal(si:f32,ci:f32,angle:f32,variance:f32)->f32 {
    let product=ci*abs(cos(angle));
    let exponent=min(0.,product-si*sin(angle)-1.)/variance;
    return scaled_i0(product/variance)*exp(exponent)/(variance*(1.-exp(-2./variance)));
}

fn hair_response(t:vec3f,v:vec3f,l:vec3f,rough:f32,tau:vec3f,paths:vec3f,
                 eta:f32,tilt:f32,scale:f32,source:vec3f,ambient:vec3f)->vec3f {
    let si=clamp(dot(t,l),-1.,1.);
    let so=clamp(dot(t,v),-1.,1.);
    let ci=sqrt(max(0.,1.-si*si));
    let co=sqrt(max(0.,1.-so*so));
    let phi=atan2(dot(t,cross(v,l)),select(dot(v,l)-si*so,1.,ci*co<1e-6));
    let angle=asin(so);
    let beta=clamp(rough,0.12,0.65);
    let spread=0.726*beta+0.812*beta*beta+3.7*pow(beta,20.);
    let variance=spread*spread;
    let longitudinal=vec3f(
        hair_longitudinal(si,ci,angle-2.*tilt,variance),
        hair_longitudinal(si,ci,angle+tilt,0.25*variance),
        hair_longitudinal(si,ci,angle+4.*tilt,4.*variance));
    let ct=sqrt(max(1e-6,1.-so*so/(eta*eta)));
    let reciprocal_eta_prime=co/(eta*ct);
    let norm=1./(scale*tanh(PI/(2.*scale)));
    var result=vec3f(0.);
    // Uniform angles place extra samples at grazing incidence, where the
    // TRT lobe changes rapidly. Average over projected diameter dh/2,
    // h=sin(gamma), with the Jacobian cos(gamma). No tube tessellation term.
    let count=select(32,64,scale<0.1);
    for (var j=0; j<count; j++) {
        let gamma=PI*((f32(j)+0.5)/f32(count)-0.5);
        let h=sin(gamma);
        let projection=cos(gamma);
        let st=h*reciprocal_eta_prime;
        let gt=asin(st);
        let mu=co*projection;
        let mt=sqrt(max(0.,1.-(1.-mu*mu)/(eta*eta)));
        let rs=(mu-eta*mt)/(mu+eta*mt);
        let rp=(eta*mu-mt)/(eta*mu+mt);
        let fr=0.5*(rs*rs+rp*rp);
        let through=exp(-tau*(sqrt(1.-st*st)/ct));
        let tt=(1.-fr)*(1.-fr)*through;
        let trt=tt*fr*through;
        // Normalized logistic on a periodic interval [-pi, pi].
        let delta=(phi+2.*gamma)-vec3f(0.,2.*gt+PI,4.*gt);
        let wrap=delta-2.*PI*round(delta/(2.*PI));
        let e=exp(-abs(wrap)/scale);
        let azimuth=norm*e/((1.+e)*(1.+e));
        let illumination=longitudinal*azimuth;
        result+=projection*(paths.x*fr*(source*illumination.x+ambient)
               +paths.y*tt*(source*illumination.y+ambient)
               +paths.z*trt*(source*illumination.z+ambient));
    }
    return result*(0.5*PI/f32(count));
}

// A fixed Gullstrand-style double spherical interface. Lengths here are mm,
// coordinates are local to the anterior vertex, forward is +Z.
fn iris_sample(uv:vec2f,ux:vec2f,uy:vec2f,view:vec3f,eta:f32,
               pupil:f32,depth:f32)->vec3f {
    let xy=(uv-0.5)*12.;
    let z=sqrt(max(0.,7.7*7.7-dot(xy,xy)));
    let n=vec3f(xy,z)/7.7;
    let t=normalize(vec3f(1.,0.,0.)-n*n.x);
    let local=mat3x3f(t,cross(n,t),n)*view;
    let ray=refract(-local,n,1./eta);
    let p=vec3f(xy,z-7.7);
    let q=p+vec3f(0.,0.,7.3);
    let b=dot(q,ray);
    let disc=b*b-dot(q,q)+6.8*6.8;
    let dark=vec3f(0.003,0.005,0.006);
    if disc<=0. {return dark;}
    let travel=-b-sqrt(disc);
    if travel<=0. {return dark;}
    let hit=p+travel*ray;
    let posterior=normalize(q+travel*ray);
    let outgoing=refract(ray,posterior,eta/1.336);
    if outgoing.z>=-1e-5 || hit.z<=-depth {return dark;}
    let point=hit.xy-outgoing.xy*((depth+hit.z)/outgoing.z);
    let radius=length(point);
    if radius>5.8 {return dark;}
    // Stretch the iris annulus, keeping the limbus fixed. The rest pupil in
    // the base map is 3.6 mm wide. Use explicit gradients in per-material code.
    let stretch=4./(5.8-pupil);
    let rest=select(1.8+(radius-pupil)*stretch,1.8*radius/pupil,radius<pupil);
    let mapped=0.5+point*(rest/(12.*max(1e-6,radius)));
    let grad=clamp(stretch,0.8,2.);
    let color=textureSampleGrad(color_map,surface_sampler,mapped,ux*grad,uy*grad).rgb;
    return mix(color,dark,smoothstep(5.42,5.8,radius));
}
