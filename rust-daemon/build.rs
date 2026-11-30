use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr;

type HMODULE = *mut c_void;
type HRESULT = i32;

#[repr(C)]
struct IUnknownVtbl {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct ID3DBlobVtbl {
    unknown: IUnknownVtbl,
    get_buffer_pointer: unsafe extern "system" fn(*mut c_void) -> *const c_void,
    get_buffer_size: unsafe extern "system" fn(*mut c_void) -> usize,
}

#[repr(C)]
struct ID3DBlob {
    vtbl: *const ID3DBlobVtbl,
}

type D3DCompileFn = unsafe extern "system" fn(
    p_src_data: *const u8,
    src_data_size: usize,
    p_source_name: *const u8,
    p_defines: *const c_void,
    p_include: *const c_void,
    p_entrypoint: *const u8,
    p_target: *const u8,
    flags1: u32,
    flags2: u32,
    pp_code: *mut *mut ID3DBlob,
    pp_error_msgs: *mut *mut ID3DBlob,
) -> HRESULT;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const u8) -> HMODULE;
    fn GetProcAddress(h_module: HMODULE, lp_proc_name: *const u8) -> *const c_void;
}

const D3DCOMPILE_OPTIMIZATION_LEVEL3: u32 = 1 << 15;

const VS_HLSL: &str = r#"
struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut main(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id & 1u) ? 1.0 : 0.0, (id >> 1u) ? 1.0 : 0.0);
    o.uv = uv;
    o.pos = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return o;
}
"#;

const PS_HLSL: &str = r#"
cbuffer Params : register(b0) {
    float  opacityLevel;
    float  smartGlow;
    float  boost;
    int    fillMode;
    float2 uvScale;
    float  yLimitNorm;
    float  featherNorm;
};

Texture2D    videoTex     : register(t0);
SamplerState clampSampler : register(s0);

float4 main(float4 pos : SV_Position, float2 inUv : TEXCOORD0) : SV_Target {
    if (inUv.y > yLimitNorm) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }
    float bandFade = 1.0;
    if (yLimitNorm < 1.5) {
        float startY = max(0.0, yLimitNorm - max(0.004, featherNorm));
        bandFade = 1.0 - smoothstep(startY, yLimitNorm, inUv.y);
    }

    float2 uv = (inUv - 0.5) * uvScale + 0.5;
    if (fillMode == 1 && (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0)) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }
    float4 c = videoTex.Sample(clampSampler, saturate(uv));

    float lum = max(c.r, max(c.g, c.b));
    float g = saturate((lum - 0.025) / 0.975);
    float glowA = pow(g, 0.46);
    float a = lerp(1.0, glowA, smartGlow) * opacityLevel * bandFade;
    float3 rgb = saturate(c.rgb * boost);
    return float4(rgb * a, a);
}
"#;

unsafe fn blob_to_bytes(blob: *mut ID3DBlob) -> Vec<u8> {
    if blob.is_null() {
        return Vec::new();
    }
    unsafe {
        let vtbl = &*(*blob).vtbl;
        let ptr = (vtbl.get_buffer_pointer)(blob.cast()) as *const u8;
        let len = (vtbl.get_buffer_size)(blob.cast());
        let bytes = std::slice::from_raw_parts(ptr, len).to_vec();
        (vtbl.unknown.release)(blob.cast());
        bytes
    }
}

unsafe fn compile_hlsl(compile_fn: D3DCompileFn, source: &str, target: &[u8]) -> Vec<u8> {
    let mut code_blob: *mut ID3DBlob = ptr::null_mut();
    let mut err_blob: *mut ID3DBlob = ptr::null_mut();
    let hr = unsafe {
        compile_fn(
            source.as_ptr(),
            source.len(),
            b"chrome_overlay.hlsl\0".as_ptr(),
            ptr::null(),
            ptr::null(),
            b"main\0".as_ptr(),
            target.as_ptr(),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code_blob,
            &mut err_blob,
        )
    };
    if hr < 0 || code_blob.is_null() {
        let err_bytes = unsafe { blob_to_bytes(err_blob) };
        let err_msg = String::from_utf8_lossy(&err_bytes);
        panic!("D3DCompile failed (HRESULT={:#010x}): {}", hr, err_msg);
    }
    if !err_blob.is_null() {
        unsafe {
            let vtbl = &*(*err_blob).vtbl;
            (vtbl.unknown.release)(err_blob.cast());
        }
    }
    unsafe { blob_to_bytes(code_blob) }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let hmod = unsafe { LoadLibraryA(b"d3dcompiler_47.dll\0".as_ptr()) };
    if hmod.is_null() {
        panic!("Failed to load d3dcompiler_47.dll at build time");
    }
    let proc_addr = unsafe { GetProcAddress(hmod, b"D3DCompile\0".as_ptr()) };
    if proc_addr.is_null() {
        panic!("Failed to locate D3DCompile in d3dcompiler_47.dll");
    }
    let d3d_compile: D3DCompileFn = unsafe { std::mem::transmute(proc_addr) };

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR missing"));
    let vs_bytes = unsafe { compile_hlsl(d3d_compile, VS_HLSL, b"vs_4_0\0") };
    let ps_bytes = unsafe { compile_hlsl(d3d_compile, PS_HLSL, b"ps_4_0\0") };

    fs::write(out_dir.join("vs.cso"), vs_bytes).expect("write vs.cso");
    fs::write(out_dir.join("ps.cso"), ps_bytes).expect("write ps.cso");
}
