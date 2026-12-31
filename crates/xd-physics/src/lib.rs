//! Fixed-step Rapier bridge for static boxes, dynamic spheres and articulated motion.
mod motion;
use motion::Walk;
pub use motion::{Impact, MotionReport};
use rapier3d::prelude::*;
use xd_scene::{Motion, Scene};

const STEP: f64 = 1.0 / 120.0;
const MAX_STEPS: u32 = 8;

pub struct Simulation {
    scene: Scene,
    previous: Vec<Vector>,
    world: PhysicsWorld,
    balls: Vec<RigidBodyHandle>,
    walk: Option<Box<Walk>>,
    remainder: f64,
}

impl Simulation {
    pub fn new(scene: Scene) -> Self {
        Self::build(scene, None)
    }

    pub fn with_motion(scene: Scene, cfg: Motion) -> Result<Self, String> {
        cfg.validate(&scene)?;
        Ok(Self::build(scene, Some(cfg)))
    }

    fn build(mut scene: Scene, cfg: Option<Motion>) -> Self {
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = STEP as f32;
        let mut panel = None;
        for (index, b) in scene.blocks.iter().enumerate() {
            let [x, y, z] = b.half_size;
            let (body, _) = world.insert(
                RigidBodyBuilder::fixed().translation(b.center.into()),
                ColliderBuilder::cuboid(x, y, z).user_data(index as u128),
            );
            if cfg.is_some_and(|c| c.breakable == index) {
                panel = Some(body);
            }
        }
        let balls = scene
            .spheres
            .iter()
            .map(|s| {
                let body = RigidBodyBuilder::dynamic()
                    .translation(s.center.into())
                    .ccd_enabled(true);
                let shape = ColliderBuilder::ball(s.radius);
                if cfg.is_some() {
                    world
                        .insert(
                            body.linear_damping(0.45).angular_damping(1.4),
                            shape.mass(0.43).restitution(0.36),
                        )
                        .0
                } else {
                    world.insert(body, shape.restitution(0.64)).0
                }
            })
            .collect();
        let previous = scene
            .spheres
            .iter()
            .map(|s| Vector::from(s.center))
            .collect();
        let walk = cfg.map(|c| {
            let w = Box::new(Walk::new(
                c,
                &scene,
                &mut world,
                panel.expect("validated panel"),
            ));
            w.sample(&world, &mut scene, 1.);
            w
        });
        Self {
            walk,
            previous,
            scene,
            world,
            balls,
            remainder: 0.,
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    pub fn motion(&self) -> Option<MotionReport<'_>> {
        self.walk
            .as_ref()
            .map(|w| w.report(&self.world.bodies[self.balls[0]]))
    }

    /// A reproducible launch even when the button is pressed mid-flight.
    pub fn launch(&mut self) {
        self.launch_with_velocity(None);
    }

    pub fn launch_with_velocity(&mut self, velocity: Option<xd_scene::Point>) {
        if let Some(w) = self.walk.as_ref() {
            if w.tick > 0 || self.remainder > 0. {
                *self = Self::build(w.initial.clone(), Some(w.cfg));
            }
            return;
        }
        for (i, &id) in self.balls.iter().enumerate() {
            let v = velocity
                .map(Vector::from)
                .unwrap_or_else(|| Vector::Y * (3.2 + 0.55 * (i % 4) as f32));
            self.world.bodies[id].set_linvel(v, true);
        }
    }

    pub fn resting(&self) -> bool {
        self.walk.as_ref().is_none_or(|w| w.resting(&self.world))
            && self
                .balls
                .iter()
                .all(|&id| self.world.bodies[id].is_sleeping())
    }

    /// Discard backlog after a long suspension. No variable-length solver steps.
    pub fn advance(&mut self, seconds: f64) -> u32 {
        if !seconds.is_finite() || seconds <= 0. {
            return 0;
        }
        self.remainder += seconds.min(STEP * f64::from(MAX_STEPS));
        let steps = (self.remainder / STEP).floor() as u32;
        self.remainder -= f64::from(steps) * STEP;
        let mut advanced = 0;
        for i in 0..steps {
            if self.walk.is_some() && self.resting() {
                self.remainder = 0.;
                break;
            }
            if i + 1 == steps {
                for (p, &id) in self.previous.iter_mut().zip(&self.balls) {
                    *p = self.world.bodies[id].translation();
                }
            }
            if let Some(w) = self.walk.as_mut() {
                w.step(&mut self.world, self.balls[0]);
            } else {
                self.world.step();
            }
            advanced += 1;
        }
        self.sample_current();
        advanced
    }

    /// Re-read the latest snapshot without stepping the solver.
    pub fn sample_current(&mut self) {
        for (s, &id) in self.scene.spheres.iter_mut().zip(&self.balls) {
            s.center = self.world.bodies[id].translation().into();
        }
        if let Some(w) = &self.walk {
            w.sample(&self.world, &mut self.scene, 1.);
        }
    }

    /// Sample the last complete interval for display. Exact tick captures use advance alone.
    pub fn interpolate(&mut self) {
        if self.resting() {
            return;
        }
        let alpha = (self.remainder / STEP) as f32;
        if let Some(w) = &self.walk {
            w.sample(&self.world, &mut self.scene, alpha);
        }
        for ((s, &previous), &id) in self
            .scene
            .spheres
            .iter_mut()
            .zip(&self.previous)
            .zip(&self.balls)
        {
            let current = self.world.bodies[id].translation();
            s.center = (previous + (current - previous) * alpha).into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_doorway_ball_replays_at_30_60_and_120_hz() {
        let cfg =
            xd_scene::SceneFile::parse(include_str!("../../../web/scenes/atrium.json")).unwrap();
        let position = |steps: u32| {
            let mut sim = Simulation::new(cfg.geometry.clone());
            sim.launch_with_velocity(cfg.launch_velocity);
            for _ in 0..120 / steps {
                assert_eq!(sim.advance(STEP * f64::from(steps)), steps);
                sim.interpolate();
            }
            sim.sample_current();
            sim.scene().spheres[0].center
        };
        let expected = position(1);
        assert!(expected[0].abs() < 0.15 && (expected[1] - 0.39).abs() < 0.01);
        assert_eq!(position(2), expected);
        assert_eq!(position(4), expected);
    }

    #[test]
    fn step_budget_survives_resuming_tab() {
        let mut sim = Simulation::new(xd_scene::studio());
        assert_eq!(sim.advance(f64::NAN), 0);
        assert_eq!(sim.advance(STEP / 2.), 0);
        assert_eq!(sim.advance(60.), MAX_STEPS);
        assert_eq!(sim.advance(STEP / 2. + 1e-10), 1);
    }

    #[test]
    fn interpolation_does_not_feed_back_into_physics() {
        let mut a = Simulation::new(xd_scene::studio());
        let mut b = Simulation::new(xd_scene::studio());
        a.launch();
        b.launch();
        a.advance(STEP * 1.5);
        let current = a.scene().spheres[0].center[1];
        a.interpolate();
        assert!((a.scene().spheres[0].center[1] - (1.28 + current) * 0.5).abs() < 1e-5);
        a.advance(STEP * 0.5 + 1e-10);
        b.advance(2. * STEP);
        assert_eq!(a.scene(), b.scene());
    }

    #[test]
    fn flight_bounce_and_sleep() {
        let initial = xd_scene::studio();
        let mut sim = Simulation::new(initial.clone());
        sim.launch();
        for _ in 0..15 {
            sim.advance(1. / 60.);
        }
        assert!(sim.scene().spheres[0].center[1] > 1.70);
        let mut rebound = false;
        for _ in 0..600 {
            let y = sim.scene().spheres[0].center[1];
            sim.advance(1. / 60.);
            rebound |= y < 1.35 && sim.scene().spheres[0].center[1] > y + 0.01;
        }
        assert!(rebound && sim.resting());
        for (s, start) in sim.scene().spheres.iter().zip(initial.spheres) {
            assert!((s.center[1] - start.center[1]).abs() < 0.01);
        }
    }
}
