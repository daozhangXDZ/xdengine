//! Foot-locked sagittal two-link IK and a rigidly bound mechanical courier.
use rapier3d::prelude::{Rotation as Q, Vector as V};
use std::f32::consts::PI;
use xd_scene::{Block, Material, Motion, Scene, Sphere};

pub const LINK: f32 = 0.365;
pub const STEPS: u32 = 9;
const RUBBER: Material = Material::new([0.013, 0.019, 0.028], 0.54, 0.);
const STEEL: Material = Material::new([0.075, 0.11, 0.14], 0.27, 0.79);
const BRASS: Material = Material::new([0.93, 0.48, 0.11], 0.27, 0.85);
const ENAMEL: Material = Material::new([0.94, 0.42, 0.037], 0.25, 0.12);
const CERAMIC: Material = Material::new([0.91, 0.83, 0.63], 0.33, 0.04);
const VISOR: Material = Material::new([0.008, 0.03, 0.043], 0.12, 0.42);
const LENS: Material = Material::new([0.12, 0.92, 0.86], 0.15, 0.05);
pub const SCARLET: Material = Material::new([0.84, 0.034, 0.012], 0.72, 0.);
const LEATHER: Material = Material::new([0.2, 0.058, 0.023], 0.57, 0.);

#[derive(Clone, Copy)]
pub struct Stride {
    pub root: V,
    pub ankles: [V; 2],
    pub knees: [V; 2],
    pub hips: [V; 2],
    swing: f32,
    lean: f32,
}

impl Stride {
    pub fn sample(tick: u32, cfg: Motion, origin: V) -> Self {
        let p = (tick as f32 / cfg.step_ticks as f32).min(STEPS as f32);
        let step = p.floor().min(8.) as usize;
        let t = p - step as f32;
        let lift = (PI * t).sin().powi(2);
        // Eight stride lengths plus a closing step. Both feet start and finish together.
        // The root covers half a stride during each end step with zero terminal speed.
        let support = step as f32 - 4.;
        let offset = match step {
            0 => 0.5 * t * t,
            8 => -0.5 * (1. - t).powi(2),
            _ => t - 0.5,
        };
        let ramp = p.min(STEPS as f32 - p).min(1.);
        let swing = (p * PI).cos() * ramp;
        let root = origin
            + V::new(
                (support + offset) * cfg.stride_m,
                0.745 + 0.043 * lift + 0.078 * (1. - ramp),
                (p * PI).sin() * 0.036,
            );
        let hips = [-0.111, 0.111].map(|z| root + V::Z * z);
        let ankles = std::array::from_fn(|side| {
            let (dx, height) = if side != step % 2 {
                let a = if step == 0 { 0. } else { -1. };
                let b = if step == 8 { 0. } else { 1. };
                (a + (b - a) * (3. - 2. * t) * t * t, 0.112 * lift)
            } else {
                (0., 0.)
            };
            origin
                + V::new(
                    (support + dx) * cfg.stride_m,
                    0.112 + height,
                    [-0.111, 0.111][side],
                )
        });
        let knees = std::array::from_fn(|side| {
            let delta = ankles[side] - hips[side];
            let bent = (LINK * LINK - 0.25 * delta.length_squared()).max(0.).sqrt();
            hips[side] + 0.5 * delta + V::Z.cross(delta).normalize() * bent
        });
        Self {
            root,
            ankles,
            knees,
            hips,
            swing,
            lean: ramp,
        }
    }

    pub fn interpolate(self, b: Self, t: f32) -> Self {
        let mix = |a: [V; 2], b: [V; 2]| std::array::from_fn(|i| a[i].lerp(b[i], t));
        Self {
            root: self.root.lerp(b.root, t),
            hips: mix(self.hips, b.hips),
            knees: mix(self.knees, b.knees),
            ankles: mix(self.ankles, b.ankles),
            swing: self.swing + t * (b.swing - self.swing),
            lean: self.lean + t * (b.lean - self.lean),
        }
    }

    pub fn toes(self) -> [V; 2] {
        self.ankles.map(|p| p + V::new(0.119, -0.043, 0.))
    }

    fn body(self) -> Q {
        Q::from_rotation_y(0.18 * self.swing) * Q::from_rotation_z(-0.115 * self.lean)
    }

    pub fn collar(self) -> V {
        self.root + self.body() * V::new(-0.138, 0.44, 0.)
    }

    pub fn append(self, scene: &mut Scene) {
        let body = self.body();
        let local = |x, y, z| self.root + body * V::new(x, y, z);
        let id = Q::IDENTITY;
        // Pelvis, bellows, chest, brass postal badge and a strapped parcel.
        oval(scene, self.root, [0.133, 0.114, 0.19], body, STEEL);
        oval(
            scene,
            local(0., 0.12, 0.),
            [0.119, 0.14, 0.151],
            body,
            RUBBER,
        );
        oval(
            scene,
            local(0., 0.267, 0.),
            [0.18, 0.209, 0.222],
            body,
            ENAMEL,
        );
        oval(
            scene,
            local(0.145, 0.256, 0.),
            [0.059, 0.113, 0.128],
            body,
            CERAMIC,
        );
        cuboid(
            scene,
            local(0.204, 0.259, 0.),
            [0.004, 0.047, 0.057],
            body,
            BRASS,
        );
        cuboid(
            scene,
            local(-0.202, 0.233, 0.),
            [0.102, 0.161, 0.184],
            body,
            LEATHER,
        );
        cuboid(
            scene,
            local(-0.21, 0.323, 0.),
            [0.105, 0.051, 0.19],
            body,
            ENAMEL,
        );
        for z in [-0.102, 0.102] {
            cuboid(
                scene,
                local(-0.21, 0.227, z),
                [0.112, 0.165, 0.018],
                body,
                RUBBER,
            );
            cuboid(
                scene,
                local(-0.325, 0.284, z),
                [0.007, 0.024, 0.024],
                body,
                BRASS,
            );
        }
        oval(
            scene,
            local(0., 0.435, 0.),
            [0.175, 0.067, 0.189],
            body,
            SCARLET,
        );
        // Helmet counter-rotates to stabilise the gaze.
        let head = Q::from_rotation_y(-0.565 - 0.068 * self.swing);
        let helmet = local(0.031, 0.658, 0.);
        let face = |x, y, z| helmet + head * V::new(x, y, z);
        oval(scene, helmet, [0.224, 0.224, 0.254], head, CERAMIC);
        oval(
            scene,
            face(0., 0.067, 0.),
            [0.235, 0.191, 0.264],
            head,
            ENAMEL,
        );
        oval(
            scene,
            face(0.114, -0.007, 0.),
            [0.142, 0.163, 0.234],
            head,
            VISOR,
        );
        oval(
            scene,
            face(0.061, 0.125, 0.),
            [0.252, 0.025, 0.252],
            head,
            BRASS,
        );
        for sign in [-1., 1.] {
            let z = 0.238 * sign;
            oval(
                scene,
                face(-0.047, 0.006, z),
                [0.088, 0.094, 0.045],
                head,
                STEEL,
            );
            oval(
                scene,
                face(-0.047, 0.006, z * 1.1),
                [0.068, 0.072, 0.029],
                head,
                BRASS,
            );
            oval(
                scene,
                face(0.242, 0., 0.082 * sign),
                [0.018, 0.055, 0.023],
                head,
                LENS,
            );
        }
        let mast = face(-0.125, 0.159, 0.);
        let tip = mast + head * V::new(-0.063, 0.199, 0.);
        link(scene, mast, tip, 0.01, STEEL);
        oval(scene, tip, [0.031; 3], id, SCARLET);
        for side in 0..2 {
            let sign = [-1., 1.][side];
            let hip = self.hips[side];
            let knee = self.knees[side];
            let ankle = self.ankles[side];
            link(scene, hip, knee, 0.053, STEEL);
            link(scene, knee, ankle, 0.044, STEEL);
            casing(scene, hip, knee, 0.074, CERAMIC);
            casing(scene, knee, ankle, 0.068, ENAMEL);
            oval(scene, knee, [0.081; 3], id, STEEL);
            oval(
                scene,
                knee + V::Z * 0.058 * sign,
                [0.053, 0.053, 0.026],
                id,
                BRASS,
            );
            oval(scene, ankle, [0.072; 3], id, STEEL);
            let sole = ankle + V::new(0.048, -0.09, 0.);
            cuboid(scene, sole, [0.14, 0.022, 0.083], id, RUBBER);
            oval(
                scene,
                sole + V::Y * 0.055,
                [0.151, 0.069, 0.091],
                id,
                RUBBER,
            );
            oval(scene, self.toes()[side], [0.084, 0.052, 0.088], id, ENAMEL);
            // Shoulder and elbow rotate opposite the matching leg.
            let shoulder = local(0., 0.327, 0.238 * sign);
            let arm = Q::from_rotation_z(-0.065 + sign * self.swing * 0.64);
            let elbow = shoulder + arm * V::new(0., -0.237, 0.036 * sign);
            let wrist = elbow + arm * V::new(0.115, -0.198, 0.);
            oval(scene, shoulder, [0.092; 3], body, CERAMIC);
            link(scene, shoulder, elbow, 0.047, STEEL);
            oval(scene, elbow, [0.06; 3], id, BRASS);
            link(scene, elbow, wrist, 0.042, STEEL);
            casing(scene, elbow, wrist, 0.067, CERAMIC);
            oval(scene, wrist, [0.071, 0.082, 0.064], arm, RUBBER);
            oval(
                scene,
                wrist + arm * V::new(0.048, 0.003, 0.),
                [0.034; 3],
                id,
                STEEL,
            );
        }
    }
}

fn oval(scene: &mut Scene, p: V, axes: [f32; 3], q: Q, material: Material) {
    let radius = V::from(axes).max_element();
    scene.spheres.push(Sphere {
        center: p.into(),
        radius,
        material,
    });
    scene.sphere_scales.push(axes.map(|x| x / radius));
    scene.sphere_rotations.push(q.to_array());
}

pub fn cuboid(scene: &mut Scene, p: V, half_size: [f32; 3], q: Q, material: Material) {
    scene.blocks.push(Block {
        center: p.into(),
        half_size,
        material,
    });
    scene.block_rotations.push(q.to_array());
}

fn link(scene: &mut Scene, a: V, b: V, r: f32, mat: Material) {
    let d = b - a;
    cuboid(
        scene,
        (a + b) * 0.5,
        [r, 0.5 * d.length(), r],
        Q::from_rotation_arc(V::NEG_Y, d.normalize()),
        mat,
    );
}

fn casing(scene: &mut Scene, a: V, b: V, r: f32, mat: Material) {
    let d = b - a;
    oval(
        scene,
        (a + b) * 0.5,
        [r, 0.4 * d.length(), r],
        Q::from_rotation_arc(V::NEG_Y, d.normalize()),
        mat,
    );
}
