// Each tangent-plane perturbation has a separate rotation and amplitude.
fn twist(p: vec2f, axis: vec2f) -> vec2f {
    return axis.x*p + axis.y*vec2f(-p.y,p.x);
}

// Smooth dielectric interface (eta = 1.5), path length inside a plane slab.
fn path_factor(mu:f32) -> f32 {
    return inverseSqrt(1.-(1.-mu*mu)/2.25);
}
fn transmission(mu:f32, view:f32, depth:vec3f, area:f32) -> vec3f {
    let interfaces=0.96*0.96*(1.-pow5(1.-mu))*(1.-pow5(1.-view));
    return mix(vec3f(1.),interfaces*exp(-depth*(path_factor(mu)+path_factor(view))),area);
}

// EON (JCGT 2025). Work with the loss directly so very small r doesn't
// subtract nearly equal albedos. Rationalize (1-s^3)/mu at grazing angles.
const FON_NORM = 0.5-2./(3.*PI);
const FON_MEAN = 2./3.-28./(15.*PI);
fn loss_shape(mu:f32) -> f32 {
    let s=sqrt(max(0.,1.-mu*mu));
    let k=mu*(1.+s*s/(1.+s));
    let g=s*(acos(mu)-s*mu+(2./3.)*(k-1.));
    return max(0.,FON_NORM-g/PI);
}
struct DiffuseResponse {
    directional:vec3f, // BRDF times pi
    hemisphere:vec3f, // directional-hemispherical reflectance
}
fn rough_diffuse(rho:vec3f, r:f32, mu_i:f32, mu_o:f32, lv:f32) -> DiffuseResponse {
    let a=1./(1.+r*FON_NORM);
    let s=lv-mu_i*mu_o;
    let angular=s/select(1.,max(mu_i,mu_o),s>0.);
    let loss=a*r*(FON_NORM-FON_MEAN);
    let outgoing=a*r*loss_shape(mu_o);
    let albedo_ms=rho*rho*(1.-loss)/(1.-rho*loss);
    let ms=albedo_ms*outgoing;
    return DiffuseResponse(rho*a*(1.+r*angular)+ms*(loss_shape(mu_i)/(FON_NORM-FON_MEAN)),
                           rho*(1.-outgoing)+ms);
}
