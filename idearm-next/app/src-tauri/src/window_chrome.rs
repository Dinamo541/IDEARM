//! What the frameless window needs from Windows that a web page cannot give it (ADR-020).
//!
//! Windows 11 shows the Snap Layouts flyout for a window that answers `WM_NCHITTEST` with `HTMAXBUTTON`.
//! The page is drawn by WebView2 in child windows of its own, which answer every hit test themselves, so the
//! window of the application is never asked about the maximize button the page draws. A small child window
//! placed exactly over that button gives the answer instead. It never paints, so the button shows through;
//! and because it takes the pointer there, it tells the page when the pointer is over it and maximizes or
//! restores the window on a click.
//!
//! The window also takes its two icons from the program's own `icon.ico`, each at the size Windows asks for,
//! so the drawing made for that size is the one shown (ADR-022). Tauri gives a window a single picture.
//!
//! A maximized window without a frame keeps one pixel out of its client area on each edge where a taskbar
//! hides itself, so the pointer can still call the taskbar (tao does this). The page cannot draw there and
//! Windows leaves it white, a line along the edge of the screen. The window paints it in the colour of the
//! theme (hand check W31).
//!
//! A window that paints outside its client area loses the frame the system composes for it (DWM), and
//! Windows then draws the old light-blue frame around it once it is restored. So the window gives that
//! frame up only while it is maximized, where the frame is off the screen, and asks for it back when it is
//! restored.
//!
//! Everywhere else these functions do nothing.

use tauri::WebviewWindow;

/// Creates the child window, still without a size. Call once, on the thread that owns the window.
pub fn install(window: &WebviewWindow) {
    imp::install(window);
}

/// Places the child window over the maximize button: its rectangle inside the window, in physical pixels.
/// A rectangle without area removes it, for instance while the button is not shown.
pub fn place_maximize_button(x: i32, y: i32, width: i32, height: i32) {
    imp::place(x, y, width, height);
}

/// The colour of the theme in use, for the part of a maximized window that the page does not cover.
pub fn set_edge_color(color: [u8; 3]) {
    imp::set_edge_color(color);
}

#[cfg(not(windows))]
mod imp {
    pub fn install(_: &tauri::WebviewWindow) {}

    pub fn set_edge_color(_: [u8; 3]) {}

    pub fn place(_: i32, _: i32, _: i32, _: i32) {}
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

    use idearm_contract::events::MAXIMIZE_BUTTON_HOVER;
    use tauri::{Emitter, WebviewWindow};

    type Hwnd = isize;
    type WindowProcedure = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WindowClass {
        style: u32,
        procedure: WindowProcedure,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct TrackMouse {
        size: u32,
        flags: u32,
        window: Hwnd,
        hover_time: u32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    type SubclassProcedure = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;

    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(window: Hwnd, procedure: SubclassProcedure, id: usize, data: usize) -> i32;
        fn DefSubclassProc(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(window: Hwnd, attribute: u32, value: *const c_void, size: u32) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
        fn DeleteObject(object: isize) -> i32;
        fn ExcludeClipRect(context: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowDC(window: Hwnd) -> isize;
        fn ReleaseDC(window: Hwnd, context: isize) -> i32;
        fn GetWindowRect(window: Hwnd, rectangle: *mut Rect) -> i32;
        fn GetClientRect(window: Hwnd, rectangle: *mut Rect) -> i32;
        fn ClientToScreen(window: Hwnd, point: *mut Rect) -> i32;
        fn FillRect(context: isize, rectangle: *const Rect, brush: isize) -> i32;
        fn RedrawWindow(window: Hwnd, rectangle: *const c_void, region: isize, flags: u32) -> i32;
        fn RegisterClassW(class: *const WindowClass) -> u16;
        fn CreateWindowExW(
            extended_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: isize,
            instance: isize,
            parameter: *const c_void,
        ) -> Hwnd;
        fn DefWindowProcW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
        fn SetWindowPos(window: Hwnd, after: Hwnd, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
        fn GetParent(window: Hwnd) -> Hwnd;
        fn IsZoomed(window: Hwnd) -> i32;
        fn PostMessageW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> i32;
        fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
        fn ValidateRect(window: Hwnd, rectangle: *const c_void) -> i32;
        fn GetDpiForWindow(window: Hwnd) -> u32;
        fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
        fn LoadImageW(instance: isize, name: *const u16, kind: u32, width: i32, height: i32, load: u32) -> isize;
        fn SendMessageW(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const HWND_TOP: Hwnd = 0;

    const WM_PAINT: u32 = 0x000F;
    const WM_NCPAINT: u32 = 0x0085;
    const WM_NCACTIVATE: u32 = 0x0086;
    const WM_WINDOWPOSCHANGED: u32 = 0x0047;
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMNCRP_DISABLED: u32 = 1;
    const DWMNCRP_ENABLED: u32 = 2;
    const RDW_INVALIDATE: u32 = 0x0001;
    const RDW_FRAME: u32 = 0x0400;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_NCMOUSEMOVE: u32 = 0x00A0;
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const WM_NCLBUTTONUP: u32 = 0x00A2;
    const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
    const WM_SYSCOMMAND: u32 = 0x0112;
    const WM_NCMOUSELEAVE: u32 = 0x02A2;
    const HTMAXBUTTON: isize = 9;
    const SC_MAXIMIZE: usize = 0xF030;
    const SC_RESTORE: usize = 0xF120;
    const TME_LEAVE: u32 = 0x0002;
    const TME_NONCLIENT: u32 = 0x0010;

    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const IMAGE_ICON: u32 = 1;
    const SM_CXICON: i32 = 11;
    const SM_CXSMICON: i32 = 49;
    /// The id `tauri-build` gives `icon.ico` in the program's resources.
    const APPLICATION_ICON: usize = 32512;

    static WINDOW: OnceLock<WebviewWindow> = OnceLock::new();
    static OVERLAY: AtomicIsize = AtomicIsize::new(0);
    static HOVERED: AtomicBool = AtomicBool::new(false);
    static PRESSED: AtomicBool = AtomicBool::new(false);
    /// The colour of the edge as Windows writes one, `0x00BBGGRR`; the dark theme's until the shell says.
    static EDGE_COLOR: AtomicU32 = AtomicU32::new(0x001f_1f1f);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn install(window: &WebviewWindow) {
        let Ok(parent) = window.hwnd() else { return };
        if WINDOW.set(window.clone()).is_err() {
            return;
        }
        set_icons(parent.0 as Hwnd);
        // SAFETY: the window lives on this thread and the procedure is a plain function of the program.
        unsafe {
            SetWindowSubclass(parent.0 as Hwnd, edge_procedure, 1, 0);
            compose_frame(parent.0 as Hwnd);
        }
        let class_name = wide("IDEARM_MAXIMIZE_BUTTON");
        // SAFETY: the class and the window are created on the thread that owns the parent window; the
        // pointers handed to Windows outlive the calls, and the procedure is a plain function.
        let overlay = unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WindowClass {
                style: 0,
                procedure,
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: 0,
                cursor: 0,
                // No brush: the window never paints, so the page's button shows through it.
                background: 0,
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
            };
            RegisterClassW(&class);
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                parent.0 as Hwnd,
                0,
                instance,
                std::ptr::null(),
            )
        };
        OVERLAY.store(overlay, Ordering::SeqCst);
    }

    /// Gives the window its small and its big icon from `icon.ico`, at the sizes of the window's scale: 16 and
    /// 32 pixels at 100 %, 24 and 48 at 150 %. A size the file lacks is drawn by Windows from the nearest one,
    /// and an icon that cannot be loaded leaves the one Tauri set.
    fn set_icons(window: Hwnd) {
        // SAFETY: plain calls on the thread that owns the window; the icons live as long as the program.
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let dpi = GetDpiForWindow(window);
            for (which, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
                let size = GetSystemMetricsForDpi(metric, dpi);
                let icon = LoadImageW(instance, APPLICATION_ICON as *const u16, IMAGE_ICON, size, size, 0);
                if icon != 0 {
                    SendMessageW(window, WM_SETICON, which, icon);
                }
            }
        }
    }

    pub fn place(x: i32, y: i32, width: i32, height: i32) {
        let overlay = OVERLAY.load(Ordering::SeqCst);
        if overlay != 0 {
            // SAFETY: `overlay` is the window created by `install`; Windows ignores a destroyed handle.
            unsafe { SetWindowPos(overlay, HWND_TOP, x, y, width.max(0), height.max(0), SWP_NOACTIVATE) };
        }
    }

    pub fn set_edge_color([red, green, blue]: [u8; 3]) {
        let color = u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16;
        if EDGE_COLOR.swap(color, Ordering::SeqCst) != color
            && let Some(Ok(window)) = WINDOW.get().map(WebviewWindow::hwnd)
        {
            // SAFETY: a plain call; Windows ignores a destroyed handle.
            unsafe { RedrawWindow(window.0 as Hwnd, std::ptr::null(), 0, RDW_FRAME | RDW_INVALIDATE) };
        }
    }

    /// Fills what a maximized window has outside its client area. Most of it is beyond the screen; what
    /// shows is the pixel kept for a taskbar that hides itself.
    unsafe fn paint_edge(window: Hwnd) {
        // SAFETY: called from the window's procedure with its own handle; every object is released here.
        unsafe {
            let (mut whole, mut client) = (Rect::default(), Rect::default());
            if GetWindowRect(window, &mut whole) == 0 || GetClientRect(window, &mut client) == 0 {
                return;
            }
            // The corner of the client area on the screen; the first two fields of a rectangle are a point.
            let mut origin = Rect::default();
            ClientToScreen(window, &mut origin);
            let (left, top) = (origin.left - whole.left, origin.top - whole.top);
            let context = GetWindowDC(window);
            if context == 0 {
                return;
            }
            ExcludeClipRect(context, left, top, left + client.right, top + client.bottom);
            let brush = CreateSolidBrush(EDGE_COLOR.load(Ordering::SeqCst));
            let area = Rect {
                left: 0,
                top: 0,
                right: whole.right - whole.left,
                bottom: whole.bottom - whole.top,
            };
            FillRect(context, &area, brush);
            DeleteObject(brush);
            ReleaseDC(window, context);
        }
    }

    /// Who draws the frame of the window: the system's compositor, except while the window is maximized and
    /// paints its own edge. Said again only when it changes.
    unsafe fn compose_frame(window: Hwnd) {
        static COMPOSED: AtomicU32 = AtomicU32::new(0);
        // SAFETY: plain calls with the window's own handle; the value outlives the call.
        unsafe {
            let policy = if IsZoomed(window) != 0 {
                DWMNCRP_DISABLED
            } else {
                DWMNCRP_ENABLED
            };
            if COMPOSED.swap(policy, Ordering::SeqCst) != policy {
                let value: *const u32 = &policy;
                DwmSetWindowAttribute(window, DWMWA_NCRENDERING_POLICY, value.cast(), size_of::<u32>() as u32);
            }
        }
    }

    unsafe extern "system" fn edge_procedure(
        window: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        _id: usize,
        _data: usize,
    ) -> isize {
        // SAFETY: Windows calls this with the handle and the arguments of a message of the main window.
        unsafe {
            if message == WM_WINDOWPOSCHANGED {
                let result = DefSubclassProc(window, message, wparam, lparam);
                compose_frame(window);
                return result;
            }
            if !matches!(message, WM_NCPAINT | WM_NCACTIVATE) || IsZoomed(window) == 0 {
                return DefSubclassProc(window, message, wparam, lparam);
            }
            // A window without a frame has nothing else to draw there, so the default drawing is left out
            // for `WM_NCPAINT`; activation still goes on, and may draw, so the edge is painted after it.
            let result = if message == WM_NCACTIVATE {
                DefSubclassProc(window, message, wparam, lparam)
            } else {
                0
            };
            paint_edge(window);
            result
        }
    }

    fn hovered(now: bool) {
        if HOVERED.swap(now, Ordering::SeqCst) != now
            && let Some(window) = WINDOW.get()
        {
            // A window that is closing cannot receive it, and nothing is left to show.
            drop(window.emit(MAXIMIZE_BUTTON_HOVER, now));
        }
    }

    unsafe extern "system" fn procedure(window: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
        // SAFETY: Windows calls this with the handle and the arguments of a message of this window.
        unsafe {
            match message {
                WM_NCHITTEST => HTMAXBUTTON,
                WM_NCMOUSEMOVE => {
                    if !HOVERED.load(Ordering::SeqCst) {
                        let mut track = TrackMouse {
                            size: size_of::<TrackMouse>() as u32,
                            flags: TME_LEAVE | TME_NONCLIENT,
                            window,
                            hover_time: 0,
                        };
                        TrackMouseEvent(&mut track);
                    }
                    hovered(true);
                    DefWindowProcW(window, message, wparam, lparam)
                }
                WM_NCMOUSELEAVE => {
                    hovered(false);
                    PRESSED.store(false, Ordering::SeqCst);
                    0
                }
                // Handled here: the default procedure would draw and track a caption button of its own.
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                    PRESSED.store(true, Ordering::SeqCst);
                    0
                }
                WM_NCLBUTTONUP => {
                    if PRESSED.swap(false, Ordering::SeqCst) {
                        let parent = GetParent(window);
                        let command = if IsZoomed(parent) != 0 { SC_RESTORE } else { SC_MAXIMIZE };
                        PostMessageW(parent, WM_SYSCOMMAND, command, 0);
                    }
                    0
                }
                WM_ERASEBKGND => 1,
                WM_PAINT => {
                    ValidateRect(window, std::ptr::null());
                    0
                }
                _ => DefWindowProcW(window, message, wparam, lparam),
            }
        }
    }
}
