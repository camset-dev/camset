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

// Win32 SetWindowPos flags (from WinUser.h / windows-sys).
#[cfg(any(target_os = "windows", test))]
const SWP_NOSIZE: u32 = 1 << 0;
#[cfg(any(target_os = "windows", test))]
const SWP_NOMOVE: u32 = 1 << 1;
#[cfg(any(target_os = "windows", test))]
const SWP_NOZORDER: u32 = 1 << 2;
#[cfg(any(target_os = "windows", test))]
const SWP_NOACTIVATE: u32 = 1 << 4;
#[cfg(any(target_os = "windows", test))]
const SWP_FRAMECHANGED: u32 = 1 << 5;
#[cfg(any(target_os = "windows", test))]
const SWP_SHOWWINDOW: u32 = 1 << 6;
#[cfg(any(target_os = "windows", test))]
const SWP_HIDEWINDOW: u32 = 1 << 7;

/// True when `WM_WINDOWPOSCHANGED` has no frame/visibility state changes that `winit` must inspect directly.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn can_bypass_windowposchanged(flags: u32) -> bool {
    (flags & (SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_HIDEWINDOW)) == 0
}

#[cfg(any(target_os = "windows", test))]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WindowPos {
    pub(crate) hwnd: usize,
    pub(crate) hwnd_insert_after: usize,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) cx: i32,
    pub(crate) cy: i32,
    pub(crate) flags: u32,
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ExitSizeMoveAction {
    pub(crate) replay_pos: Option<WindowPos>,
    pub(crate) redraw: bool,
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Default)]
pub(crate) struct DragState {
    pub(crate) in_size_move: bool,
    pub(crate) in_dpi_change: bool,
    pub(crate) last_pos: Option<WindowPos>,
    pub(crate) skipped_paint: bool,
}

#[cfg(any(target_os = "windows", test))]
impl DragState {
    pub(crate) fn on_enter_size_move(&mut self) {
        self.in_size_move = true;
        self.in_dpi_change = false;
        self.last_pos = None;
        self.skipped_paint = false;
    }

    pub(crate) fn begin_dpi_change(&mut self) {
        if self.in_size_move {
            self.in_dpi_change = true;
            self.last_pos = None;
            self.skipped_paint = false;
        }
    }

    pub(crate) fn end_dpi_change(&mut self) {
        self.in_dpi_change = false;
    }

    /// True when the subclass should bypass `winit` and forward directly to `DefWindowProcW`.
    pub(crate) fn on_window_pos_changed(&mut self, wp: WindowPos) -> bool {
        if !self.in_size_move || self.in_dpi_change || !can_bypass_windowposchanged(wp.flags) {
            return false;
        }
        if (wp.flags & SWP_NOMOVE) == 0 {
            self.last_pos = Some(wp);
        }
        true
    }

    /// True when the subclass should suppress `winit`'s `WM_PAINT` via `DefWindowProcW`.
    pub(crate) fn on_paint(&mut self) -> bool {
        if self.in_size_move && !self.in_dpi_change {
            self.skipped_paint = true;
            true
        } else {
            false
        }
    }

    pub(crate) fn on_exit_size_move(&mut self) -> ExitSizeMoveAction {
        let replay_pos = self.last_pos.take().map(|mut wp| {
            wp.flags |= SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            wp
        });
        let redraw = self.skipped_paint;
        self.in_size_move = false;
        self.in_dpi_change = false;
        self.skipped_paint = false;
        ExitSizeMoveAction { replay_pos, redraw }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // Win32 message IDs and RedrawWindow flag (decimal values from WinUser.h / windows-sys).
    pub(super) const WM_PAINT: u32 = 15;
    pub(super) const WM_WINDOWPOSCHANGED: u32 = 71;
    const WM_NCDESTROY: u32 = 130;
    pub(super) const WM_ENTERSIZEMOVE: u32 = 561;
    pub(super) const WM_EXITSIZEMOVE: u32 = 562;
    pub(super) const WM_DPICHANGED: u32 = 736;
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

    thread_local! {
        static STATES: RefCell<HashMap<isize, DragState>> = RefCell::new(HashMap::new());
    }

    #[cfg(test)]
    pub(super) fn has_tracked_state(key: isize) -> bool {
        STATES.with(|states| states.borrow().contains_key(&key))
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
                    states.borrow_mut().entry(key).or_default().on_enter_size_move();
                });
                unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
            }
            WM_DPICHANGED => {
                // Scope bypass relaxation strictly to synchronous Win32 moves inside DefSubclassProc.
                STATES.with(|states| {
                    if let Some(st) = states.borrow_mut().get_mut(&key) {
                        st.begin_dpi_change();
                    }
                });
                let res = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
                STATES.with(|states| {
                    if let Some(st) = states.borrow_mut().get_mut(&key) {
                        st.end_dpi_change();
                    }
                });
                res
            }
            WM_WINDOWPOSCHANGED => {
                let bypass = if lparam != 0 {
                    let wp = unsafe { *(lparam as *const WindowPos) };
                    STATES.with(|states| {
                        states
                            .borrow_mut()
                            .get_mut(&key)
                            .is_some_and(|st| st.on_window_pos_changed(wp))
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
                    states
                        .borrow_mut()
                        .get_mut(&key)
                        .is_some_and(DragState::on_paint)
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
                let action = STATES.with(|states| {
                    states
                        .borrow_mut()
                        .get_mut(&key)
                        .map(DragState::on_exit_size_move)
                        .unwrap_or_default()
                });
                let res = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
                if let Some(mut wp) = action.replay_pos {
                    unsafe {
                        DefSubclassProc(
                            hwnd,
                            WM_WINDOWPOSCHANGED,
                            0,
                            std::ptr::from_mut(&mut wp) as isize,
                        );
                    }
                }
                if action.redraw {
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

        pub(super) unsafe fn install_on_hwnd(hwnd: *mut c_void) -> Self {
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

        pub(crate) fn install(cc: &eframe::CreationContext<'_>) -> Self {
            let Ok(handle) = cc.window_handle() else {
                return Self::none();
            };
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return Self::none();
            };
            let hwnd = win32.hwnd.get() as *mut c_void;
            unsafe { Self::install_on_hwnd(hwnd) }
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

    fn wp(x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> WindowPos {
        WindowPos { hwnd: 1, hwnd_insert_after: 0, x, y, cx, cy, flags }
    }

    #[test]
    fn bypass_predicate_guards_frame_and_visibility_changes() {
        assert!(can_bypass_windowposchanged(SWP_NOSIZE));
        assert!(can_bypass_windowposchanged(SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE));
        assert!(can_bypass_windowposchanged(0)); // move + resize: DefWindowProcW still dispatches WM_SIZE
        assert!(can_bypass_windowposchanged(SWP_NOMOVE)); // resize only
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_FRAMECHANGED));
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_SHOWWINDOW));
        assert!(!can_bypass_windowposchanged(SWP_NOSIZE | SWP_HIDEWINDOW));
    }

    #[test]
    fn drag_state_tracks_moves_resizes_dpi_transitions_and_exits() {
        let mut st = DragState::default();
        // Outside size/move, nothing is suppressed or painted over.
        assert!(!st.on_window_pos_changed(wp(10, 20, 800, 600, SWP_NOSIZE)));
        assert!(!st.on_paint());

        // Pure move records latest moved position and suppresses paints, then replays with SWP_NOSIZE
        // and still triggers a coalesced redraw when any WM_PAINT was skipped during the drag.
        st.on_enter_size_move();
        assert!(st.on_window_pos_changed(wp(50, 60, 0, 0, SWP_NOSIZE)));
        assert!(st.on_window_pos_changed(wp(90, 110, 0, 0, SWP_NOSIZE)));
        assert!(st.on_paint());
        let exit = st.on_exit_size_move();
        assert!(exit.redraw);
        assert_eq!(
            exit.replay_pos,
            Some(wp(90, 110, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE))
        );
        assert!(!st.in_size_move);

        // Resize-only (SWP_NOMOVE) does not record a stale move replay and does not redraw if no WM_PAINT arrived.
        st.on_enter_size_move();
        assert!(st.on_window_pos_changed(wp(0, 0, 900, 700, SWP_NOMOVE)));
        assert_eq!(st.on_exit_size_move(), ExitSizeMoveAction { replay_pos: None, redraw: false });

        // Mid-drag DPI change only lifts suppression during the synchronous DPI update, then resumes.
        st.on_enter_size_move();
        assert!(st.on_window_pos_changed(wp(100, 100, 0, 0, SWP_NOSIZE)));
        assert!(st.on_paint());
        st.begin_dpi_change();
        assert!(!st.on_window_pos_changed(wp(200, 200, 1000, 800, SWP_NOZORDER)));
        assert!(!st.on_paint());
        st.end_dpi_change();
        assert!(st.on_window_pos_changed(wp(240, 250, 0, 0, SWP_NOSIZE)));
        assert_eq!(
            st.on_exit_size_move(),
            ExitSizeMoveAction {
                replay_pos: Some(wp(240, 250, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)),
                redraw: false,
            }
        );
    }
}

#[cfg(all(test, target_os = "windows"))]
mod win32_hwnd_tests {
    use super::imp::{
        has_tracked_state, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_PAINT,
        WM_WINDOWPOSCHANGED,
    };
    use super::*;
    use std::cell::RefCell;
    use std::ffi::c_void;

    const WM_SIZE: u32 = 5;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;

    type WndProc = Option<
        unsafe extern "system" fn(
            hwnd: *mut c_void,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize,
    >;

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: WndProc,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: *mut c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
        fn UnregisterClassW(lp_class_name: *const u16, h_instance: *mut c_void) -> i32;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: *mut c_void,
            h_menu: *mut c_void,
            h_instance: *mut c_void,
            lp_param: *mut c_void,
        ) -> *mut c_void;
        fn DestroyWindow(hwnd: *mut c_void) -> i32;
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Seen {
        PosChanged { x: i32, y: i32, flags: u32 },
        Size { w: u16, h: u16 },
        Paint,
        DpiChanged,
    }

    thread_local! {
        static BASE_LOG: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
    }

    /// Simulates `winit`'s base WndProc sitting underneath `drag_subclass_proc`.
    unsafe extern "system" fn fake_winit_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_WINDOWPOSCHANGED if lparam != 0 => {
                let wp = unsafe { *(lparam as *const WindowPos) };
                BASE_LOG.with(|log| {
                    log.borrow_mut().push(Seen::PosChanged {
                        x: wp.x,
                        y: wp.y,
                        flags: wp.flags,
                    });
                });
            }
            WM_SIZE => {
                let w = lparam as u16;
                let h = (lparam >> 16) as u16;
                BASE_LOG.with(|log| log.borrow_mut().push(Seen::Size { w, h }));
            }
            WM_PAINT => {
                BASE_LOG.with(|log| log.borrow_mut().push(Seen::Paint));
            }
            WM_DPICHANGED => {
                BASE_LOG.with(|log| log.borrow_mut().push(Seen::DpiChanged));
                // Simulate winit's synchronous SetWindowPos inside WM_DPICHANGED:
                unsafe {
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        250,
                        260,
                        900,
                        700,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                return 0;
            }
            _ => {}
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    #[test]
    fn real_hwnd_subclass_suppresses_modal_drag_overpaint_and_preserves_wm_size() {
        let class_name: Vec<u16> = "CamsetWinDragTestClass\0".encode_utf16().collect();
        let title: Vec<u16> = "CamsetWinDragTest\0".encode_utf16().collect();
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(fake_winit_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinstance,
            h_icon: std::ptr::null_mut(),
            h_cursor: std::ptr::null_mut(),
            hbr_background: std::ptr::null_mut(),
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: std::ptr::null_mut(),
        };
        let atom = unsafe { RegisterClassExW(&wc) };
        assert_ne!(atom, 0, "RegisterClassExW failed");

        // Hidden top-level overlapped window (never shown, safe for headless CI).
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                100,
                100,
                800,
                600,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null_mut(),
            )
        };
        assert!(!hwnd.is_null(), "CreateWindowExW failed");

        let mut guard = unsafe { WinDragGuard::install_on_hwnd(hwnd) };
        assert!(has_tracked_state(hwnd as isize));

        // 1. Pure title-bar drag: 3 moves + WM_PAINTs -> 0 base PosChanged, 0 base Paint during drag,
        //    then 1 replayed PosChanged (with SWP_NOSIZE) on WM_EXITSIZEMOVE.
        BASE_LOG.with(|l| l.borrow_mut().clear());
        unsafe { SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0) };
        for (x, y) in [(120, 130), (140, 150), (180, 195)] {
            unsafe {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                SendMessageW(hwnd, WM_PAINT, 0, 0);
            }
        }
        BASE_LOG.with(|l| assert!(l.borrow().is_empty(), "expected 0 events during pure move, got {:?}", *l.borrow()));

        unsafe { SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0) };
        BASE_LOG.with(|l| {
            let events = l.borrow();
            assert_eq!(events.len(), 1, "expected 1 final PosChanged replay, got {:?}", *events);
            assert!(matches!(
                events[0],
                Seen::PosChanged { x: 180, y: 195, flags } if (flags & SWP_NOSIZE) != 0
            ));
        });

        // 2. Live resize: WM_WINDOWPOSCHANGED is bypassed, yet DefWindowProcW still dispatches real WM_SIZE!
        BASE_LOG.with(|l| l.borrow_mut().clear());
        unsafe {
            SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                180,
                195,
                860,
                640,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        BASE_LOG.with(|l| {
            let events = l.borrow();
            assert!(!events.iter().any(|e| matches!(e, Seen::PosChanged { .. })));
            assert!(events.iter().any(|e| matches!(e, Seen::Size { .. })), "DefWindowProcW must still emit WM_SIZE");
        });

        // 3. Cross-monitor WM_DPICHANGED mid-drag passes synchronous resize through, then resumes suppression!
        BASE_LOG.with(|l| l.borrow_mut().clear());
        unsafe {
            SendMessageW(hwnd, WM_DPICHANGED, 0, 0);
        }
        BASE_LOG.with(|l| {
            let events = l.borrow();
            assert!(events.contains(&Seen::DpiChanged));
            assert!(events.iter().any(|e| matches!(e, Seen::PosChanged { x: 250, y: 260, .. })));
        });
        BASE_LOG.with(|l| l.borrow_mut().clear());
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                310,
                320,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        BASE_LOG.with(|l| assert!(l.borrow().is_empty(), "suppression must resume after WM_DPICHANGED"));
        unsafe { SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0) };

        // 4. DestroyWindow triggers WM_NCDESTROY cleanup; Drop on guard is then a safe no-op.
        unsafe { DestroyWindow(hwnd) };
        assert!(!has_tracked_state(hwnd as isize));
        guard.uninstall();
        unsafe { UnregisterClassW(class_name.as_ptr(), hinstance) };
    }
}
