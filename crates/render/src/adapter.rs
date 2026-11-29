//! Graphics adapter descriptions for reproducible diagnostics.

use std::fmt;

/// One graphics adapter as wgpu reports it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterReport {
    pub name: String,
    /// Graphics API wgpu drives the adapter through.
    pub backend: String,
    /// Discrete, integrated, virtual, CPU or other.
    pub device_type: String,
    pub driver: String,
    pub driver_info: String,
    pub vendor_id: u32,
    pub device_id: u32,
}

impl From<wgpu::AdapterInfo> for AdapterReport {
    fn from(info: wgpu::AdapterInfo) -> Self {
        let device_type = match info.device_type {
            wgpu::DeviceType::Other => "other",
            wgpu::DeviceType::IntegratedGpu => "integrated GPU",
            wgpu::DeviceType::DiscreteGpu => "discrete GPU",
            wgpu::DeviceType::VirtualGpu => "virtual GPU",
            wgpu::DeviceType::Cpu => "CPU",
        };
        Self {
            name: info.name,
            backend: info.backend.to_string(),
            device_type: device_type.to_owned(),
            driver: info.driver,
            driver_info: info.driver_info,
            vendor_id: info.vendor,
            device_id: info.device,
        }
    }
}

impl fmt::Display for AdapterReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ({}) via {}; driver {} {}; vendor {:#06x}, device {:#06x}",
            self.name,
            self.device_type,
            self.backend,
            or_unknown(&self.driver),
            self.driver_info,
            self.vendor_id,
            self.device_id,
        )
    }
}

fn or_unknown(value: &str) -> &str {
    if value.is_empty() { "unknown" } else { value }
}

/// Adapters available without a window, and the one automatic selection
/// picks among them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AdapterProbe {
    pub adapters: Vec<AdapterReport>,
    /// Index into `adapters` of the automatic choice, if any adapter works.
    pub selected: Option<usize>,
}

/// Lists the adapters of the backends the renderer would use, honoring the
/// same `WGPU_BACKEND` environment variable. A window surface can narrow
/// the choice further, so the running renderer's adapter may differ.
#[must_use]
pub fn probe_adapters() -> AdapterProbe {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        );
        let adapters: Vec<AdapterReport> = instance
            .enumerate_adapters(wgpu::Backends::all())
            .await
            .into_iter()
            .map(|adapter| adapter.get_info().into())
            .collect();
        let selected = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: None,
                ..Default::default()
            })
            .await
            .ok()
            .map(|adapter| AdapterReport::from(adapter.get_info()))
            .and_then(|chosen| {
                adapters.iter().position(|report| *report == chosen)
            });
        AdapterProbe { adapters, selected }
    })
}
