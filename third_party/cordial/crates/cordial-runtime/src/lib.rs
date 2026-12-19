#![allow(unsafe_code)]

pub fn window_title(backend: &str) -> String {
    format!("Cordial {} ({backend})", env!("CARGO_PKG_VERSION"))
}

pub mod android;
pub mod battery;
pub mod bloxstrap_rpc;
pub mod browser_tracker;
pub mod client_settings;
pub mod cookies;
pub mod deeplink;
pub mod devctl;
pub mod elf;
pub mod ffi;
pub mod game_launch;
pub mod game_log;
pub mod gamemode;
pub mod post_gate;

mod ffi_util;
pub mod flag_reapply;
pub mod flags;
mod flog_shape;
pub mod graphics;

pub mod bionic;
pub mod cache;
pub mod control;
pub mod data;
pub mod engine;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_audio;
#[cfg(feature = "vr")]
pub mod guest_dex;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_jni;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_libc;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_link;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_ovr;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_sys;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_vk;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
pub mod guest_xr;
pub mod headless;
pub mod identity;
pub mod linking;
pub mod live_settings;
pub mod mimalloc_lib;
pub mod network_error;
pub mod permissions;
pub mod plugin_host;
pub mod recording;
pub mod refresh;
pub mod roblox_api;
pub mod roblox_http;
pub mod secrets;
pub mod storage;
pub mod stubs;
pub mod symtab;
pub mod unimplemented;
mod url_policy;
pub mod webview;
#[cfg(all(feature = "vr", target_arch = "x86_64"))]
mod xr_runtime_pin;
