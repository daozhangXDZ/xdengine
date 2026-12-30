//! Device identity, negotiation and validation. wgpu owns backend handles.
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use wgpu::{
    Adapter, Device, Features, Instance, Queue, Surface, TextureFormat, TextureFormatFeatureFlags,
};
static NEXT: AtomicU32 = AtomicU32::new(1);

pub struct Gpu {
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    pub generation: u32,
    requested: Features,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    pub async fn request(
        instance: &Instance,
        surface: Option<&Surface<'_>>,
    ) -> Result<Self, String> {
        Self::request_with(instance, surface, false).await
    }
    pub async fn request_with(
        instance: &Instance,
        surface: Option<&Surface<'_>>,
        timestamps: bool,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("Requesting GPU adapter: {e}"))?;
        let mut requested = Features::empty();
        if !cfg!(target_arch = "wasm32")
            && timestamps
            && adapter.features().contains(Features::TIMESTAMP_QUERY)
        {
            requested |= Features::TIMESTAMP_QUERY;
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("XD portable device"),
                required_features: requested,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("Requesting GPU device: {e}"))?;
        let generation = NEXT.fetch_add(1, Ordering::Relaxed);
        let lost = Arc::new(AtomicBool::new(false));
        // On the Web, wgpu 26 drops the Promise closure at registration.
        // The canvas host instead owns the configured device.lost Promise.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let flag = lost.clone();
            device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Release));
        }
        Ok(Self {
            adapter,
            device,
            queue,
            generation,
            requested,
            lost,
        })
    }
    #[cfg(target_arch = "wasm32")]
    pub fn mark_lost(&self) {
        self.lost.store(true, Ordering::Release)
    }
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
    /// Reject stale handles before submitting commands or changing their CPU mirrors.
    pub fn check_generation(&self, owner: u32) -> Result<(), String> {
        if self.generation != owner || self.lost() {
            return Err("stale device generation".into());
        }
        Ok(())
    }
    pub fn capabilities(&self) -> Capabilities {
        let available = self.adapter.features();
        Capabilities {
            backend: self.adapter.get_info().backend,
            max_dimension: self.device.limits().max_texture_dimension_2d,
            timestamps_available: available.contains(Features::TIMESTAMP_QUERY),
            native_ray_queries_available: available.contains(
                Features::EXPERIMENTAL_RAY_QUERY
                    | Features::EXPERIMENTAL_RAY_TRACING_ACCELERATION_STRUCTURE,
            ),
        }
    }
    pub fn report(&self) -> Value {
        let info = self.adapter.get_info();
        let feature = |f: Features| json!({"available":self.adapter.features().contains(f),"requested":self.requested.contains(f),"enabled":self.device.features().contains(f)});
        let limits = |l: wgpu::Limits| json!({"max_dimension":l.max_texture_dimension_2d,"bindings":l.max_bindings_per_bind_group,"attributes":l.max_vertex_attributes,"storage_bytes":l.max_storage_buffer_binding_size,"workgroups":l.max_compute_workgroups_per_dimension});
        let known = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        let msaa = |f| {
            self.adapter
                .get_texture_format_features(f)
                .flags
                .contains(TextureFormatFeatureFlags::MULTISAMPLE_X4)
        };
        json!({"generation":self.generation,"lost":self.lost(),"name":known(&info.name),"backend":format!("{:?}",info.backend),
            "driver":known(&info.driver),"driver_info":known(&info.driver_info),
            "adapter_limits":limits(self.adapter.limits()),"device_limits":limits(self.device.limits()),
            "rgba16float_x4":msaa(TextureFormat::Rgba16Float),"depth32float_x4":msaa(TextureFormat::Depth32Float),
            "timestamps":feature(Features::TIMESTAMP_QUERY),"indirect_first_instance":feature(Features::INDIRECT_FIRST_INSTANCE),
            "ray_query":feature(Features::EXPERIMENTAL_RAY_QUERY)})
    }
    pub fn check_extent(&self, width: u32, height: u32) -> Result<(), String> {
        let max = self.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width.max(height) > max {
            return Err(format!(
                "Invalid extent {width}×{height}, device limit {max}"
            ));
        }
        Ok(())
    }
    /// Optional lower ceilings exercise admission control without impersonating another adapter.
    pub fn admit(&self, dimension: u32, bindings: u32, limits: [u32; 2]) -> Result<(), String> {
        if self.lost() {
            return Err("device lost: rebuild from scene".into());
        }
        let actual = self.device.limits();
        for (name, need, max) in [
            (
                "dimension",
                dimension,
                limits[0].min(actual.max_texture_dimension_2d),
            ),
            (
                "bindings",
                bindings,
                limits[1].min(actual.max_bindings_per_bind_group),
            ),
        ] {
            if need > max {
                return Err(format!(
                    "device budget: {name} requires {need}, limit {max}"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Capabilities {
    pub backend: wgpu::Backend,
    pub max_dimension: u32,
    pub timestamps_available: bool,
    pub native_ray_queries_available: bool,
}
