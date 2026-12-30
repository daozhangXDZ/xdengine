// Project a containing cube. An eye-plane crossing uses all tiles.
// The first and last slices absorb the two infinite tails.
struct Rect { lo:vec4u, hi:vec4u }
struct CameraBlock { vp:mat4x4f }
@group(0) @binding(0) var<storage,read> lamps:Rig;
@group(0) @binding(1) var<uniform> camera:CameraBlock;
@group(0) @binding(2) var<storage,read_write> bounds:array<Rect>;
@group(0) @binding(3) var<storage,read_write> cells:array<u32>;
@compute @workgroup_size(64)
fn project_lamps(@builtin(global_invocation_id) gid:vec3u) {
    let k=gid.x;
    if k>=lamps.setup.x{return;}
    let l=lamps.lamps[k];
    let center=camera.vp*vec4f(l.origin.xyz,1.);
    let r=l.origin.w;
    let first=max(0.,center.w-r-0.002);
    let last=center.w+r+0.002;
    var lo=vec2f(0.);
    var hi=lamps.scale.zw;
    if center.w>1.733*r+0.03 {
        lo=vec2f(1e30);hi=-lo;
        for(var j=0u;j<8u;j++){
            let signs=vec3f(vec3u(j&1u,(j>>1u)&1u,j>>2u))*2.-1.;
            let q=center+camera.vp*vec4f(signs*r,0.);
            let uv=(q.xy/q.w*vec2f(.5,-.5)+.5)*lamps.scale.zw;
            lo=min(lo,uv-1.);hi=max(hi,uv+1.);
        }
    }
    let hit=l.energy.w>0. && last>=.03 && all(hi>=vec2f(0.)) && all(lo<=lamps.scale.zw);
    let size=f32(lamps.setup.y);
    let z0=z_layer(first,lamps.scale,lamps.dims.z);
    let z1=z_layer(last,lamps.scale,lamps.dims.z);
    bounds[k].lo=vec4u(vec2u(clamp(lo,vec2f(0.),lamps.scale.zw)/size),z0,select(0u,1u,hit));
    bounds[k].hi=vec4u(vec2u(clamp(hi,vec2f(0.),lamps.scale.zw)/size),z1,0u);
}
@compute @workgroup_size(64)
fn fill_cells(@builtin(global_invocation_id) gid:vec3u) {
    let cell=gid.x;
    let dim=lamps.dims.xyz;
    if cell>=dim.x*dim.y*dim.z {return;}
    let key=vec3u(cell%dim.x,(cell/dim.x)%dim.y,cell/(dim.x*dim.y));
    let base=cell*(lamps.setup.z+1u);
    var count=0u;
    // A single owner per cell keeps the original summation order.
    for(var k=0u;k<lamps.setup.x;k++){
        let rect=bounds[k];
        if rect.lo.w==1u && all(key>=rect.lo.xyz) && all(key<=rect.hi.xyz){
            if count<lamps.setup.z {cells[base+1u+count]=k;}
            count++;
        }
    }
    cells[base]=count; // real count, including rejected writes
}
