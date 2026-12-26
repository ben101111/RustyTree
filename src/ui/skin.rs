//! DPI-aware GDI primitives. No cached device contexts. Every selected GDI
//! object is restored before the owner can release it.
use super::*;
use windows_sys::Win32::{
    Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
    System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
};

pub const fn rgb(hex: u32) -> u32 {
    (hex & 0xff) << 16 | hex & 0xff00 | (hex >> 16) & 0xff
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Auto,
    Light,
    Dark,
    Contrast,
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub paper: u32,
    pub band: u32,
    pub line: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub selected: u32,
    pub on_selected: u32,
    pub hot: u32,
    pub signal: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub scale: [u32; 6],
    pub dark: bool,
    pub hc: bool,
}
impl Colors {
    pub fn new(theme: Theme) -> Self {
        // SAFETY: Fixed buffers, a single registry DWORD and system-provided colors.
        unsafe {
            let mut hc = HIGHCONTRASTW {
                cbSize: size_of::<HIGHCONTRASTW>() as u32,
                ..Default::default()
            };
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, (&raw mut hc).cast(), 0);
            let mut light = 1u32;
            let mut len = 4;
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
                wide("AppsUseLightTheme").as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&raw mut light).cast(),
                &mut len,
            );
            if hc.dwFlags & HCF_HIGHCONTRASTON != 0 || theme == Theme::Contrast {
                let base = GetSysColor(COLOR_WINDOW);
                let ink = GetSysColor(COLOR_WINDOWTEXT);
                let mark = GetSysColor(COLOR_HIGHLIGHT);
                let selected = GetSysColor(COLOR_HIGHLIGHTTEXT);
                return Self {
                    paper: base,
                    band: base,
                    line: ink,
                    ink,
                    muted: ink,
                    accent: ink,
                    selected: mark,
                    on_selected: selected,
                    hot: base,
                    signal: ink,
                    primary: mark,
                    on_primary: selected,
                    scale: [mark, ink, mark, ink, mark, ink],
                    dark: base < 0x808080,
                    hc: true,
                };
            }
            if theme == Theme::Dark || (theme == Theme::Auto && light == 0) {
                return Self {
                    paper: rgb(0x171d24),
                    band: rgb(0x202932),
                    line: rgb(0x333e48),
                    ink: rgb(0xe8eff4),
                    muted: rgb(0xadc0ce),
                    accent: rgb(0x64dcc8),
                    selected: rgb(0x183f41),
                    on_selected: rgb(0xf0fffb),
                    hot: rgb(0x27343f),
                    signal: rgb(0xffc073),
                    primary: rgb(0x2cc8ab),
                    on_primary: rgb(0x092e32),
                    scale: [0x2e756f, 0x426c93, 0x506b81, 0x6c608f, 0x4d706e, 0x626777].map(rgb),
                    dark: true,
                    hc: false,
                };
            }
        }
        Self {
            paper: rgb(0xffffff),
            band: rgb(0xf2f5f8),
            line: rgb(0xdce3e9),
            ink: rgb(0x182c3b),
            muted: rgb(0x53697b),
            accent: rgb(0x006f64),
            selected: rgb(0xdaf1ed),
            on_selected: rgb(0x102e35),
            hot: rgb(0xe9eff4),
            signal: rgb(0x9d480a),
            primary: rgb(0x007466),
            on_primary: rgb(0xffffff),
            scale: [0x8dd9c7, 0xa0c9e8, 0xb6ccd9, 0xc0b9dc, 0xafcec7, 0xcbd6de].map(rgb),
            dark: false,
            hc: false,
        }
    }
}
pub struct Skin {
    pub c: Colors,
    pub regular: Font,
    pub strong: Font,
    pub icon: Font,
    pub brush: HBRUSH,
    height_list: HIMAGELIST,
}
impl Skin {
    pub fn new(window: HWND, controls: &[HWND], theme: Theme, dpi: u32) -> Self {
        let px = |n: i32| (n * dpi as i32 + 48) / 96;
        let c = Colors::new(theme);
        let regular = Font::new(px(13), 400, "Segoe UI");
        let strong = Font::new(px(13), 600, "Segoe UI");
        let icon = Font::new(px(15), 400, "Segoe Fluent Icons");
        let list = controls[LIST];
        for &w in controls {
            if !w.is_null() {
                send(w, WM_SETFONT, regular.0 as usize, 0);
            }
        }
        // SAFETY: App owns the brush and small image list. LVS_SHAREIMAGELISTS
        // prevents control destruction from also freeing the row-height list.
        unsafe {
            let brush = CreateSolidBrush(c.paper);
            let height_list = ImageList_Create(1, px(26), ILC_COLOR32, 1, 1);
            send(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, height_list);
            let dark = i32::from(c.dark);
            DwmSetWindowAttribute(
                window,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark).cast(),
                4,
            );
            let style = wide(if c.dark && !c.hc {
                "DarkMode_Explorer"
            } else {
                "Explorer"
            });
            SetWindowTheme(list, style.as_ptr(), null());
            send(list, LVM_SETBKCOLOR, 0, c.paper as isize);
            send(list, LVM_SETTEXTBKCOLOR, 0, c.paper as isize);
            send(list, LVM_SETTEXTCOLOR, 0, c.ink as isize);
            Self {
                c,
                regular,
                strong,
                icon,
                brush,
                height_list,
            }
        }
    }
}
impl Drop for Skin {
    fn drop(&mut self) {
        // SAFETY: Replaced after all controls have been updated, or after teardown.
        unsafe {
            DeleteObject(self.brush);
            ImageList_Destroy(self.height_list);
        }
    }
}

pub fn box_at(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub fn inset(r: RECT, x: i32, y: i32) -> RECT {
    RECT {
        left: r.left + x,
        top: r.top + y,
        right: r.right - x,
        bottom: r.bottom - y,
    }
}
pub fn hit(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub struct Paint(pub HDC);
impl Paint {
    pub fn fill(&self, r: RECT, color: u32) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        // SAFETY: The DC is borrowed only during a Windows paint callback.
        // DC_BRUSH is a shared stock object whose color is local to this DC.
        unsafe {
            let old = SetDCBrushColor(self.0, color);
            FillRect(self.0, &r, GetStockObject(DC_BRUSH));
            SetDCBrushColor(self.0, old);
        }
    }
    pub fn frame(&self, r: RECT, color: u32) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        // SAFETY: As above. FrameRect borrows the stock brush.
        unsafe {
            let old = SetDCBrushColor(self.0, color);
            FrameRect(self.0, &r, GetStockObject(DC_BRUSH));
            SetDCBrushColor(self.0, old);
        }
    }
    pub fn text(&self, r: RECT, text: &str, font: &Font, color: u32, format: u32) {
        if r.left >= r.right || r.top >= r.bottom {
            return;
        }
        let mut r = r;
        let data = wide(text);
        // SAFETY: No DT_MODIFYSTRING. The temporary, NUL-terminated input is
        // copied during this call. Restore the original font and DC properties.
        unsafe {
            let old = SelectObject(self.0, font.0);
            let prev = SetTextColor(self.0, color);
            let mode = SetBkMode(self.0, TRANSPARENT as i32);
            DrawTextW(
                self.0,
                data.as_ptr(),
                -1,
                &mut r,
                DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | format,
            );
            SetBkMode(self.0, mode);
            SetTextColor(self.0, prev);
            SelectObject(self.0, old);
        }
    }
    pub fn width(&self, text: &str, font: &Font) -> i32 {
        let data = wide(text);
        let mut size = SIZE::default();
        // SAFETY: The explicit length excludes the NUL terminator.
        unsafe {
            let old = SelectObject(self.0, font.0);
            GetTextExtentPoint32W(self.0, data.as_ptr(), data.len() as i32 - 1, &mut size);
            SelectObject(self.0, old);
        }
        size.cx
    }
    pub fn elide(&self, text: &str, font: &Font, width: i32) -> String {
        if self.width(text, font) <= width {
            return text.into();
        }
        let mut p: Vec<char> = text.chars().take(256).collect();
        let mut q: Vec<char> = text.chars().rev().take(256).collect();
        q.reverse();
        let mut n = (p.len() + q.len()).min(text.chars().count()).min(250);
        loop {
            let a = (n * 2 / 5).min(p.len());
            let b = (n - a).min(q.len());
            let mut s = String::from_iter(&p[..a]);
            s.push('…');
            s.extend(&q[q.len() - b..]);
            if n == 0 || self.width(&s, font) <= width {
                return s;
            }
            n -= ((n / 8).max(1)).min(n);
            p.truncate(n);
        }
    }
}
