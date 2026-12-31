// The grid reuses three wave lanes. Weather and IBL are mutually exclusive.
struct ProbeNode {
    position: vec3f,
    flags: u32,
    sh: array<vec4f,9>,
    // SH4_MEMBER
}
@group(0) @binding(20) var<storage,read> probes:array<ProbeNode>;
struct ProbeSample { mean:vec3f, weights:vec3f }

fn blocked(p:vec3f,q:vec3f,mask:u32)->bool {
    let ray=q-p;
    let parallel=abs(ray)<vec3f(1e-8);
    let inv=1./select(ray,vec3f(1.),parallel);
    var todo=mask;
    while todo!=0u {
        let box=diffuse_sh.shapes[firstTrailingBit(todo)];
        todo=todo&(todo-1u);
        let delta=box.origin.xyz-p;
        let half_size=box.extent.xyz;
        if any(parallel & (abs(delta)>=half_size)){continue;}
        let a=(delta-half_size)*inv;
        let b=(delta+half_size)*inv;
        let lo=select(min(a,b),vec3f(-1.),parallel);
        let hi=select(max(a,b),vec3f(2.),parallel);
        if max(max(lo.x,lo.y),max(lo.z,0.)) < min(min(hi.x,hi.y),min(hi.z,1.)){
            return true;
        }
    }
    return false;
}
// Bounded contact correction for moving receivers. Never rebake their motion.
fn sphere_contact(world:vec3f,ray_origin:vec3f,n:vec3f,uid:u32)->f32 {
    if frame.waves[3].x==0. {return 1.;}
    let walls=(1u<<u32(frame.waves[3].y))-1u;
    var visibility=1.;
    for(var j=0u;j<4u;j++){
        let ball=frame.proxies[2u*j];
        if ball.w<=0. || uid==j+1u {continue;}
        let delta=ball.xyz-world;
        let d=length(delta);
        if d>=ball.w*4. || d<=1e-6 {continue;}
        if blocked(ray_origin,ball.xyz,walls){continue;}
        let q=min(1.,ball.w/d);
        let c=dot(n,delta)/d;
        let cap=max(0.,c+q);
        let cosine=select(cap*cap/(4.*q),c,c>=q);
        visibility*=1.-saturate(cosine*q*q)*(1.-smoothstep(3.,4.,d/ball.w));
    }
    return visibility;
}
fn probe_sample(world:vec3f,n:vec3f,fallback:vec3f,uid:u32)->ProbeSample {
    let origin=frame.waves[0];
    let stride=frame.waves[1];
    let dims=frame.waves[2].xyz;
    let counts=vec3u(dims);
    let p=world+n*.00025;
    let g=(p-origin.xyz)*stride.xyz;
    let empty=ProbeSample(fallback,vec3f(0.,0.,1.));
    if origin.w==0. || any(g<vec3f(-.5)) || any(g>dims-.5) {return empty;}
    let clamped=clamp(g,vec3f(0.),dims-1.);
    let cell=min(vec3u(clamped),counts-2u);
    let frac=clamped-vec3f(cell);
    let step=vec3u(counts.y*counts.z,counts.z,1u);
    let base=cell.x*step.x+cell.y*step.y+cell.z;
    let walls=probes[base].flags&0x7fffffffu;
    var total=0.;
    var rejected=0.;
    var light=vec3f(0.);
    for(var j=0u;j<8u;j++) {
        let k=vec3u(j>>2u,(j>>1u)&1u,j&1u);
        let f=select(1.-frac,frac,k==vec3u(1u));
        let w=f.x*f.y*f.z;
        let id=base+k.x*step.x+k.y*step.y+k.z;
        if w<=0. || (probes[id].flags&0x80000000u)!=0u {continue;}
        if stride.w>0. && walls!=0u && blocked(p,probes[id].position,walls){
            rejected+=w;
            continue;
        }
        total+=w;
        light+=w*evaluate_sh(n,probes[id].sh);
        // SH4_CONTRIBUTION
    }
    if total<=1e-6 {return ProbeSample(fallback,vec3f(0.,rejected,1.));}
    return ProbeSample(max(vec3f(0.),light/total)*sphere_contact(world,p,n,uid),vec3f(total,rejected,0.));
}
