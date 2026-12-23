use cef::{args::Args, *};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc as StdRc;
use std::time::{Duration, Instant};

static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

struct Opts {
    frames: u32,
    height: u32,
    out: Option<PathBuf>,
    preset: Option<PathBuf>,
    url: String,
    warmup: u32,
    width: u32,
}

impl Opts {
    fn from_env() -> anyhow::Result<Self> {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (width, height) = match var("LAYER_SIZE") {
            Some(s) => {
                let (w, h) = s.split_once('x').ok_or_else(|| anyhow::anyhow!("LAYER_SIZE=WxH"))?;
                (w.parse()?, h.parse()?)
            }
            None => (1920, 1080),
        };
        Ok(Self {
            frames: var("LAYER_FRAMES").map(|v| v.parse()).transpose()?.unwrap_or(600),
            height,
            out: var("LAYER_OUT").map(PathBuf::from),
            preset: var("LAYER_PRESET").map(PathBuf::from),
            url: var("LAYER_URL").unwrap_or_else(|| "https://deadv1z.com/play/?embed&layers=rings".into()),
            warmup: var("LAYER_WARMUP").map(|v| v.parse()).transpose()?.unwrap_or(240),
            width,
        })
    }
}

#[derive(Default)]
struct Paint {
    copy_us: Vec<u64>,
    error: Option<String>,
    frames: u32,
    software: u32,
    texture: Option<wgpu::Texture>,
}

#[derive(Clone)]
struct Handler {
    device: wgpu::Device,
    paint: StdRc<RefCell<Paint>>,
    queue: wgpu::Queue,
    size: (u32, u32),
}

impl Handler {
    fn accept(&self, info: &AcceleratedPaintInfo) {
        let started = Instant::now();
        let result = self.copy(info);
        let mut paint = self.paint.borrow_mut();
        match result {
            Ok(texture) => {
                paint.frames += 1;
                paint.copy_us.push(started.elapsed().as_micros() as u64);
                paint.texture = Some(texture);
            }
            Err(e) => {
                if paint.error.is_none() {
                    eprintln!("cef-layer: import failed: {e:#}");
                }
                paint.error = Some(format!("{e:#}"));
            }
        }
    }

    fn copy(&self, info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
        let shared = import(&self.device, info)?;
        let coded = shared.size();
        let v = &info.extra.visible_rect;
        let (x, y, w, h) = if v.width > 0 && v.height > 0 { (v.x as u32, v.y as u32, v.width as u32, v.height as u32) } else { (0, 0, coded.width, coded.height) };
        anyhow::ensure!(x + w <= coded.width && y + h <= coded.height, "visible rect {x},{y} {w}x{h} outside {}x{}", coded.width, coded.height);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let owned = {
            let paint = self.paint.borrow();
            paint.texture.clone().filter(|t| t.size() == size && t.format() == shared.format())
        };
        let owned = owned.unwrap_or_else(|| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("cef-layer"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: shared.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        let origin = wgpu::Origin3d { x, y, z: 0 };
        enc.copy_texture_to_texture(wgpu::TexelCopyTextureInfo { origin, ..shared.as_image_copy() }, owned.as_image_copy(), size);
        let index = self.queue.submit([enc.finish()]);
        self.device.poll(wgpu::PollType::Wait { submission_index: index, timeout: Some(Duration::from_secs(1)) })?;
        Ok(owned)
    }
}

#[cfg(target_os = "linux")]
fn import(device: &wgpu::Device, info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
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
fn import(device: &wgpu::Device, info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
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
fn import(_device: &wgpu::Device, _info: &AcceleratedPaintInfo) -> anyhow::Result<wgpu::Texture> {
    anyhow::bail!("shared texture import isn't implemented on this platform yet")
}

wrap_render_handler! {
    struct RenderHandlerBuilder {
        handler: Handler,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| eprintln!("cef-layer: view_rect asked"));
            if let Some(rect) = rect {
                rect.width = self.handler.size.0 as _;
                rect.height = self.handler.size.1 as _;
            }
        }

        fn screen_info(&self, _browser: Option<&mut Browser>, info: Option<&mut ScreenInfo>) -> ::std::os::raw::c_int {
            let Some(info) = info else { return 0 };
            info.device_scale_factor = 1.0;
            1
        }

        fn on_accelerated_paint(&self, _browser: Option<&mut Browser>, kind: PaintElementType, _dirty: Option<&[Rect]>, info: Option<&AcceleratedPaintInfo>) {
            if kind != PaintElementType::default() {
                return;
            }
            if let Some(info) = info {
                self.handler.accept(info);
            }
        }

        fn on_paint(&self, _browser: Option<&mut Browser>, _kind: PaintElementType, _dirty: Option<&[Rect]>, _buffer: *const u8, _width: ::std::os::raw::c_int, _height: ::std::os::raw::c_int) {
            self.handler.paint.borrow_mut().software += 1;
        }
    }
}

#[derive(Clone)]
struct Log;

wrap_display_handler! {
    struct DisplayHandlerBuilder {
        log: Log,
    }

    impl DisplayHandler {
        fn on_console_message(&self, _browser: Option<&mut Browser>, _level: LogSeverity, message: Option<&CefString>, _source: Option<&CefString>, _line: ::std::os::raw::c_int) -> ::std::os::raw::c_int {
            if let Some(m) = message {
                eprintln!("cef-layer: console {m}");
            }
            0
        }
    }
}

wrap_load_handler! {
    struct LoadHandlerBuilder {
        log: Log,
    }

    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, status: ::std::os::raw::c_int) {
            eprintln!("cef-layer: load end {status} at {:.1}s", START.elapsed().as_secs_f64());
        }

        fn on_load_error(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, code: Errorcode, text: Option<&CefString>, url: Option<&CefString>) {
            eprintln!("cef-layer: load error {:?} {:?} {:?}", code, text.map(|t| t.to_string()), url.map(|u| u.to_string()));
        }
    }
}

wrap_client! {
    struct ClientBuilder {
        render_handler: RenderHandler,
    }

    impl Client {
        fn render_handler(&self) -> Option<cef::RenderHandler> {
            Some(self.render_handler.clone())
        }

        fn display_handler(&self) -> Option<cef::DisplayHandler> {
            Some(DisplayHandlerBuilder::new(Log))
        }

        fn load_handler(&self) -> Option<cef::LoadHandler> {
            Some(LoadHandlerBuilder::new(Log))
        }
    }
}

#[derive(Clone)]
struct LayerApp;

wrap_app! {
    struct AppBuilder {
        app: LayerApp,
    }

    impl App {
        fn on_before_command_line_processing(&self, _kind: Option<&CefStringUtf16>, command_line: Option<&mut CommandLine>) {
            let Some(cl) = command_line else { return };
            for switch in ["enable-unsafe-webgpu", "ignore-gpu-blocklist", "no-first-run", "disable-gpu-vsync"] {
                cl.append_switch(Some(&switch.into()));
            }
            if cfg!(target_os = "linux") && std::env::var("LAYER_VULKAN").map_or(true, |v| v == "1") {
                cl.append_switch_with_value(Some(&"enable-features".into()), Some(&"Vulkan,VulkanFromANGLE,DefaultANGLEVulkan".into()));
                cl.append_switch_with_value(Some(&"use-angle".into()), Some(&"vulkan".into()));
            }
            cl.append_switch_with_value(Some(&"password-store".into()), Some(&"basic".into()));
            cl.append_switch(Some(&"use-mock-keychain".into()));
        }
    }
}

struct Composite {
    bind: Option<(wgpu::Texture, wgpu::BindGroup)>,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Composite {
    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cef-layer"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cef-layer"), source: wgpu::ShaderSource::Wgsl(include_str!("layer.wgsl").into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cef-layer"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Self { bind: None, layout, pipeline, sampler }
    }

    fn draw(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, layer: &wgpu::Texture) {
        if self.bind.as_ref().is_none_or(|(t, _)| t != layer) {
            let view = layer.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cef-layer"),
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
            });
            self.bind = Some((layer.clone(), group));
        }
        let (_, group) = self.bind.as_ref().unwrap();
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cef-layer"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use cef::application_mac::{CefAppProtocol, CrAppControlProtocol, CrAppProtocol};
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2::{DefinedClass, define_class, extern_methods};
    use objc2_app_kit::NSApplication;
    use std::cell::Cell;

    #[derive(Default)]
    pub struct Ivars {
        handling: Cell<Bool>,
    }

    define_class!(
        #[unsafe(super(NSApplication))]
        #[ivars = Ivars]
        pub struct LayerApplication;

        unsafe impl CrAppControlProtocol for LayerApplication {
            #[unsafe(method(setHandlingSendEvent:))]
            unsafe fn set_handling(&self, handling: Bool) {
                self.ivars().handling.set(handling);
            }
        }

        unsafe impl CrAppProtocol for LayerApplication {
            #[unsafe(method(isHandlingSendEvent))]
            unsafe fn handling(&self) -> Bool {
                self.ivars().handling.get()
            }
        }

        unsafe impl CefAppProtocol for LayerApplication {}
    );

    impl LayerApplication {
        extern_methods! {
            #[unsafe(method(sharedApplication))]
            fn shared() -> Retained<Self>;
        }
    }

    pub fn install() {
        let _ = LayerApplication::shared();
    }
}

fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    let _loader = {
        let exe = std::env::current_exe()?;
        let helper = exe.file_name().is_some_and(|n| n.to_string_lossy().contains(" Helper"));
        let loader = library_loader::LibraryLoader::new(&exe, helper);
        anyhow::ensure!(loader.load(), "couldn't load the CEF framework");
        loader
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    #[cfg(target_os = "macos")]
    mac::install();
    let args = Args::new();
    let cmd = args.as_cmd_line().ok_or_else(|| anyhow::anyhow!("no command line"))?;
    let browser_process = cmd.has_switch(Some(&CefString::from("type"))) != 1;
    let mut app = AppBuilder::new(LayerApp);
    let code = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if !browser_process {
        std::process::exit(code);
    }
    let opts = Opts::from_env()?;
    let _ = *START;
    let mut settings = Settings {
        windowless_rendering_enabled: 1,
        external_message_pump: 1,
        no_sandbox: 1,
        root_cache_path: CefString::from(std::env::temp_dir().join("cef-layer").to_string_lossy().as_ref()),
        ..Default::default()
    };
    if let Ok(resources) = std::env::var("CEF_RESOURCES").map(PathBuf::from) {
        settings.resources_dir_path = CefString::from(resources.to_string_lossy().as_ref());
        settings.locales_dir_path = CefString::from(resources.join("locales").to_string_lossy().as_ref());
    }
    anyhow::ensure!(initialize(Some(args.as_main_args()), Some(&settings), Some(&mut app), std::ptr::null_mut()) == 1, "CEF didn't initialize");
    let result = run(&opts);
    shutdown();
    result
}

fn run(opts: &Opts) -> anyhow::Result<()> {
    let gpu = render::Gpu::headless()?;
    eprintln!("cef-layer: adapter {:?}", gpu.adapter.get_info().name);
    let (w, h) = (opts.width, opts.height);
    let mut md = match &opts.preset {
        Some(preset) => {
            let cfg = milkdrop::Config { preset_dir: preset.parent().map(PathBuf::from), width: w, height: h, ..Default::default() };
            let mut md = milkdrop::Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
            md.load(preset, 0.0)?;
            Some(md)
        }
        None => None,
    };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let mut composite = Composite::new(&gpu.device);

    let paint = StdRc::new(RefCell::new(Paint::default()));
    let handler = Handler { device: gpu.device.clone(), paint: paint.clone(), queue: gpu.queue.clone(), size: (w, h) };
    let flag = |k: &str, default: bool| std::env::var(k).map(|v| v == "1").unwrap_or(default);
    let external = flag("LAYER_EXTERNAL_BEGIN", true);
    let window = WindowInfo { windowless_rendering_enabled: 1, shared_texture_enabled: flag("LAYER_SHARED", true) as _, external_begin_frame_enabled: external as _, ..Default::default() };
    let browser_settings = BrowserSettings { windowless_frame_rate: 60, background_color: 0, ..Default::default() };
    let browser = browser_host_create_browser_sync(Some(&window), Some(&mut ClientBuilder::new(RenderHandlerBuilder::new(handler))), Some(&opts.url.as_str().into()), Some(&browser_settings), None, None)
        .ok_or_else(|| anyhow::anyhow!("couldn't create the browser"))?;
    let host = browser.host().ok_or_else(|| anyhow::anyhow!("no browser host"))?;

    let period = Duration::from_secs_f64(1.0 / 60.0);
    let mut next = Instant::now();
    let started = Instant::now();
    let mut cef_us = Vec::new();
    let mut frame_us = Vec::new();
    let mut late = 0u32;
    let mut measured_from = (0u32, 0u32);
    let mut measuring = Instant::now();
    for i in 0..opts.warmup + opts.frames {
        if i == opts.warmup {
            measuring = Instant::now();
            let p = paint.borrow();
            measured_from = (p.frames, p.software);
            drop(p);
            paint.borrow_mut().copy_us.clear();
            cef_us.clear();
            frame_us.clear();
            late = 0;
        }
        let t0 = Instant::now();
        if external {
            host.send_external_begin_frame();
        }
        do_message_loop_work();
        let t1 = Instant::now();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        if let Some(md) = md.as_mut() {
            md.frame(started.elapsed().as_secs_f64(), None)?;
            md.blit(&gpu.device, &mut enc, &view, FORMAT);
        } else {
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
        }
        if let Some(layer) = paint.borrow().texture.clone() {
            composite.draw(&gpu.device, &mut enc, &view, &layer);
        }
        let index = gpu.queue.submit([enc.finish()]);
        gpu.device.poll(wgpu::PollType::Wait { submission_index: index, timeout: Some(Duration::from_secs(1)) })?;
        cef_us.push((t1 - t0).as_micros() as u64);
        frame_us.push(t0.elapsed().as_micros() as u64);
        next += period;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            late += 1;
            next = now;
        }
    }
    let secs = measuring.elapsed().as_secs_f64();
    let p = paint.borrow();
    println!("size {w}x{h} url {} preset {}", opts.url, opts.preset.as_ref().map_or("none".into(), |p| p.display().to_string()));
    println!("cef frames {} ({:.1}/s) software frames {} error {:?}", p.frames - measured_from.0, (p.frames - measured_from.0) as f64 / secs, p.software - measured_from.1, p.error);
    println!("copy in callback   {}", stats(&p.copy_us));
    println!("cef pump (incl copy) {}", stats(&cef_us));
    println!("whole frame (cef + milkdrop + composite, gpu synced) {}", stats(&frame_us));
    println!("late frames {late} of {}", opts.frames);
    drop(p);
    if let Some(out) = &opts.out {
        save(&gpu, &target, out)?;
    }
    host.close_browser(1);
    for _ in 0..30 {
        do_message_loop_work();
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn stats(us: &[u64]) -> String {
    if us.is_empty() {
        return "no samples".into();
    }
    let mut v = us.to_vec();
    v.sort_unstable();
    let ms = |x: u64| x as f64 / 1000.0;
    let mean = v.iter().sum::<u64>() as f64 / v.len() as f64 / 1000.0;
    format!("n={} mean={mean:.2}ms p50={:.2}ms p95={:.2}ms max={:.2}ms", v.len(), ms(v[v.len() / 2]), ms(v[v.len() * 95 / 100]), ms(v[v.len() - 1]))
}

fn save(gpu: &render::Gpu, texture: &wgpu::Texture, path: &std::path::Path) -> anyhow::Result<()> {
    let wgpu::Extent3d { width, height, .. } = texture.size();
    let row = (width * 4).div_ceil(256) * 256;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        texture.size(),
    );
    gpu.queue.submit([enc.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    let data = buffer.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("map: {e:?}"))?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for px in data[(y * row) as usize..][..(width * 4) as usize].chunks_exact(4) {
            rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
