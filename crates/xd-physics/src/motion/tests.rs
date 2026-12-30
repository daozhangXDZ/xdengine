use super::{SHARDS, STEPS, Stride, Vector, rig::LINK};
use crate::{STEP, Simulation};
use xd_scene::SceneFile;

fn setup() -> SceneFile {
    SceneFile::parse(include_str!("../../../../web/scenes/crossing.json")).unwrap()
}

fn replay(file: SceneFile) -> Simulation {
    let mut sim = Simulation::with_motion(file.geometry, file.motion.unwrap()).unwrap();
    sim.launch();
    sim
}

fn ticks(sim: &mut Simulation, count: u32) {
    for _ in 0..count {
        assert_eq!(sim.advance(STEP), 1);
    }
}

#[test]
fn history_budget_matches_fixed_snapshot_topology() {
    let file = setup();
    let authored = file.geometry.spheres.len() + file.geometry.blocks.len();
    for (cloth, particles) in [(false, 0), (true, 96)] {
        let motion = xd_scene::Motion {
            cloth,
            particles,
            ..file.motion.unwrap()
        };
        let sim = Simulation::with_motion(file.geometry.clone(), motion).unwrap();
        let scene = sim.scene();
        assert_eq!(
            authored + motion.extra_instances(),
            scene.spheres.len() + scene.blocks.len()
        );
    }
}

#[test]
fn display_30_60_120_hz_agree_through_sleep() {
    let file = setup();
    let mut runs = [30, 60, 120].map(|_| replay(file.clone()));
    let instances = |s: &Simulation| (s.scene().spheres.len(), s.scene().blocks.len());
    let initial = instances(&runs[0]);
    for _ in 0..240 {
        for (s, hz) in runs.iter_mut().zip([30, 60, 120]) {
            for _ in 0..hz / 30 {
                s.advance(1. / hz as f64);
                s.interpolate();
            }
        }
        for other in &runs[1..] {
            assert_eq!(runs[0].motion(), other.motion());
            assert_eq!(runs[0].scene(), other.scene());
        }
        assert_eq!(instances(&runs[0]), initial);
        if runs[0].resting() {
            break;
        }
    }
    assert!(runs.iter().all(Simulation::resting));
    let m = runs[0].motion().unwrap();
    assert_eq!(m.particles, 0);
    assert_eq!(m.velocity, [0.; 3]);
    assert_eq!(m.dropped_events, 0);
    assert!(m.root[0] > 1.99);
}

#[test]
fn support_foot_stays_planted_and_leg_links_keep_length() {
    let mut cfg = setup().motion.unwrap();
    for stride in [0.35, 0.5, 0.6] {
        cfg.stride_m = stride;
        for tick in 0..STEPS * cfg.step_ticks {
            let pose = Stride::sample(tick, cfg, Vector::ZERO);
            let next = Stride::sample(tick + 1, cfg, Vector::ZERO);
            let support = (tick / cfg.step_ticks % 2) as usize;
            assert!(pose.ankles[support].distance(next.ankles[support]) < 1e-6);
            assert!((pose.ankles[support].y - 0.112).abs() < 1e-6);
            for i in 0..2 {
                assert!((pose.hips[i].distance(pose.knees[i]) - LINK).abs() < 2e-6);
                assert!((pose.ankles[i].distance(pose.knees[i]) - LINK).abs() < 2e-6);
            }
        }
    }
}

#[test]
fn half_step_interpolation_and_relaunch_do_not_feed_back() {
    let mut a = replay(setup());
    let mut b = replay(setup());
    let origin = a.scene().clone();
    ticks(&mut a, 194);
    let previous = a.scene().clone();
    a.advance(STEP * 1.5);
    let current = a.scene().clone();
    a.interpolate();
    for i in 0..2 {
        let sample = Vector::from(a.scene().spheres[i].center);
        let p = Vector::from(previous.spheres[i].center);
        let q = Vector::from(current.spheres[i].center);
        assert!(sample.distance((p + q) * 0.5) < 1e-5);
        assert!(p.distance(q) > 1e-4);
    }
    let sample = a.scene().clone();
    assert_eq!(a.advance(0.), 0);
    assert_eq!(a.scene(), &sample);
    a.advance(STEP * 0.5 + 1e-10);
    ticks(&mut b, 196);
    assert_eq!(a.motion(), b.motion());
    assert_eq!(a.scene(), b.scene());
    a.launch();
    assert_eq!(a.scene(), &origin);
    assert!(a.motion().unwrap().events.is_empty());
    ticks(&mut a, 196);
    assert_eq!(a.scene(), b.scene());
    assert_eq!(a.motion(), b.motion());
}

#[test]
fn measured_ball_contacts_trigger_one_break_and_real_rigid_shards() {
    let mut sim = replay(setup());
    ticks(&mut sim, 155);
    assert!(sim.motion().unwrap().events.is_empty());
    assert_eq!(sim.motion().unwrap().particles, 0);
    ticks(&mut sim, 41);
    let m = sim.motion().unwrap();
    let w = sim.walk.as_ref().unwrap();
    let foot = m.events.iter().find(|e| e.other == "foot:1").unwrap();
    let panel = m.events.iter().find(|e| e.other == "block:1").unwrap();
    assert!(foot.tick < panel.tick && panel.impulse >= w.cfg.fracture_impulse);
    assert!((panel.point[0] - 0.569).abs() < 0.003);
    assert!(panel.normal[0] > 0.99);
    assert!(m.events.iter().all(|e| e.impulse > 0.
        && Vector::from(e.point).is_finite()
        && (Vector::from(e.normal).length() - 1.).abs() < 1e-4));
    assert_eq!(Some(panel.tick), m.fracture_tick);
    assert_eq!(m.fragments, SHARDS);
    assert!(!sim.world.bodies.contains(w.panel));
    assert!(m.particles > 0 && m.particles <= w.cfg.particles);
    let generations = &sim.scene().block_generations;
    assert_eq!(generations.len(), sim.scene().blocks.len());
    assert_eq!(generations[w.cfg.breakable], panel.tick);
    assert!(
        generations
            .iter()
            .rev()
            .take(SHARDS)
            .all(|&g| g == panel.tick)
    );
    let shard = w.fragments[0].body;
    let before = *sim.world.bodies[shard].position();
    ticks(&mut sim, 24);
    assert_ne!(&before, sim.world.bodies[shard].position());
    assert_eq!(sim.motion().unwrap().fragments, SHARDS);

    let mut file = setup();
    file.motion.as_mut().unwrap().fracture_impulse = 1000.;
    let mut intact = replay(file.clone());
    ticks(&mut intact, 220);
    assert!(
        intact
            .motion()
            .unwrap()
            .events
            .iter()
            .any(|e| e.other == "block:1")
    );
    assert_eq!(intact.motion().unwrap().fragments, 0);

    file.geometry.spheres[0].center[2] = -0.58;
    file.motion.as_mut().unwrap().fracture_impulse = 0.28;
    let mut miss = replay(file);
    ticks(&mut miss, 355);
    assert!(miss.motion().unwrap().events.is_empty());
    assert_eq!(miss.motion().unwrap().fracture_tick, None);
}

#[test]
fn cloth_and_particle_options_leave_rigid_events_unchanged() {
    let mut file = setup();
    let mut dynamic = replay(file.clone());
    let cfg = file.motion.as_mut().unwrap();
    cfg.cloth = false;
    cfg.particles = 0;
    let mut reduced = replay(file);
    let mut file = setup();
    file.motion.as_mut().unwrap().seed += 7;
    let mut reseeded = replay(file);
    let mut max_stretch = 0.0f32;
    let mut tip_delta = 0.0f32;
    for tick in 1..=540 {
        dynamic.advance(STEP);
        reduced.advance(STEP);
        let w = dynamic.walk.as_ref().unwrap();
        let [a, b] = w.cloth.nodes[0];
        assert!(w.current.collar().distance((a + b) * 0.5) < 1e-6);
        for pair in w.cloth.nodes.windows(2) {
            for (p, q) in pair[0].into_iter().zip(pair[1]) {
                let d = p.distance(q);
                assert!(d.is_finite());
                max_stretch = max_stretch.max(d / 0.068);
            }
        }
        let m = dynamic.motion().unwrap();
        let off = reduced.motion().unwrap();
        assert_eq!(m.events, off.events);
        assert_eq!(m.knees, off.knees);
        assert_eq!(m.ball, off.ball);
        assert_eq!(off.particles, 0);
        tip_delta = tip_delta.max(Vector::from(m.cloth_tip).distance(off.cloth_tip.into()));
        if tick <= 196 {
            reseeded.advance(STEP);
            assert_eq!(m.events, reseeded.motion().unwrap().events);
            if tick == 196 {
                assert_ne!(dynamic.scene().blocks, reseeded.scene().blocks);
            }
        }
    }
    assert!(tip_delta > 0.14);
    assert!(max_stretch <= 1.061, "{max_stretch}");
}
