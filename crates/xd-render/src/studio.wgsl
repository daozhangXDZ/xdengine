// Linear-light reference path. One sample per pixel per trace pass.
struct Shape {
    center_radius: vec4f,
    extent: vec4f,
    albedo_metal: vec4f,
    surface: vec4f,
}
struct Frame {
    camera: vec4f,
    focus: vec4f,
    sun: vec4f,
    viewport: vec4f,
    counts: vec4u, // spheres, total shapes, previous samples, view
    shapes: array<Shape, 32>,
}
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var history: texture_2d<f32>;

struct Boundary {
    absorption_ior: vec4f,
    links: vec4u, // parent + 1, first decal, end decal, depth
}
struct Projector {
    center_opacity: vec4f,
    right_mask: vec4f,
    up_count: vec4f,
    direction_width: vec4f,
    color_roughness: vec4f,
    material: vec4f,
}
struct OpticalTable {
    environment: vec4f,
    controls: vec4f, // 1 - cos(sun radius), sample clamp, interface limit, straight shadows
    boundaries: array<Boundary, 32>,
    decals: array<Projector, 32>,
}
// Only trace_optics requires a second bind group.
@group(1) @binding(0) var<uniform> optics: OpticalTable;

const PI = 3.14159265;
const FAR = 1000.0;
const EPS = 0.0003;
const BOUNDARY_EPS = 0.00001;

@vertex fn fullscreen(@builtin(vertex_index) id: u32) -> @builtin(position) vec4f {
    let uv = vec2f(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4f(uv * 2.0 - 1.0, 0., 1.);
}

var<private> seed: u32;
var<private> first_surface: f32;
fn random() -> f32 {
    seed = seed * 747796405u + 2891336453u;
    let x = ((seed >> ((seed >> 28u) + 4u)) ^ seed) * 277803737u;
    return f32(((x >> 22u) ^ x) >> 8u) * (1.0 / 16777216.0);
}

struct Hit { t: f32, id: u32, normal: vec3f }

// A valid containment tree can only exit its innermost volume. All other
// intersections, including the legacy opaque path (inside = 0), use the near root.
fn intersect_boundary(origin: vec3f, ray: vec3f, inside: u32, prior: u32, optical: bool) -> Hit {
    let min_t = select(EPS, BOUNDARY_EPS, optical);
    var closest = Hit(FAR, 0u, vec3f(0.));
    for (var i = 0u; i < frame.counts.x; i++) {
        // A departing ray cannot immediately re-enter the same convex solid.
        if prior == i + 1u && inside != prior { continue; }
        let sphere = frame.shapes[i].center_radius;
        let delta = origin - sphere.xyz;
        let b = dot(delta, ray);
        var d = b*b - dot(delta, delta) + sphere.w*sphere.w;
        if optical {
            // Perpendicular distance remains accurate for small distant bubbles.
            let radial = cross(delta, ray);
            d = sphere.w*sphere.w - dot(radial, radial);
        }
        if d > 0.0 {
            let t = -b + select(-sqrt(d), sqrt(d), inside == i + 1u);
            if t > min_t && t < closest.t {
                closest = Hit(t, i, normalize(delta + ray * t));
            }
        }
    }
    let inv = 1.0 / select(ray, vec3f(1e-8), abs(ray) < vec3f(1e-8));
    for (var i = frame.counts.x; i < frame.counts.y; i++) {
        if prior == i + 1u && inside != prior { continue; }
        let center = frame.shapes[i].center_radius.xyz;
        let half_size = frame.shapes[i].extent.xyz;
        let mid = (center - origin) * inv;
        let radius = half_size * abs(inv);
        let lo = mid - radius;
        let hi = mid + radius;
        let near = max(max(lo.x, lo.y), lo.z);
        let far = min(min(hi.x, hi.y), hi.z);
        let exiting = inside == i + 1u;
        let t = select(near, far, exiting);
        if near < far && t > min_t && t < closest.t {
            let slab = select(lo, hi, exiting);
            let side = select(-sign(ray), sign(ray), exiting);
            var normal = vec3f(0., 0., side.z);
            if t == slab.x { normal = vec3f(side.x, 0., 0.); }
            else if t == slab.y { normal = vec3f(0., side.y, 0.); }
            closest = Hit(t, i, normal);
        }
    }
    return closest;
}

fn intersect(origin: vec3f, ray: vec3f) -> Hit {
    return intersect_boundary(origin, ray, 0u, 0u, false);
}

fn around(axis: vec3f, cos_theta: f32) -> vec3f {
    let helper = select(vec3f(0., 1., 0.), vec3f(1., 0., 0.), abs(axis.y) > 0.95);
    let t = normalize(cross(axis, helper));
    let phi = 2.0 * PI * random();
    return axis * cos_theta + sqrt(max(0., 1.-cos_theta*cos_theta)) *
        (cos(phi) * t + sin(phi) * cross(axis, t));
}

fn environment(d: vec3f) -> vec3f {
    // A cool sky and two rectangular studio softboxes, visible in reflections.
    let sky = mix(vec3f(0.23, 0.25, 0.31), vec3f(0.62, 0.77, 1.), max(0., d.y));
    let key = d.x < -0.45 && d.y > 0.28 && d.y < 0.84 && abs(d.z - 0.25) < 0.28;
    let rim = d.z > 0.6 && abs(d.x - 0.43) < 0.10 && d.y > 0.05 && d.y < 0.65;
    return sky + select(vec3f(0.), vec3f(4.8, 4.5, 4.2), key || rim);
}

fn ggx(nh: f32, a2: f32) -> f32 {
    let d = nh * nh * (a2 - 1.) + 1.;
    return a2 / (PI * d * d);
}

fn smith_g1(cosine: f32, a2: f32) -> f32 {
    return 2. * cosine / (cosine + sqrt(a2 + (1. - a2) * cosine * cosine));
}

// Returns f * cos(theta) and the mixture PDF for the sampled outgoing direction.
fn evaluate(m: Shape, n: vec3f, v: vec3f, l: vec3f, a2: f32, p_spec: f32) -> vec4f {
    let nl = dot(n, l);
    if nl <= 0. { return vec4f(0.); }
    let nv = max(dot(n, v), 0.0001);
    let h = normalize(v + l);
    let nh = clamp(dot(n, h), 0., 1.);
    let vh = clamp(dot(v, h), 0.0001, 1.);
    let color = m.albedo_metal.rgb;
    let metal = m.albedo_metal.w;
    let f0 = mix(vec3f(0.04), color, metal);
    let f = f0 + (1. - f0) * pow(1. - vh, 5.);
    let d = ggx(nh, a2);
    let g = smith_g1(nl, a2) * smith_g1(nv, a2);
    let specular = d * g * f / (4. * nv);
    let diffuse = (1. - metal) * (1. - f) * color * nl / PI;
    return vec4f(specular + diffuse, mix(nl / PI, d * nh / (4. * vh), p_spec));
}

struct Scatter { ray: vec3f, bsdf: vec4f }

fn sample_bsdf(m: Shape, n: vec3f, v: vec3f, a2: f32, p_spec: f32) -> Scatter {
    var ray: vec3f;
    if random() < p_spec {
        let u = random();
        let h = around(n, sqrt((1.-u) / (1. + (a2-1.)*u)));
        if dot(v, h) <= 0. { return Scatter(); }
        ray = reflect(-v, h);
    } else {
        ray = around(n, sqrt(random()));
    }
    return Scatter(ray, evaluate(m, n, v, ray, a2, p_spec));
}

fn radiance(eye: vec3f, direction: vec3f) -> vec3f {
    var origin = eye;
    var ray = direction;
    var weight = vec3f(1.);
    var result = vec3f(0.);
    let mode = frame.counts.w;
    for (var bounce = 0; bounce < 4; bounce++) {
        let hit = intersect(origin, ray);
        if hit.t == FAR {
            if mode >= 2u { return vec3f(0.); }
            result += weight * environment(ray);
            break;
        }
        if bounce == 0 { first_surface = f32(hit.id + 1u); }
        let n = hit.normal;
        let m = frame.shapes[hit.id];
        if mode == 2u { return m.albedo_metal.rgb; }
        if mode == 3u { return n * 0.5 + 0.5; }
        let v = -ray;
        origin += ray * hit.t + n * EPS;
        let roughness = clamp(m.surface.x, 0.1, 1.);
        let a2 = pow(roughness, 4.);
        let p_spec = mix(0.22, 1., m.albedo_metal.w);

        // Uniform cone, with the solid angle folded into the sun power.
        let sun = around(normalize(frame.sun.xyz), 1.-0.0025*random());
        if dot(n, sun) > 0. && intersect(origin, sun).t == FAR {
            result += weight * (frame.sun.w*vec3f(1.,0.92,0.83)) * evaluate(m, n, v, sun, a2, p_spec).rgb;
        }
        if mode == 1u || bounce == 3 { break; }
        let sample = sample_bsdf(m, n, v, a2, p_spec);
        ray = sample.ray;
        let bsdf = sample.bsdf;
        if bsdf.w < 0.000001 { break; }
        weight *= bsdf.rgb / bsdf.w;
    }
    return min(result, vec3f(16.));
}

struct Primary { eye: vec3f, ray: vec3f }

fn camera_ray(pos: vec4f) -> Primary {
    let size = frame.viewport.xy;
    let sample_id = frame.counts.z;
    seed = u32(pos.y) * u32(size.x) + u32(pos.x) + sample_id * 2654435761u;
    let jitter = vec2f(random(), random()) - 0.5;
    let p = (pos.xy + jitter - 0.5*size) / size.y;
    let yaw = frame.camera.x;
    let pitch = frame.camera.y;
    let back = vec3f(sin(yaw)*cos(pitch), sin(pitch), cos(yaw)*cos(pitch));
    let right = vec3f(cos(yaw), 0., -sin(yaw));
    let up = cross(back, right);
    let eye = frame.focus.xyz + frame.camera.z * back;
    let ray = normalize(-back + frame.focus.w*(p.x * right - p.y * up));
    return Primary(eye, ray);
}

fn accumulate(pos: vec4f, value: vec3f) -> vec4f {
    let sample_id = frame.counts.z;
    if sample_id == 0u { return vec4f(value, first_surface); }
    let old = textureLoad(history, vec2i(pos.xy), 0).rgb;
    return vec4f(old + (value-old) / f32(sample_id+1u), first_surface);
}

@fragment fn trace(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let primary = camera_ray(pos);
    return accumulate(pos, radiance(primary.eye, primary.ray));
}

// A small display-only filter. Never feed spatial smoothing back into the estimator.
fn preview(pixel: vec2i) -> vec3f {
    let center = textureLoad(history, pixel, 0);
    if frame.viewport.w == 0. || frame.counts.w != 0u { return center.rgb; }
    var sum = vec3f(0.);
    var total = 0.;
    let end = vec2i(frame.viewport.xy) - 1;
    let radius = select(2, 1, frame.counts.z >= 128u);
    for (var y = -radius; y <= radius; y++) {
        for (var x = -radius; x <= radius; x++) {
            let tap = textureLoad(history, clamp(pixel + vec2i(x, y), vec2i(0), end), 0);
            if tap.a == center.a {
                let w = 1. / (1. + 0.4*f32(x*x + y*y));
                sum += w * tap.rgb;
                total += w;
            } else if frame.counts.z >= 32u && abs(x) + abs(y) <= 1 {
                // Preserve accumulated sub-pixel coverage at silhouettes.
                return center.rgb;
            }
        }
    }
    return sum / max(total, 1.);
}

@fragment fn display(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    var x = preview(vec2i(pos.xy));
    if frame.counts.w < 2u {
        x *= exp2(frame.viewport.z);
        // Narkowicz filmic approximation, not a full ACES transform.
        x = (x * (2.51*x + 0.03)) / (x * (2.43*x + 0.59) + 0.14);
    }
    x = clamp(x, vec3f(0.), vec3f(1.));
    let srgb = select(1.055 * pow(x, vec3f(1.0/2.4)) - 0.055, 12.92*x, x <= vec3f(0.0031308));
    return vec4f(srgb, 1.);
}

// Analytical projection in receiver space. Supersampling filters the mask in
// exactly the same way as the silhouette, including reflected and refracted rays.
fn ink_mask(d: Projector, local: vec3f, normal: vec3f) -> f32 {
    let z = d.direction_width.xyz;
    if dot(normal, z) <= 0. { return 0.; }
    let p = local - d.center_opacity.xyz;
    let uv = vec2f(dot(p, d.right_mask.xyz), dot(p, d.up_count.xyz));
    if any(abs(uv) > vec2f(1.)) || abs(dot(p, z)) > 1. { return 0.; }
    let mask = u32(d.right_mask.w);
    let width = d.direction_width.w;
    let count = d.up_count.w;
    let radius = length(uv);
    var covered = true;
    switch mask {
        case 1u: { covered = radius <= 1.; }
        case 2u: { covered = radius <= 1. && radius >= 1. - width; }
        case 3u: { covered = fract((0.5 * uv.x + 0.5) * count) < width; }
        case 4u: {
            if radius < 0.8 || radius > 1. { return 0.; }
            let tick = (atan2(uv.y, uv.x)/(2.*PI) + 0.5) * count + 0.5;
            let major = u32(floor(tick)) % 5u == 0u;
            covered = radius >= select(0.92, 0.8, major) && abs(fract(tick)-0.5) < width * 0.5;
        }
        default: {}
    }
    return select(0., d.center_opacity.w, covered);
}

struct Surface {
    shape: Shape,
    normal: vec3f,
    coverage: f32,
}

fn surface_at(hit: Hit, p: vec3f) -> Surface {
    var m = frame.shapes[hit.id];
    let links = optics.boundaries[hit.id].links;
    var normal = hit.normal;
    var coverage = 0.;
    for (var i = links.y; i < links.z; i++) {
        let d = optics.decals[i];
        let a = ink_mask(d, p - m.center_radius.xyz, hit.normal);
        if a <= 0. { continue; }
        coverage += a * (1. - coverage);
        // On glass, evaluate the conditional color of the covered portion.
        let blend = select(a, a / coverage, links.w != 0u);
        let color = select(m.albedo_metal.rgb, d.color_roughness.rgb, d.color_roughness.r >= 0.);
        let metal = select(m.albedo_metal.w, d.material.x, d.material.x >= 0.);
        m.albedo_metal = mix(m.albedo_metal, vec4f(color, metal), blend);
        if d.color_roughness.w >= 0. {
            m.surface.x = mix(m.surface.x, d.color_roughness.w, blend);
        }
        let slope = normalize(d.right_mask.xyz) * d.material.y + normalize(d.up_count.xyz) * d.material.z;
        normal = normalize(normal + blend * (slope - hit.normal * dot(slope, hit.normal)));
    }
    return Surface(m, normal, coverage);
}

// Medium identifiers use one plus the primitive index. Air occupies slot zero.
fn medium_at(eye: vec3f) -> u32 {
    var depth = 0u;
    var inside = 0u;
    for (var i = 0u; i < frame.counts.y; i++) {
        let next = optics.boundaries[i].links.w;
        if next <= depth { continue; }
        let m = frame.shapes[i];
        let d = eye - m.center_radius.xyz;
        let contains = select(all(abs(d) < m.extent.xyz), dot(d,d) < m.center_radius.w*m.center_radius.w, i < frame.counts.x);
        if contains {
            depth = next;
            inside = i + 1u;
        }
    }
    return inside;
}

fn medium(inside: u32) -> vec4f {
    if inside == 0u { return vec4f(0., 0., 0., 1.); }
    return optics.boundaries[inside-1u].absorption_ior;
}

struct Interface {
    next: u32,
    eta: f32,
    fresnel: f32,
    // Under total internal reflection this is the reflected direction.
    direction: vec3f,
}

fn dielectric(hit: Hit, inside: u32, ray: vec3f) -> Interface {
    let exiting = hit.id + 1u == inside;
    let next = select(hit.id + 1u, optics.boundaries[hit.id].links.x, exiting);
    let eta = medium(inside).w / medium(next).w;
    if eta == 1. { return Interface(next, 1., 0., ray); }
    let n = select(hit.normal, -hit.normal, exiting);
    let ci = clamp(-dot(n, ray), 0., 1.);
    let sin_t_sq = eta * eta * (1. - ci * ci);
    if sin_t_sq >= 1. {
        return Interface(inside, 1., 1., reflect(ray, n));
    }
    let ct = sqrt(1. - sin_t_sq);
    let rs = (eta * ci - ct) / (eta * ci + ct);
    let rp = (ci - eta * ct) / (ci + eta * ct);
    let transmitted = normalize(eta * ray + (eta * ci - ct) * n);
    return Interface(next, eta, 0.5 * (rs*rs + rp*rp), transmitted);
}

// The probe follows the first transmitted branch. Direct lighting can connect
// through matched indices; bending legs are left to specular chain sampling
// unless the straight-shadow approximation was requested.
fn transmitted_power(start: vec3f, direction: vec3f, initial: u32, shadow: bool) -> vec3f {
    var origin = start;
    var ray = direction;
    var inside = initial;
    var prior = 0u;
    var power = vec3f(1.);
    for (var i = 0u; i <= u32(optics.controls.z); i++) {
        let hit = intersect_boundary(origin, ray, inside, prior, true);
        if hit.t == FAR { return select(vec3f(0.), power, inside == 0u && (shadow || i > 0u)); }
        if !shadow && i == 0u { first_surface = f32(hit.id + 1u); }
        power *= exp(-medium(inside).rgb * hit.t);
        if optics.boundaries[hit.id].links.w == 0u {
            // The probe reports throughput to the first opaque receiver.
            return select(vec3f(0.), power, !shadow && (i > 0u || initial != 0u));
        }
        origin += ray * hit.t;
        let edge = dielectric(hit, inside, ray);
        if edge.fresnel >= 1. || (shadow && optics.controls.w == 0. && edge.eta != 1.) {
            return vec3f(0.);
        }
        let clear_fraction = 1. - surface_at(hit, origin).coverage;
        power *= (1. - edge.fresnel) * clear_fraction;
        if !shadow { ray = edge.direction; }
        inside = edge.next;
        prior = hit.id + 1u;
    }
    return vec3f(0.);
}

fn optical_radiance(eye: vec3f, direction: vec3f) -> vec3f {
    var origin = eye;
    var ray = direction;
    var inside = medium_at(eye);
    let mode = frame.counts.w;
    let sun_axis = normalize(frame.sun.xyz);
    let sun_power = frame.sun.w * vec3f(1., 0.92, 0.83);
    let straight = optics.controls.w > 0.;
    if mode == 6u { return transmitted_power(eye, direction, inside, false); }
    var weight = vec3f(1.);
    var result = vec3f(0.);
    var interfaces = 0u;
    var diffuse_hits = 0u;
    var specular_chain = false;
    var prior = 0u;
    for (var step = 0u; step < 36u; step++) {
        let hit = intersect_boundary(origin, ray, inside, prior, true);
        if hit.t == FAR {
            if mode >= 2u || inside != 0u { break; }
            let sky = select(environment(ray), optics.environment.rgb, optics.environment.w > 0.);
            result += weight * sky;
            // Ordinary opaque paths already sample the finite light cone
            // explicitly. Add visible emitters and unsampled specular chains.
            if (diffuse_hits == 0u || (specular_chain && !straight)) && dot(ray, sun_axis) >= 1. - optics.controls.x {
                result += weight * sun_power / (2. * PI * optics.controls.x);
            }
            break;
        }
        if step == 0u { first_surface = f32(hit.id + 1u); }
        prior = hit.id + 1u;
        let p = origin + ray * hit.t;
        let paint = surface_at(hit, p);
        let m = paint.shape;
        let glass = optics.boundaries[hit.id].links.w > 0u;
        let back = inside == hit.id + 1u;
        if mode == 2u {
            return mix(frame.shapes[hit.id].albedo_metal.rgb, m.albedo_metal.rgb, select(1., paint.coverage, glass));
        }
        if mode == 3u {
            let n = normalize(mix(hit.normal, paint.normal, select(1., paint.coverage, glass)));
            return n * 0.5 + 0.5;
        }
        if mode == 7u { return vec3f(paint.coverage); }
        if mode == 4u || mode == 5u {
            if !glass { return vec3f(0.); }
            let edge = dielectric(hit, inside, ray);
            if mode == 4u { return vec3f(edge.fresnel); }
            return edge.direction * 0.5 + 0.5;
        }
        weight *= exp(-medium(inside).rgb * hit.t);
        if glass && (paint.coverage == 0. || random() >= paint.coverage) {
            if interfaces >= u32(optics.controls.z) { break; }
            interfaces++;
            let edge = dielectric(hit, inside, ray);
            if random() < edge.fresnel {
                ray = normalize(reflect(ray, hit.normal));
            } else {
                // Fresnel probabilities cancel the corresponding BSDF factors.
                // Radiance transport retains the relative squared index.
                weight *= edge.eta * edge.eta;
                ray = edge.direction;
                inside = edge.next;
            }
            // Stay exactly on the boundary so the next hit measures full
            // optical distance. The positive t threshold excludes self-hits.
            origin = p;
            specular_chain = specular_chain || edge.eta != 1. || edge.fresnel > 0.;
            continue;
        }
        let geometric = select(hit.normal, -hit.normal, back);
        let n = select(paint.normal, -paint.normal, back);
        let v = -ray;
        if dot(n, v) <= 0. { break; }
        origin = p + geometric * BOUNDARY_EPS;
        let a2 = pow(clamp(m.surface.x, 0.1, 1.), 4.);
        let p_spec = mix(0.22, 1., m.albedo_metal.w);
        let sun = around(sun_axis, 1. - optics.controls.x * random());
        if frame.sun.w > 0. && dot(n, sun) > 0. && dot(geometric, sun) > 0. {
            let visibility = transmitted_power(origin, sun, inside, true);
            result += weight * visibility * sun_power * evaluate(m, n, v, sun, a2, p_spec).rgb;
        }
        diffuse_hits++;
        if mode == 1u || diffuse_hits == 4u { break; }
        let sample = sample_bsdf(m, n, v, a2, p_spec);
        if sample.bsdf.w < 0.000001 || dot(sample.ray, geometric) <= 0. { break; }
        ray = normalize(sample.ray);
        weight *= sample.bsdf.rgb / sample.bsdf.w;
        specular_chain = false;
    }
    if optics.controls.y > 0. { result = min(result, vec3f(optics.controls.y)); }
    return result;
}

@fragment fn trace_optics(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let primary = camera_ray(pos);
    return accumulate(pos, optical_radiance(primary.eye, primary.ray));
}
