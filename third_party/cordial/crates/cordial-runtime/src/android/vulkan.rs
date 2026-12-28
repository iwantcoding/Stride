use std::ffi::{c_char, c_ulong, c_void, CStr};
use std::sync::OnceLock;

#[repr(C)]
#[derive(Clone, Copy)]
struct VkInstanceCreateInfo {
    s_type: i32,
    p_next: *const c_void,
    flags: u32,
    p_application_info: *const c_void,
    enabled_layer_count: u32,
    pp_enabled_layer_names: *const *const c_char,
    enabled_extension_count: u32,
    pp_enabled_extension_names: *const *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkExtensionProperties {
    extension_name: [c_char; 256],
    spec_version: u32,
}

impl VkExtensionProperties {
    fn zeroed() -> Self {
        unsafe { std::mem::zeroed() }
    }

    fn named(name: &str, spec_version: u32) -> Self {
        let mut p = Self::zeroed();
        for (dst, &b) in p.extension_name.iter_mut().zip(name.as_bytes()) {
            *dst = b as c_char;
        }
        p.spec_version = spec_version;
        p
    }

    fn name_matches(&self, target: &[u8]) -> bool {
        let bytes: &[u8] =
            unsafe { std::slice::from_raw_parts(self.extension_name.as_ptr().cast(), 256) };
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(256);
        &bytes[..end] == target
    }
}

#[repr(C)]
struct VkAndroidSurfaceCreateInfoKHR {
    s_type: i32,
    p_next: *const c_void,
    flags: u32,
    window: *mut c_void,
}

#[repr(C)]
struct VkXlibSurfaceCreateInfoKHR {
    s_type: i32,
    p_next: *const c_void,
    flags: u32,
    dpy: *mut c_void,
    window: c_ulong,
}

const VK_STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO_KHR: i32 = 1000004000;

#[repr(C)]
struct VkWaylandSurfaceCreateInfoKHR {
    s_type: i32,
    p_next: *const c_void,
    flags: u32,
    display: *mut c_void,
    surface: *mut c_void,
}

const VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR: i32 = 1000006000;

#[repr(C)]
#[derive(Clone, Copy)]
struct VkExtent2D {
    width: u32,
    height: u32,
}

#[repr(C)]
struct VkSurfaceCapabilitiesKHR {
    min_image_count: u32,
    max_image_count: u32,
    current_extent: VkExtent2D,
    min_image_extent: VkExtent2D,
    max_image_extent: VkExtent2D,
    max_image_array_layers: u32,
    supported_transforms: u32,
    current_transform: i32,
    supported_composite_alpha: u32,
    supported_usage_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkSwapchainCreateInfoKHR {
    s_type: i32,
    p_next: *const c_void,
    flags: u32,
    surface: u64,
    min_image_count: u32,
    image_format: i32,
    image_color_space: i32,
    image_extent: VkExtent2D,
    image_array_layers: u32,
    image_usage: u32,
    image_sharing_mode: i32,
    queue_family_index_count: u32,
    p_queue_family_indices: *const u32,
    pre_transform: u32,
    composite_alpha: u32,
    present_mode: i32,
    clipped: u32,
    old_swapchain: u64,
}

const VK_PRESENT_MODE_IMMEDIATE_KHR: i32 = 0;
const VK_PRESENT_MODE_MAILBOX_KHR: i32 = 1;
const VK_PRESENT_MODE_FIFO_KHR: i32 = 2;
const VK_PRESENT_MODE_FIFO_RELAXED_KHR: i32 = 3;

fn present_mode_name(mode: i32) -> &'static str {
    match mode {
        VK_PRESENT_MODE_IMMEDIATE_KHR => "IMMEDIATE",
        VK_PRESENT_MODE_MAILBOX_KHR => "MAILBOX",
        VK_PRESENT_MODE_FIFO_KHR => "FIFO",
        VK_PRESENT_MODE_FIFO_RELAXED_KHR => "FIFO_RELAXED",
        _ => "unknown",
    }
}

const ANDROID_SURFACE_SPEC_VERSION: u32 = 6;

fn real_surface_extension_name() -> &'static CStr {
    match crate::android::backend() {
        crate::android::Backend::Wayland => c"VK_KHR_wayland_surface",
        crate::android::Backend::X11 => c"VK_KHR_xlib_surface",
    }
}

const VK_SUCCESS: i32 = 0;
const VK_INCOMPLETE: i32 = 5;
const VK_ERROR_INITIALIZATION_FAILED: i32 = -3;
const VK_ERROR_EXTENSION_NOT_PRESENT: i32 = -7;

const VK_SUBOPTIMAL_KHR: i32 = 1_000_001_003;
const VK_ERROR_OUT_OF_DATE_KHR: i32 = -1_000_001_004;

struct HostVulkan {
    get_instance_proc_addr: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    create_instance:
        unsafe extern "C" fn(*const VkInstanceCreateInfo, *const c_void, *mut *mut c_void) -> i32,
    enumerate_instance_extension_properties:
        unsafe extern "C" fn(*const c_char, *mut u32, *mut VkExtensionProperties) -> i32,
}

unsafe impl Send for HostVulkan {}
unsafe impl Sync for HostVulkan {}

static HOST: OnceLock<Option<HostVulkan>> = OnceLock::new();

fn host() -> Option<&'static HostVulkan> {
    HOST.get_or_init(load_host).as_ref()
}

extern "C" {

    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
use std::ffi::c_int;
const RTLD_NOW: c_int = 2;

fn load_host() -> Option<HostVulkan> {
    if std::env::var_os("CORDIAL_NO_VULKAN").is_some() {
        return None;
    }

    if !crate::graphics::choice().backend.offers_vulkan() {
        return None;
    }

    if super::wl_dmabuf::withhold_vulkan() {
        return None;
    }

    let mut handle = std::ptr::null_mut();

    for name in [c"libvulkan.so.1", c"libvulkan.so"] {
        handle = unsafe { dlopen(name.as_ptr(), RTLD_NOW) };
        if !handle.is_null() {
            break;
        }
    }
    if handle.is_null() {
        return None;
    }

    let gipa = unsafe { dlsym(handle, c"vkGetInstanceProcAddr".as_ptr()) };
    if gipa.is_null() {
        return None;
    }

    let gipa: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void =
        unsafe { std::mem::transmute(gipa) };

    let create_instance = unsafe { gipa(std::ptr::null_mut(), c"vkCreateInstance".as_ptr()) };
    let enum_ext = unsafe {
        gipa(
            std::ptr::null_mut(),
            c"vkEnumerateInstanceExtensionProperties".as_ptr(),
        )
    };
    if create_instance.is_null() || enum_ext.is_null() {
        return None;
    }

    Some(HostVulkan {
        get_instance_proc_addr: gipa,

        create_instance: unsafe { std::mem::transmute(create_instance) },
        enumerate_instance_extension_properties: unsafe { std::mem::transmute(enum_ext) },
    })
}

pub const LIBRARY_NAMES: [&str; 2] = ["libvulkan.so", "libvulkan.so.1"];

pub fn get_instance_proc_addr_symbol() -> Option<*mut c_void> {
    host().map(|_| vk_get_instance_proc_addr as *const () as *mut c_void)
}

static INSTANCE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_get_instance_proc_addr(instance: *mut c_void, name: *const c_char) -> *mut c_void {
    if !instance.is_null() {
        INSTANCE.store(instance as usize, std::sync::atomic::Ordering::Relaxed);
    }
    let Some(h) = host() else {
        return std::ptr::null_mut();
    };
    if name.is_null() {
        return std::ptr::null_mut();
    }

    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();

    match bytes {
        b"vkGetInstanceProcAddr" => vk_get_instance_proc_addr as *const () as *mut c_void,
        b"vkCreateInstance" => vk_create_instance as *const () as *mut c_void,
        b"vkEnumerateInstanceExtensionProperties" => {
            vk_enumerate_instance_extension_properties as *const () as *mut c_void
        }
        b"vkCreateAndroidSurfaceKHR" => vk_create_android_surface_khr as *const () as *mut c_void,

        b"vkGetPhysicalDeviceFormatProperties" => {
            HOST_GET_FORMAT_PROPS.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_get_physical_device_format_properties as *const () as *mut c_void
        }

        b"vkGetDeviceProcAddr" => {
            HOST_GET_DEVICE_PROC_ADDR.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_get_device_proc_addr as *const () as *mut c_void
        }
        b"vkQueuePresentKHR" => {
            HOST_QUEUE_PRESENT.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_queue_present_khr as *const () as *mut c_void
        }

        b"vkCreateDevice" => {
            HOST_CREATE_DEVICE.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_create_device as *const () as *mut c_void
        }

        b"vkCreateSwapchainKHR" => {
            HOST_CREATE_SWAPCHAIN.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_create_swapchain_khr as *const () as *mut c_void
        }
        b"vkDestroySwapchainKHR" => {
            let p = unsafe { (h.get_instance_proc_addr)(instance, name) };
            destroy_swapchain_entry(p)
        }

        b"vkAcquireNextImageKHR" => {
            HOST_ACQUIRE_NEXT_IMAGE.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_acquire_next_image_khr as *const () as *mut c_void
        }

        b"vkCreateShaderModule" => {
            HOST_CREATE_SHADER_MODULE.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_create_shader_module as *const () as *mut c_void
        }

        b"vkGetPhysicalDeviceSurfacePresentModesKHR" => {
            HOST_GET_PRESENT_MODES.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_get_physical_device_surface_present_modes_khr as *const () as *mut c_void
        }

        b"vkGetPhysicalDeviceSurfaceCapabilitiesKHR" => {
            HOST_GET_SURFACE_CAPS.store(
                unsafe { (h.get_instance_proc_addr)(instance, name) } as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_get_physical_device_surface_capabilities_khr as *const () as *mut c_void
        }

        _ => {
            let p = unsafe { (h.get_instance_proc_addr)(instance, name) };
            super::vulkan_etc::hook(bytes, p, std::ptr::null_mut()).unwrap_or(p)
        }
    }
}

pub(super) fn host_instance_proc(name: &CStr) -> *mut c_void {
    let Some(h) = host() else {
        return std::ptr::null_mut();
    };
    let inst = INSTANCE.load(std::sync::atomic::Ordering::Relaxed) as *mut c_void;
    unsafe { (h.get_instance_proc_addr)(inst, name.as_ptr()) }
}

static HOST_GET_DEVICE_PROC_ADDR: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_get_device_proc_addr(device: *mut c_void, name: *const c_char) -> *mut c_void {
    let f = HOST_GET_DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 || name.is_null() {
        return std::ptr::null_mut();
    }

    let host: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void =
        unsafe { std::mem::transmute(f) };

    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    match bytes {
        b"vkQueuePresentKHR" => {
            HOST_QUEUE_PRESENT.store(
                host(device, name) as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_queue_present_khr as *const () as *mut c_void
        }
        b"vkCreateSwapchainKHR" => {
            HOST_CREATE_SWAPCHAIN.store(
                host(device, name) as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_create_swapchain_khr as *const () as *mut c_void
        }
        b"vkDestroySwapchainKHR" => destroy_swapchain_entry(host(device, name)),
        b"vkAcquireNextImageKHR" => {
            HOST_ACQUIRE_NEXT_IMAGE.store(
                host(device, name) as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_acquire_next_image_khr as *const () as *mut c_void
        }
        b"vkCreateShaderModule" => {
            HOST_CREATE_SHADER_MODULE.store(
                host(device, name) as usize,
                std::sync::atomic::Ordering::Relaxed,
            );
            vk_create_shader_module as *const () as *mut c_void
        }
        _ => {
            let p = host(device, name);
            super::vulkan_etc::hook(bytes, p, device).unwrap_or(p)
        }
    }
}

static HOST_ACQUIRE_NEXT_IMAGE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_acquire_next_image_khr(
    device: *mut c_void,
    swapchain: u64,
    timeout: u64,
    semaphore: u64,
    fence: u64,
    image_index: *mut u32,
) -> i32 {
    let f = HOST_ACQUIRE_NEXT_IMAGE.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn_ = extern "C" fn(*mut c_void, u64, u64, u64, u64, *mut u32) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let rc = f(device, swapchain, timeout, semaphore, fence, image_index);

    if rc == VK_SUBOPTIMAL_KHR {
        report_suboptimal_acquire();
    }
    normalize_acquire_result(rc)
}

fn report_suboptimal_acquire() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SWALLOWED: AtomicU64 = AtomicU64::new(0);
    let n = SWALLOWED.fetch_add(1, Ordering::Relaxed) + 1;
    if is_first_or_power_of_ten(n) {
        println!(
            "[android] vulkan: vkAcquireNextImageKHR returned VK_SUBOPTIMAL_KHR; \
             reported to the engine as VK_SUCCESS, {n} so far"
        );
    }
}

fn normalize_acquire_result(rc: i32) -> i32 {
    if rc == VK_SUBOPTIMAL_KHR {
        VK_SUCCESS
    } else {
        rc
    }
}

static HOST_QUEUE_PRESENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_queue_present_khr(queue: *mut c_void, info: *const c_void) -> i32 {
    crate::android::glcount::QUEUE_PRESENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    crate::android::frame_pacing::record_present();
    let f = HOST_QUEUE_PRESENT.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return 0;
    }

    let f: extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(f) };
    let mut patched_present_info: VkPresentInfoKhr;
    let mut wait_semaphore_override: u64 = 0;
    let mut present_info_ptr = info;

    if !info.is_null() {
        let sem = overlay_on_present(queue, info);
        if sem != 0 {
            wait_semaphore_override = sem;
            patched_present_info = unsafe { std::ptr::read_unaligned(info as *const VkPresentInfoKhr) };
            patched_present_info.wait_semaphore_count = 1;
            patched_present_info.p_wait_semaphores = &wait_semaphore_override;
            present_info_ptr = &patched_present_info as *const VkPresentInfoKhr as *const c_void;
        }
    }

    if super::capture::pending() || crate::recording::frame_due() {
        take_capture(queue, present_info_ptr);
    }

    let rc = f(queue, present_info_ptr);
    if rc != VK_SUCCESS {
        report_present_result(rc);
    }
    rc
}

fn take_capture(queue: *mut c_void, info: *const c_void) {
    if info.is_null() {
        return;
    }

    let (swapchain, image_index) = unsafe {
        let base = info as *const u8;
        let count = std::ptr::read_unaligned(base.add(32) as *const u32);
        let chains = std::ptr::read_unaligned(base.add(40) as *const *const u64);
        let indices = std::ptr::read_unaligned(base.add(48) as *const *const u32);
        if count == 0 || chains.is_null() || indices.is_null() {
            return;
        }
        (
            std::ptr::read_unaligned(chains),
            std::ptr::read_unaligned(indices),
        )
    };
    let Some(h) = host() else { return };
    let gdpa = HOST_GET_DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Relaxed);
    if gdpa == 0 {
        println!("[android] vulkan: capture needs vkGetDeviceProcAddr and it was never resolved");
        return;
    }
    let phys = PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed) as *mut c_void;
    if phys.is_null() {
        println!(
            "[android] vulkan: capture needs the physical device and vkCreateDevice never ran"
        );
        return;
    }
    let name = c"vkGetPhysicalDeviceMemoryProperties";
    let inst = INSTANCE.load(std::sync::atomic::Ordering::Relaxed) as *mut c_void;

    let gpdmp = unsafe { (h.get_instance_proc_addr)(inst, name.as_ptr()) };
    if gpdmp.is_null() {
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            println!("[android] vulkan: no vkGetPhysicalDeviceMemoryProperties, so no capture");
        }
        super::capture::abandon("vkGetPhysicalDeviceMemoryProperties is unavailable");
        return;
    }

    let (gdpa, gpdmp) = unsafe {
        (
            std::mem::transmute::<usize, extern "C" fn(u64, *const c_char) -> *mut c_void>(gdpa),
            std::mem::transmute::<
                *mut c_void,
                extern "C" fn(*mut c_void, *mut super::capture::PhysicalDeviceMemoryProperties),
            >(gpdmp),
        )
    };

    super::capture::capture(queue as u64, swapchain, image_index, gdpa, gpdmp, phys);
    if crate::recording::frame_due() {
        match super::capture::frame_target(queue as u64, swapchain, image_index, gdpa) {
            Ok(target) => crate::recording::on_frame(queue as u64, target, gdpa, gpdmp, phys),
            Err(e) => {
                static SAID: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    println!("[record] cannot read the presented frame: {e}");
                }
            }
        }
    }
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub(crate) fn capture_image(
    instance: u64,
    physical_device: u64,
    queue_index: u32,
    mut target: super::capture::Target,
) {
    let Some(h) = host() else {
        super::capture::abandon("no host Vulkan");
        return;
    };
    let inst = instance as *mut c_void;
    let mut gdpa = HOST_GET_DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Relaxed);
    if gdpa == 0 {
        gdpa =
            unsafe { (h.get_instance_proc_addr)(inst, c"vkGetDeviceProcAddr".as_ptr()) } as usize;
    }

    let gpdmp = unsafe {
        (h.get_instance_proc_addr)(inst, c"vkGetPhysicalDeviceMemoryProperties".as_ptr())
    };
    if gdpa == 0 || gpdmp.is_null() {
        super::capture::abandon(
            "vkGetDeviceProcAddr or vkGetPhysicalDeviceMemoryProperties is unavailable",
        );
        return;
    }

    let gdpa: extern "C" fn(u64, *const c_char) -> *mut c_void =
        unsafe { std::mem::transmute(gdpa) };
    let gdq = gdpa(target.device, c"vkGetDeviceQueue".as_ptr());
    if gdq.is_null() {
        super::capture::abandon("vkGetDeviceQueue is unavailable");
        return;
    }

    let gdq: extern "C" fn(u64, u32, u32, *mut u64) = unsafe { std::mem::transmute(gdq) };
    let mut queue = 0u64;
    gdq(target.device, target.queue_family, queue_index, &mut queue);
    target.queue = queue;
    super::capture::capture_target(
        &target,
        gdpa,
        unsafe {
            std::mem::transmute::<
                *mut c_void,
                extern "C" fn(*mut c_void, *mut super::capture::PhysicalDeviceMemoryProperties),
            >(gpdmp)
        },
        physical_device as *mut c_void,
    );
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub(crate) fn created_device() -> (u64, u64) {
    (
        PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed) as u64,
        CREATED_DEVICE.load(std::sync::atomic::Ordering::Relaxed) as u64,
    )
}

pub fn request_capture(path: &str) -> Result<String, String> {
    super::capture::request(path);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        if let Some(r) = super::capture::take_result() {
            return r;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err("no frame was presented within three seconds (the engine may be wedged)".into())
}

pub fn last_extent() -> (u32, u32) {
    super::capture::extent()
}

fn report_present_result(rc: i32) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SUBOPTIMAL: AtomicU64 = AtomicU64::new(0);
    static OUT_OF_DATE: AtomicU64 = AtomicU64::new(0);
    static OTHER: AtomicU64 = AtomicU64::new(0);
    let (counter, name) = match rc {
        VK_SUBOPTIMAL_KHR => (&SUBOPTIMAL, "VK_SUBOPTIMAL_KHR"),
        VK_ERROR_OUT_OF_DATE_KHR => (&OUT_OF_DATE, "VK_ERROR_OUT_OF_DATE_KHR"),
        _ => (&OTHER, "a non-success code"),
    };
    let n = counter.fetch_add(1, Ordering::Relaxed) + 1;
    if is_first_or_power_of_ten(n) {
        println!("[android] vulkan: vkQueuePresentKHR returned {name} ({rc}), {n} so far");
    }
}

fn is_first_or_power_of_ten(n: u64) -> bool {
    let mut p = 1u64;
    while p < n {
        let next = p.saturating_mul(10);
        if next == p {
            return false;
        }
        p = next;
    }
    p == n
}

static HOST_INSTANCE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

static PHYSICAL_DEVICE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

static HOST_CREATE_DEVICE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_create_device(
    physical_device: *mut c_void,
    create_info: *const c_void,
    allocator: *const c_void,
    device_out: *mut *mut c_void,
) -> i32 {
    let f = HOST_CREATE_DEVICE.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    PHYSICAL_DEVICE.store(
        physical_device as usize,
        std::sync::atomic::Ordering::Relaxed,
    );
    announce_physical_device(physical_device);

    if !create_info.is_null() {
        unsafe {
            let base = create_info as *const u8;
            let count = std::ptr::read_unaligned(base.add(20) as *const u32);
            let infos = std::ptr::read_unaligned(base.add(24) as *const *const u8);
            if count > 0 && !infos.is_null() {
                let family = std::ptr::read_unaligned(infos.add(20) as *const u32);
                super::capture::QUEUE_FAMILY
                    .store(family as u64, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
    type Fn_ = extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut *mut c_void) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let stripped = super::vulkan_etc::strip_device_features(physical_device, create_info);
    let info = stripped
        .as_ref()
        .map_or(create_info, |s| s.as_ptr(create_info));
    let rc = f(physical_device, info, allocator, device_out);

    drop(stripped);
    if rc == VK_SUCCESS && !device_out.is_null() {
        let device = unsafe { *device_out };
        #[cfg(all(feature = "vr", target_arch = "x86_64"))]
        CREATED_DEVICE.store(device as usize, std::sync::atomic::Ordering::Relaxed);
        super::vulkan_etc::device_created(physical_device, device);
    }
    rc
}

#[cfg(all(feature = "vr", target_arch = "x86_64"))]
static CREATED_DEVICE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresentModeChoice {
    Untouched,

    Prefer(&'static [i32]),
}

pub const PRESENT_MODE_KEY: &str = "CordialPresentMode";

pub const PRESENT_MODE_ENV: &str = "CORDIAL_PRESENT_MODE";

fn parse_present_mode(text: &str) -> Option<PresentModeChoice> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => Some(PresentModeChoice::Prefer(&[VK_PRESENT_MODE_MAILBOX_KHR])),
        "off" | "engine" => Some(PresentModeChoice::Untouched),
        "mailbox" => Some(PresentModeChoice::Prefer(&[VK_PRESENT_MODE_MAILBOX_KHR])),
        "immediate" => Some(PresentModeChoice::Prefer(&[VK_PRESENT_MODE_IMMEDIATE_KHR])),

        "uncapped" => Some(PresentModeChoice::Prefer(&[
            VK_PRESENT_MODE_MAILBOX_KHR,
            VK_PRESENT_MODE_IMMEDIATE_KHR,
        ])),
        "fifo" => Some(PresentModeChoice::Prefer(&[VK_PRESENT_MODE_FIFO_KHR])),
        "fifo-relaxed" | "fifo_relaxed" => Some(PresentModeChoice::Prefer(&[
            VK_PRESENT_MODE_FIFO_RELAXED_KHR,
        ])),
        _ => None,
    }
}

const PRESENT_MODE_NAMES: &str = "off, auto, mailbox, immediate, uncapped, fifo, fifo-relaxed";

fn resolve_present_mode(
    from_env: Option<String>,
    from_flags: Option<(String, String)>,
) -> (PresentModeChoice, String) {
    let auto = PresentModeChoice::Prefer(&[VK_PRESENT_MODE_MAILBOX_KHR]);

    if let Some(text) = from_env.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        match parse_present_mode(text) {
            Some(choice) if choice == auto && text.eq_ignore_ascii_case("auto") => {}
            Some(choice) => return (choice, format!("{PRESENT_MODE_ENV}={text}")),
            None => {
                println!(
                    "[android] vulkan: {PRESENT_MODE_ENV}={text:?} is not a present mode; \
                     using auto. Known: {PRESENT_MODE_NAMES}"
                );
                return (auto, format!("auto, after an unusable {PRESENT_MODE_ENV}"));
            }
        }
    }

    if let Some((source, text)) = from_flags {
        match parse_present_mode(&text) {
            Some(choice) => return (choice, format!("{PRESENT_MODE_KEY}={text} from {source}")),
            None => {
                println!(
                    "[android] vulkan: {PRESENT_MODE_KEY}={text:?} from {source} is not a \
                     present mode; using auto. Known: {PRESENT_MODE_NAMES}"
                );
                return (auto, format!("auto, after an unusable {PRESENT_MODE_KEY}"));
            }
        }
    }

    (auto, "auto".to_string())
}

fn present_mode_from_flags() -> Option<(String, String)> {
    let resolved = crate::flags::resolve(crate::flags::collect());
    let entry = resolved.get(PRESENT_MODE_KEY)?;
    Some((entry.source.describe(), entry.value.clone()))
}

fn present_mode_choice() -> PresentModeChoice {
    static CHOICE: OnceLock<PresentModeChoice> = OnceLock::new();
    *CHOICE.get_or_init(|| {
        let (choice, source) = resolve_present_mode(
            std::env::var(PRESENT_MODE_ENV).ok(),
            present_mode_from_flags(),
        );
        println!("[android] vulkan: present mode setting is {source}");
        choice
    })
}

fn supported_present_modes(surface: u64) -> Option<Vec<i32>> {
    let h = host()?;
    let instance = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    let physical_device = PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed);
    if instance == 0 || physical_device == 0 {
        return None;
    }

    let f = unsafe {
        (h.get_instance_proc_addr)(
            instance as *mut c_void,
            c"vkGetPhysicalDeviceSurfacePresentModesKHR".as_ptr(),
        )
    };
    if f.is_null() {
        return None;
    }
    type Fn_ = extern "C" fn(*mut c_void, u64, *mut u32, *mut i32) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };

    let mut count: u32 = 0;
    if f(
        physical_device as *mut c_void,
        surface,
        &mut count,
        std::ptr::null_mut(),
    ) != VK_SUCCESS
    {
        return None;
    }
    let mut modes = vec![0i32; count as usize];
    if count > 0
        && f(
            physical_device as *mut c_void,
            surface,
            &mut count,
            modes.as_mut_ptr(),
        ) != VK_SUCCESS
    {
        return None;
    }
    modes.truncate(count as usize);
    Some(modes)
}

fn surface_image_count_limits(surface: u64) -> Option<(u32, u32)> {
    surface_capabilities(surface).map(|c| (c.min_image_count, c.max_image_count))
}

#[cfg(feature = "vr")]
fn srgb_twin(format: i32) -> Option<i32> {
    match format {
        37 => Some(43),
        44 => Some(50),
        _ => None,
    }
}

#[cfg(feature = "vr")]
fn surface_supports(surface: u64, format: i32, color_space: i32) -> bool {
    let Some(h) = host() else { return false };
    let instance = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    let physical_device = PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed);
    if instance == 0 || physical_device == 0 {
        return false;
    }

    let f = unsafe {
        (h.get_instance_proc_addr)(
            instance as *mut c_void,
            c"vkGetPhysicalDeviceSurfaceFormatsKHR".as_ptr(),
        )
    };
    if f.is_null() {
        return false;
    }
    type Fn_ = extern "C" fn(*mut c_void, u64, *mut u32, *mut [i32; 2]) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let mut n = 0u32;
    if f(
        physical_device as *mut c_void,
        surface,
        &mut n,
        std::ptr::null_mut(),
    ) != VK_SUCCESS
    {
        return false;
    }
    let mut formats = vec![[0i32; 2]; n as usize];
    if f(
        physical_device as *mut c_void,
        surface,
        &mut n,
        formats.as_mut_ptr(),
    ) != VK_SUCCESS
    {
        return false;
    }
    formats
        .iter()
        .take(n as usize)
        .any(|&[fmt, cs]| fmt == format && cs == color_space)
}

fn surface_capabilities(surface: u64) -> Option<VkSurfaceCapabilitiesKHR> {
    let h = host()?;
    let instance = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    let physical_device = PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed);
    if instance == 0 || physical_device == 0 {
        return None;
    }

    let f = unsafe {
        (h.get_instance_proc_addr)(
            instance as *mut c_void,
            c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR".as_ptr(),
        )
    };
    if f.is_null() {
        return None;
    }
    type Fn_ = extern "C" fn(*mut c_void, u64, *mut VkSurfaceCapabilitiesKHR) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let mut caps = VkSurfaceCapabilitiesKHR {
        min_image_count: 0,
        max_image_count: 0,
        current_extent: VkExtent2D {
            width: 0,
            height: 0,
        },
        min_image_extent: VkExtent2D {
            width: 0,
            height: 0,
        },
        max_image_extent: VkExtent2D {
            width: 0,
            height: 0,
        },
        max_image_array_layers: 0,
        supported_transforms: 0,
        current_transform: 0,
        supported_composite_alpha: 0,
        supported_usage_flags: 0,
    };
    if f(physical_device as *mut c_void, surface, &mut caps) != VK_SUCCESS {
        return None;
    }
    Some(caps)
}

static HOST_CREATE_SWAPCHAIN: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_create_swapchain_khr(
    device: *mut c_void,
    create_info: *const VkSwapchainCreateInfoKHR,
    allocator: *const c_void,
    swapchain_out: *mut u64,
) -> i32 {
    #[cfg(feature = "vr")]
    let mut widened;
    #[cfg_attr(not(feature = "vr"), allow(unused_mut))]
    let mut create_info = create_info;
    #[cfg(feature = "vr")]
    if let Some(info) = unsafe { create_info.as_ref() } {
        let want = super::xr_mirror::USAGE_TRANSFER_DST;
        if super::xr_mirror::SESSION.load(std::sync::atomic::Ordering::Relaxed)
            && super::xr_mirror::enabled()
            && info.image_usage & want == 0
        {
            match surface_capabilities(info.surface) {
                Some(c) if c.supported_usage_flags & want != 0 => {
                    println!(
                        "[android] vulkan: window swapchain usage {:#x} -> {:#x} for the XR mirror",
                        info.image_usage,
                        info.image_usage | want
                    );
                    widened = *info;
                    widened.image_usage |= want;








                    if let Some(t) = srgb_twin(info.image_format)
                        .filter(|&t| surface_supports(info.surface, t, info.image_color_space))
                    {
                        println!(
                            "[android] vulkan: window swapchain format {} -> {t} for the XR mirror, to match \
                             the sRGB left eye",
                            info.image_format
                        );
                        widened.image_format = t;
                    }
                    create_info = &widened;
                }
                _ => println!(
                    "[android] vulkan: window swapchain usage {:#x} left alone: the surface does not \
                     allow a transfer into it, so the XR mirror cannot write it",
                    info.image_usage
                ),
            }
        }
    }

    #[cfg(feature = "vr")]
    let mut relinked;
    #[cfg(feature = "vr")]
    let mut replaced_mirror = 0;
    #[cfg(feature = "vr")]
    if let Some(info) = unsafe { create_info.as_ref() } {
        if info.old_swapchain != 0 {
            if let Some(current) = mirror_swapchain_for_retired(info.old_swapchain) {
                relinked = *info;
                relinked.old_swapchain = current;
                replaced_mirror = current;
                create_info = &relinked;
            }
        }
    }
    let rc = vk_create_swapchain_inner(device, create_info, allocator, swapchain_out);
    #[cfg(feature = "vr")]
    if rc == VK_SUCCESS && replaced_mirror != 0 {
        vk_destroy_swapchain_khr(device, replaced_mirror, std::ptr::null());
        MIRROR_RESIZE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
    }
    if rc == VK_SUCCESS && !create_info.is_null() && !swapchain_out.is_null() {
        unsafe {
            let info = &*create_info;
            super::capture::DEVICE.store(device as usize, std::sync::atomic::Ordering::Relaxed);
            super::capture::note_swapchain(
                *swapchain_out,
                info.image_extent.width,
                info.image_extent.height,
                info.image_format as u32,
            );
            overlay_notify_swapchain_created(
                device,
                *swapchain_out,
                info.image_extent.width,
                info.image_extent.height,
                info.image_format as u32,
                info.min_image_count,
            );
            #[cfg(feature = "vr")]
            if super::xr_mirror::SESSION.load(std::sync::atomic::Ordering::Relaxed) {
                let mut kept = *info;
                kept.p_next = std::ptr::null();
                kept.old_swapchain = 0;
                if kept.image_sharing_mode != 0 {
                    kept.queue_family_index_count = 0;
                }
                kept.p_queue_family_indices = std::ptr::null();
                *WINDOW_SHAPE.lock().unwrap_or_else(|e| e.into_inner()) = Some(SendShape(kept));
            }
            #[cfg(feature = "vr")]
            super::xr_mirror::note_window_swapchain(
                device as u64,
                info.surface,
                *swapchain_out,
                info.image_extent.width,
                info.image_extent.height,
                info.image_format as u32,
                info.image_usage,
            );
        }
    }
    rc
}

static HOST_DESTROY_SWAPCHAIN: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn destroy_swapchain_entry(host: *mut c_void) -> *mut c_void {
    if host.is_null() {
        return host;
    }
    HOST_DESTROY_SWAPCHAIN.store(host as usize, std::sync::atomic::Ordering::Relaxed);
    vk_destroy_swapchain_khr as *const () as *mut c_void
}

extern "C" fn vk_destroy_swapchain_khr(
    device: *mut c_void,
    swapchain: u64,
    allocator: *const c_void,
) {
    overlay_notify_swapchain_destroyed(swapchain);
    #[cfg(feature = "vr")]
    super::xr_mirror::forget_swapchain(swapchain);
    let f = HOST_DESTROY_SWAPCHAIN.load(std::sync::atomic::Ordering::Relaxed);
    if f != 0 {
        let f: extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(f) };
        f(device, swapchain, allocator);
    }
}

#[repr(C)]
struct VkPresentInfoKhr {
    s_type: u32,
    _pad0: u32,
    p_next: *const c_void,
    wait_semaphore_count: u32,
    _pad1: u32,
    p_wait_semaphores: *const u64,
    swapchain_count: u32,
    _pad2: u32,
    p_swapchains: *const u64,
    p_image_indices: *const u32,
    p_results: *mut i32,
}

#[repr(C)]
pub struct OverlaySwapchainInfo {
    pub struct_size: u32,
    pub _pad0: u32,
    pub instance: u64,
    pub physical_device: u64,
    pub device: u64,
    pub queue_family_index: u32,
    pub _pad1: u32,
    pub queue: u64,
    pub swapchain: u64,
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub min_image_count: u32,
    pub image_count: u32,
    pub _pad2: u32,
    pub images: *const u64,
    pub get_instance_proc_addr: *const c_void,
    pub get_device_proc_addr: *const c_void,
}

#[repr(C)]
pub struct OverlayPresentInfo {
    pub struct_size: u32,
    pub _pad0: u32,
    pub device: u64,
    pub queue: u64,
    pub swapchain: u64,
    pub image_index: u32,
    pub wait_semaphore_count: u32,
    pub wait_semaphores: *const u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OverlayCallbacks {
    pub struct_size: u32,
    pub _pad0: u32,
    pub on_swapchain_created: Option<extern "C" fn(*const OverlaySwapchainInfo, *mut c_void)>,
    pub on_swapchain_destroyed: Option<extern "C" fn(u64, *mut c_void)>,
    pub on_present: Option<extern "C" fn(*const OverlayPresentInfo, *mut c_void) -> u64>,
    pub user_data: *mut c_void,
}

unsafe impl Send for OverlayCallbacks {}
unsafe impl Sync for OverlayCallbacks {}

static OVERLAY_CALLBACKS: std::sync::Mutex<Option<OverlayCallbacks>> = std::sync::Mutex::new(None);

pub unsafe extern "C" fn register_overlay(callbacks: *const OverlayCallbacks) {
    let mut guard = OVERLAY_CALLBACKS.lock().unwrap_or_else(|e| e.into_inner());
    if callbacks.is_null() {
        *guard = None;
        return;
    }
    let cb = unsafe { *callbacks };
    if (cb.struct_size as usize) < std::mem::size_of::<OverlayCallbacks>() {
        return;
    }
    *guard = Some(cb);
}

fn overlay_notify_swapchain_created(
    device: *mut c_void,
    swapchain: u64,
    width: u32,
    height: u32,
    format: u32,
    min_image_count: u32,
) {
    let cb = *OVERLAY_CALLBACKS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(cb) = cb else { return };
    let Some(on_created) = cb.on_swapchain_created else {
        return;
    };

    let Some(h) = host() else { return };
    let gdpa = HOST_GET_DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Relaxed);
    if gdpa == 0 {
        return;
    }
    let gdpa_fn: extern "C" fn(u64, *const c_char) -> *mut c_void =
        unsafe { std::mem::transmute(gdpa) };

    let gsi_ptr = gdpa_fn(device as u64, c"vkGetSwapchainImagesKHR".as_ptr());
    let gdq_ptr = gdpa_fn(device as u64, c"vkGetDeviceQueue".as_ptr());
    if gsi_ptr.is_null() || gdq_ptr.is_null() {
        return;
    }

    let gsi: extern "C" fn(u64, u64, *mut u32, *mut u64) -> i32 =
        unsafe { std::mem::transmute(gsi_ptr) };
    let gdq: extern "C" fn(u64, u32, u32, *mut u64) = unsafe { std::mem::transmute(gdq_ptr) };

    let mut image_count = 0u32;
    if gsi(device as u64, swapchain, &mut image_count, std::ptr::null_mut()) != VK_SUCCESS
        || image_count == 0
    {
        return;
    }
    let mut images = vec![0u64; image_count as usize];
    if gsi(device as u64, swapchain, &mut image_count, images.as_mut_ptr()) != VK_SUCCESS {
        return;
    }

    let queue_family = super::capture::QUEUE_FAMILY.load(std::sync::atomic::Ordering::Relaxed) as u32;
    let mut queue = 0u64;
    gdq(device as u64, queue_family, 0, &mut queue);

    let mut inst = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    if inst == 0 {
        inst = INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    }
    let phys = PHYSICAL_DEVICE.load(std::sync::atomic::Ordering::Relaxed);

    let info = OverlaySwapchainInfo {
        struct_size: std::mem::size_of::<OverlaySwapchainInfo>() as u32,
        _pad0: 0,
        instance: inst as u64,
        physical_device: phys as u64,
        device: device as u64,
        queue_family_index: queue_family,
        _pad1: 0,
        queue,
        swapchain,
        format,
        width,
        height,
        min_image_count: min_image_count.max(2),
        image_count,
        _pad2: 0,
        images: images.as_ptr(),
        get_instance_proc_addr: h.get_instance_proc_addr as *const c_void,
        get_device_proc_addr: gdpa as *const c_void,
    };
    on_created(&info, cb.user_data);
}

fn overlay_notify_swapchain_destroyed(swapchain: u64) {
    let cb = *OVERLAY_CALLBACKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cb) = cb {
        if let Some(on_destroyed) = cb.on_swapchain_destroyed {
            on_destroyed(swapchain, cb.user_data);
        }
    }
}

fn overlay_on_present(queue: *mut c_void, info: *const c_void) -> u64 {
    let cb = *OVERLAY_CALLBACKS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(cb) = cb else { return 0 };
    let Some(on_present) = cb.on_present else {
        return 0;
    };
    let present = unsafe { &*(info as *const VkPresentInfoKhr) };
    if present.swapchain_count == 0 || present.p_swapchains.is_null() || present.p_image_indices.is_null()
    {
        return 0;
    }
    let device = super::capture::DEVICE.load(std::sync::atomic::Ordering::Relaxed) as u64;
    if device == 0 {
        return 0;
    }
    let swapchain = unsafe { *present.p_swapchains };
    let image_index = unsafe { *present.p_image_indices };
    let present_info = OverlayPresentInfo {
        struct_size: std::mem::size_of::<OverlayPresentInfo>() as u32,
        _pad0: 0,
        device,
        queue: queue as u64,
        swapchain,
        image_index,
        wait_semaphore_count: present.wait_semaphore_count,
        wait_semaphores: present.p_wait_semaphores,
    };
    on_present(&present_info, cb.user_data)
}

#[cfg(feature = "vr")]
struct SendShape(VkSwapchainCreateInfoKHR);

#[cfg(feature = "vr")]
unsafe impl Send for SendShape {}
#[cfg(feature = "vr")]
static WINDOW_SHAPE: std::sync::Mutex<Option<SendShape>> = std::sync::Mutex::new(None);

#[cfg(feature = "vr")]
static MIRROR_RESIZE: std::sync::Mutex<Option<(u64, u64)>> = std::sync::Mutex::new(None);

#[cfg(feature = "vr")]
fn mirror_swapchain_for_retired(old: u64) -> Option<u64> {
    let g = MIRROR_RESIZE.lock().unwrap_or_else(|e| e.into_inner());
    g.filter(|&(retired, _)| retired == old)
        .map(|(_, current)| current)
}

#[cfg(feature = "vr")]
pub(super) fn recreate_mirror_swapchain(
    device: u64,
    old: u64,
    width: u32,
    height: u32,
) -> Result<u64, String> {
    let Some(SendShape(mut info)) = WINDOW_SHAPE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|s| SendShape(s.0))
    else {
        return Err("no window swapchain create info to recreate from".into());
    };
    if info.image_sharing_mode != 0 {
        return Err("the window swapchain uses concurrent sharing".into());
    }
    if let Some(c) = surface_capabilities(info.surface) {
        info.image_extent = VkExtent2D {
            width: width.clamp(
                c.min_image_extent.width.max(1),
                c.max_image_extent.width.max(1),
            ),
            height: height.clamp(
                c.min_image_extent.height.max(1),
                c.max_image_extent.height.max(1),
            ),
        };
    } else {
        info.image_extent = VkExtent2D {
            width: width.max(1),
            height: height.max(1),
        };
    }
    info.old_swapchain = old;
    let mut out = 0u64;
    let rc = vk_create_swapchain_khr(device as *mut c_void, &info, std::ptr::null(), &mut out);
    if rc != VK_SUCCESS {
        return Err(format!("vkCreateSwapchainKHR returned {rc}"));
    }
    let mut g = MIRROR_RESIZE.lock().unwrap_or_else(|e| e.into_inner());
    match *g {
        Some((retired, previous)) if previous == old => {
            *g = Some((retired, out));
            drop(g);
            vk_destroy_swapchain_khr(device as *mut c_void, old, std::ptr::null());
        }
        _ => *g = Some((old, out)),
    }
    Ok(out)
}

#[cfg(feature = "vr")]
pub(crate) fn device_proc_getter() -> Option<extern "C" fn(u64, *const c_char) -> *mut c_void> {
    let f = HOST_GET_DEVICE_PROC_ADDR.load(std::sync::atomic::Ordering::Relaxed);

    (f != 0).then(|| unsafe {
        std::mem::transmute::<usize, extern "C" fn(u64, *const c_char) -> *mut c_void>(f)
    })
}

#[cfg(feature = "vr")]
pub(crate) fn instance_fn(name: &CStr) -> Option<*mut c_void> {
    let h = host()?;
    let mut inst = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    if inst == 0 {
        inst = INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    }

    let p = unsafe { (h.get_instance_proc_addr)(inst as *mut c_void, name.as_ptr()) };
    (!p.is_null()).then_some(p)
}

extern "C" fn vk_create_swapchain_inner(
    device: *mut c_void,
    create_info: *const VkSwapchainCreateInfoKHR,
    allocator: *const c_void,
    swapchain_out: *mut u64,
) -> i32 {
    let f = HOST_CREATE_SWAPCHAIN.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn_ =
        extern "C" fn(*mut c_void, *const VkSwapchainCreateInfoKHR, *const c_void, *mut u64) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };

    let Some(info) = (unsafe { create_info.as_ref() }) else {
        return f(device, create_info, allocator, swapchain_out);
    };

    println!(
        "[android] vulkan: vkCreateSwapchainKHR extent {}x{}, minImageCount {} (old swapchain {})",
        info.image_extent.width,
        info.image_extent.height,
        info.min_image_count,
        if info.old_swapchain == 0 {
            "none"
        } else {
            "recreated"
        },
    );
    let asked = info.present_mode;

    let PresentModeChoice::Prefer(preferences) = present_mode_choice() else {
        println!(
            "[android] vulkan: swapchain present mode {} (the engine's own choice; \
             CORDIAL_PRESENT_MODE=off)",
            present_mode_name(asked)
        );
        return f(device, create_info, allocator, swapchain_out);
    };

    let Some(supported) = supported_present_modes(info.surface) else {
        println!(
            "[android] vulkan: swapchain present mode {} (could not ask the driver what it \
             supports, so the engine's own choice stands)",
            present_mode_name(asked)
        );
        return f(device, create_info, allocator, swapchain_out);
    };
    let advertised: Vec<&str> = supported.iter().map(|&m| present_mode_name(m)).collect();

    let chosen = preferences
        .iter()
        .copied()
        .find(|m| supported.contains(m))
        .unwrap_or(asked);
    if chosen == asked {
        println!(
            "[android] vulkan: swapchain present mode {} (unchanged; driver offers {})",
            present_mode_name(asked),
            advertised.join(", ")
        );
        return f(device, create_info, allocator, swapchain_out);
    }

    println!(
        "[android] vulkan: swapchain present mode {} -> {} (driver offers {})",
        present_mode_name(asked),
        present_mode_name(chosen),
        advertised.join(", ")
    );

    let mut images = info.min_image_count;
    if !matches!(
        chosen,
        VK_PRESENT_MODE_FIFO_KHR | VK_PRESENT_MODE_FIFO_RELAXED_KHR
    ) && images < 3
    {
        match surface_image_count_limits(info.surface) {
            Some((_, max)) if max != 0 && max < 3 => println!(
                "[android] vulkan: minImageCount stays {images}; {} wants three and the driver \
                 caps this surface at {max}",
                present_mode_name(chosen),
            ),
            Some(_) => {
                println!(
                    "[android] vulkan: minImageCount {images} -> 3 (a replacement mode needs a \
                     spare image; two would stall the renderer on the refresh {} exists to skip)",
                    present_mode_name(chosen),
                );
                images = 3;
            }
            None => println!(
                "[android] vulkan: minImageCount stays {images}; could not ask the driver how \
                 many images this surface allows"
            ),
        }
    }
    let patched = VkSwapchainCreateInfoKHR {
        present_mode: chosen,
        min_image_count: images,
        ..*info
    };

    f(device, &patched, allocator, swapchain_out)
}

const PROPS_BUFFER_BYTES: usize = 1024;

#[derive(Clone)]
struct DeviceIdentity {
    name: String,
    vendor_id: u32,
    device_id: u32,
    gate: cordial_host::nvidia::Gate,
}

static DEVICE_IDENTITIES: std::sync::Mutex<Vec<(usize, DeviceIdentity)>> =
    std::sync::Mutex::new(Vec::new());

fn gpu_vendor_override() -> Option<cordial_host::nvidia::VendorOverride> {
    static OVERRIDE: OnceLock<Option<cordial_host::nvidia::VendorOverride>> = OnceLock::new();
    *OVERRIDE.get_or_init(cordial_host::nvidia::override_from_env)
}

fn device_identity(physical_device: *mut c_void) -> Option<DeviceIdentity> {
    if physical_device.is_null() {
        return None;
    }
    if let Ok(known) = DEVICE_IDENTITIES.lock() {
        if let Some((_, id)) = known.iter().find(|(pd, _)| *pd == physical_device as usize) {
            return Some(id.clone());
        }
    }
    let h = host()?;
    let instance = HOST_INSTANCE.load(std::sync::atomic::Ordering::Relaxed);
    if instance == 0 {
        return None;
    }

    let f = unsafe {
        (h.get_instance_proc_addr)(
            instance as *mut c_void,
            c"vkGetPhysicalDeviceProperties".as_ptr(),
        )
    };
    if f.is_null() {
        return None;
    }
    type Fn_ = extern "C" fn(*mut c_void, *mut u8);

    let f: Fn_ = unsafe { std::mem::transmute(f) };

    let mut buffer = [0u64; PROPS_BUFFER_BYTES / 8];
    f(physical_device, buffer.as_mut_ptr() as *mut u8);

    let bytes =
        unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, PROPS_BUFFER_BYTES) };

    let word =
        |at: usize| u32::from_ne_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let driver_version = word(4);
    let vendor_id = word(8);
    let device_id = word(12);
    let name_bytes = &bytes[20..276];
    let end = name_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(name_bytes.len());
    let name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
    let identity = DeviceIdentity {
        name,
        vendor_id,
        device_id,
        gate: cordial_host::nvidia::gate(vendor_id, driver_version, gpu_vendor_override()),
    };
    if let Ok(mut known) = DEVICE_IDENTITIES.lock() {
        known.push((physical_device as usize, identity.clone()));
    }
    Some(identity)
}

fn is_nvidia_device(physical_device: *mut c_void) -> bool {
    device_identity(physical_device).is_some_and(|id| id.gate.nvidia())
}

fn announce_physical_device(physical_device: *mut c_void) {
    let Some(id) = device_identity(physical_device) else {
        return;
    };
    println!(
        "{}",
        cordial_host::nvidia::identity_line(&id.name, id.vendor_id, id.device_id, &id.gate)
    );
    if id.gate.nvidia() {
        if let Some(text) = cordial_host::nvidia::driver_advisory(id.gate.driver.major) {
            println!("{} {text}", cordial_host::nvidia::ADVISORY_MARKER);
        }
        if let Some(host) = cordial_host::nvidia::host_driver_version() {
            println!("[android] vulkan: NVIDIA kernel module {host}");
        }
    }
}

static HOST_GET_PRESENT_MODES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn injected_failures_left() -> &'static std::sync::atomic::AtomicU32 {
    static LEFT: OnceLock<std::sync::atomic::AtomicU32> = OnceLock::new();
    LEFT.get_or_init(|| {
        let n = std::env::var(cordial_host::nvidia::FAIL_PRESENT_MODES_ENV)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        std::sync::atomic::AtomicU32::new(n)
    })
}

extern "C" fn vk_get_physical_device_surface_present_modes_khr(
    physical_device: *mut c_void,
    surface: u64,
    count: *mut u32,
    modes: *mut i32,
) -> i32 {
    let f = HOST_GET_PRESENT_MODES.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn_ = extern "C" fn(*mut c_void, u64, *mut u32, *mut i32) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    if !is_nvidia_device(physical_device) {
        return f(physical_device, surface, count, modes);
    }
    static ARMED: std::sync::Once = std::sync::Once::new();
    ARMED.call_once(|| {
        println!("[android] vulkan: NVIDIA device: present-mode queries will be retried if the driver refuses them")
    });
    let injected = injected_failures_left();
    let result = cordial_host::nvidia::retry(
        || {
            let took = injected.fetch_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |n| n.checked_sub(1),
            );
            if took.is_ok() {
                -13
            } else {
                f(physical_device, surface, count, modes)
            }
        },
        |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        cordial_host::nvidia::retryable_present_modes_error,
    );
    if result.attempts > 1 {
        println!(
            "[android] vulkan: NVIDIA present-modes query took {} attempts and ended at {}",
            result.attempts, result.rc
        );
    }
    if cordial_host::nvidia::retryable_present_modes_error(result.rc) {
        println!(
            "{} (last result {}); the engine will report it",
            cordial_host::nvidia::PRESENT_MODES_GAVE_UP_MARKER,
            result.rc
        );
    }
    result.rc
}

static HOST_GET_SURFACE_CAPS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

const VK_WHOLE_SIZE_UNDEFINED_EXTENT: u32 = 0xFFFF_FFFF;

const RESIZE_SETTLE: std::time::Duration = std::time::Duration::from_millis(120);

const RESIZE_MAX_LAG: std::time::Duration = std::time::Duration::from_millis(100);

fn resize_max_lag() -> std::time::Duration {
    static LAG: OnceLock<std::time::Duration> = OnceLock::new();
    *LAG.get_or_init(|| {
        std::env::var("CORDIAL_RESIZE_MAX_LAG_MS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(std::time::Duration::from_millis)
            .unwrap_or(RESIZE_MAX_LAG)
    })
}

#[derive(Clone, Copy)]
struct ResizeSettleState {
    committed: (u32, u32),
    committed_at: std::time::Instant,
    pending: (u32, u32),
    pending_since: std::time::Instant,
}

static RESIZE_SETTLE_STATE: std::sync::Mutex<Option<ResizeSettleState>> =
    std::sync::Mutex::new(None);

fn settle_resize_extent(
    state: Option<ResizeSettleState>,
    raw: (u32, u32),
    now: std::time::Instant,
    max_lag: std::time::Duration,
) -> ((u32, u32), ResizeSettleState) {
    let mut state = state.unwrap_or(ResizeSettleState {
        committed: raw,
        committed_at: now,
        pending: raw,
        pending_since: now,
    });
    if raw != state.pending {
        state.pending = raw;
        state.pending_since = now;
    }
    if state.pending != state.committed
        && (now.duration_since(state.pending_since) >= RESIZE_SETTLE
            || now.duration_since(state.committed_at) >= max_lag)
    {
        state.committed = state.pending;
        state.committed_at = now;
    }
    (state.committed, state)
}

static HOST_GET_FORMAT_PROPS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn mask_mobile_texture_formats() -> bool {
    static MASK: OnceLock<bool> = OnceLock::new();
    *MASK.get_or_init(|| std::env::var_os("CORDIAL_MASK_MOBILE_TEXTURE_FORMATS").is_some())
}

#[repr(C)]
struct VkFormatProperties {
    linear_tiling_features: u32,
    optimal_tiling_features: u32,
    buffer_features: u32,
}

fn format_family(format: u32) -> &'static str {
    match format {
        131..=146 => "bc",
        147..=156 => "etc2",
        157..=184 => "astc",
        _ => "other",
    }
}

extern "C" fn vk_get_physical_device_format_properties(
    physical_device: *mut c_void,
    format: u32,
    out: *mut VkFormatProperties,
) {
    let f = HOST_GET_FORMAT_PROPS.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return;
    }
    type Fn_ = extern "C" fn(*mut c_void, u32, *mut VkFormatProperties);

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    f(physical_device, format, out);
    let raw: extern "C" fn(*mut c_void, u32, *mut c_void) = unsafe { std::mem::transmute(f) };
    super::vulkan_etc::patch_format_properties(physical_device, format, out as *mut c_void, raw);

    let family = format_family(format);
    if (family == "etc2" || family == "astc") && mask_mobile_texture_formats() {
        let props = unsafe { &mut *out };
        props.linear_tiling_features = 0;
        props.optimal_tiling_features = 0;
        props.buffer_features = 0;
        crate::android::trace(format_args!(
            "vkGetPhysicalDeviceFormatProperties(format={format}, family={family}): \
             MASKED to unsupported (CORDIAL_MASK_MOBILE_TEXTURE_FORMATS=1)"
        ));
    }
    match family {
        "etc2" => {
            super::glcount::FORMAT_QUERY_ETC2.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        }
        "astc" => {
            super::glcount::FORMAT_QUERY_ASTC.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        }
        "bc" => super::glcount::FORMAT_QUERY_BC.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        _ => super::glcount::FORMAT_QUERY_OTHER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    };

    let props = unsafe { &*out };
    let unsupported = props.optimal_tiling_features == 0 && props.linear_tiling_features == 0;
    if unsupported {
        super::glcount::FORMAT_QUERY_UNSUPPORTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    if family != "other" || unsupported {
        crate::android::trace(format_args!(
            "vkGetPhysicalDeviceFormatProperties(format={format}, family={family}): \
             linearTiling=0x{:x} optimalTiling=0x{:x} buffer=0x{:x}{}",
            props.linear_tiling_features,
            props.optimal_tiling_features,
            props.buffer_features,
            if unsupported { " UNSUPPORTED" } else { "" },
        ));
    }
}

static HOST_CREATE_SHADER_MODULE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

extern "C" fn vk_create_shader_module(
    device: *mut c_void,
    create_info: *const c_void,
    allocator: *const c_void,
    out: *mut u64,
) -> i32 {
    let f = HOST_CREATE_SHADER_MODULE.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn_ = extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut u64) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let rc = f(device, create_info, allocator, out);
    if rc == VK_SUCCESS {
        super::glcount::CREATE_SHADER_MODULE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    rc
}

extern "C" fn vk_get_physical_device_surface_capabilities_khr(
    physical_device: *mut c_void,
    surface: *mut c_void,
    out: *mut VkSurfaceCapabilitiesKHR,
) -> i32 {
    let f = HOST_GET_SURFACE_CAPS.load(std::sync::atomic::Ordering::Relaxed);
    if f == 0 {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn_ = extern "C" fn(*mut c_void, *mut c_void, *mut VkSurfaceCapabilitiesKHR) -> i32;

    let f: Fn_ = unsafe { std::mem::transmute(f) };
    let rc = f(physical_device, surface, out);
    if rc != VK_SUCCESS || crate::android::backend() != crate::android::Backend::Wayland {
        return rc;
    }

    let Some(caps) = (unsafe { out.as_mut() }) else {
        return rc;
    };
    if caps.current_extent.width == VK_WHOLE_SIZE_UNDEFINED_EXTENT
        && caps.current_extent.height == VK_WHOLE_SIZE_UNDEFINED_EXTENT
    {
        if let Some(w) = crate::android::wayland::current() {
            let (width, height, _) = w.geometry();

            if std::env::var_os("CORDIAL_INSTR").is_some() {
                eprintln!("[instr] surface_caps currentExtent <- geometry() {width}x{height}");
            }

            let clamp = |v: i32, lo: u32, hi: u32| (v.max(0) as u32).clamp(lo, hi);
            let raw = (
                clamp(
                    width,
                    caps.min_image_extent.width,
                    caps.max_image_extent.width,
                ),
                clamp(
                    height,
                    caps.min_image_extent.height,
                    caps.max_image_extent.height,
                ),
            );

            let settled = {
                let mut guard = RESIZE_SETTLE_STATE.lock().unwrap();
                let (reported, next) =
                    settle_resize_extent(*guard, raw, std::time::Instant::now(), resize_max_lag());
                *guard = Some(next);
                reported
            };
            caps.current_extent.width = settled.0;
            caps.current_extent.height = settled.1;
            crate::android::trace(format_args!(
                "wayland: vkGetPhysicalDeviceSurfaceCapabilitiesKHR currentExtent was undefined \
                 (0xFFFFFFFF), reporting the window's own {}x{} (raw {}x{})",
                caps.current_extent.width, caps.current_extent.height, raw.0, raw.1,
            ));

            let packed =
                ((caps.current_extent.width as u64) << 32) | caps.current_extent.height as u64;
            static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            if LAST.swap(packed, std::sync::atomic::Ordering::Relaxed) != packed {
                println!(
                    "[android] vulkan: reporting surface extent {}x{} to the engine",
                    caps.current_extent.width, caps.current_extent.height,
                );
            }
        }
    }
    rc
}

extern "C" fn vk_create_instance(
    create_info: *const VkInstanceCreateInfo,
    allocator: *const c_void,
    instance_out: *mut *mut c_void,
) -> i32 {
    let Some(h) = host() else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    let Some(info) = (unsafe { create_info.as_ref() }) else {
        return unsafe { (h.create_instance)(create_info, allocator, instance_out) };
    };

    let count = info.enabled_extension_count as usize;

    let names: &[*const c_char] = if count == 0 || info.pp_enabled_extension_names.is_null() {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(info.pp_enabled_extension_names, count) }
    };

    let real_name = real_surface_extension_name();
    let mut swapped = false;
    let rewritten: Vec<*const c_char> = names
        .iter()
        .map(|&p| {
            if !p.is_null() && unsafe { CStr::from_ptr(p) }.to_bytes() == b"VK_KHR_android_surface"
            {
                swapped = true;
                real_name.as_ptr()
            } else {
                p
            }
        })
        .collect();

    crate::android::trace(format_args!(
        "vkCreateInstance: {count} extension(s) requested, VK_KHR_android_surface -> {}: {swapped}",
        real_name.to_string_lossy()
    ));

    let patched = VkInstanceCreateInfo {
        pp_enabled_extension_names: if rewritten.is_empty() {
            info.pp_enabled_extension_names
        } else {
            rewritten.as_ptr()
        },
        ..*info
    };

    let rc = unsafe { (h.create_instance)(&patched, allocator, instance_out) };

    if rc == VK_SUCCESS {
        if let Some(&instance) = unsafe { instance_out.as_ref() } {
            HOST_INSTANCE.store(instance as usize, std::sync::atomic::Ordering::Relaxed);
        }
    }
    rc
}

extern "C" fn vk_enumerate_instance_extension_properties(
    layer_name: *const c_char,
    property_count: *mut u32,
    properties: *mut VkExtensionProperties,
) -> i32 {
    let Some(h) = host() else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    if property_count.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }

    let mut host_count: u32 = 0;

    let rc = unsafe {
        (h.enumerate_instance_extension_properties)(
            layer_name,
            &mut host_count,
            std::ptr::null_mut(),
        )
    };
    if rc != VK_SUCCESS {
        return rc;
    }
    let mut combined = vec![VkExtensionProperties::zeroed(); host_count as usize];
    if host_count > 0 {
        let rc = unsafe {
            (h.enumerate_instance_extension_properties)(
                layer_name,
                &mut host_count,
                combined.as_mut_ptr(),
            )
        };
        if rc != VK_SUCCESS {
            return rc;
        }
        combined.truncate(host_count as usize);
    }

    let real_name = real_surface_extension_name();
    let has_real = combined
        .iter()
        .any(|p| p.name_matches(real_name.to_bytes()));
    let has_android = combined
        .iter()
        .any(|p| p.name_matches(b"VK_KHR_android_surface"));
    if layer_name.is_null() && has_real && !has_android {
        combined.push(VkExtensionProperties::named(
            "VK_KHR_android_surface",
            ANDROID_SURFACE_SPEC_VERSION,
        ));
        crate::android::trace(format_args!(
            "vkEnumerateInstanceExtensionProperties: advertising VK_KHR_android_surface (backing {})",
            real_name.to_string_lossy()
        ));
    }

    let combined_count = combined.len() as u32;
    if properties.is_null() {
        unsafe { *property_count = combined_count };
        return VK_SUCCESS;
    }

    let requested = unsafe { *property_count };
    let to_copy = requested.min(combined_count);

    unsafe {
        std::ptr::copy_nonoverlapping(combined.as_ptr(), properties, to_copy as usize);
        *property_count = to_copy;
    }
    if to_copy < combined_count {
        VK_INCOMPLETE
    } else {
        VK_SUCCESS
    }
}

extern "C" fn vk_create_android_surface_khr(
    instance: *mut c_void,
    create_info: *const VkAndroidSurfaceCreateInfoKHR,
    allocator: *const c_void,
    surface_out: *mut *mut c_void,
) -> i32 {
    let _ = create_info;
    let Some(h) = host() else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };

    match crate::android::backend() {
        crate::android::Backend::Wayland => {
            let Some(win) = crate::android::wayland::current() else {
                return VK_ERROR_INITIALIZATION_FAILED;
            };

            let f = unsafe {
                (h.get_instance_proc_addr)(instance, c"vkCreateWaylandSurfaceKHR".as_ptr())
            };
            if f.is_null() {
                return VK_ERROR_EXTENSION_NOT_PRESENT;
            }
            type Fn_ = unsafe extern "C" fn(
                *mut c_void,
                *const VkWaylandSurfaceCreateInfoKHR,
                *const c_void,
                *mut *mut c_void,
            ) -> i32;

            let f: Fn_ = unsafe { std::mem::transmute(f) };
            let wayland_info = VkWaylandSurfaceCreateInfoKHR {
                s_type: VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR,
                p_next: std::ptr::null(),
                flags: 0,
                display: win.wl_display(),
                surface: win.wl_surface(),
            };
            crate::android::trace(format_args!(
                "vkCreateAndroidSurfaceKHR -> vkCreateWaylandSurfaceKHR"
            ));

            unsafe { f(instance, &wayland_info, allocator, surface_out) }
        }
        crate::android::Backend::X11 => {
            let Some(win) = crate::android::window::current() else {
                return VK_ERROR_INITIALIZATION_FAILED;
            };

            let f =
                unsafe { (h.get_instance_proc_addr)(instance, c"vkCreateXlibSurfaceKHR".as_ptr()) };
            if f.is_null() {
                return VK_ERROR_EXTENSION_NOT_PRESENT;
            }
            type Fn_ = unsafe extern "C" fn(
                *mut c_void,
                *const VkXlibSurfaceCreateInfoKHR,
                *const c_void,
                *mut *mut c_void,
            ) -> i32;

            let f: Fn_ = unsafe { std::mem::transmute(f) };
            let xlib_info = VkXlibSurfaceCreateInfoKHR {
                s_type: VK_STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO_KHR,
                p_next: std::ptr::null(),
                flags: 0,
                dpy: win.egl_native_display(),
                window: win.egl_native_window(),
            };
            crate::android::trace(format_args!(
                "vkCreateAndroidSurfaceKHR -> vkCreateXlibSurfaceKHR"
            ));

            unsafe { f(instance, &xlib_info, allocator, surface_out) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: PresentModeChoice = PresentModeChoice::Prefer(&[VK_PRESENT_MODE_MAILBOX_KHR]);

    fn resolved(env: Option<&str>, flag: Option<(&str, &str)>) -> PresentModeChoice {
        resolve_present_mode(
            env.map(str::to_string),
            flag.map(|(s, v)| (s.to_string(), v.to_string())),
        )
        .0
    }

    #[test]
    fn suboptimal_acquire_is_the_only_result_normalized_for_roblox() {
        assert_eq!(normalize_acquire_result(VK_SUBOPTIMAL_KHR), VK_SUCCESS);
        assert_eq!(normalize_acquire_result(VK_SUCCESS), VK_SUCCESS);
        assert_eq!(
            normalize_acquire_result(VK_ERROR_OUT_OF_DATE_KHR),
            VK_ERROR_OUT_OF_DATE_KHR
        );
        assert_eq!(
            normalize_acquire_result(VK_ERROR_INITIALIZATION_FAILED),
            VK_ERROR_INITIALIZATION_FAILED
        );
    }

    #[test]
    fn nothing_set_is_mailbox_because_fifo_measured_floaty() {
        assert_eq!(resolved(None, None), DEFAULT);
        assert_eq!(resolved(Some(""), None), DEFAULT);
        assert_eq!(
            resolved(None, None),
            PresentModeChoice::Prefer(&[VK_PRESENT_MODE_MAILBOX_KHR]),
            "spelled out once, so a change to DEFAULT cannot make this test agree with itself"
        );
    }

    #[test]
    fn every_mode_the_settings_row_offers_is_reachable_by_name() {
        const FIFO: &[i32] = &[VK_PRESENT_MODE_FIFO_KHR];
        const MAILBOX: &[i32] = &[VK_PRESENT_MODE_MAILBOX_KHR];
        const IMMEDIATE: &[i32] = &[VK_PRESENT_MODE_IMMEDIATE_KHR];
        for (name, want) in [
            ("fifo", FIFO),
            ("mailbox", MAILBOX),
            ("immediate", IMMEDIATE),
        ] {
            assert_eq!(
                resolved(Some(name), None),
                PresentModeChoice::Prefer(want),
                "{name}"
            );
        }
    }

    #[test]
    fn uncapped_takes_the_untearing_one_first_and_falls_back_to_the_tearing_one() {
        assert_eq!(
            resolved(Some("uncapped"), None),
            PresentModeChoice::Prefer(&[
                VK_PRESENT_MODE_MAILBOX_KHR,
                VK_PRESENT_MODE_IMMEDIATE_KHR
            ])
        );
    }

    #[test]
    fn a_plugin_can_ask_for_a_present_mode_without_being_given_the_swapchain() {
        assert_eq!(
            resolved(None, Some(("plugin:fps-flex", "immediate"))),
            PresentModeChoice::Prefer(&[VK_PRESENT_MODE_IMMEDIATE_KHR])
        );
    }

    #[test]
    fn an_explicit_setting_beats_a_plugin_and_auto_does_not() {
        assert_eq!(
            resolved(Some("fifo"), Some(("plugin:p", "immediate"))),
            PresentModeChoice::Prefer(&[VK_PRESENT_MODE_FIFO_KHR])
        );
        assert_eq!(
            resolved(Some("auto"), Some(("plugin:p", "immediate"))),
            PresentModeChoice::Prefer(&[VK_PRESENT_MODE_IMMEDIATE_KHR])
        );
    }

    #[test]
    fn the_control_for_a_measurement_is_still_reachable() {
        assert_eq!(resolved(Some("off"), None), PresentModeChoice::Untouched);
        assert_eq!(resolved(Some("engine"), None), PresentModeChoice::Untouched);
    }

    #[test]
    fn a_value_nobody_understands_falls_back_rather_than_guessing() {
        assert_eq!(resolved(Some("imediate"), None), DEFAULT);
        assert_eq!(
            resolved(None, Some(("plugin:p", "as-fast-as-possible"))),
            DEFAULT
        );
    }

    #[test]
    fn the_present_mode_key_is_cordials_own_and_never_reaches_roblox() {
        assert!(PRESENT_MODE_KEY.starts_with("Cordial"));
    }

    const LAG: std::time::Duration = RESIZE_MAX_LAG;

    #[test]
    fn a_storm_of_extents_48ms_apart_collapses_to_a_handful() {
        let steps: [(u32, u32); 9] = [
            (1920, 1034),
            (1920, 1049),
            (1920, 1057),
            (1920, 1061),
            (1920, 1069),
            (1920, 1076),
            (1920, 1078),
            (1920, 1079),
            (1920, 1080),
        ];
        let start = std::time::Instant::now();
        let mut state = None;
        let mut reports = Vec::new();
        for (i, &extent) in steps.iter().enumerate() {
            let now = start + std::time::Duration::from_millis(48 * i as u64);
            let (reported, next) = settle_resize_extent(state, extent, now, LAG);
            state = Some(next);
            reports.push(reported);
        }
        assert!(reports.iter().all(|r| steps.contains(r)));
        let mut distinct = reports.clone();
        distinct.dedup();
        assert!(
            distinct.len() < steps.len() / 2 + 1,
            "reported {distinct:?}"
        );

        let settle_time =
            start + std::time::Duration::from_millis(48 * (steps.len() as u64 - 1)) + RESIZE_SETTLE;
        let (reported, _) = settle_resize_extent(state, *steps.last().unwrap(), settle_time, LAG);
        assert_eq!(reported, *steps.last().unwrap());
    }

    #[test]
    fn a_continuous_drag_commits_about_every_max_lag() {
        let start = std::time::Instant::now();
        let mut state = None;
        let mut last = (0, 0);
        let mut commits: Vec<(u64, (u32, u32))> = Vec::new();
        let mut final_raw = (0, 0);
        for i in 0..63u64 {
            let ms = 16 * i;
            final_raw = (800 + 8 * i as u32, 600);
            let now = start + std::time::Duration::from_millis(ms);
            let (reported, next) = settle_resize_extent(state, final_raw, now, LAG);
            state = Some(next);
            if reported != last {
                if i > 0 {
                    commits.push((ms, reported));

                    assert_eq!(reported, final_raw);
                }
                last = reported;
            }
        }
        assert!((8..=10).contains(&commits.len()), "commits {commits:?}");
        for pair in commits.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            assert!((100..=116).contains(&gap), "gap {gap} ms in {commits:?}");
        }
        let still = start + std::time::Duration::from_millis(16 * 62) + RESIZE_SETTLE;
        let (reported, _) = settle_resize_extent(state, final_raw, still, LAG);
        assert_eq!(reported, final_raw);
    }

    #[test]
    fn an_enormous_max_lag_restores_the_pure_debounce() {
        let huge = std::time::Duration::from_secs(100_000);
        let start = std::time::Instant::now();
        let mut state = None;
        for i in 0..63u64 {
            let now = start + std::time::Duration::from_millis(16 * i);
            let (reported, next) =
                settle_resize_extent(state, (800 + 8 * i as u32, 600), now, huge);
            state = Some(next);
            assert_eq!(reported, (800, 600));
        }
    }

    #[test]
    fn the_first_extent_reports_immediately() {
        let (reported, _) = settle_resize_extent(None, (1280, 720), std::time::Instant::now(), LAG);
        assert_eq!(reported, (1280, 720));
    }

    #[test]
    fn a_resize_that_holds_past_the_settle_window_is_reported() {
        let start = std::time::Instant::now();
        let (_, state) = settle_resize_extent(None, (1280, 720), start, LAG);
        let at = start + std::time::Duration::from_millis(10);
        let (held, state) = settle_resize_extent(Some(state), (1600, 900), at, LAG);
        assert_eq!(held, (1280, 720));
        let (reported, state) =
            settle_resize_extent(Some(state), (1600, 900), at + RESIZE_SETTLE, LAG);
        assert_eq!(reported, (1600, 900));
        let (again, _) = settle_resize_extent(
            Some(state),
            (1600, 900),
            at + RESIZE_SETTLE + std::time::Duration::from_millis(250),
            LAG,
        );
        assert_eq!(again, (1600, 900));
    }

    #[test]
    fn format_family_covers_the_ranges_roblox_ships() {
        assert_eq!(format_family(131), "bc");
        assert_eq!(format_family(146), "bc");
        assert_eq!(format_family(147), "etc2");
        assert_eq!(format_family(153), "etc2");
        assert_eq!(format_family(156), "etc2");
        assert_eq!(format_family(157), "astc");
        assert_eq!(format_family(184), "astc");
        assert_eq!(format_family(130), "other");
        assert_eq!(format_family(185), "other");
        assert_eq!(format_family(37), "other");
        assert_eq!(format_family(1_000_066_000), "other");
    }

    #[test]
    fn mask_only_applies_to_etc2_and_astc_families() {
        for (format, expect_maskable) in [
            (131u32, false),
            (146, false),
            (147, true),
            (156, true),
            (157, true),
            (184, true),
            (37, false),
        ] {
            let family = format_family(format);
            let maskable = family == "etc2" || family == "astc";
            assert_eq!(
                maskable, expect_maskable,
                "format {format} (family {family}) maskability"
            );
        }
    }
}
