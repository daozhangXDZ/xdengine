// Identity selection first. The second dispatch gathers only the selected rows.
// firstInstance stays zero, even on adapters advertising indirect-first-instance.
struct Instances { rows:array<vec4u,12> }
@group(0) @binding(0) var<uniform> settings:vec4u; // indices, candidates, hide, reserved
@group(0) @binding(1) var<storage,read_write> visible:array<u32>;
@group(0) @binding(2) var<storage,read_write> args:array<u32>;
@group(0) @binding(3) var<storage,read> source:array<Instances>;
@group(0) @binding(4) var<storage,read_write> output_rows:array<Instances>;
@compute @workgroup_size(64)
fn select_instances(@builtin(global_invocation_id) gid:vec3u){
    let i=gid.x;
    let count=select(settings.y,0u,settings.z!=0u);
    if i==0u {
        args[0]=settings.x;args[1]=count;args[2]=0u;args[3]=0u;args[4]=0u;
    }
    if i<count {visible[i]=i;}
}
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) gid:vec3u){
    if gid.x<args[1] {output_rows[gid.x]=source[visible[gid.x]];}
}
