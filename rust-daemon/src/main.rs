#![windows_subsystem = "windows"]

mod config;
mod http_server;
mod overlay;

use std::env;
use std::ffi::c_void;
use std::io::{self, Read, Write};
use std::mem::{size_of, zeroed};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_core::w;

use crate::config::{DEFAULT_HTTP_PORT, resolve_root_dir};
use crate::http_server::{ServerBridge, spawn_http_server};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

#[repr(C)]
struct PowerThrottlingState {
    version: u32,
    control_mask: u32,
    state_mask: u32,
}

#[repr(C)]
#[allow(non_snake_case)]
struct ProcessEntry32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetProcessInformation(
        h_process: HANDLE,
        process_information_class: i32,
        process_information: *const c_void,
        process_information_size: u32,
    ) -> i32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> HANDLE;
    fn Process32FirstW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> i32;
    fn CreateMutexW(lp_attrs: *const c_void, b_initial_owner: i32, lp_name: *const u16) -> HANDLE;
}

unsafe fn enable_eco_qos() {
    const PROCESS_POWER_THROTTLING: i32 = 4;
    const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
    let state = PowerThrottlingState {
        version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        state_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    unsafe {
        let proc = GetCurrentProcess();
        let _ = SetPriorityClass(proc, BELOW_NORMAL_PRIORITY_CLASS);
        let _ = SetProcessInformation(
            proc,
            PROCESS_POWER_THROTTLING,
            (&state as *const PowerThrottlingState).cast(),
            size_of::<PowerThrottlingState>() as u32,
        );
    }
}

fn any_chrome_process_alive() -> bool {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.0.is_null() {
        return true;
    }
    let mut entry: ProcessEntry32W = unsafe { zeroed() };
    entry.dwSize = size_of::<ProcessEntry32W>() as u32;
    let mut found = false;
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if name.eq_ignore_ascii_case("chrome.exe") {
                found = true;
                break;
            }
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    found
}

fn is_daemon_listening() -> bool {
    let addr: SocketAddr = format!("127.0.0.1:{DEFAULT_HTTP_PORT}").parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok()
}

fn ensure_daemon_spawned(wait_ready: bool) -> bool {
    if is_daemon_listening() {
        return true;
    }
    let Ok(exe) = env::current_exe() else {
        return false;
    };
    if Command::new(exe)
        .arg("--daemon")
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .is_err()
    {
        return false;
    }
    if !wait_ready {
        return true;
    }
    for _ in 0..25 {
        if is_daemon_listening() {
            return true;
        }
        thread::sleep(Duration::from_millis(25));
    }
    false
}

fn locate_chrome_exe() -> PathBuf {
    for p in [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ] {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return pb;
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let pb = Path::new(&local).join(r"Google\Chrome\Application\chrome.exe");
        if pb.is_file() {
            return pb;
        }
    }
    PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
}

fn run_chrome_launcher(extra_args: &[String]) {
    let _ = ensure_daemon_spawned(false);
    let chrome = locate_chrome_exe();

    let mut has_enable_features = false;
    let mut has_disable_features = false;
    let mut has_source_shortcut = false;
    let mut forwarded: Vec<String> = Vec::with_capacity(extra_args.len() + 3);

    for arg in extra_args {
        if let Some(rest) = arg.strip_prefix("--enable-features=") {
            has_enable_features = true;
            let mut merged = rest.to_string();
            for feat in ["kGlassFrame", "kDesktopGlowUp", "kGlassExpandOnHoverEnabled", "kRoundedIcons", "kWebUIRoundedIcons"] {
                if !merged.split(',').any(|x| x.trim() == feat) {
                    if !merged.is_empty() {
                        merged.push(',');
                    }
                    merged.push_str(feat);
                }
            }
            forwarded.push(format!("--enable-features={merged}"));
        } else if let Some(rest) = arg.strip_prefix("--disable-features=") {
            has_disable_features = true;
            let mut merged = rest.to_string();
            for feat in ["kNtpFooter", "NtpFooter"] {
                if !merged.split(',').any(|x| x.trim() == feat) {
                    if !merged.is_empty() {
                        merged.push(',');
                    }
                    merged.push_str(feat);
                }
            }
            forwarded.push(format!("--disable-features={merged}"));
        } else {
            if arg.starts_with("--source-shortcut-location=") {
                has_source_shortcut = true;
            }
            forwarded.push(arg.clone());
        }
    }

    if !has_enable_features {
        forwarded.push(
            "--enable-features=kGlassFrame,kDesktopGlowUp,kGlassExpandOnHoverEnabled,kRoundedIcons,kWebUIRoundedIcons"
                .to_string(),
        );
    }
    if !has_disable_features {
        forwarded.push("--disable-features=kNtpFooter,NtpFooter".to_string());
    }
    if !has_source_shortcut {
        forwarded.push("--source-shortcut-location=desktop".to_string());
    }

    let _ = Command::new(&chrome).args(&forwarded).spawn();
}

fn run_native_messaging_host() {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();

    let mut len_buf = [0u8; 4];
    if stdin.read_exact(&mut len_buf).is_ok() {
        let msg_len = u32::from_le_bytes(len_buf) as usize;
        if msg_len > 0 && msg_len <= 1024 * 1024 {
            let mut payload = vec![0u8; msg_len];
            let _ = stdin.read_exact(&mut payload);
        }
    }

    let ok = ensure_daemon_spawned(true);
    let resp = serde_json::json!({
        "ok": ok,
        "port": DEFAULT_HTTP_PORT,
    })
    .to_string();
    let bytes = resp.as_bytes();
    let len_out = (bytes.len() as u32).to_le_bytes();
    let _ = stdout.write_all(&len_out);
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

fn run_daemon(no_auto_exit: bool) {
    unsafe {
        enable_eco_qos();
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex_handle = unsafe { CreateMutexW(std::ptr::null(), 1, w!(r"Local\HydroChromeThemeDaemon_V1").as_ptr()) };
    if !mutex_handle.is_invalid() && !mutex_handle.0.is_null() {
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { let _ = CloseHandle(mutex_handle); }
            return;
        }
    }

    let root = resolve_root_dir();
    let stop = Arc::new(AtomicBool::new(false));
    let bridge = Arc::new(ServerBridge::new(root, Arc::clone(&stop)));

    let Some(http_thread) = spawn_http_server(Arc::clone(&bridge)) else {
        return;
    };

    if !no_auto_exit {
        let stop_watch = Arc::clone(&stop);
        let bridge_watch = Arc::clone(&bridge);
        thread::spawn(move || {
            let started = Instant::now();
            let mut seen_chrome = false;
            let mut empty_streak = 0u32;
            while !stop_watch.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(2000));
                if any_chrome_process_alive() {
                    seen_chrome = true;
                    empty_streak = 0;
                } else if seen_chrome || started.elapsed() > Duration::from_secs(25) {
                    empty_streak += 1;
                    if empty_streak >= 2 {
                        stop_watch.store(true, Ordering::Release);
                        let hwnd = *bridge_watch.overlay_hwnd.lock().unwrap_or_else(|e| e.into_inner());
                        if hwnd != 0 {
                            overlay::post_quit(hwnd);
                        }
                        break;
                    }
                }
            }
        });
    }

    overlay::run_overlay_loop(Arc::clone(&bridge));
    stop.store(true, Ordering::Release);
    let _ = http_thread.join();
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(first) = args.first() {
        if first.eq_ignore_ascii_case("--launch-chrome") {
            run_chrome_launcher(&args[1..]);
            return;
        }
        if first.eq_ignore_ascii_case("--daemon") {
            let keep_alive = args.iter().any(|a| a.eq_ignore_ascii_case("--keep-alive"));
            run_daemon(keep_alive);
            return;
        }
        if first.eq_ignore_ascii_case("--native-host")
            || first.starts_with("chrome-extension://")
            || args.iter().any(|a| a.starts_with("chrome-extension://"))
        {
            run_native_messaging_host();
            return;
        }
    }
    // Default double-click / no-arg invocation: launch daemon briefly or launch Chrome directly
    run_daemon(false);
}
