use cef::{AcceleratedPaintInfo, sys};

#[cfg(target_os = "linux")]
pub fn import(device: &wgpu::Device, info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
    use std::os::fd::BorrowedFd;
    use wgpu::hal::api::Vulkan;
    anyhow::ensure!(info.plane_count == 1, "{} planes", info.plane_count);
    let plane = &info.planes[0];
    let format = match *info.format.as_ref() {
        sys::cef_color_type_t::CEF_COLOR_TYPE_BGRA_8888 => wgpu::TextureFormat::Bgra8Unorm,
        sys::cef_color_type_t::CEF_COLOR_TYPE_RGBA_8888 => wgpu::TextureFormat::Rgba8Unorm,
        other => anyhow::bail!("color type {other:?}"),
    };
    let size = wgpu::Extent3d { width: info.extra.coded_size.width as u32, height: info.extra.coded_size.height as u32, depth_or_array_layers: 1 };
    let fd = unsafe { BorrowedFd::borrow_raw(plane.fd) }.try_clone_to_owned()?;
    let hal_desc = wgpu::hal::TextureDescriptor {
        label: Some("cef-shared"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        texture_binding_view_dimension: None,
        view_formats: vec![],
    };
    let hal = unsafe {
        let dev = device.as_hal::<Vulkan>().ok_or_else(|| anyhow::anyhow!("not a Vulkan device"))?;
        dev.texture_from_dmabuf_fd(fd, &hal_desc, info.modifier, plane.stride as u64, plane.offset)
    }
    .map_err(|e| anyhow::anyhow!("dmabuf import: {e:?}"))?;
    Ok(unsafe {
        device.create_texture_from_hal::<Vulkan>(
            hal,
            &wgpu::TextureDescriptor {
                label: Some("cef-shared"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::TextureUses::RESOURCE,
            true,
        )
    })
}

#[cfg(target_os = "macos")]
pub fn import(device: &wgpu::Device, info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
    use objc2_io_surface::IOSurfaceRef;
    use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
    use wgpu::hal::api::Metal;
    let surface = std::ptr::NonNull::new(info.shared_texture_io_surface.cast::<IOSurfaceRef>()).ok_or_else(|| anyhow::anyhow!("no IOSurface"))?;
    let (format, pixel) = match *info.format.as_ref() {
        sys::cef_color_type_t::CEF_COLOR_TYPE_BGRA_8888 => (wgpu::TextureFormat::Bgra8Unorm, MTLPixelFormat::BGRA8Unorm),
        sys::cef_color_type_t::CEF_COLOR_TYPE_RGBA_8888 => (wgpu::TextureFormat::Rgba8Unorm, MTLPixelFormat::RGBA8Unorm),
        other => anyhow::bail!("color type {other:?}"),
    };
    let (width, height) = (info.extra.coded_size.width as u32, info.extra.coded_size.height as u32);
    let desc = MTLTextureDescriptor::new();
    unsafe {
        desc.setWidth(width as _);
        desc.setHeight(height as _);
        desc.setTextureType(MTLTextureType::Type2D);
        desc.setPixelFormat(pixel);
        desc.setUsage(MTLTextureUsage::ShaderRead);
        desc.setStorageMode(MTLStorageMode::Managed);
    }
    let hal = unsafe {
        let dev = device.as_hal::<Metal>().ok_or_else(|| anyhow::anyhow!("not a Metal device"))?;
        let raw = dev.raw_device().newTextureWithDescriptor_iosurface_plane(&desc, surface.as_ref(), 0).ok_or_else(|| anyhow::anyhow!("IOSurface texture"))?;
        <Metal as wgpu::hal::Api>::Device::texture_from_raw(raw, format, MTLTextureType::Type2D, 1, 1, wgpu::hal::CopyExtent { width, height, depth: 1 }, None)
    };
    Ok(unsafe {
        device.create_texture_from_hal::<Metal>(
            hal,
            &wgpu::TextureDescriptor {
                label: Some("cef-shared"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::TextureUses::RESOURCE,
            true,
        )
    })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn import(_device: &wgpu::Device, _info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
    anyhow::bail!("shared texture import isn't implemented on this platform yet")
}
