use std::cell::Cell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use windows::Win32::Foundation::{COLORREF, HANDLE, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, S_OK, WPARAM};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
    D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BUFFER_DESC, D3D11_COMPARISON_NEVER, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_RESOURCE_MISC_FLAG,
    D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_VIEWPORT, D3D11CreateDevice, ID3D11Buffer, ID3D11Device,
    ID3D11DeviceContext, ID3D11Multithread, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::DirectComposition::{
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR, DCompositionCreateDevice, IDCompositionDevice,
    IDCompositionScaleTransform, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIAdapter, IDXGIDevice, IDXGIDevice1, IDXGIDevice3, IDXGIFactory1, IDXGIFactory2,
    IDXGISwapChain1,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
    IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl, MFARGB,
    MFCreateAttributes, MFCreateDXGIDeviceManager, MFSTARTUP_NOSOCKET, MFShutdown, MFStartup,
    MFVideoNormalizedRect, MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_EVENT_CANPLAY, MF_MEDIA_ENGINE_EVENT_CANPLAYTHROUGH,
    MF_MEDIA_ENGINE_EVENT_ENDED, MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY,
    MF_MEDIA_ENGINE_EVENT_FORMATCHANGE, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA,
    MF_MEDIA_ENGINE_FORCEMUTE, MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC, MF_MEDIA_ENGINE_REAL_TIME_MODE,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, SetProcessWorkingSetSize};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GWL_EXSTYLE,
    GWL_STYLE, GWLP_HWNDPARENT, GWLP_USERDATA, GW_HWNDPREV, GetClassNameW, GetClientRect,
    GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    HWND_TOP, HTTRANSPARENT, IDC_ARROW, IsIconic, IsWindow, IsWindowVisible, KillTimer, LWA_ALPHA,
    LoadCursorW, MSG, OBJID_WINDOW, PostMessageW, PostQuitMessage, RegisterClassExW,
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetCoalescableTimer, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_DESTROY,
    WM_NCHITTEST, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_core::{BSTR, Interface, PCSTR, PCWSTR, implement, w};

use crate::config::{OverlayDirective, normalize_user_media_name};
use crate::http_server::ServerBridge;

static VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso"));
static PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps.cso"));

const WM_APP_MEDIA: u32 = WM_APP + 2;
const WM_APP_SYNC: u32 = WM_APP + 3;
const WM_APP_QUIT: u32 = WM_APP + 4;
const WM_APP_CONFIG: u32 = WM_APP + 5;
const TIMER_FRAME: usize = 1;
const TIMER_CHROME_WATCH: usize = 2;
const FRAME_INTERVAL_MS: u32 = 41; // 24 FPS hardware cadence -> zero VCN iGPU contention

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWCP_ROUND: u32 = 2;
const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;

type DwmSetWindowAttributeFn = unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;

#[allow(non_snake_case)]
unsafe fn DwmSetWindowAttribute(
    hwnd: HWND,
    dw_attribute: u32,
    pv_attribute: *const c_void,
    cb_attribute: u32,
) -> i32 {
    static DWM_FN: OnceLock<Option<DwmSetWindowAttributeFn>> = OnceLock::new();
    let func = *DWM_FN.get_or_init(|| unsafe {
        let Ok(hmod) = LoadLibraryW(w!("dwmapi.dll")) else {
            return None;
        };
        GetProcAddress(hmod, PCSTR(b"DwmSetWindowAttribute\0".as_ptr()))
            .map(|p| std::mem::transmute::<_, DwmSetWindowAttributeFn>(p))
    });
    match func {
        Some(f) => unsafe { f(hwnd, dw_attribute, pv_attribute, cb_attribute) },
        None => -1,
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryFullProcessImageNameW(
        h_process: HANDLE,
        dw_flags: u32,
        lp_exe_name: *mut u16,
        lpdw_size: *mut u32,
    ) -> i32;
}

thread_local! {
    static HOOK_HWND: Cell<isize> = const { Cell::new(0) };
}
static SYNC_PENDING: AtomicBool = AtomicBool::new(false);
static BRIDGE_REF: OnceLock<Arc<ServerBridge>> = OnceLock::new();

pub fn post_config_refresh(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut c_void), WM_APP_CONFIG, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn post_quit(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut c_void), WM_APP_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

fn hex_to_colorref(hex: &str) -> u32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u32::from_str_radix(&clean[0..2], 16),
            u32::from_str_radix(&clean[2..4], 16),
            u32::from_str_radix(&clean[4..6], 16),
        )
    {
        return (b << 16) | (g << 8) | r;
    }
    0x00F8_BD38
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FillMode {
    Scale = 0,
    Plain = 1,
    Tile = 2,
}

impl FillMode {
    fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("plain") {
            Self::Plain
        } else if s.eq_ignore_ascii_case("tile") {
            Self::Tile
        } else {
            Self::Scale
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
struct ShaderParams {
    opacity_level: f32,
    smart_glow: f32,
    boost: f32,
    fill_mode: i32,
    uv_scale: [f32; 2],
    y_limit_norm: f32,
    feather_norm: f32,
}

#[implement(IMFMediaEngineNotify)]
struct MediaNotify {
    hwnd: isize,
}

impl IMFMediaEngineNotify_Impl for MediaNotify_Impl {
    fn EventNotify(&self, event: u32, _param1: usize, _param2: u32) -> windows_core::Result<()> {
        if self.hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(self.hwnd as *mut c_void),
                    WM_APP_MEDIA,
                    WPARAM(event as usize),
                    LPARAM(0),
                );
            }
        }
        Ok(())
    }
}

fn pid_is_chrome(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(hp) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return false;
    };
    let mut buf = [0u16; 320];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(hp, 0, buf.as_mut_ptr(), &mut len) } != 0;
    unsafe {
        let _ = windows::Win32::Foundation::CloseHandle(hp);
    }
    if !ok || len == 0 {
        return false;
    }
    let exe = String::from_utf16_lossy(&buf[..len as usize]);
    exe.rsplit('\\')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("chrome.exe"))
}

fn is_chrome_top_browser_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() || unsafe { !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() } {
        return false;
    }
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut cls) };
    if n <= 0 {
        return false;
    }
    let cls_str = String::from_utf16_lossy(&cls[..n as usize]);
    if cls_str != "Chrome_WidgetWin_1" {
        return false;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if (style & WS_CAPTION.0) == 0 || (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return false;
    }
    let mut rc = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rc) }.is_err() {
        return false;
    }
    if (rc.right - rc.left) < 260 || (rc.bottom - rc.top) < 160 {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid_is_chrome(pid)
}

unsafe fn find_best_chrome_hwnd(preferred: isize) -> isize {
    let fg = unsafe { GetForegroundWindow() };
    if is_chrome_top_browser_window(fg) {
        return fg.0 as isize;
    }
    if preferred != 0 {
        let p_hwnd = HWND(preferred as *mut c_void);
        if is_chrome_top_browser_window(p_hwnd) {
            return preferred;
        }
    }
    struct Search {
        found: isize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> windows::Win32::Foundation::BOOL {
        let st = unsafe { &mut *(lp.0 as *mut Search) };
        if is_chrome_top_browser_window(hwnd) {
            st.found = hwnd.0 as isize;
            return windows::Win32::Foundation::BOOL(0);
        }
        windows::Win32::Foundation::BOOL(1)
    }
    let mut s = Search { found: 0 };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM((&mut s as *mut Search) as isize));
    }
    s.found
}

unsafe fn find_display_adapter() -> Option<IDXGIAdapter> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1().ok()? };
    for idx in 0..16u32 {
        let Ok(adapter1) = (unsafe { factory.EnumAdapters1(idx) }) else {
            break;
        };
        if let Ok(desc) = unsafe { adapter1.GetDesc1() }
            && (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0
        {
            continue;
        }
        if unsafe { adapter1.EnumOutputs(0) }.is_ok()
            && let Ok(adapter) = adapter1.cast::<IDXGIAdapter>()
        {
            return Some(adapter);
        }
    }
    None
}

fn resolve_video_disk_path(root: &Path, rel: &str) -> String {
    let clean = rel.trim();
    if clean.is_empty() {
        return String::new();
    }
    let candidate = if Path::new(clean).is_absolute() {
        Path::new(clean).to_path_buf()
    } else if clean.starts_with("user_media/") {
        let name = normalize_user_media_name(clean);
        root.join("user_media").join(name)
    } else {
        root.join(clean.replace('/', "\\"))
    };
    if candidate.is_file() {
        candidate.to_string_lossy().to_string()
    } else {
        String::new()
    }
}

struct OverlayState {
    hwnd: HWND,
    bridge: Arc<ServerBridge>,
    directive: OverlayDirective,

    device: ID3D11Device,
    context: ID3D11DeviceContext,
    dxgi_device3: IDXGIDevice3,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    scale_tx: IDCompositionScaleTransform,
    swapchain: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    cbuffer: ID3D11Buffer,

    dxgi_manager: IMFDXGIDeviceManager,
    media_factory: IMFMediaEngineClassFactory,
    media_engine: Option<IMFMediaEngine>,
    loaded_video_path: String,

    video_tex: Option<ID3D11Texture2D>,
    video_srv: Option<ID3D11ShaderResourceView>,
    video_w: u32,
    video_h: u32,

    owner_hwnd: isize,
    applied_owner: isize,
    border_styled_hwnd: isize,
    last_border_val: u32,

    win_w: u32,
    win_h: u32,
    sc_w: u32,
    sc_h: u32,
    last_x: i32,
    last_y: i32,
    last_w: i32,
    last_h: i32,

    is_shown: bool,
    is_playing: bool,
    timer_running: bool,
    has_frame: bool,
    video_ready: bool,
    trimmed_idle: bool,
    shutting_down: bool,
    frames_drawn: u64,
    last_cb: Option<ShaderParams>,
    hooks: Vec<HWINEVENTHOOK>,
}

impl OverlayState {
    unsafe fn new(hwnd: HWND, bridge: Arc<ServerBridge>) -> windows_core::Result<Self> {
        let levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];
        let mut device_opt: Option<ID3D11Device> = None;
        let mut context_opt: Option<ID3D11DeviceContext> = None;
        let mut chosen = D3D_FEATURE_LEVEL::default();

        let adapter_pref = unsafe { find_display_adapter() };
        let dtype = if adapter_pref.is_some() {
            D3D_DRIVER_TYPE_UNKNOWN
        } else {
            D3D_DRIVER_TYPE_HARDWARE
        };

        let res = unsafe {
            D3D11CreateDevice(
                adapter_pref.as_ref(),
                dtype,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device_opt),
                Some(&mut chosen),
                Some(&mut context_opt),
            )
        };
        if res.is_err() {
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device_opt),
                    Some(&mut chosen),
                    Some(&mut context_opt),
                )?;
            }
        }
        let device = device_opt.expect("d3d device");
        let context = context_opt.expect("d3d ctx");

        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            unsafe { let _ = mt.SetMultithreadProtected(true); }
        }
        if let Ok(dev1) = device.cast::<IDXGIDevice1>() {
            unsafe { let _ = dev1.SetMaximumFrameLatency(1); }
        }

        let dxgi_device: IDXGIDevice = device.cast()?;
        let dxgi_device3: IDXGIDevice3 = device.cast()?;
        let adapter = unsafe { dxgi_device.GetAdapter()? };
        let dxgi_factory: IDXGIFactory2 = unsafe { adapter.GetParent()? };

        let init_w = 480u32;
        let init_h = 270u32;
        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: init_w,
            Height: init_h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swapchain = unsafe { dxgi_factory.CreateSwapChainForComposition(&device, &sc_desc, None)? };
        let mut rtv_opt: Option<ID3D11RenderTargetView> = None;
        {
            let backbuf: ID3D11Texture2D = unsafe { swapchain.GetBuffer(0)? };
            unsafe { device.CreateRenderTargetView(&backbuf, None, Some(&mut rtv_opt))? };
        }

        let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };
        let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true)? };
        let dcomp_visual = unsafe { dcomp_device.CreateVisual()? };
        let scale_tx = unsafe { dcomp_device.CreateScaleTransform()? };
        unsafe {
            let _ = dcomp_visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR);
            let _ = scale_tx.SetScaleX2(1.0);
            let _ = scale_tx.SetScaleY2(1.0);
            let _ = dcomp_visual.SetTransform(&scale_tx);
            dcomp_visual.SetContent(&swapchain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;
        }

        let mut vs_opt: Option<ID3D11VertexShader> = None;
        let mut ps_opt: Option<ID3D11PixelShader> = None;
        unsafe {
            device.CreateVertexShader(VS_CSO, None, Some(&mut vs_opt))?;
            device.CreatePixelShader(PS_CSO, None, Some(&mut ps_opt))?;
        }

        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MipLODBias: 0.0,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            BorderColor: [0.0; 4],
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
        };
        let mut sampler_opt: Option<ID3D11SamplerState> = None;
        unsafe { device.CreateSamplerState(&samp_desc, Some(&mut sampler_opt))? };

        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<ShaderParams>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let mut cb_opt: Option<ID3D11Buffer> = None;
        unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut cb_opt))? };

        let mut reset_token: u32 = 0;
        let mut manager_opt: Option<IMFDXGIDeviceManager> = None;
        unsafe { MFCreateDXGIDeviceManager(&mut reset_token, &mut manager_opt)? };
        let dxgi_manager = manager_opt.expect("mf dxgi mgr");
        unsafe { dxgi_manager.ResetDevice(&device, reset_token)? };
        let media_factory: IMFMediaEngineClassFactory =
            unsafe { CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)? };

        let dir = bridge.directive.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut st = Self {
            hwnd,
            bridge,
            directive: dir,
            device,
            context,
            dxgi_device3,
            dcomp_device,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            scale_tx,
            swapchain,
            rtv: rtv_opt,
            vs: vs_opt.expect("VS"),
            ps: ps_opt.expect("PS"),
            sampler: sampler_opt.expect("Sampler"),
            cbuffer: cb_opt.expect("CB"),
            dxgi_manager,
            media_factory,
            media_engine: None,
            loaded_video_path: String::new(),
            video_tex: None,
            video_srv: None,
            video_w: 0,
            video_h: 0,
            owner_hwnd: 0,
            applied_owner: 0,
            border_styled_hwnd: 0,
            last_border_val: DWMWA_COLOR_DEFAULT,
            win_w: init_w,
            win_h: init_h,
            sc_w: init_w,
            sc_h: init_h,
            last_x: i32::MIN,
            last_y: i32::MIN,
            last_w: -1,
            last_h: -1,
            is_shown: false,
            is_playing: false,
            timer_running: false,
            has_frame: false,
            video_ready: false,
            trimmed_idle: false,
            shutting_down: false,
            frames_drawn: 0,
            last_cb: None,
            hooks: Vec::new(),
        };

        unsafe {
            st.install_hooks();
            SetCoalescableTimer(hwnd, TIMER_CHROME_WATCH, 1200, None, 100);
            st.apply_directive_and_sync(true);
        }
        Ok(st)
    }

    unsafe fn install_hooks(&mut self) {
        HOOK_HWND.with(|c| c.set(self.hwnd.0 as isize));
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        for (ev_min, ev_max) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE),
        ] {
            let h = unsafe { SetWinEventHook(ev_min, ev_max, None, Some(win_event_proc), 0, 0, flags) };
            if !h.is_invalid() {
                self.hooks.push(h);
            }
        }
    }

    unsafe fn unhook_all(&mut self) {
        for h in self.hooks.drain(..) {
            unsafe { let _ = UnhookWinEvent(h); }
        }
    }

    unsafe fn apply_dwm_border(&mut self, target_hwnd: isize) {
        let want_val = if self.directive.dwm_border_enabled && target_hwnd != 0 {
            hex_to_colorref(&self.directive.border_hex)
        } else {
            DWMWA_COLOR_DEFAULT
        };

        if self.border_styled_hwnd != 0 && self.border_styled_hwnd != target_hwnd {
            let prev = HWND(self.border_styled_hwnd as *mut c_void);
            if unsafe { IsWindow(prev).as_bool() } {
                let def = DWMWA_COLOR_DEFAULT;
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        prev,
                        DWMWA_BORDER_COLOR,
                        (&def as *const u32).cast(),
                        size_of::<u32>() as u32,
                    );
                }
            }
            self.border_styled_hwnd = 0;
            self.last_border_val = DWMWA_COLOR_DEFAULT;
        }

        if target_hwnd == 0 {
            return;
        }
        if self.border_styled_hwnd == target_hwnd && self.last_border_val == want_val {
            return;
        }

        let hw = HWND(target_hwnd as *mut c_void);
        if unsafe { !IsWindow(hw).as_bool() } {
            return;
        }
        let dark_mode: u32 = 1;
        let corner_pref: u32 = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hw,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark_mode as *const u32).cast(),
                size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hw,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const u32).cast(),
                size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hw,
                DWMWA_BORDER_COLOR,
                (&want_val as *const u32).cast(),
                size_of::<u32>() as u32,
            );
        }
        self.border_styled_hwnd = target_hwnd;
        self.last_border_val = want_val;
    }

    unsafe fn apply_directive_and_sync(&mut self, force_sync: bool) {
        self.directive = self.bridge.directive.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let disk_path = if self.directive.scope == "off" {
            String::new()
        } else {
            resolve_video_disk_path(&self.bridge.root, &self.directive.video_rel_path)
        };
        if !disk_path.eq_ignore_ascii_case(&self.loaded_video_path) {
            unsafe { self.load_video(&disk_path) };
        }
        unsafe { self.sync_bounds_and_playback(force_sync) };
    }

    unsafe fn apply_owner_style(&mut self) {
        if self.owner_hwnd == self.applied_owner {
            return;
        }
        let owner = HWND(self.owner_hwnd as *mut c_void);
        let resolved = if self.owner_hwnd != 0 && unsafe { IsWindow(owner).as_bool() } {
            self.owner_hwnd
        } else {
            0
        };
        unsafe { SetWindowLongPtrW(self.hwnd, GWLP_HWNDPARENT, resolved) };
        self.applied_owner = resolved;
    }

    unsafe fn load_video(&mut self, path: &str) {
        let clean = path.trim();
        if clean.eq_ignore_ascii_case(&self.loaded_video_path) && self.media_engine.is_some() {
            return;
        }
        self.video_ready = false;
        self.has_frame = false;
        self.is_playing = false;
        unsafe { self.set_frame_timer(false) };

        if let Some(old) = self.media_engine.take() {
            unsafe { let _ = old.Shutdown(); }
        }
        self.video_srv = None;
        self.video_tex = None;
        self.video_w = 0;
        self.video_h = 0;
        self.frames_drawn = 0;
        self.loaded_video_path.clear();

        if clean.is_empty() || !Path::new(clean).is_file() {
            self.clear_swapchain();
            return;
        }

        let mut attrs_opt: Option<IMFAttributes> = None;
        if unsafe { MFCreateAttributes(&mut attrs_opt, 3) }.is_err() {
            return;
        }
        let Some(attrs) = attrs_opt else { return };
        let cb: IMFMediaEngineNotify = MediaNotify { hwnd: self.hwnd.0 as isize }.into();
        unsafe {
            if attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &self.dxgi_manager).is_err()
                || attrs
                    .SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)
                    .is_err()
                || attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &cb).is_err()
            {
                return;
            }
            let flags = (MF_MEDIA_ENGINE_FORCEMUTE.0 | MF_MEDIA_ENGINE_REAL_TIME_MODE.0) as u32;
            let Ok(engine) = self.media_factory.CreateInstance(flags, &attrs) else {
                return;
            };
            let _ = engine.SetMuted(true);
            let _ = engine.SetVolume(0.0);
            let _ = engine.SetLoop(true);
            let _ = engine.SetAutoPlay(false);
            let _ = engine.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC);
            let bstr = BSTR::from(clean);
            if engine.SetSource(&bstr).is_err() {
                let _ = engine.Shutdown();
                return;
            }
            let _ = engine.Load();
            self.media_engine = Some(engine);
            self.loaded_video_path = clean.to_string();
        }
    }

    fn clear_swapchain(&mut self) {
        if let Some(ref rtv) = self.rtv {
            unsafe {
                let clear = [0.0f32; 4];
                self.context.ClearRenderTargetView(rtv, &clear);
                let _ = self.swapchain.Present(0, windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0));
                let _ = self.dcomp_device.Commit();
            }
        }
    }

    unsafe fn ensure_video_texture(&mut self) {
        let Some(ref engine) = self.media_engine else { return };
        let (mut vw, mut vh) = (0u32, 0u32);
        if unsafe { engine.GetNativeVideoSize(Some(&mut vw), Some(&mut vh)) }.is_err() || vw == 0 || vh == 0 {
            return;
        }
        if vw == self.video_w && vh == self.video_h && self.video_tex.is_some() {
            return;
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: vw,
            Height: vh,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_FLAG(0).0 as u32,
        };
        let mut tex_opt = None;
        if unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex_opt)) }.is_err() {
            return;
        }
        let Some(tex) = tex_opt else { return };
        let mut srv_opt = None;
        if unsafe { self.device.CreateShaderResourceView(&tex, None, Some(&mut srv_opt)) }.is_err() {
            return;
        }
        self.video_tex = Some(tex);
        self.video_srv = srv_opt;
        self.video_w = vw;
        self.video_h = vh;
        self.has_frame = false;
    }

    unsafe fn resize_swapchain(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w == self.win_w && h == self.win_h && self.rtv.is_some()) {
            return;
        }
        let scale = (800.0 / w as f32).min(450.0 / h as f32).min(1.0);
        let tw = ((w as f32 * scale).round() as u32).max(2);
        let th = ((h as f32 * scale).round() as u32).max(2);

        if tw != self.sc_w || th != self.sc_h || self.rtv.is_none() {
            self.rtv = None;
            unsafe {
                self.context.ClearState();
                self.context.Flush();
                let ok = self
                    .swapchain
                    .ResizeBuffers(2, tw, th, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                    .is_ok();
                if let Ok(back) = self.swapchain.GetBuffer::<ID3D11Texture2D>(0) {
                    let mut rtv_opt = None;
                    if self.device.CreateRenderTargetView(&back, None, Some(&mut rtv_opt)).is_ok() {
                        self.rtv = rtv_opt;
                        if ok {
                            self.sc_w = tw;
                            self.sc_h = th;
                        }
                    }
                }
            }
        }
        unsafe {
            let _ = self.scale_tx.SetScaleX2(w as f32 / self.sc_w.max(1) as f32);
            let _ = self.scale_tx.SetScaleY2(h as f32 / self.sc_h.max(1) as f32);
            let _ = self.dcomp_device.Commit();
        }
        self.win_w = w;
        self.win_h = h;
        self.last_cb = None;
    }

    unsafe fn set_frame_timer(&mut self, enable: bool) {
        if enable == self.timer_running {
            return;
        }
        unsafe {
            if enable {
                SetCoalescableTimer(self.hwnd, TIMER_FRAME, FRAME_INTERVAL_MS, None, 8);
                self.timer_running = true;
            } else {
                let _ = KillTimer(self.hwnd, TIMER_FRAME);
                self.timer_running = false;
            }
        }
    }

    unsafe fn sync_bounds_and_playback(&mut self, force_sync: bool) {
        if self.shutting_down {
            return;
        }
        let target = unsafe { find_best_chrome_hwnd(self.owner_hwnd) };
        if target != self.owner_hwnd {
            self.owner_hwnd = target;
            self.last_w = -1;
        }
        *self.bridge.chrome_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = target;

        unsafe {
            self.apply_owner_style();
            self.apply_dwm_border(target);
        }

        let owner = HWND(target as *mut c_void);
        let owner_valid = target != 0
            && unsafe { IsWindow(owner).as_bool() && IsWindowVisible(owner).as_bool() && !IsIconic(owner).as_bool() };
        let has_video = self.media_engine.is_some() && !self.loaded_video_path.is_empty();
        let should_show = self.directive.scope != "off" && owner_valid && has_video;

        if !should_show {
            if self.is_shown || force_sync {
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE,
                    );
                }
                self.is_shown = false;
            }
            unsafe { self.pause_and_trim() };
            return;
        }

        let mut rc = RECT::default();
        if unsafe { GetClientRect(owner, &mut rc) }.is_err() {
            unsafe { self.pause_and_trim() };
            return;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w <= 40 || h <= 40 {
            unsafe { self.pause_and_trim() };
            return;
        }

        let mut pt = POINT { x: 0, y: 0 };
        unsafe { let _ = ClientToScreen(owner, &mut pt); }

        let size_changed = w != self.last_w || h != self.last_h;
        let pos_changed = pt.x != self.last_x || pt.y != self.last_y;
        if force_sync || !self.is_shown || size_changed || pos_changed {
            unsafe { self.resize_swapchain(w as u32, h as u32) };
            let mut flags = SWP_NOZORDER | SWP_NOACTIVATE;
            if !self.is_shown {
                flags |= SWP_SHOWWINDOW;
            }
            unsafe { let _ = SetWindowPos(self.hwnd, None, pt.x, pt.y, w, h, flags); }
            self.last_x = pt.x;
            self.last_y = pt.y;
            self.last_w = w;
            self.last_h = h;
            self.is_shown = true;
            if self.has_frame && (size_changed || force_sync) {
                unsafe { self.draw_current_frame() };
            }
        }

        unsafe { self.tuck_directly_above_owner(owner) };

        let mut should_play = true;
        if self.directive.autopause {
            let fg = unsafe { GetForegroundWindow() };
            if fg != owner && !is_chrome_top_browser_window(fg) {
                should_play = false;
            }
        }

        if should_play {
            unsafe { self.play_if_ready() };
        } else {
            unsafe { self.pause_and_trim() };
        }
    }

    unsafe fn tuck_directly_above_owner(&self, owner: HWND) {
        if !self.is_shown {
            return;
        }
        let mut cursor = owner;
        let mut non_topmost_prev = HWND::default();
        for _ in 0..32 {
            let Ok(prev) = (unsafe { GetWindow(cursor, GW_HWNDPREV) }) else {
                break;
            };
            if prev.0.is_null() {
                break;
            }
            if prev == self.hwnd {
                return;
            }
            let ex = unsafe { GetWindowLongPtrW(prev, GWL_EXSTYLE) } as u32;
            if (ex & WS_EX_TOPMOST.0) != 0 {
                cursor = prev;
                continue;
            }
            non_topmost_prev = prev;
            break;
        }
        let insert_after = if !non_topmost_prev.0.is_null() {
            non_topmost_prev
        } else {
            HWND_TOP
        };
        unsafe {
            let _ = SetWindowPos(self.hwnd, insert_after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    unsafe fn play_if_ready(&mut self) {
        self.trimmed_idle = false;
        let Some(ref engine) = self.media_engine else {
            unsafe { self.set_frame_timer(false) };
            return;
        };
        if !self.is_playing && self.video_ready && unsafe { engine.Play() }.is_ok() {
            self.is_playing = true;
        }
        unsafe { self.set_frame_timer(self.video_ready) };
    }

    unsafe fn pause_and_trim(&mut self) {
        unsafe { self.set_frame_timer(false) };
        if self.is_playing {
            if let Some(ref engine) = self.media_engine {
                let _ = unsafe { engine.Pause() };
            }
            self.is_playing = false;
        }
        if !self.trimmed_idle {
            self.trimmed_idle = true;
            unsafe {
                self.dxgi_device3.Trim();
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
        }
    }

    unsafe fn tick_video_frame(&mut self, force_transfer: bool) {
        if !self.is_shown || self.shutting_down {
            return;
        }
        if self.video_tex.is_none() {
            unsafe { self.ensure_video_texture() };
        }
        let Some(ref engine) = self.media_engine else { return };
        let Some(ref dst_tex) = self.video_tex else { return };

        let mut pts = 0i64;
        let hr = unsafe { (Interface::vtable(engine).OnVideoStreamTick)(engine.as_raw(), &mut pts) };
        if hr != S_OK && (!force_transfer || self.has_frame) {
            return;
        }

        let norm = MFVideoNormalizedRect { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
        let dst_rect = RECT { left: 0, top: 0, right: self.video_w as i32, bottom: self.video_h as i32 };
        let border = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 0 };
        if unsafe { engine.TransferVideoFrame(dst_tex, Some(&norm), &dst_rect, Some(&border)) }.is_ok() {
            self.has_frame = true;
            unsafe { self.draw_current_frame() };
        }
    }

    fn compute_uv_scale(&self, fill: FillMode) -> [f32; 2] {
        let vw = self.video_w.max(1) as f32;
        let vh = self.video_h.max(1) as f32;
        let ww = self.win_w.max(1) as f32;
        let wh = self.win_h.max(1) as f32;
        let va = vw / vh;
        let wa = ww / wh;
        match fill {
            FillMode::Scale => {
                if wa > va { [1.0, va / wa] } else { [wa / va, 1.0] }
            }
            FillMode::Plain => {
                if wa > va { [wa / va, 1.0] } else { [1.0, va / wa] }
            }
            FillMode::Tile => [1.0, 1.0],
        }
    }

    unsafe fn draw_current_frame(&mut self) {
        if !self.has_frame {
            return;
        }
        let Some(ref rtv) = self.rtv else { return };
        let Some(ref srv) = self.video_srv else { return };

        let fill = FillMode::from_str(&self.directive.fill_mode);
        let (y_limit_norm, feather_norm) = if self.directive.scope == "chrome_bar" {
            let wh = self.win_h.max(120) as f32;
            let dpi = if self.owner_hwnd != 0 {
                let d = unsafe { GetDpiForWindow(HWND(self.owner_hwnd as *mut c_void)) };
                if d >= 72 { d as f32 / 96.0 } else { 1.0 }
            } else {
                1.0
            };
            let bar_px = (self.directive.toolbar_height_px as f32) * dpi;
            ((bar_px / wh).clamp(0.05, 0.45), ((20.0 * dpi) / wh).clamp(0.008, 0.07))
        } else {
            (2.0, 0.0)
        };

        let params = ShaderParams {
            opacity_level: (self.directive.opacity_pct.clamp(5, 75) as f32) / 100.0,
            smart_glow: if self.directive.smart_glow { 1.0 } else { 0.0 },
            boost: if self.directive.smart_glow { 1.14 } else { 1.0 },
            fill_mode: fill as i32,
            uv_scale: self.compute_uv_scale(fill),
            y_limit_norm,
            feather_norm,
        };

        unsafe {
            if self.last_cb != Some(params) {
                self.context.UpdateSubresource(
                    &self.cbuffer,
                    0,
                    None,
                    (&params as *const ShaderParams).cast(),
                    0,
                    0,
                );
                self.last_cb = Some(params);
            }
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.sc_w as f32,
                Height: self.sc_h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.context.RSSetViewports(Some(&[vp]));
            self.context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            self.context.IASetInputLayout(None);
            self.context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context.PSSetConstantBuffers(0, Some(&[Some(self.cbuffer.clone())]));
            self.context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.context.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
            self.context.Draw(4, 0);
            self.frames_drawn = self.frames_drawn.wrapping_add(1);
            let _ = self.swapchain.Present(0, windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0));

            if self.frames_drawn == 40 {
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
        }
    }

    unsafe fn handle_media_event(&mut self, ev: u32) {
        if self.shutting_down {
            return;
        }
        match ev as i32 {
            x if x == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 || x == MF_MEDIA_ENGINE_EVENT_FORMATCHANGE.0 => {
                unsafe { self.ensure_video_texture() };
            }
            x if x == MF_MEDIA_ENGINE_EVENT_CANPLAY.0
                || x == MF_MEDIA_ENGINE_EVENT_CANPLAYTHROUGH.0
                || x == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY.0 =>
            {
                unsafe { self.ensure_video_texture() };
                self.video_ready = true;
                unsafe {
                    self.sync_bounds_and_playback(false);
                    self.tick_video_frame(true);
                }
            }
            x if x == MF_MEDIA_ENGINE_EVENT_ENDED.0 => {
                if let Some(ref engine) = self.media_engine {
                    unsafe {
                        let _ = engine.SetCurrentTime(0.0);
                        if self.is_playing {
                            let _ = engine.Play();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    unsafe fn begin_shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        unsafe {
            self.set_frame_timer(false);
            let _ = KillTimer(self.hwnd, TIMER_CHROME_WATCH);
            self.unhook_all();
            self.directive.dwm_border_enabled = false;
            self.apply_dwm_border(0);
            if let Some(engine) = self.media_engine.take() {
                let _ = engine.Pause();
                let _ = engine.Shutdown();
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let target_raw = HOOK_HWND.with(|c| c.get());
    if target_raw == 0 || hwnd.0 as isize == target_raw {
        return;
    }
    if event != EVENT_SYSTEM_FOREGROUND {
        let is_min = event == EVENT_SYSTEM_MINIMIZESTART || event == EVENT_SYSTEM_MINIMIZEEND;
        let is_win_obj = (event == EVENT_OBJECT_LOCATIONCHANGE
            || event == EVENT_OBJECT_SHOW
            || event == EVENT_OBJECT_HIDE
            || event == EVENT_OBJECT_DESTROY)
            && id_object == OBJID_WINDOW.0
            && id_child == CHILDID_SELF as i32;
        if !is_min && !is_win_obj {
            return;
        }
        if !is_chrome_top_browser_window(hwnd) && event != EVENT_OBJECT_DESTROY && event != EVENT_OBJECT_HIDE {
            return;
        }
    }
    if !SYNC_PENDING.swap(true, Ordering::AcqRel) {
        unsafe {
            let _ = PostMessageW(HWND(target_raw as *mut c_void), WM_APP_SYNC, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut OverlayState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let st = unsafe { &mut *ptr };
    match msg {
        WM_TIMER => {
            if wparam.0 == TIMER_FRAME {
                unsafe { st.tick_video_frame(false) };
            } else if wparam.0 == TIMER_CHROME_WATCH {
                unsafe { st.sync_bounds_and_playback(false) };
            }
            LRESULT(0)
        }
        WM_APP_MEDIA => {
            unsafe { st.handle_media_event(wparam.0 as u32) };
            LRESULT(0)
        }
        WM_APP_CONFIG => {
            unsafe { st.apply_directive_and_sync(true) };
            if st.has_frame {
                unsafe { st.draw_current_frame() };
            }
            LRESULT(0)
        }
        WM_APP_SYNC => {
            SYNC_PENDING.store(false, Ordering::Release);
            unsafe { st.sync_bounds_and_playback(false) };
            LRESULT(0)
        }
        WM_APP_QUIT => {
            unsafe { st.begin_shutdown() };
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
                HOOK_HWND.with(|c| c.set(0));
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run_overlay_loop(bridge: Arc<ServerBridge>) {
    let _ = BRIDGE_REF.set(Arc::clone(&bridge));
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        if MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_err() {
            CoUninitialize();
            return;
        }
    }

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls_name: PCWSTR = w!("HydroChromeOverlayClass");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: cls_name,
        ..unsafe { zeroed() }
    };
    unsafe { RegisterClassExW(&wc) };

    let ex_style = WS_EX_NOREDIRECTIONBITMAP
        | WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_TOOLWINDOW
        | WS_EX_NOACTIVATE;

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            ex_style,
            cls_name,
            w!("HydroChromeOverlay"),
            WS_POPUP,
            -32000,
            -32000,
            10,
            10,
            None,
            None,
            windows::Win32::Foundation::HINSTANCE::from(hinstance),
            None,
        )
    }) else {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
        return;
    };

    unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA); }

    let Ok(state) = (unsafe { OverlayState::new(hwnd, Arc::clone(&bridge)) }) else {
        unsafe {
            let _ = DestroyWindow(hwnd);
            let _ = MFShutdown();
            CoUninitialize();
        }
        return;
    };

    *bridge.overlay_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = hwnd.0 as isize;
    let state_ptr = Box::into_raw(Box::new(state));
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let _ = PostMessageW(hwnd, WM_APP_CONFIG, WPARAM(0), LPARAM(0));
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = MFShutdown();
        CoUninitialize();
    }
    *bridge.overlay_hwnd.lock().unwrap_or_else(|e| e.into_inner()) = 0;
}
