//! Thread-affine Win32 helpers. Window and DC handles are borrowed from the UI
//! thread. Synchronous messages never retain pointers to these local buffers.
use super::*;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn caption(w: HWND, s: &str) {
    native_caption(w, OsStr::new(s));
}
pub fn native_caption(w: HWND, s: &OsStr) {
    // SAFETY: NUL-terminated temporary lives through the synchronous call.
    unsafe {
        SetWindowTextW(w, wide(s).as_ptr());
    }
}
pub fn value(w: HWND) -> OsString {
    // SAFETY: GetWindowTextW caps writes at the provided UTF-16 capacity.
    unsafe {
        let mut b = vec![0; GetWindowTextLengthW(w).max(0) as usize + 1];
        let n = GetWindowTextW(w, b.as_mut_ptr(), b.len() as i32);
        OsString::from_wide(&b[..n.max(0) as usize])
    }
}
pub fn rect(w: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: Output parameter only.
    unsafe {
        GetClientRect(w, &mut r);
    }
    r
}
pub fn show(w: HWND, visible: bool) {
    // SAFETY: Child belongs to the calling thread.
    unsafe {
        ShowWindow(w, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}
pub fn enable(w: HWND, enabled: bool) {
    // SAFETY: Only our own controls. Expose actual availability to tab
    // navigation and UI Automation as well as to the owner-draw painter.
    unsafe {
        if (IsWindowEnabled(w) != 0) != enabled {
            EnableWindow(w, enabled.into());
        }
    }
}
pub fn place(w: HWND, x: i32, y: i32, width: i32, height: i32) {
    // SAFETY: Position our child only. A null z-order handle is ignored.
    unsafe {
        SetWindowPos(
            w,
            null_mut(),
            x,
            y,
            width.max(1),
            height.max(1),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
pub fn invalidate(w: HWND) {
    // Do not pass a null HWND, which would invalidate all top-level windows.
    if !w.is_null() {
        // SAFETY: Null rectangle requests the entire client area.
        unsafe {
            InvalidateRect(w, null(), 0);
        }
    }
}
pub fn repaint_background(w: HWND) {
    if !w.is_null() {
        // SAFETY: Main window only. WS_CLIPCHILDREN protects the live table.
        unsafe {
            InvalidateRect(w, null(), 1);
        }
    }
}
pub fn focus(w: HWND) {
    // SAFETY: UI thread control.
    unsafe {
        SetFocus(w);
    }
}
pub fn ask_focus() -> HWND {
    // SAFETY: No pointers are passed.
    unsafe { GetFocus() }
}
pub fn key_down(key: u16) -> bool {
    // SAFETY: Pure query of a virtual key.
    unsafe { GetKeyState(key as i32) < 0 }
}
pub fn send(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    // SAFETY: Private to this module tree. Call sites provide either scalar
    // arguments or Win32 structures valid through completion of SendMessage.
    unsafe { SendMessageW(w, msg, a, b) }
}
pub fn post(w: HWND, msg: u32, a: usize, b: isize) {
    // SAFETY: Queued messages carry scalar identifiers only.
    unsafe {
        PostMessageW(w, msg, a, b);
    }
}
pub fn child(parent: HWND, id: usize, class: &str, label: &str, style: u32) -> HWND {
    // SAFETY: Class and text are copied by Windows. The parent owns the
    // control. Its integer child ID is carried in the HMENU slot.
    unsafe {
        CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            style | WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            parent,
            id as HMENU,
            GetModuleHandleW(null()),
            null(),
        )
    }
}
pub struct Font(pub HFONT);
impl Font {
    pub fn new(height: i32, weight: i32, name: &str) -> Self {
        // SAFETY: Parameter and string data are copied. The Font owns the GDI object.
        Self(unsafe {
            CreateFontW(
                -height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide(name).as_ptr(),
            )
        })
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: Replaced only after controls switch font or are destroyed.
        unsafe {
            DeleteObject(self.0);
        }
    }
}
pub fn popup(
    owner: HWND,
    items: &[(usize, &str)],
    pos: POINT,
    chosen: impl FnOnce(&mut App, usize) + 'static,
) {
    popup_checked(owner, items, pos, None, chosen)
}
pub fn popup_checked(
    owner: HWND,
    items: &[(usize, &str)],
    pos: POINT,
    checked: Option<usize>,
    chosen: impl FnOnce(&mut App, usize) + 'static,
) {
    let labels: Vec<_> = items.iter().map(|&(id, s)| (id, s.to_owned())).collect();
    defer(owner, move || {
        let id = track(owner, &labels, pos, checked);
        if id != 0 {
            access(|a| chosen(a, id));
        }
    });
}
fn track(owner: HWND, items: &[(usize, String)], pos: POINT, checked: Option<usize>) -> usize {
    // SAFETY: The menu is populated synchronously and destroyed once the
    // modal tracking loop returns. String buffers are copied by the system.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        for &(id, ref label) in items {
            AppendMenuW(
                menu,
                if id == 0 {
                    MF_SEPARATOR
                } else if Some(id) == checked {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                },
                id,
                wide(label).as_ptr(),
            );
        }
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            owner,
            null(),
        );
        DestroyMenu(menu);
        choice as usize
    }
}
pub fn anchor(w: HWND) -> POINT {
    let mut r = RECT::default();
    // SAFETY: Output on our stack.
    unsafe {
        GetWindowRect(w, &mut r);
    }
    POINT {
        x: r.left,
        y: r.bottom,
    }
}
pub fn message(owner: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: The modal dialog copies text during the call.
    let show = move || unsafe {
        MessageBoxW(
            owner,
            text.as_ptr(),
            wide(PRODUCT).as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    };
    if owner.is_null() {
        show()
    } else {
        defer(owner, show)
    }
}
pub fn browse(owner: HWND) -> Option<PathBuf> {
    // SAFETY: COM is initialized on the calling thread. The dialog owns its
    // input strings only during the call. PIDLs returned by the shell use
    // the COM allocator. The destination length is in UTF-16 units.
    unsafe {
        let mut name = [0u16; 260];
        let title = wide(word::folder_title());
        let b = BROWSEINFOW {
            hwndOwner: owner,
            pszDisplayName: name.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS
                | BIF_NEWDIALOGSTYLE
                | BIF_EDITBOX
                | BIF_NONEWFOLDERBUTTON,
            ..Default::default()
        };
        let pidl = SHBrowseForFolderW(&b);
        if pidl.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32768];
        let ok = SHGetPathFromIDListEx(pidl, buf.as_mut_ptr(), buf.len() as u32, 0);
        CoTaskMemFree(pidl.cast());
        let n = buf.iter().position(|&x| x == 0)?;
        (ok != 0 && n > 0).then(|| PathBuf::from(OsString::from_wide(&buf[..n])))
    }
}
pub fn drop_path(h: HDROP) -> Option<PathBuf> {
    // SAFETY: Query size first, release the WM_DROPFILES handle exactly once.
    unsafe {
        let n = DragQueryFileW(h, 0, null_mut(), 0);
        let mut name = vec![0u16; n as usize + 1];
        let len = DragQueryFileW(h, 0, name.as_mut_ptr(), n + 1);
        DragFinish(h);
        (len > 0).then(|| PathBuf::from(OsString::from_wide(&name[..len as usize])))
    }
}
/// Expand only an unmodified launch window. Respect manually resized windows
/// and keep the result within the work area of the current monitor.
pub fn expand_start(w: HWND, width: i32, height: i32, dpi: u32) {
    let mut r = RECT::default();
    let mut m = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Fixed Win32 out parameters and an application-owned top-level window.
    unsafe {
        if GetWindowRect(w, &mut r) == 0
            || IsZoomed(w) != 0
            || r.right - r.left != width
            || r.bottom - r.top != height
        {
            return;
        }
        if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return;
        }
        let a = m.rcWork;
        let wide = (dpi as i32 * 1100 / 96).min(a.right - a.left);
        let high = (dpi as i32 * 710 / 96).min(a.bottom - a.top);
        let x = ((r.left + r.right - wide) / 2).clamp(a.left, a.right - wide);
        let y = ((r.top + r.bottom - high) / 2).clamp(a.top, a.bottom - high);
        SetWindowPos(
            w,
            null_mut(),
            x,
            y,
            wide,
            high,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}
