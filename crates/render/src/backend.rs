//! Graphics API selection, and what the renderer can do with each API.

pub(super) mod webgl2;

/// Native graphics backend selection for a new renderer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RendererSelection {
    /// Honor `WGPU_BACKEND` and wgpu's automatic backend choice.
    #[default]
    Auto,
    /// Vulkan.
    Vulkan,
    /// OpenGL or OpenGL ES.
    Gl,
    /// Direct3D 12.
    Dx12,
    /// Metal.
    Metal,
}

#[cfg(not(target_arch = "wasm32"))]
impl RendererSelection {
    pub(super) fn backends(self) -> Option<wgpu::Backends> {
        match self {
            Self::Auto => None,
            Self::Vulkan => Some(wgpu::Backends::VULKAN),
            Self::Gl => Some(wgpu::Backends::GL),
            Self::Dx12 => Some(wgpu::Backends::DX12),
            Self::Metal => Some(wgpu::Backends::METAL),
        }
    }
}

/// Graphics API to try for one browser renderer initialization.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrowserBackend {
    /// The browser's WebGPU implementation.
    WebGpu,
    /// WebGL2 through wgpu's GL backend.
    WebGl2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RendererBackend {
    pub(super) wgpu_backend: wgpu::Backend,
}

impl RendererBackend {
    pub(super) const fn from_wgpu(backend: wgpu::Backend) -> Self {
        Self { wgpu_backend: backend }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) const fn supports_visibility(self) -> bool {
        !matches!(self.wgpu_backend, wgpu::Backend::Gl)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) const fn supports_visibility(self) -> bool {
        true
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) const fn uses_uniform_scene_tables(self) -> bool {
        matches!(self.wgpu_backend, wgpu::Backend::Gl)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) const fn uses_uniform_scene_tables(self) -> bool {
        false
    }

    pub(super) fn required_limits(self) -> wgpu::Limits {
        #[cfg(target_arch = "wasm32")]
        if self.wgpu_backend == wgpu::Backend::Gl {
            return webgl2::required_limits();
        }
        wgpu::Limits::default()
    }

    pub(super) fn scene_shader(self) -> std::borrow::Cow<'static, str> {
        if self.uses_uniform_scene_tables() {
            return webgl2::scene_shader();
        }
        crate::scene::native_scene_shader()
    }
}
