//! Native app shell. The UI thread owns every HWND. Background workers pass
//! immutable results through a bounded channel, identified by generation number.
use rustytree::{
    PRODUCT, archive,
    format::{bytes, date, decimal, number, share},
    fs,
    i18n::{self, Language},
    model::{Index, Metric, NONE},
    query::{self, Column, Mode, ResultSet, View},
    scan::{self, Control, Progress},
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{Arc, mpsc},
    thread,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::GetModuleHandleW},
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

mod native;
mod skin;
use skin::*;
mod draw;
mod menus;
mod panel;
mod strings;
mod transfer;
use native::*;
use strings::*;
mod app;
use app::*;
mod actions;
mod language;
mod table;

const READY: u32 = WM_APP + 1;

fn spawn_localized(run: impl FnOnce() + Send + 'static) {
    let lang = i18n::language();
    thread::spawn(move || i18n::with_language(lang, run));
}

thread_local! {
    static STATE:RefCell<Option<App>>=const{RefCell::new(None)};
    static PENDING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static MODALS:RefCell<std::collections::VecDeque<Modal>>=const{RefCell::new(std::collections::VecDeque::new())};
}
type Modal = Box<dyn FnOnce()>;
// Native menus, message boxes and file dialogs run nested message loops.
// Only enter these after the outer dispatch released its mutable UI borrow.
// In particular, owner drawing, accessibility and scan updates remain live.
fn defer(owner: HWND, call: impl FnOnce() + 'static) {
    MODALS.with(|q| q.borrow_mut().push_back(Box::new(call)));
    post(owner, WM_NULL, 0, 0);
}
fn access<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    // Never hand out two mutable aliases on nested Win32 callbacks.
    STATE.with(|slot| {
        let mut borrow = slot.try_borrow_mut().ok()?;
        let app = borrow.as_mut()?;
        let result = f(app);
        // A native dialog/menu may have dispatched READY in a nested loop.
        // Redeliver one notification after returning to the outer loop.
        if PENDING.with(|p| p.replace(false)) {
            post(app.window, READY, 0, 0);
        }
        Some(result)
    })
}
fn notify(a: &mut App, l: isize) -> isize {
    // SAFETY: Notifications come from our Unicode list. Each code determines
    // the documented structure. Text is copied up to cchTextMax including NUL.
    unsafe {
        let header = &*(l as *const NMHDR);
        if header.hwndFrom != a.list() {
            return 0;
        }
        match header.code {
            NM_CUSTOMDRAW => return a.row_draw(&*(l as *const NMCUSTOMDRAW)),
            LVN_ODSTATECHANGED if !a.home => a.update_panels(),
            LVN_ITEMCHANGED => {
                if a.home {
                    let d = &*(l as *const NMLISTVIEW);
                    if d.uNewState & LVIS_SELECTED != 0
                        && let Some(disk) = a.disks.get_mut(d.iItem as usize)
                    {
                        let root = disk.root.clone();
                        let probe = disk.remote && !disk.waiting && disk.info.is_none();
                        if probe {
                            disk.waiting = true;
                        }
                        caption(a.ctl(PATH), &root);
                        if probe {
                            a.read_volume(root);
                        }
                    }
                } else {
                    a.update_panels();
                }
            }
            LVN_GETDISPINFOW => {
                let d = &mut *(l as *mut NMLVDISPINFOW);
                if d.item.mask & LVIF_TEXT != 0
                    && !d.item.pszText.is_null()
                    && d.item.cchTextMax > 0
                    && let Some(&(col, _)) = a.columns.get(d.item.iSubItem as usize)
                {
                    let text = a.cell(d.item.iItem as usize, col);
                    let dest =
                        std::slice::from_raw_parts_mut(d.item.pszText, d.item.cchTextMax as usize);
                    let mut len = 0;
                    for c in text.encode_utf16().take(dest.len() - 1) {
                        dest[len] = c;
                        len += 1;
                    }
                    dest[len] = 0;
                }
            }
            NM_DBLCLK | NM_CLICK => {
                let d = &*(l as *const NMITEMACTIVATE);
                if d.iItem >= 0 {
                    if header.code == NM_DBLCLK {
                        a.open(Some(d.iItem as usize))
                    } else {
                        a.click(d.iItem as usize, d.ptAction.x)
                    }
                }
            }
            LVN_COLUMNCLICK => {
                let d = &*(l as *const NMLISTVIEW);
                a.sort(d.iSubItem as usize);
            }
            _ => {}
        }
        0
    }
}
unsafe extern "system" fn procedure(w: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    // SAFETY: Windows calls this only on our registered window class. State is
    // created after CreateWindowExW and dropped after its message loop finishes.
    unsafe {
        let done = match msg {
            WM_CLOSE => access(|a| {
                if let Some(writer) = &a.writer {
                    a.closing = true;
                    writer.cancel();
                    a.status();
                    true
                } else {
                    false
                }
            })
            .and_then(|wait| wait.then_some(0)),
            WM_DESTROY => {
                PostQuitMessage(0);
                Some(0)
            }
            WM_SIZE if wp != SIZE_MINIMIZED as usize => access(|a| {
                a.layout();
                0
            }),
            WM_COMMAND => access(|a| {
                if wp >> 16 == 0 {
                    a.act(wp & 0xffff);
                }
                0
            }),
            WM_NOTIFY if lp != 0 => access(|a| notify(a, lp)),
            WM_DRAWITEM if lp != 0 => access(|a| {
                a.draw_control(&*(lp as *const DRAWITEMSTRUCT));
                1
            }),
            WM_ERASEBKGND => access(|a| {
                let d = Paint(wp as HDC);
                let r = rect(w);
                let c = a.skin.c;
                d.fill(r, c.paper);
                for id in [PATH, FILTER] {
                    let ctrl = a.ctl(id);
                    if IsWindowVisible(ctrl) == 0 {
                        continue;
                    }
                    let mut b = RECT::default();
                    GetWindowRect(ctrl, &mut b);
                    MapWindowPoints(null_mut(), w, (&raw mut b).cast(), 2);
                    d.frame(
                        inset(b, -a.px(6), -a.px(5)),
                        if ask_focus() == ctrl {
                            c.accent
                        } else {
                            c.line
                        },
                    );
                }
                1
            }),
            WM_CTLCOLOREDIT => access(|a| {
                SetTextColor(wp as HDC, a.skin.c.ink);
                SetBkColor(wp as HDC, a.skin.c.paper);
                a.skin.brush as isize
            }),
            WM_CONTEXTMENU if wp as HWND != w => access(|a| {
                a.context(POINT {
                    x: lp as i16 as i32,
                    y: (lp >> 16) as i16 as i32,
                });
                0
            }),
            WM_SETTINGCHANGE | WM_THEMECHANGED => access(|a| {
                a.restyle(a.theme, a.zoom);
                0
            }),
            WM_DEVICECHANGE => {
                access(|a| {
                    if a.home {
                        a.refresh_drives()
                    }
                });
                Some(1)
            }
            WM_DPICHANGED if lp != 0 => access(|a| {
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    w,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                a.restyle(a.theme, a.zoom);
                0
            }),
            WM_GETMINMAXINFO if lp != 0 => access(|a| {
                let track = &mut *(lp as *mut MINMAXINFO);
                track.ptMinTrackSize = POINT {
                    x: a.px(450),
                    y: a.px(280),
                };
                0
            }),
            WM_DROPFILES => {
                if let Some(path) = drop_path(wp as HDROP) {
                    access(|a| a.begin(path, None));
                }
                Some(0)
            }
            WM_TIMER if wp == 1 => access(|a| {
                if a.scanning {
                    if !a.paused {
                        a.status();
                        invalidate(a.window);
                    }
                } else {
                    KillTimer(w, 1);
                }
                0
            }),
            READY => access(|a| {
                a.drain();
                0
            })
            .or_else(|| {
                PENDING.with(|p| p.set(true));
                Some(0)
            }),
            _ => None,
        };
        done.unwrap_or_else(|| DefWindowProcW(w, msg, wp, lp))
    }
}
pub fn run() {
    // SAFETY: This thread is the UI thread throughout its COM apartment. All
    // strings and the class remain alive during registration and creation.
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES,
        });
        let instance = GetModuleHandleW(null());
        let class = wide(concat!(env!("PRODUCT"), "MainWindow"));
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            // MAKEINTRESOURCEW(1) is an integer resource ID, never dereferenced.
            hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        let scale = GetDpiForSystem() as i32;
        let (source, session_language) = language::startup(std::env::args_os().skip(1));
        i18n::set_language(session_language.unwrap_or_else(language::preference));
        let (dw, dh) = if source.is_none() {
            (900, 302)
        } else {
            (1100, 710)
        };
        let width = (dw * scale / 96).min(work.right - work.left).max(400);
        let height = (dh * scale / 96).min(work.bottom - work.top).max(310);
        let w = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            class.as_ptr(),
            wide(PRODUCT).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (work.left + work.right - width) / 2,
            (work.top + work.bottom - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if w.is_null() {
            message(null_mut(), &std::io::Error::last_os_error().to_string());
            return;
        }
        let mut app = App::new(w);
        app.save_language = session_language.is_none();
        if source.is_none() {
            app.compact = Some((width, height));
        }
        app.layout();
        app.status();
        let initial = app.list();
        STATE.with(|s| *s.borrow_mut() = Some(app));
        ShowWindow(w, SW_SHOW);
        UpdateWindow(w);
        focus(initial);
        if let Some(path) = source {
            access(|a| a.begin(PathBuf::from(path), None));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN)
                && access(|a| a.key(&msg)) == Some(true)
            {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            while IsWindow(w) != 0 {
                let Some(call) = MODALS.with(|q| q.borrow_mut().pop_front()) else {
                    break;
                };
                call();
            }
        }
        STATE.with(|s| {
            if let Some(a) = s.borrow_mut().take() {
                a.task.cancel()
            }
        });
        if com {
            CoUninitialize()
        }
    }
}
