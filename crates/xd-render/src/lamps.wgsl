struct Lamp {
    origin:vec4f, // position, range
    energy:vec4f, // linear colour, axial candela
    axis:vec4f,   // outward direction, cosine of outer angle (-1 for point)
    cone:vec4f,   // cosine of inner angle, first shadow view (-1 for unshadowed)
}
struct Rig {
    setup:vec4u, // lamp count, tile size, list capacity, binning enabled
    dims:vec4u,
    scale:vec4f,
    projections:array<mat4x4f,24>,
    lamps:array<Lamp>,
}
fn z_layer(z:f32,scale:vec4f,count:u32)->u32 {
    let relative=max(z/scale.x,1.);
    return min(u32(log2(relative)*scale.y),count-1u);
}
