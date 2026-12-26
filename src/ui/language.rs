//! The only saved preference is a per-user language value. No settings file
//! beside the EXE, no path history, and no writes on an ordinary first launch.
use super::*;
use std::ffi::OsString;
use windows_sys::Win32::System::Registry::*;

const KEY: &str = concat!("Software\\", env!("PRODUCT"));
const VALUE: &str = "Language";
const DE: u32 = 0x0407;

pub fn startup(mut args: impl Iterator<Item = OsString>) -> (Option<OsString>, Option<Language>) {
    let first = args.next();
    match first.as_deref().and_then(|s| s.to_str()) {
        Some("--lang=de") => (args.next(), Some(Language::German)),
        Some("--lang=en") => (args.next(), Some(Language::English)),
        _ => (first, None),
    }
}

pub fn preference() -> Language {
    let mut lang = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: Predefined current-user key, NUL-terminated inputs and a
    // DWORD buffer with its exact byte length. No handle is acquired.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(KEY).as_ptr(),
            wide(VALUE).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut lang).cast(),
            &mut size,
        )
    };
    if result == ERROR_SUCCESS && size == 4 && lang == DE {
        Language::German
    } else {
        Language::English
    }
}

fn remember(language: Language) -> bool {
    let key = wide(KEY);
    let name = wide(VALUE);
    // SAFETY: Synchronous calls on the predefined per-user key. Only the
    // dedicated DWORD value is updated or cleared, never a containing key.
    unsafe {
        if language == Language::German {
            let code = DE;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_DWORD,
                (&raw const code).cast(),
                size_of_val(&code) as u32,
            ) == ERROR_SUCCESS
        } else {
            matches!(
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()),
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND
            )
        }
    }
}

impl App {
    pub fn language_menu(&mut self) {
        let button = if self.home { LANGUAGE } else { MENU };
        popup_checked(
            self.window,
            &[(1, "English"), (2, "Deutsch")],
            anchor(self.ctl(button)),
            Some(if i18n::german() { 2 } else { 1 }),
            |a, id| {
                a.apply_language(if id == 2 {
                    Language::German
                } else {
                    Language::English
                })
            },
        );
    }

    fn apply_language(&mut self, language: Language) {
        let old = i18n::language();
        if old != language {
            i18n::set_language(language);
            for (id, label) in buttons() {
                if id != CRUMB || self.home {
                    caption(self.ctl(id), label);
                }
            }
            caption(self.ctl(METRIC), self.view.metric.label());
            if self.paused {
                caption(self.ctl(PAUSE), word::resume());
            }
            caption(self.list(), word::results());
            send(
                self.ctl(PATH),
                EM_SETCUEBANNER,
                1,
                wide(word::path_hint()).as_ptr() as isize,
            );
            self.filter_hint();
            self.panel.reset();
            self.panel.label_tips(self.window, &self.controls, false);
            self.layout();
            self.status();
            for &w in &self.controls {
                invalidate(w);
            }
            // Only language-dependent ordering and issue search require a
            // fresh projection. Leave the scan and any editor in place.
            let dependent = match self.view.mode {
                Mode::Problems => self.view.sort == Column::Cause || !self.view.filter.is_empty(),
                Mode::Changes => self.view.sort == Column::Change,
                _ => false,
            };
            if dependent
                && self.busy.is_none()
                && !self.editing
                && (!self.finding || value(self.ctl(FILTER)) == self.view.filter.as_str())
            {
                self.navigate(self.state(), false);
            }
        }
        if self.save_language && !remember(language) {
            message(self.window, word::session_only());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_override_is_optional_and_preserves_the_path() {
        let source = OsString::from(r"C:\My test data\Größe · 日本");
        for (arg, lang) in [
            ("--lang=de", Language::German),
            ("--lang=en", Language::English),
        ] {
            assert_eq!(
                startup([OsString::from(arg), source.clone()].into_iter()),
                (Some(source.clone()), Some(lang))
            );
        }
        assert_eq!(startup([source.clone()].into_iter()), (Some(source), None));
        assert_eq!(startup(std::iter::empty()), (None, None));
    }
}
