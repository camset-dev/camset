//! Windows title-bar drag and resize smoothness hook (`SetWindowSubclass`).
//!
//! While dragging or resizing a window on Windows, Win32 runs a modal size/move loop inside
//! `DefWindowProcW`. Two event paths in `winit 0.30` / `eframe 0.31` trigger redundant repaints
//! inside that modal loop:
//! 1. `WM_WINDOWPOSCHANGED` -> `WindowEvent::Moved` -> `egui-winit` (`repaint: true`).
//! 2. `WM_INPUT` on `winit`'s hidden `Winit Thread Event Target` window -> `DeviceEvent::MouseMotion`
//!    -> `eframe` returns `EventResult::RepaintNext` while the window is focused.
//!
//! Both paths call `RedrawWindow(..., RDW_INTERNALPAINT)`, dispatching `WM_PAINT` inside the modal
//! loop and stalling on VSync:
//! - During a pure title-bar move, no client pixel changed, so every `WM_PAINT` is pure waste.
//! - During a live resize, `eframe` already paints synchronously inside `WM_SIZE` (`RepaintNow`),
//!   so any `WM_PAINT` triggered by `WM_INPUT` / `WindowEvent::Moved` causes a second VSync stall
//!   per resize step.
//!
//! This subclass suppresses redundant `WM_WINDOWPOSCHANGED` (`Moved`) and `WM_PAINT` deliveries
//! between `WM_ENTERSIZEMOVE` and `WM_EXITSIZEMOVE` (calling `DefWindowProcW` directly, which still
//! generates `WM_SIZE` whenever `SWP_NOSIZE` is clear), then replays one final position update /
//! redraw on `WM_EXITSIZEMOVE`. Cross-monitor DPI changes (`WM_DPICHANGED`) and frame/visibility
//! changes pass straight through.

#[cfg(target_os = "windows")]
use std::cell::RefCell;
#[cfg(target_os = "windows")]
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::ffi::c_void;

// Win32 SetWindowPos flags (decimal values from WinUser.h / windows-sys).
#[cfg(any(target_os = "windows", test))]
const SWP_NOSIZE: u32 = 1;
#[cfg(any(target_os = "windows", test))]
const SWP_NOMOVE: u32 = 2;
#[cfg(any(target_os = "windows", test))]
const SWP_FRAMECHANGED: u32 = 32;
#[cfg(any(target_os = "windows", test))]
const SWP_SHOWWINDOW: u32 = 64;
#[cfg(any(target_os = "windows", test))]
const SWP_HIDEWINDOW: u32 = 128;

/// True when `WM_WINDOWPOSCHANGED` has no frame/visibility state changes that `winit` must inspect directly.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn can_bypass_windowposchanged(flags: u32) -> bool {
    (flags & (SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_HIDEWINDOW)) == 0
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Win32 message IDs and RedrawWindow flag (decimal values from WinUser.h / windows-sys).
    const WM_PAINT: u32 = 15;
    const WM_WINDOWPOSCHANGED: u32 = 71;
    const WM_NCDESTROY: u32 = 130;
    const WM_ENTERSIZEMOVE: u32 = 561;
    const WM_EXITSIZEMOVE: u32 = 562;
    const WM_DPICHANGED: u32 = 736;
    const RDW_INTERNALPAINT: u32 = 2;
    const SUBCLASS_ID: usize = u32::from_be_bytes(*b"CAMS") as usize;

    type SubclassProc = Option<
        unsafe extern "system" fn(
            hwnd: *mut c_void,
            msg: u32,
            wparam: usize,
            lparam: isize,
            uid_subclass: usize,
            dw_ref_data: usize,
        ) -> isize,
    >;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WindowPos {
        hwnd: *mut c_void,
        hwnd_insert_after: *mut c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    }

    #[derive(Default)]
    struct DragState {
        in_size_move: bool,
        dpi_changed: bool,
        last_pos: Option<WindowPos>,
        skipped_paint: bool,
    }

    thread_local! {
        static STATES: RefCell<HashMap<isize, DragState>> = RefCell::new(HashMap::new());
    }

    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(
            hwnd: *mut c_void,
            pfn_subclass: SubclassProc,
            uid_subclass: usize,
            dw_ref_data: usize,
        ) -> i32;
        fn RemoveWindowSubclass(
            hwnd: *mut c_void,
            pfn_subclass: SubclassProc,
            uid_subclass: usize,
        ) -> i32;
        fn DefSubclassProc(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn RedrawWindow(
            hwnd: *mut c_void,
            lprc_update: *const c_void,
            hrgn_update: *mut c_void,
            flags: u32,
        ) -> i32;
    }

    unsafe extern "system" fn drag_subclass_proc(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
        _uid_subclass: usize,
        _dw_ref_data: usize,
    ) -> isize {
        let key = hwnd as isize;
        match msg {
            WM_ENTERSIZEMOVE => {
                STATES.with(|states| {
                    let mut map = states.borrow_mut();
                    let st = map.entry(key).or_default();
                    st.in_size_move = true;
                    st.dpi_changed = false;
                    st.last_pos = None;
                    st.skipped_paint = false;
                });
                unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
            }
            WM_DPICHANGED => {
                STATES.with(|states| {
                    let mut map = states.borrow_mut();
                    if let Some(st) = map.get_mut(&key) {
                        if st.in_size_move {
                            st.dpi_changed = true;
                            st.last_pos = None;
                        }
                    }
                });
                unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
            }
            WM_WINDOWPOSCHANGED => {
                let bypass = if lparam != 0 {
                    let wp = unsafe { *(lparam as *const WindowPos) };
                    STATES.with(|states| {
                        let mut map = states.borrow_mut();
                        let Some(st) = map.get_mut(&key) else {
                            return false;
                        };
                        if !st.in_size_move || st.dpi_changed {
                            return false;
                        }
                        if can_bypass_windowposchanged(wp.flags) {
                            if (wp.flags & SWP_NOMOVE) == 0 {
                                st.last_pos = Some(wp);
                            }
                            true
                        } else {
                            false
                        }
                    })
                } else {
                    false
                };
                if bypass {
                    // DefWindowProcW still dispatches WM_SIZE when SWP_NOSIZE is clear, while
                    // avoiding winit's WindowEvent::Moved -> redundant repaint request.
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                } else {
                    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
                }
            }
            WM_PAINT => {
                let suppress = STATES.with(|states| {
                    let mut map = states.borrow_mut();
                    let Some(st) = map.get_mut(&key) else {
                        return false;
                    };
                    if st.in_size_move && !st.dpi_changed {
                        st.skipped_paint = true;
                        true
                    } else {
                        false
                    }
                });
                if suppress {
                    // DefWindowProcW runs BeginPaint/EndPaint, clearing RDW_INTERNALPAINT.
                    // Pure drags need 0 repaints; live resizes already paint synchronously in WM_SIZE.
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                } else {
                    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
                }
            }
            WM_EXITSIZEMOVE => {
                let (final_pos, skipped_paint) = STATES.with(|states| {
                    let mut map = states.borrow_mut();
                    if let Some(st) = map.get_mut(&key) {
                        let res = (st.last_pos.take(), st.skipped_paint);
                        st.in_size_move = false;
                        st.dpi_changed = false;
                        st.skipped_paint = false;
                        res
                    } else {
                        (None, false)
                    }
                });
                let res = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
                if let Some(mut wp) = final_pos {
                    // Emit only the final WindowEvent::Moved without synthesizing a duplicate WM_SIZE.
                    wp.flags |= SWP_NOSIZE;
                    unsafe {
                        DefSubclassProc(
                            hwnd,
                            WM_WINDOWPOSCHANGED,
                            0,
                            (&mut wp as *mut WindowPos) as isize,
                        );
                    }
                } else if skipped_paint {
                    unsafe {
                        RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INTERNALPAINT);
                    }
                }
                res
            }
            WM_NCDESTROY => {
                STATES.with(|states| {
                    states.borrow_mut().remove(&key);
                });
                unsafe {
                    RemoveWindowSubclass(hwnd, Some(drag_subclass_proc), SUBCLASS_ID);
                    DefSubclassProc(hwnd, msg, wparam, lparam)
                }
            }
            _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
        }
    }

    pub(crate) struct WinDragGuard {
        hwnd: Option<isize>,
    }

    impl WinDragGuard {
        pub(crate) fn none() -> Self {
            Self { hwnd: None }
        }

        pub(crate) fn install(cc: &eframe::CreationContext<'_>) -> Self {
            let Ok(handle) = cc.window_handle() else {
                return Self::none();
            };
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return Self::none();
            };
            let hwnd = win32.hwnd.get() as *mut c_void;
            let key = hwnd as isize;
            let ok = unsafe { SetWindowSubclass(hwnd, Some(drag_subclass_proc), SUBCLASS_ID, 0) };
            if ok != 0 {
                STATES.with(|states| {
                    states.borrow_mut().insert(key, DragState::default());
                });
                Self { hwnd: Some(key) }
            } else {
                Self::none()
            }
        }

        pub(crate) fn uninstall(&mut self) {
            if let Some(key) = self.hwnd.take() {
                STATES.with(|states| {
                    states.borrow_mut().remove(&key);
                });
                unsafe {
                    RemoveWindowSubclass(key as *mut c_void, Some(drag_subclass_proc), SUBCLASS_ID);
                }
            }
        }
    }

    impl Drop for WinDragGuard {
        fn drop(&mut self) {
            self.uninstall();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub(crate) struct WinDragGuard;

    impl WinDragGuard {
        pub(crate) fn none() -> Self {
            Self
        }

        pub(crate) fn install(_cc: &eframe::CreationContext<'_>) -> Self {
            Self
        }

        pub(crate) fn uninstall(&mut self) {}
    }
}

pub(crate) use imp::WinDragGuard;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_predicate_guards_frame_and_visibility_changes() {
        const SWP_NOZORDER: u32 = 0x0004;
        const SWP_NOACTIVATE: u32 = 0x0010;

        assert!(can_bypass_windowposchanged(SWP_NOSIZE));
        assert!(can_bypass_windowposchanged(SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE));
        assert!(can_bypass_windowposchanged(0)); // move + resize: DefWindowProcW still dispatches WM_SIZE
        assert!(can_bypass_windowposchanged(SWP_NOMOVE)); // resize only
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_FRAMECHANGED));
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_SHOWWINDOW));
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_HIDEWINDOW));
    }
}
