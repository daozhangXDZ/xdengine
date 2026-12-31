//! Compile once for each cache state. No graph construction in the render loop.
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU32, Ordering};
use xd_scene::{Schedule, StorePolicy};

/// One resource layout owns all four shadow cache plans, independent of device lifetime.
pub(super) fn next_epoch() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pass {
    Prepare,
    Bin,
    Sun,
    Local,
    Mirror,
    Main,
    Horizontal,
    Vertical,
    Contours,
    History,
    Display,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Handle {
    epoch: u32,
    slot: usize,
}
struct Resource {
    name: &'static str,
    version: u32,
    bytes: u64,
    imported: bool,
}
struct Node {
    op: Pass,
    reads: Vec<Handle>,
    writes: Vec<Handle>,
}
struct Graph {
    epoch: u32,
    resources: Vec<Resource>,
    nodes: Vec<Node>,
}
pub(super) struct Plan {
    pub order: Vec<Pass>,
    pub report: Value,
}
impl Graph {
    fn new(epoch: u32) -> Self {
        Self {
            epoch,
            resources: vec![],
            nodes: vec![],
        }
    }
    fn resource(&mut self, name: &'static str, bytes: u64, imported: bool) -> Handle {
        let version = self.resources.iter().filter(|r| r.name == name).count() as u32;
        let h = Handle {
            epoch: self.epoch,
            slot: self.resources.len(),
        };
        self.resources.push(Resource {
            name,
            version,
            bytes,
            imported,
        });
        h
    }
    fn add(&mut self, op: Pass, reads: &[Handle], writes: &[Handle]) {
        self.nodes.push(Node {
            op,
            reads: reads.into(),
            writes: writes.into(),
        });
    }
    fn compile(self, roots: &[Handle], schedule: Schedule) -> Result<Plan, String> {
        let mut producers = vec![None; self.resources.len()];
        let valid = |h: &Handle| h.epoch == self.epoch && h.slot < producers.len();
        if !self
            .nodes
            .iter()
            .flat_map(|n| n.reads.iter().chain(&n.writes))
            .chain(roots)
            .all(valid)
        {
            return Err("stale frame graph handle".into());
        }
        for (i, node) in self.nodes.iter().enumerate() {
            for w in &node.writes {
                let r = &self.resources[w.slot];
                if node.reads.contains(w) {
                    return Err(format!("attachment feedback: {}", r.name));
                }
                if r.imported || producers[w.slot].replace(i).is_some() {
                    return Err(format!("repeated producer: {}", r.name));
                }
            }
        }
        let mut dependencies = vec![Vec::new(); self.nodes.len()];
        let producer = |h: &Handle| -> Result<Option<usize>, String> {
            let r = &self.resources[h.slot];
            if !r.imported && producers[h.slot].is_none() {
                return Err(format!("read before write: {}", r.name));
            }
            Ok(producers[h.slot])
        };
        for (i, node) in self.nodes.iter().enumerate() {
            for h in &node.reads {
                if let Some(prev) = producer(h)? {
                    dependencies[i].push(prev);
                }
            }
        }
        fn visit(
            i: usize,
            edges: &[Vec<usize>],
            mark: &mut [u8],
            order: &mut Vec<usize>,
        ) -> Result<(), String> {
            match mark[i] {
                1 => return Err("frame graph cycle".into()),
                2 => return Ok(()),
                _ => {}
            }
            mark[i] = 1;
            for &dep in &edges[i] {
                visit(dep, edges, mark, order)?;
            }
            mark[i] = 2;
            order.push(i);
            Ok(())
        }
        let mut mark = vec![0; self.nodes.len()];
        let mut order = Vec::new();
        for root in roots {
            if let Some(i) = producer(root)? {
                visit(i, &dependencies, &mut mark, &mut order)?;
            }
        }
        let live = order.len();
        for i in 0..self.nodes.len() {
            visit(i, &dependencies, &mut mark, &mut order)?;
        }
        let skipped: Vec<_> = order
            .drain(live..)
            .map(|i| format!("{:?}: unused output", self.nodes[i].op))
            .collect();
        if schedule == Schedule::Fixed {
            if dependencies
                .iter()
                .enumerate()
                .any(|(i, deps)| deps.iter().any(|j| *j >= i))
            {
                return Err("invalid fixed order".into());
            }
            order = (0..self.nodes.len()).collect();
        }
        let op = |i: usize| format!("{:?}", self.nodes[i].op);
        let mut resources = vec![];
        let mut active = vec![0u64; order.len() + 1];
        for (slot, r) in self.resources.iter().enumerate() {
            let h = Handle {
                epoch: self.epoch,
                slot,
            };
            let mut uses = order.iter().enumerate().filter_map(|(index, &i)| {
                let n = &self.nodes[i];
                (n.writes.contains(&h) || n.reads.contains(&h)).then_some(index)
            });
            let Some(first) = uses.next() else { continue };
            let last = if roots.contains(&h) {
                order.len()
            } else {
                uses.next_back().unwrap_or(first)
            };
            active[first..=last].iter_mut().for_each(|b| *b += r.bytes);
            resources.push(json!({"name":r.name,"version":r.version,"bytes":r.bytes,
                "producer":producers[slot].map(op).unwrap_or_else(||"external".into()),
                "first":first,"last":last,"last_use":order.get(last).copied().map(op).unwrap_or_else(||"export".into())}));
        }
        let report = json!({"generation":self.epoch,"schedule":schedule,"passes":order.iter().copied().map(op).collect::<Vec<_>>(),
            "resources":resources,"unused":skipped,"peak_live_bytes":active.into_iter().max()});
        Ok(Plan {
            order: order.into_iter().map(|i| self.nodes[i].op).collect(),
            report,
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Layout {
    pub epoch: u32,
    pub schedule: Schedule,
    pub store: StorePolicy,
    pub size: [u32; 2],
    pub mirror: bool,
    pub diffusion: bool,
    pub contours: bool,
    pub history: bool,
    pub indirect_bytes: u64,
    pub grid_bytes: u64,
    pub local_bytes: u64,
    pub ibl_bytes: u64,
    pub probe_bytes: u64,
}
impl Layout {
    pub fn plans(self) -> Result<Vec<Plan>, String> {
        (0..4)
            .map(|mask| self.plan(mask & 1 != 0, mask & 2 != 0))
            .collect()
    }
    fn plan(self, sun_dirty: bool, local_dirty: bool) -> Result<Plan, String> {
        use Pass::*;
        let mut g = Graph::new(self.epoch);
        let px = u64::from(self.size[0]) * u64::from(self.size[1]);
        let mut geometry = vec![];
        if self.indirect_bytes > 0 {
            let stream = g.resource("instances", self.indirect_bytes, false);
            g.add(Prepare, &[], &[stream]);
            geometry.push(stream);
        }
        let mut shading = vec![];
        if self.ibl_bytes > 0 {
            shading.push(g.resource("ibl", self.ibl_bytes, true));
        }
        if self.probe_bytes > 0 {
            shading.push(g.resource("light_probes", self.probe_bytes, true));
        }
        if self.grid_bytes > 0 {
            let list = g.resource("light_list", self.grid_bytes, false);
            g.add(Bin, &[], &[list]);
            shading.push(list);
        }
        let sun = g.resource("sun", 4 * 1024 * 1024, !sun_dirty);
        if sun_dirty {
            g.add(Sun, &geometry, &[sun]);
        }
        shading.push(sun);
        let mut persistent = vec![sun];
        if self.local_bytes > 0 {
            let depth = g.resource("local_depth", self.local_bytes, !local_dirty);
            if local_dirty {
                g.add(Local, &geometry, &[depth]);
            }
            shading.push(depth);
            persistent.push(depth);
        }
        shading.extend(geometry);
        if self.mirror {
            let mirror = g.resource("mirror", px * 8, false);
            let color = g.resource("msaa", px * 32, false);
            let depth = g.resource("depth", px * 16, false);
            let mut writes = vec![mirror, color, depth];
            if self.diffusion {
                writes.push(g.resource("diffuse_msaa", px * 32, false));
                writes.push(g.resource("scatter", px * 8, false));
            }
            g.add(Mirror, &shading, &writes);
            shading.push(mirror);
        }
        let hdr = g.resource("linear_hdr", px * 8, false);
        let msaa = g.resource("msaa", px * 32, false);
        let depth = g.resource("depth", px * 16, false);
        let mut writes = vec![msaa, depth];
        let guide = if self.contours || self.diffusion {
            let g0 = g.resource("scatter", px * 8, false);
            writes.extend([g0, g.resource("diffuse_msaa", px * 32, false)]);
            Some(g0)
        } else {
            None
        };
        let flow = self.history.then(|| {
            let f = g.resource("flow", px * 8, false);
            writes.extend([f, g.resource("flow_msaa", px * 32, false)]);
            f
        });
        let pigment = self.contours.then(|| g.resource("pigment", px * 8, false));
        if !self.diffusion {
            writes.push(pigment.unwrap_or(hdr));
        }
        g.add(Main, &shading, &writes);
        if let Some(c) = pigment {
            let mut reads = vec![c, guide.unwrap()];
            if let Some(f) = flow {
                reads.extend([
                    f,
                    g.resource("history", px * 8, true),
                    g.resource("old_flow", px * 8, true),
                ]);
            }
            g.add(Contours, &reads, &[hdr]);
            if let Some(f) = flow {
                let save = [
                    g.resource("history", px * 8, false),
                    g.resource("old_flow", px * 8, false),
                ];
                g.add(History, &[hdr, f], &save);
                persistent.extend(save);
            }
        } else if let Some(scatter) = guide {
            let tmp = g.resource("diffuse_x", px * 8, false);
            g.add(Horizontal, &[msaa, scatter], &[tmp]);
            g.add(Vertical, &[msaa, tmp], &[hdr]);
        }
        let screen = g.resource("display", px * 4, false);
        g.add(Display, &[hdr], &[screen]);
        // HDR exports stay live independently of the display and temporal writes.
        let mut roots = vec![screen, hdr];
        roots.extend(persistent);
        let mut plan = g.compile(&roots, self.schedule)?;
        let per_view =
            48 + 32 * u64::from(self.contours || self.diffusion) + 32 * u64::from(self.history);
        let discard = if self.store == StorePolicy::Retain {
            0
        } else {
            px * (per_view * (1 + u64::from(self.mirror)) - 32 * u64::from(self.diffusion))
        };
        plan.report["discardable_bytes"] = json!(discard);
        plan.report["store"] = json!(self.store);
        plan.report["external_memory_traffic_bytes"] = Value::Null;
        Ok(plan)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_slot_from_an_older_layout_is_stale() {
        let old = Graph::new(next_epoch()).resource("hdr", 8, true);
        let mut resized = Graph::new(next_epoch());
        let current = resized.resource("hdr", 16, true);
        assert_eq!(old.slot, current.slot);
        assert_eq!(
            resized.compile(&[old], Schedule::Graph).err().as_deref(),
            Some("stale frame graph handle")
        );
    }
    #[test]
    fn invalid_dependencies() {
        for mode in 0..4 {
            let mut g = Graph::new(1);
            let a = g.resource("a", 8, false);
            let b = g.resource("b", 8, false);
            match mode {
                0 => g.add(Pass::Main, &[a], &[a]),
                1 => g.add(Pass::Main, &[b], &[a]),
                2 => {
                    g.add(Pass::Main, &[b], &[a]);
                    g.add(Pass::Display, &[a], &[b]);
                }
                _ => g.add(Pass::Main, &[Handle { epoch: 0, slot: 0 }], &[a]),
            };
            assert!(g.compile(&[a], Schedule::Graph).is_err());
        }
    }
    #[test]
    fn reverse_declarations_and_unused_outputs() {
        let mut g = Graph::new(3);
        let a = g.resource("a", 8, false);
        let b = g.resource("b", 8, false);
        let c = g.resource("c", 8, false);
        g.add(Pass::Display, &[a], &[b]);
        g.add(Pass::Mirror, &[], &[c]);
        g.add(Pass::Main, &[], &[a]);
        let plan = g.compile(&[b], Schedule::Graph).unwrap();
        assert_eq!(plan.order, [Pass::Main, Pass::Display]);
        assert_eq!(plan.report["peak_live_bytes"], 16);
    }
}
