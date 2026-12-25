//! Linux zero-copy DMA-BUF texture import (`cef::on_accelerated_paint` -> Vulkan -> `wgpu 30`).
//! Eliminates the GPU -> CPU -> GPU `on_paint` readback copy so WebGL/CSS/video run at native speed.

use std::ffi::CStr;
use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use ash::vk;
use egui_wgpu::wgpu;
use egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupExisting};

/// A dup'd single-plane BGRA8 Linux DMA-BUF frame handed off from CEF's `on_accelerated_paint`.
#[derive(Debug)]
pub struct DmabufFrame {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub offset: u64,
    pub modifier: u64,
    pub fd: OwnedFd,
}

impl DmabufFrame {
    /// Duplicates `raw_fd` immediately (CEF closes its original fd after `on_accelerated_paint`).
    #[must_use]
    pub fn dup_from_raw(
        raw_fd: RawFd,
        width: u32,
        height: u32,
        stride: u32,
        offset: u64,
        modifier: u64,
    ) -> Option<Self> {
        if raw_fd < 0 || width == 0 || height == 0 {
            return None;
        }
        let dup_fd = unsafe { libc::dup(raw_fd) };
        if dup_fd < 0 {
            return None;
        }
        Some(Self {
            width,
            height,
            stride,
            offset,
            modifier,
            fd: unsafe { OwnedFd::from_raw_fd(dup_fd) },
        })
    }
}

/// Attempts to create a `WgpuConfiguration` backed by a Vulkan device with
/// `VK_KHR_external_memory_fd` and `VK_EXT_image_drm_format_modifier` enabled.
/// Returns `(config, true)` on success or `(WgpuConfiguration::default(), false)` to fall back cleanly.
pub fn try_create_dmabuf_wgpu_config() -> (WgpuConfiguration, bool) {
    match create_dmabuf_wgpu_setup() {
        Ok(existing) => {
            let mut cfg = WgpuConfiguration::default();
            cfg.wgpu_setup = WgpuSetup::Existing(existing);
            (cfg, true)
        }
        Err(err) => {
            eprintln!("[shizu] DMA-BUF zero-copy unavailable ({err}); falling back to on_paint");
            (WgpuConfiguration::default(), false)
        }
    }
}

fn create_dmabuf_wgpu_setup() -> Result<WgpuSetupExisting, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });

    // Prefer a real hardware GPU over software llvmpipe/CPU adapters.
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let adapter = adapters
        .into_iter()
        .max_by_key(|a| match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 4,
            wgpu::DeviceType::IntegratedGpu => 3,
            wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Other => 1,
            wgpu::DeviceType::Cpu => 0,
        })
        .ok_or_else(|| "no Vulkan adapter found".to_owned())?;

    if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return Err("only software CPU Vulkan adapter available".to_owned());
    }

    let features = wgpu::Features::default();
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());

    let (device, queue) = unsafe {
        let hal_adapter = adapter
            .as_hal::<wgpu_hal::api::Vulkan>()
            .ok_or_else(|| "adapter is not Vulkan".to_owned())?;

        let raw_instance = hal_adapter.shared_instance().raw_instance();
        let phys = hal_adapter.raw_physical_device();

        let avail_exts = raw_instance
            .enumerate_device_extension_properties(phys)
            .map_err(|e| format!("enumerate_device_extension_properties failed: {e}"))?;
        let has_ext = |target: &CStr| {
            avail_exts
                .iter()
                .any(|p| p.extension_name_as_c_str().ok() == Some(target))
        };

        let ext_mem_fd = ash::khr::external_memory_fd::NAME;
        let ext_drm_mod = ash::ext::image_drm_format_modifier::NAME;
        if !has_ext(ext_mem_fd) || !has_ext(ext_drm_mod) {
            return Err("missing VK_KHR_external_memory_fd or VK_EXT_image_drm_format_modifier".to_owned());
        }

        let mut enabled_exts: Vec<&'static CStr> = hal_adapter.required_device_extensions(features);
        for extra in [ext_mem_fd, ext_drm_mod] {
            if !enabled_exts.contains(&extra) {
                enabled_exts.push(extra);
            }
        }

        let mut phd_features = hal_adapter.physical_device_features(&enabled_exts, features);
        let qf_props = raw_instance.get_physical_device_queue_family_properties(phys);
        let family_index = qf_props
            .iter()
            .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .ok_or_else(|| "no Vulkan graphics queue family".to_owned())? as u32;

        let queue_priorities = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family_index)
            .queue_priorities(&queue_priorities)];

        let ext_ptrs: Vec<*const std::os::raw::c_char> =
            enabled_exts.iter().map(|c| c.as_ptr()).collect();

        let mut device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&ext_ptrs);
        device_info = phd_features.add_to_device_create(device_info);

        let raw_device = raw_instance
            .create_device(phys, &device_info, None)
            .map_err(|e| format!("vkCreateDevice failed: {e}"))?;

        let open_device = hal_adapter
            .device_from_raw(
                raw_device,
                None,
                &enabled_exts,
                features,
                &limits,
                &wgpu::MemoryHints::Performance,
                family_index,
                0,
            )
            .map_err(|e| format!("device_from_raw failed: {e}"))?;

        adapter
            .create_device_from_hal::<wgpu_hal::api::Vulkan>(
                open_device,
                &wgpu::DeviceDescriptor {
                    label: Some("shizu_dmabuf_device"),
                    required_features: features,
                    required_limits: limits,
                    experimental_features: wgpu::ExperimentalFeatures::disabled(),
                    memory_hints: wgpu::MemoryHints::Performance,
                    trace: wgpu::Trace::Off,
                },
            )
            .map_err(|e| format!("create_device_from_hal failed: {e}"))?
    };

    eprintln!(
        "[shizu] Zero-copy DMA-BUF Vulkan enabled on {}",
        adapter.get_info().name
    );
    Ok(WgpuSetupExisting {
        instance,
        adapter,
        device,
        queue,
    })
}

/// Imports a single-plane BGRA8 Linux DMA-BUF frame directly into a sampled `wgpu::Texture`
/// with zero CPU readback and zero buffer copies.
pub fn import_dmabuf_texture(
    device: &wgpu::Device,
    frame: &DmabufFrame,
) -> Result<wgpu::Texture, String> {
    let wgpu_desc = wgpu::TextureDescriptor {
        label: Some("cef_dmabuf_bgra"),
        size: wgpu::Extent3d {
            width: frame.width,
            height: frame.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };

    let hal_desc = wgpu_hal::TextureDescriptor {
        label: Some("cef_dmabuf_bgra"),
        size: wgpu_desc.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUses::RESOURCE,
        memory_flags: wgpu_hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };

    // Duplicate the fd for Vulkan (Vulkan takes ownership of the fd passed to vkAllocateMemory).
    let import_fd = unsafe { libc::dup(frame.fd.as_raw_fd()) };
    if import_fd < 0 {
        return Err("libc::dup failed".to_owned());
    }

    let hal_tex = unsafe {
        let hal_device = device
            .as_hal::<wgpu_hal::api::Vulkan>()
            .ok_or_else(|| {
                libc::close(import_fd);
                "device is not Vulkan".to_owned()
            })?;
        let raw_device = hal_device.raw_device();
        let raw_instance = hal_device.shared_instance().raw_instance();
        let phys = hal_device.raw_physical_device();

        let plane_layout = [vk::SubresourceLayout {
            offset: frame.offset,
            size: 0,
            row_pitch: frame.stride as u64,
            array_pitch: 0,
            depth_pitch: 0,
        }];
        let mut drm_mod_info = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default()
            .drm_format_modifier(frame.modifier)
            .plane_layouts(&plane_layout);
        let mut ext_mem_img = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);

        let image_info = vk::ImageCreateInfo::default()
            .push_next(&mut ext_mem_img)
            .push_next(&mut drm_mod_info)
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::B8G8R8A8_UNORM)
            .extent(vk::Extent3D {
                width: frame.width,
                height: frame.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(vk::ImageUsageFlags::SAMPLED)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let vk_image = raw_device.create_image(&image_info, None).map_err(|e| {
            libc::close(import_fd);
            format!("vkCreateImage (DMA-BUF) failed: {e}")
        })?;

        let mem_req = raw_device.get_image_memory_requirements(vk_image);
        let mem_props = raw_instance.get_physical_device_memory_properties(phys);
        let Some(mem_type_idx) = (0..mem_props.memory_type_count).find(|&i| {
            (mem_req.memory_type_bits & (1 << i)) != 0
                && mem_props.memory_types[i as usize]
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
        }).or_else(|| {
            (0..mem_props.memory_type_count).find(|&i| (mem_req.memory_type_bits & (1 << i)) != 0)
        }) else {
            raw_device.destroy_image(vk_image, None);
            libc::close(import_fd);
            return Err("no compatible memory type for DMA-BUF".to_owned());
        };

        let mut import_fd_info = vk::ImportMemoryFdInfoKHR::default()
            .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT)
            .fd(import_fd);
        let mut dedicated_info = vk::MemoryDedicatedAllocateInfo::default().image(vk_image);
        let alloc_info = vk::MemoryAllocateInfo::default()
            .push_next(&mut import_fd_info)
            .push_next(&mut dedicated_info)
            .allocation_size(mem_req.size)
            .memory_type_index(mem_type_idx);

        let vk_memory = raw_device.allocate_memory(&alloc_info, None).map_err(|e| {
            raw_device.destroy_image(vk_image, None);
            libc::close(import_fd);
            format!("vkAllocateMemory (DMA-BUF import) failed: {e}")
        })?;

        if let Err(e) = raw_device.bind_image_memory(vk_image, vk_memory, 0) {
            raw_device.free_memory(vk_memory, None);
            raw_device.destroy_image(vk_image, None);
            return Err(format!("vkBindImageMemory failed: {e}"));
        }

        hal_device.texture_from_raw(
            vk_image,
            &hal_desc,
            None,
            wgpu_hal::vulkan::TextureMemory::Dedicated(vk_memory),
        )
    };

    Ok(unsafe {
        device.create_texture_from_hal::<wgpu_hal::api::Vulkan>(
            hal_tex,
            &wgpu_desc,
            wgpu::TextureUses::RESOURCE,
        )
    })
}
