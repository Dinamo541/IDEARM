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

#[cfg(not(windows))]
mod imp {
    pub fn install(_: &tauri::WebviewWindow) {}

    pub fn place(_: i32, _: i32, _: i32, _: i32) {}
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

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

    #[link(name = "user32")]
    unsafe extern "system" {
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

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn install(window: &WebviewWindow) {
        let Ok(parent) = window.hwnd() else { return };
        if WINDOW.set(window.clone()).is_err() {
            return;
        }
        set_icons(parent.0 as Hwnd);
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
