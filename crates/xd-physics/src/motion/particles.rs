//! Deterministic mesh particles. No random draws or contacts feed back into Rapier.
use super::{DT, Impact, rig::cuboid};
use rapier3d::prelude::{Rotation as Q, Vector as V};
use xd_scene::{Block, Material, Scene};

#[derive(Clone, Copy, Default)]
struct Chip {
    pos: V,
    prev: V,
    velocity: V,
    axis: V,
    age: u32,
    life: u32,
    generation: u32,
    size: f32,
}

pub struct Particles {
    slots: Vec<Chip>,
    cursor: usize,
    seed: u32,
    deck: Block,
}

impl Particles {
    pub fn new(deck: Block, count: usize, seed: u32) -> Self {
        Self {
            slots: vec![Chip::default(); count],
            cursor: 0,
            seed,
            deck,
        }
    }

    pub fn burst(&mut self, event: &Impact, fracture: bool) {
        let count = if fracture {
            self.slots.len()
        } else {
            ((event.impulse * 3.) as usize)
                .clamp(3, 9)
                .min(self.slots.len())
        };
        let mut rand = || {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((self.seed >> 8) as f32) / 16777216.
        };
        let point = V::from(event.point);
        for _ in 0..count {
            let angle = rand() * std::f32::consts::TAU;
            let axis = V::new(angle.cos(), 2. * rand() - 1., angle.sin()).normalize();
            let outward = V::from(event.normal) * if fracture { 0.42 } else { -0.36 };
            let speed = event.impulse.sqrt().clamp(0.7, 2.) * (0.6 + 0.79 * rand());
            let velocity = (outward + V::new(axis.x, 0.35 + 1.62 * rand(), axis.z)) * speed;
            self.slots[self.cursor] = Chip {
                pos: point,
                prev: point,
                velocity,
                axis,
                age: 0,
                generation: event.tick,
                life: 35 + (rand() * 53.) as u32,
                size: (0.008 + rand() * 0.014) * if fracture { 1. } else { 0.52 },
            };
            self.cursor = (self.cursor + 1) % self.slots.len();
        }
    }

    pub fn step(&mut self) {
        let deck = V::from(self.deck.center);
        let half = V::from(self.deck.half_size);
        for c in &mut self.slots {
            if c.age >= c.life {
                continue;
            }
            c.prev = c.pos;
            c.velocity = (c.velocity - V::Y * (9.81 * DT)) * 0.992;
            c.pos += DT * c.velocity;
            let h = deck.y + half.y + c.size;
            if (c.pos.x - deck.x).abs() < half.x
                && (c.pos.z - deck.z).abs() < half.z
                && c.pos.y < h
                && c.velocity.y < 0.
            {
                c.pos.y = h;
                c.velocity *= V::new(0.72, -0.39, 0.72);
            }
            c.age += 1;
        }
    }

    pub fn count(&self) -> usize {
        self.slots.iter().filter(|c| c.age < c.life).count()
    }

    pub fn append(&self, scene: &mut Scene, t: f32) {
        const IVORY: Material = Material::new([0.93, 0.81, 0.52], 0.63, 0.);
        const OCHRE: Material = Material::new([0.92, 0.28, 0.035], 0.57, 0.);
        for (index, c) in self.slots.iter().enumerate() {
            if c.age >= c.life {
                // Keep dormant slots inside opaque geometry to preserve topology.
                scene.block_generations.push(0);
                cuboid(
                    scene,
                    self.deck.center.into(),
                    [0.001; 3],
                    Q::IDENTITY,
                    IVORY,
                );
                continue;
            }
            scene.block_generations.push(c.generation);
            let age = (c.age as f32 + t - 1.).max(0.);
            let size = c.size * (1. - (age / c.life as f32).powi(3));
            cuboid(
                scene,
                c.prev.lerp(c.pos, t),
                [size * 0.63, size * 0.37, size * 1.42],
                Q::from_axis_angle(c.axis, age * 0.21 + index as f32),
                if index % 3 == 0 { OCHRE } else { IVORY },
            );
        }
    }
}
