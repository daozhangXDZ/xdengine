//! Two edge chains joined by cross and diagonal constraints. The collar has zero inverse mass.
use super::rig::{SCARLET, cuboid};
use rapier3d::prelude::{Rotation as Q, Vector as V};
use xd_scene::{Material, Motion, Scene};

const SEGMENTS: usize = 12;
const LENGTH: f32 = 0.068;
const WIDTH: f32 = 0.117;
type Strip = [[V; 2]; SEGMENTS + 1];

pub struct Cloth {
    pub nodes: Strip,
    previous: Strip,
}

fn pinned(root: V) -> Strip {
    std::array::from_fn(|i| {
        let centre = root - V::X * (i as f32 * LENGTH);
        [-0.5, 0.5].map(|s| centre + V::new(0., 0.8, 0.6) * (s * WIDTH))
    })
}

fn constrain(nodes: &mut Strip, (i, a): (usize, usize), (j, b): (usize, usize), rest: f32) {
    let d = nodes[j][b] - nodes[i][a];
    let correction = d - rest * d.normalize_or_zero();
    if i == 0 {
        nodes[j][b] -= correction;
    } else {
        nodes[i][a] += 0.5 * correction;
        nodes[j][b] -= 0.5 * correction;
    }
}

impl Cloth {
    pub fn new(root: V, cfg: Motion) -> Self {
        let nodes = pinned(root);
        let mut strip = Self {
            nodes,
            previous: nodes,
        };
        if cfg.cloth {
            // Settle the strip under gravity and the configured headwind before frame zero.
            for i in -80..=0 {
                strip.step(root, i, true, cfg.wind_mps);
            }
            strip.previous = strip.nodes;
        }
        strip
    }

    pub fn step(&mut self, root: V, tick: i32, enabled: bool, wind: f32) {
        let rest = pinned(root);
        if !enabled {
            self.previous = self.nodes;
            self.nodes = rest;
            return;
        }
        let last = self.nodes;
        self.nodes[0] = rest[0];
        let dt = super::DT;
        for (i, pair) in self.nodes.iter_mut().enumerate().skip(1) {
            let phase = tick as f32 * dt * 10. - i as f32 * 0.48;
            let lift = V::new(-1., 0.27 + 0.57 * phase.sin(), 0.45 * (phase * 0.73).cos());
            let acceleration = V::Y * -9.81 + lift * (0.58 * wind * wind);
            for (pos, prev) in pair.iter_mut().zip(self.previous[i]) {
                *pos += (*pos - prev) * 0.961 + acceleration * (dt * dt);
            }
        }
        self.previous = last;
        for _ in 0..10 {
            for i in 1..=SEGMENTS {
                constrain(&mut self.nodes, (i, 0), (i, 1), WIDTH);
                for edge in 0..2 {
                    // A two-edge chord limits curvature but still allows buckling.
                    if i >= 2
                        && self.nodes[i][edge].distance(self.nodes[i - 2][edge]) < 1.86 * LENGTH
                    {
                        constrain(&mut self.nodes, (i - 2, edge), (i, edge), 1.86 * LENGTH);
                    }
                    constrain(
                        &mut self.nodes,
                        (i - 1, 1 - edge),
                        (i, edge),
                        (LENGTH * LENGTH + WIDTH * WIDTH).sqrt(),
                    );
                    constrain(&mut self.nodes, (i - 1, edge), (i, edge), LENGTH);
                    let p = &mut self.nodes[i][edge];
                    // Keep cloth behind the collar and project onto the pack's top or back.
                    p.x = p.x.min(root.x - 0.033);
                    let dx = p.x - (root.x - 0.218);
                    let dy = root.y - 0.056 - p.y;
                    if dx > 0. && dy > 0. {
                        if dx < dy {
                            p.x -= dx;
                        } else {
                            p.y += dy;
                        }
                    }
                }
            }
        }
        // Limit transient stretch during sharp changes of anchor velocity.
        for i in 1..=SEGMENTS {
            for edge in 0..2 {
                let a = self.nodes[i - 1][edge];
                let offset = self.nodes[i][edge] - a;
                self.nodes[i][edge] = a + offset.clamp_length_max(LENGTH * 1.06);
            }
        }
    }

    pub fn tip(&self) -> V {
        let [a, b] = self.nodes[SEGMENTS];
        (a + b) * 0.5
    }

    pub fn append(&self, scene: &mut Scene, t: f32) {
        let pair = |i: usize| [0, 1].map(|j| self.previous[i][j].lerp(self.nodes[i][j], t));
        for i in 0..SEGMENTS {
            let [a, b] = pair(i);
            let [c, d] = pair(i + 1);
            let along = ((c - a) + (d - b)) * 0.5;
            let across = ((b - a) + (d - c)) * 0.5;
            let x = along.try_normalize().unwrap_or(V::NEG_X);
            let q = Q::from_rotation_arc(V::X, x);
            let y = q * V::Y;
            let roll = y.cross(across).dot(x).atan2(y.dot(across));
            let mat = if i == SEGMENTS - 2 {
                Material::new([0.98, 0.65, 0.27], 0.65, 0.)
            } else {
                SCARLET
            };
            cuboid(
                scene,
                (a + b + c + d) * 0.25,
                [0.5 * along.length() + 0.003, 0.5 * WIDTH, 0.005],
                Q::from_axis_angle(x, roll) * q,
                mat,
            );
        }
    }
}
