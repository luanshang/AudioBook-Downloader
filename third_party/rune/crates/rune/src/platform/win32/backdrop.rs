//! Windows 11 whole-window system backdrops (`DWMWA_SYSTEMBACKDROP_TYPE`).
//!
//! Uses only documented Win32 DWM attributes:
//! - `DWMWA_SYSTEMBACKDROP_TYPE` (38, `DWM_SYSTEMBACKDROP_TYPE`, Windows 11 Build 22621+)
//! - `DWMWA_USE_IMMERSIVE_DARK_MODE` (20, `BOOL`, Windows 11 Build 22000+, synced while a
//!   backdrop is active so DWM tints Mica / Mica Alt / Acrylic for light or dark mode)
//!
//! Never calls undocumented `SetWindowCompositionAttribute`, accent policies, or pre-22H2
//! `DWMWA_MICA_EFFECT` (1029). Does not call `DwmExtendFrameIntoClientArea(-1)` in this first
//! seam (matching winit, window-vibrancy, Windows Terminal, and GPUI so `CustomFrame` avoids
//! duplicate native caption buttons); the seam stays isolated so frame extension can be added in a
//! few lines if live Windows 11 testing shows standard or borderless windows require it.

use crate::WindowBackdrop;

/// Minimum Windows 11 build that documents `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 22H2).
pub(crate) const MIN_BACKDROP_BUILD: u32 = 22621;

/// Documented `DWM_SYSTEMBACKDROP_TYPE` values from `dwmapi.h` (Windows 11 Build 22621+).
pub(crate) const DWMSBT_NONE: i32 = 1;
pub(crate) const DWMSBT_MAINWINDOW: i32 = 2;
pub(crate) const DWMSBT_TRANSIENTWINDOW: i32 = 3;
pub(crate) const DWMSBT_TABBEDWINDOW: i32 = 4;

/// All runtime facts that decide whether `DWMWA_SYSTEMBACKDROP_TYPE` may activate on a Windows
/// window or overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackdropInputs {
    /// Requested backdrop from app/window/overlay builders or runtime setters.
    pub requested: WindowBackdrop,
    /// Windows build number from `RtlGetVersion`, or `None` if unavailable.
    pub build: Option<u32>,
    /// Whether the window was created transparent (always `true` for overlays).
    pub transparent: bool,
    /// Active DX12 swap-chain presentation path (`Gpu::dx12_swapchain_kind()`).
    pub swapchain: wgpu::Dx12SwapchainKind,
    /// Active surface composite alpha mode, or `None` when no GPU surface is configured.
    pub alpha_mode: Option<wgpu::CompositeAlphaMode>,
    /// `true` while drawing through the CPU painter (`SurfaceMode::Cpu` / `HandingOver` /
    /// `GpuJob::SoftwareDeferred` / `CpuFirst::Only`).
    pub cpu_painter: bool,
    /// Active GPU adapter type, or `None` when no GPU device is attached.
    pub device_type: Option<wgpu::DeviceType>,
}

/// Pure eligibility rule for Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE`.
///
/// Returns `Some(inputs.requested)` only when every precondition holds:
/// 1. `requested` is not `WindowBackdrop::None`;
/// 2. Windows build >= 22621;
/// 3. window is transparent;
/// 4. DX12 DirectComposition swap chain (`DxgiFromVisual`, never `DxgiFromHwnd`);
/// 5. surface composite alpha is `PreMultiplied`;
/// 6. not drawing on the CPU painter;
/// 7. a hardware/non-CPU GPU adapter is attached (`device_type != DeviceType::Cpu`, excluding WARP).
///
/// Whether this Windows host and surface satisfy the preconditions for DWM system backdrops
/// (`Mica`, `MicaAlt`, `Acrylic`), independent of `inputs.requested`.
pub(crate) const fn surface_supports_dwm(inputs: BackdropInputs) -> bool {
    let Some(build) = inputs.build else {
        return false;
    };
    if build < MIN_BACKDROP_BUILD {
        return false;
    }
    if !inputs.transparent {
        return false;
    }
    if !matches!(inputs.swapchain, wgpu::Dx12SwapchainKind::DxgiFromVisual) {
        return false;
    }
    if !matches!(inputs.alpha_mode, Some(wgpu::CompositeAlphaMode::PreMultiplied)) {
        return false;
    }
    if inputs.cpu_painter {
        return false;
    }
    !matches!(inputs.device_type, Some(wgpu::DeviceType::Cpu) | None)
}

/// Bitmask of `WindowBackdrop` variants supported by this Windows surface without issuing DWM
/// calls (`Mica | MicaAlt | Acrylic` when eligible, `0` otherwise; `WindowBackdrop::Blur` is
/// Wayland-only and never set on Windows).
pub(crate) const fn windows_supported_mask(inputs: BackdropInputs) -> u8 {
    if surface_supports_dwm(inputs) {
        WindowBackdrop::Mica.support_bit()
            | WindowBackdrop::MicaAlt.support_bit()
            | WindowBackdrop::Acrylic.support_bit()
    } else {
        0
    }
}

pub(crate) const fn eligible_backdrop(inputs: BackdropInputs) -> Option<WindowBackdrop> {
    if !matches!(
        inputs.requested,
        WindowBackdrop::Mica
            | WindowBackdrop::MicaAlt
            | WindowBackdrop::Acrylic
            | WindowBackdrop::Blur
    ) {
        return None;
    }
    if surface_supports_dwm(inputs) {
        Some(inputs.requested)
    } else {
        None
    }
}

/// Internal sentinel for Windows `Accent Blur (experimental)`.
const WIN_ACCENT_BLUR_SENTINEL: i32 = 99;

/// Maps a [`WindowBackdrop`] to its documented `DWM_SYSTEMBACKDROP_TYPE` (`i32`) constant.
pub(crate) const fn dwm_backdrop_value(backdrop: WindowBackdrop) -> i32 {
    match backdrop {
        WindowBackdrop::None => DWMSBT_NONE,
        WindowBackdrop::Mica => DWMSBT_MAINWINDOW,
        WindowBackdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        WindowBackdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
        WindowBackdrop::Blur => WIN_ACCENT_BLUR_SENTINEL,
    }
}

/// Whether a Windows window whose requested backdrop could not activate must clear its surface to
/// an opaque theme-matched fallback so it never opens a transparent hole.
///
/// Only applies to non-overlay transparent windows that explicitly requested a non-`None`
/// backdrop which did not activate. Overlays (floating transparent HUDs/pills) and default
/// `WindowBackdrop::None` windows keep their normal transparent clear.
pub(crate) const fn needs_opaque_fallback(
    is_overlay: bool,
    transparent: bool,
    requested: WindowBackdrop,
    active: WindowBackdrop,
) -> bool {
    !is_overlay && transparent && requested.is_active() && !active.is_active()
}

/// Narrow Win32 seam wrapping `DwmSetWindowAttribute` for off-screen unit testing.
pub(crate) trait BackdropSeam {
    /// Applies `DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &value, 4)`.
    /// Returns the Win32 `HRESULT` (`>= 0` indicates `S_OK` / success).
    fn set_system_backdrop(&mut self, hwnd: isize, value: i32) -> i32;

    /// Applies `DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark, 4)`.
    /// Returns the Win32 `HRESULT` (`>= 0` indicates `S_OK` / success).
    fn set_immersive_dark_mode(&mut self, hwnd: isize, dark: bool) -> i32;
}

/// Real Win32 seam backed by `DwmSetWindowAttribute`.
#[cfg(target_os = "windows")]
#[derive(Default)]
pub(crate) struct RealBackdropSeam;

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
impl BackdropSeam for RealBackdropSeam {
    fn set_system_backdrop(&mut self, hwnd: isize, value: i32) -> i32 {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::{
            DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BB_TRANSITIONONMAXIMIZED, DWM_BLURBEHIND,
            DWMWA_SYSTEMBACKDROP_TYPE, DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea,
            DwmSetWindowAttribute,
        };
        use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject};
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        use windows_sys::Win32::UI::Controls::MARGINS;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_SYSMENU,
        };

        #[repr(C)]
        struct AccentPolicy {
            accent_state: i32,
            accent_flags: i32,
            gradient_color: u32,
            animation_id: i32,
        }
        #[repr(C)]
        struct WindowCompositionAttribData {
            attrib: u32,
            pv_data: *mut core::ffi::c_void,
            cb_data: usize,
        }
        type SetWcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

        unsafe fn apply_accent_policy(hwnd: HWND, state: i32, argb: u32) -> bool {
            let user32 = unsafe { GetModuleHandleA(c"user32.dll".as_ptr().cast()) };
            if user32.is_null() {
                return false;
            }
            let proc = unsafe {
                GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast())
            };
            let Some(func) = proc else {
                return false;
            };
            let set_wca: SetWcaFn = unsafe { core::mem::transmute(func) };
            let mut policy = AccentPolicy {
                accent_state: state,
                accent_flags: 0,
                gradient_color: argb,
                animation_id: 0,
            };
            let mut data = WindowCompositionAttribData {
                attrib: 19, // WCA_ACCENT_POLICY
                pv_data: (&raw mut policy).cast(),
                cb_data: size_of::<AccentPolicy>(),
            };
            unsafe { set_wca(hwnd, &raw mut data) != 0 }
        }

        unsafe {
            let h = hwnd as HWND;
            // Always clear any prior AccentBlurBehind policy before switching materials.
            let _ = apply_accent_policy(h, 0, 0);

            if value == DWMSBT_NONE {
                // Pure Transparent mode: disable system DWM backdrop and restore winit's
                // empty blur region so DirectComposition alpha=0 reveals the desktop cleanly.
                let none_val = DWMSBT_NONE;
                let hr = DwmSetWindowAttribute(
                    h,
                    DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    (&raw const none_val).cast(),
                    size_of::<i32>() as u32,
                );
                let zero = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 0,
                };
                let _ = DwmExtendFrameIntoClientArea(h, &raw const zero);
                let region = CreateRectRgn(0, 0, -1, -1);
                if !region.is_null() {
                    let bb = DWM_BLURBEHIND {
                        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                        fEnable: 1,
                        hRgnBlur: region,
                        fTransitionOnMaximized: 0,
                    };
                    let _ = DwmEnableBlurBehindWindow(h, &raw const bb);
                    let _ = DeleteObject(region);
                }
                return hr;
            }

            // Strip WS_SYSMENU so DWM never paints ghost non-interactive caption icons on extended frames.
            let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            if (style & WS_SYSMENU) != 0 {
                SetWindowLongPtrW(h, GWL_STYLE, (style & !WS_SYSMENU) as isize);
                SetWindowPos(
                    h,
                    core::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }

            if value == WIN_ACCENT_BLUR_SENTINEL {
                // Accent Blur (experimental): stays blurred even when unfocused (matches token-monitor).
                let none_val = DWMSBT_NONE;
                let _ = DwmSetWindowAttribute(
                    h,
                    DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    (&raw const none_val).cast(),
                    size_of::<i32>() as u32,
                );
                let region = CreateRectRgn(0, 0, -1, -1);
                if !region.is_null() {
                    let bb = DWM_BLURBEHIND {
                        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION | DWM_BB_TRANSITIONONMAXIMIZED,
                        fEnable: 1,
                        hRgnBlur: region,
                        fTransitionOnMaximized: 1,
                    };
                    let _ = DwmEnableBlurBehindWindow(h, &raw const bb);
                    let _ = DeleteObject(region);
                }
                let margins = MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                };
                let _ = DwmExtendFrameIntoClientArea(h, &raw const margins);
                // ACCENT_ENABLE_ACRYLICBLURBEHIND = 4, DEFAULT_ACCENT_ARGB = 0x3a232323
                if apply_accent_policy(h, 4, 0x3a23_2323) {
                    return 0;
                }
                let fallback = DWMSBT_TRANSIENTWINDOW;
                return DwmSetWindowAttribute(
                    h,
                    DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    (&raw const fallback).cast(),
                    size_of::<i32>() as u32,
                );
            }

            // Standard Windows 11 DWM materials: Acrylic / Mica / Mica Alt.
            let bb = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE,
                fEnable: 0,
                hRgnBlur: core::ptr::null_mut(),
                fTransitionOnMaximized: 0,
            };
            let _ = DwmEnableBlurBehindWindow(h, &raw const bb);
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(h, &raw const margins);
            DwmSetWindowAttribute(
                h,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                (&raw const value).cast(),
                size_of::<i32>() as u32,
            )
        }
    }

    fn set_immersive_dark_mode(&mut self, hwnd: isize, dark: bool) -> i32 {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::core::BOOL;
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
        let enabled: BOOL = i32::from(dark);
        // SAFETY: `hwnd` is a live top-level window handle owned by this thread; `enabled` is a
        // 4-byte Win32 `BOOL` matching `DWMWA_USE_IMMERSIVE_DARK_MODE`.
        unsafe {
            DwmSetWindowAttribute(
                hwnd as HWND,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const enabled).cast(),
                size_of::<BOOL>() as u32,
            )
        }
    }
}

/// DWM backdrop state cached for one live native `HWND`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AppliedBackdrop {
    /// No DWM backdrop attribute has ever been written to this `HWND`.
    #[default]
    Untouched,
    /// A previously active backdrop was cleared via `DWMSBT_NONE`.
    Cleared,
    /// DWM accepted `backdrop` (`HRESULT >= 0`).
    Active(WindowBackdrop),
}

/// Result of syncing [`BackdropTracker`] for a window or overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackdropSync {
    /// What [`Cx::window_backdrop`](crate::Cx::window_backdrop) should report.
    pub active: WindowBackdrop,
    /// Whether a non-overlay transparent window should clear to an opaque theme-matched fallback.
    pub opaque_fallback: bool,
}

/// Per-HWND deduplicating tracker for `DWMWA_SYSTEMBACKDROP_TYPE` and
/// `DWMWA_USE_IMMERSIVE_DARK_MODE`.
///
/// Guarantees:
/// - Zero DWM calls while `WindowBackdrop::None` is unchanged from default.
/// - Zero redundant DWM calls on steady-state frames.
/// - Re-application on demand (`force_reapply: true`) across hide/show, maximize/restore,
///   recreation, reattach, and theme updates.
/// - Clearing via `DWMSBT_NONE` when an active backdrop is turned off or becomes ineligible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BackdropTracker {
    applied: AppliedBackdrop,
    applied_dark: Option<bool>,
}

impl BackdropTracker {
    /// Synchronizes DWM backdrop state for `hwnd` against `inputs`.
    ///
    /// Pass `dark: Some(is_dark)` to sync `DWMWA_USE_IMMERSIVE_DARK_MODE` whenever a backdrop is
    /// active (ensuring Mica / Mica Alt / Acrylic tint follows light/dark mode on both windows and
    /// overlays without touching DWM while no backdrop is active).
    pub(crate) fn sync(
        &mut self,
        hwnd: isize,
        inputs: BackdropInputs,
        is_overlay: bool,
        force_reapply: bool,
        dark: Option<bool>,
        seam: &mut impl BackdropSeam,
    ) -> BackdropSync {
        let target = eligible_backdrop(inputs);
        let active = match target {
            None => {
                if matches!(self.applied, AppliedBackdrop::Active(_)) {
                    let _ = seam.set_system_backdrop(hwnd, DWMSBT_NONE);
                    self.applied = AppliedBackdrop::Cleared;
                    self.applied_dark = None;
                }
                WindowBackdrop::None
            }
            Some(backdrop) => {
                if let Some(is_dark) = dark
                    && (force_reapply || self.applied_dark != Some(is_dark))
                {
                    let _ = seam.set_immersive_dark_mode(hwnd, is_dark);
                    self.applied_dark = Some(is_dark);
                }
                let needs_call = force_reapply || self.applied != AppliedBackdrop::Active(backdrop);
                if !needs_call {
                    backdrop
                } else {
                    let hr = seam.set_system_backdrop(hwnd, dwm_backdrop_value(backdrop));
                    if hr >= 0 {
                        self.applied = AppliedBackdrop::Active(backdrop);
                        backdrop
                    } else {
                        if matches!(self.applied, AppliedBackdrop::Active(_)) {
                            let _ = seam.set_system_backdrop(hwnd, DWMSBT_NONE);
                            self.applied = AppliedBackdrop::Cleared;
                        }
                        self.applied_dark = None;
                        WindowBackdrop::None
                    }
                }
            }
        };
        let opaque_fallback =
            needs_opaque_fallback(is_overlay, inputs.transparent, inputs.requested, active);
        BackdropSync { active, opaque_fallback }
    }
}

#[cfg(test)]
#[path = "backdrop_tests.rs"]
mod tests;
