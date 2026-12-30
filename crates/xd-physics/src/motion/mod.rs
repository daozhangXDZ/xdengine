//! Fixed-tick walk, breakable panel and one-way visual effects.
mod cloth;
mod particles;
mod rig;

use cloth::Cloth;
use particles::Particles;
use rapier3d::prelude::*;
use rig::{STEPS, Stride, cuboid};
use xd_scene::{Block, Motion, Point, Scene};

const DT: f32 = super::STEP as f32;
const SHARDS: usize = 6;
const MAX_EVENTS: usize = 64;
const IDENTITY: [f32; 4] = [0., 0., 0., 1.];

/// The first object is always sphere:0. Normal points from it to the second object.
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    pub tick: u32,
    pub other: String,
    pub point: Point,
    pub normal: Point,
    pub impulse: f32,
}

/// Exact tick diagnostics, independent of the interpolated display snapshot.
#[derive(Debug, PartialEq)]
pub struct MotionReport<'a> {
    pub tick: u32,
    pub root: Point,
    pub knees: [Point; 2],
    pub ankles: [Point; 2],
    pub velocity: Point,
    pub ball: Point,
    pub ball_velocity: Point,
    pub cloth_tip: Point,
    pub particles: usize,
    pub fracture_tick: Option<u32>,
    pub fragments: usize,
    pub events: &'a [Impact],
    pub dropped_events: u32,
}

struct Fragment {
    body: RigidBodyHandle,
    previous: Pose,
}

/// No GPU handles or frame time. Inputs are a validated rig and an authored collision scene.
pub(super) struct Walk {
    pub cfg: Motion,
    pub initial: Scene,
    pub tick: u32,
    origin: Vector,
    feet: [RigidBodyHandle; 2],
    panel: RigidBodyHandle,
    previous: Stride,
    current: Stride,
    rotations: [Rotation; 2],
    cloth: Cloth,
    particles: Particles,
    fracture_tick: Option<u32>,
    fragments: Vec<Fragment>,
    events: Vec<Impact>,
    dropped_events: u32,
}

impl Walk {
    pub fn new(
        cfg: Motion,
        scene: &Scene,
        world: &mut PhysicsWorld,
        panel: RigidBodyHandle,
    ) -> Self {
        let deck = scene.blocks[cfg.deck];
        let origin = Vector::from(deck.center) + Vector::Y * deck.half_size[1];
        let current = Stride::sample(0, cfg, origin);
        let feet = current.toes().map(|centre| {
            world
                .insert(
                    RigidBodyBuilder::kinematic_position_based().translation(centre),
                    ColliderBuilder::ball(0.071).friction(0.64),
                )
                .0
        });
        Self {
            cfg,
            initial: scene.clone(),
            tick: 0,
            origin,
            feet,
            panel,
            previous: current,
            current,
            rotations: [Rotation::IDENTITY; 2],
            cloth: Cloth::new(current.collar(), cfg),
            particles: Particles::new(deck, cfg.particles, cfg.seed),
            fracture_tick: None,
            fragments: Vec::with_capacity(SHARDS),
            events: Vec::with_capacity(MAX_EVENTS),
            dropped_events: 0,
        }
    }

    pub fn report<'a>(&'a self, ball: &RigidBody) -> MotionReport<'a> {
        MotionReport {
            tick: self.tick,
            root: self.current.root.into(),
            knees: self.current.knees.map(Into::into),
            ankles: self.current.ankles.map(Into::into),
            velocity: ((self.current.root - self.previous.root) / DT).into(),
            ball: ball.translation().into(),
            ball_velocity: ball.linvel().into(),
            cloth_tip: self.cloth.tip().into(),
            particles: self.particles.count(),
            fracture_tick: self.fracture_tick,
            fragments: self.fragments.len(),
            events: &self.events,
            dropped_events: self.dropped_events,
        }
    }

    pub fn resting(&self, world: &PhysicsWorld) -> bool {
        self.tick >= STEPS * self.cfg.step_ticks + 120
            && self.particles.count() == 0
            && self
                .fragments
                .iter()
                .all(|f| world.bodies[f.body].is_sleeping())
    }

    pub fn step(&mut self, world: &mut PhysicsWorld, ball: RigidBodyHandle) {
        self.tick += 1;
        self.previous = self.current;
        self.current = Stride::sample(self.tick, self.cfg, self.origin);
        if self.tick <= STEPS * self.cfg.step_ticks + 1 {
            for (id, toe) in self.feet.into_iter().zip(self.current.toes()) {
                world.bodies[id].set_next_kinematic_translation(toe);
            }
        }
        for f in &mut self.fragments {
            f.previous = *world.bodies[f.body].position();
        }
        world.step();
        self.rotations = [self.rotations[1], *world.bodies[ball].rotation()];
        self.particles.step();
        self.contacts(world, ball);
        let coast = self.tick.saturating_sub(STEPS * self.cfg.step_ticks);
        let wind = self.cfg.wind_mps * (1. - coast as f32 / 90.).max(0.);
        self.cloth.step(
            self.current.collar(),
            self.tick as i32,
            self.cfg.cloth,
            wind,
        );
    }

    fn contacts(&mut self, world: &mut PhysicsWorld, ball: RigidBodyHandle) {
        let collider = world.bodies[ball].colliders()[0];
        let mut fracture = None;
        for pair in world.contact_pairs_with(collider) {
            let first = pair.collider1 == collider;
            let other = if first {
                pair.collider2
            } else {
                pair.collider1
            };
            let Some(body) = world.colliders[other].parent() else {
                continue;
            };
            let impulse = pair.total_impulse_magnitude();
            let breaks = body == self.panel && impulse >= self.cfg.fracture_impulse;
            // A stationary 430 g ball contributes about 0.035 N s per step.
            if !pair.has_any_active_contact() || (!breaks && impulse < 0.075) {
                continue;
            }
            let Some((manifold, contact)) = pair.find_deepest_contact() else {
                continue;
            };
            let point = if first {
                contact.local_p2
            } else {
                contact.local_p1
            };
            let point = world.colliders[other].position().transform_point(point);
            let normal = manifold.data.normal * if first { 1. } else { -1. };
            let other = if let Some(i) = self.feet.iter().position(|&id| body == id) {
                format!("foot:{i}")
            } else if let Some(i) = self.fragments.iter().position(|f| f.body == body) {
                format!("fragment:{i}")
            } else {
                format!("block:{}", world.colliders[other].user_data)
            };
            let event = Impact {
                tick: self.tick,
                other,
                point: point.into(),
                normal: normal.into(),
                impulse,
            };
            if breaks || impulse > 0.25 {
                self.particles.burst(&event, breaks);
            }
            if breaks {
                fracture = Some((point, normal, impulse));
            }
            if self.events.len() < MAX_EVENTS {
                self.events.push(event);
            } else {
                self.dropped_events += 1;
            }
        }
        if let Some((point, normal, impulse)) = fracture {
            self.fracture(world, point, normal, impulse);
        }
    }

    fn fracture(&mut self, world: &mut PhysicsWorld, point: Vector, normal: Vector, impulse: f32) {
        let panel = self.initial.blocks[self.cfg.breakable];
        world.remove_body(self.panel);
        self.fracture_tick = Some(self.tick);
        let [x, y, z] = shard_size(panel);
        // Release six independently colliding pieces. Limit launch speed for this brittle prop.
        let mass = 8. * x * y * z * 430.;
        let speed = (0.68 * impulse / (mass * SHARDS as f32)).min(4.);
        let half = Vector::new(x, y, z);
        let inertia_per_kg = Vector::new(y * y + z * z, x * x + z * z, x * x + y * y) / 3.;
        for i in 0..SHARDS {
            let row = (i / 3) as f32 - 0.5;
            let column = (i % 3) as f32 - 1.;
            let centre =
                Vector::from(panel.center) + Vector::new(0., 2. * row * y, 2. * column * z);
            let velocity = speed * (normal + Vector::new(0., 0.55 + 0.75 * row, 0.68 * column));
            let lever = (point - centre).clamp(-half, half);
            let spin = (lever.cross(normal * speed) * 0.31 / inertia_per_kg).clamp_length_max(24.);
            let (body, _) = world.insert(
                RigidBodyBuilder::dynamic()
                    .translation(centre)
                    .linvel(velocity)
                    .angular_damping(0.65)
                    .angvel(spin)
                    .ccd_enabled(true),
                ColliderBuilder::cuboid(x, y, z)
                    .mass(mass)
                    .friction(0.69)
                    .restitution(0.16),
            );
            self.fragments.push(Fragment {
                body,
                previous: *world.bodies[body].position(),
            });
        }
    }

    pub fn sample(&self, world: &PhysicsWorld, scene: &mut Scene, alpha: f32) {
        // The first sphere and authored blocks stay at stable indices for the whole clip.
        let blocks = self.initial.blocks.len();
        scene.spheres.truncate(1);
        scene.blocks.truncate(blocks);
        scene.sphere_scales.clear();
        scene.sphere_scales.push([1.; 3]);
        scene.sphere_rotations.clear();
        scene
            .sphere_rotations
            .push(self.rotations[0].slerp(self.rotations[1], alpha).to_array());
        scene.block_rotations.clear();
        scene.block_rotations.resize(blocks, IDENTITY);
        let pose = if alpha == 1. {
            self.current
        } else {
            self.previous.interpolate(self.current, alpha)
        };
        pose.append(scene);
        self.cloth.append(scene, alpha);
        scene.block_generations.clear();
        scene.block_generations.resize(scene.blocks.len(), 0);
        self.particles.append(scene, alpha);

        let panel = self.initial.blocks[self.cfg.breakable];
        let inside = self.initial.blocks[self.cfg.deck].center;
        if let Some(tick) = self.fracture_tick {
            scene.block_generations[self.cfg.breakable] = tick;
            scene.blocks[self.cfg.breakable].center = inside;
            scene.blocks[self.cfg.breakable].half_size = [0.001; 3];
        }
        for i in 0..SHARDS {
            scene
                .block_generations
                .push(self.fracture_tick.unwrap_or(0));
            if let Some(part) = self.fragments.get(i) {
                let now = world.bodies[part.body].position();
                let p = part.previous.translation.lerp(now.translation, alpha);
                let q = part.previous.rotation.slerp(now.rotation, alpha);
                cuboid(scene, p, shard_size(panel), q, panel.material);
            } else {
                cuboid(
                    scene,
                    inside.into(),
                    [0.001; 3],
                    Rotation::IDENTITY,
                    panel.material,
                );
            }
        }
    }
}

fn shard_size(panel: Block) -> Point {
    let [x, y, z] = panel.half_size;
    [x, y * 0.5, z / 3.]
}

#[cfg(test)]
mod tests;
