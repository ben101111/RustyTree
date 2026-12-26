use super::*;
impl App {
    pub fn file_keys(&self) -> Vec<u32> {
        if self.scanning || self.home {
            return vec![];
        }
        self.selected_keys()
            .into_iter()
            .filter_map(|k| match self.view.mode {
                Mode::Problems => self
                    .index
                    .as_ref()?
                    .problems
                    .get(k as usize)
                    .map(|p| p.node),
                Mode::Changes => self.result.changes.get(k as usize)?.now,
                Mode::Types | Mode::Age => None,
                _ => Some(k),
            })
            .collect()
    }
    pub fn context(&mut self, mut pos: POINT) {
        if self.scanning {
            return;
        }
        if self.home {
            self.main_menu();
            return;
        }
        if pos.x < 0 || pos.y < 0 {
            // SAFETY: Client point translated relative to the list window.
            unsafe {
                pos = POINT {
                    x: self.px(30),
                    y: self.px(50),
                };
                ClientToScreen(self.list(), &mut pos);
            }
        }
        let Some(index) = self.index.as_ref() else {
            return;
        };
        let keys = self.file_keys();
        let mut m = Vec::new();
        if let Some(&id) = keys.first() {
            m.push((FILE_INFO, "Eintragsdetails"));
            if self.view.mode != Mode::Tree {
                m.push((SHOW_TREE, "Im Baum zeigen"))
            }
            if !index.offline {
                m.push((EXPLORE, "Im Explorer markieren\tStrg+E"));
                m.push((PROPS, "Eigenschaften\tAlt+Enter"));
            }
            m.push((COPY, "Pfad kopieren\tStrg+C"));
            if index.node(id).links > 1 {
                m.push((LINKS, "Weitere Namen dieser Datei"));
            }
            m.extend([(0, ""), (SELECT, "Auswahl prüfen\tStrg+P")]);
            if !index.offline {
                m.push((RECHECK, "Erneut einlesen\tUmschalt+F5"));
            }
        }
        m.extend([
            (EXPORT, "Exportieren …"),
            (COLUMNS, "Spalten …"),
            (DETAILS, "Scandetails"),
        ]);
        let id = popup(self.window, &m, pos);
        if id != 0 {
            self.act(id)
        }
    }
    pub fn main_menu(&mut self) {
        let mut m = vec![
            (BROWSE, "Ordner wählen …\tStrg+O"),
            (PATH_EDIT, "Pfad eingeben\tStrg+L"),
        ];
        if !self.home {
            m.insert(0, (HOME, "Laufwerke"));
        }
        if !self.scanning {
            m.push((LOAD, "Bestand öffnen …"));
            if let Some(i) = self.index.as_ref() {
                if !i.cancelled {
                    if !i.offline {
                        m.push((SAVE, "Bestand speichern …\tStrg+S"));
                    }
                    m.push((COMPARE, "Mit früherem Bestand vergleichen …"));
                }
                m.extend([
                    (EXPORT, "Exportieren …"),
                    (0, ""),
                    (TAB_EXTRA, "Ansicht wählen …"),
                    (FIND, "Suchen und filtern\tStrg+F"),
                    (ISSUES, "Hinweise und Zugriffslücken"),
                    (DETAILS, "Scandetails"),
                ]);
                if !i.offline {
                    m.push((SUBSCAN, "Aktuellen Ordner neu einlesen"));
                }
                if self.view.mode.individual() {
                    m.push((SELECT, "Auswahl prüfen\tStrg+P"));
                }
                m.extend([
                    (0, ""),
                    (COLUMNS, "Spalten …"),
                    (LENS_MODE, "Pfadlupe umschalten"),
                    (
                        EXACT,
                        if self.exact {
                            "IEC-Einheiten"
                        } else {
                            "Exakte Bytes"
                        },
                    ),
                ]);
            }
        }
        m.extend([(STYLE, "Darstellung …"), (HELP, "Bedienung und Messwerte")]);
        let id = popup(self.window, &m, anchor(self.ctl(MENU)));
        if id != 0 {
            self.act(id);
        }
    }
    pub fn columns_menu(&mut self) {
        use Column::*;
        let cols = [Logical, Allocated, Unique, Ads, Dirs, Attr, Type, Path];
        let labels: Vec<_> = cols
            .iter()
            .map(|&c| {
                format!(
                    "{} {}",
                    if self.extra.contains(&c) { "✓" } else { "  " },
                    self.title(c)
                )
            })
            .collect();
        let mut items: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, s)| (i + 1, s.as_str()))
            .collect();
        items.extend([(0, ""), (100, "Standardbreiten und -spalten")]);
        let k = popup(self.window, &items, anchor(self.ctl(MENU)));
        if k == 0 {
            return;
        }
        if k == 100 {
            self.extra.clear();
            self.widths.clear();
        } else {
            let col = cols[k - 1];
            if self.extra.contains(&col) {
                self.extra.retain(|&c| c != col)
            } else {
                self.extra.insert(0, col);
            }
        }
        self.layout();
    }
    pub fn style_menu(&mut self) {
        let p = popup(
            self.window,
            &[
                (1, "Systemdesign"),
                (2, "Hell"),
                (3, "Dunkel"),
                (4, "Hoher Kontrast · Systemfarben"),
                (0, ""),
                (10, "Systemskalierung"),
                (100, "100 %"),
                (125, "125 %"),
                (150, "150 %"),
                (200, "200 %"),
                (0, ""),
                (9, "Ansicht zurücksetzen"),
            ],
            anchor(self.ctl(MENU)),
        );
        self.apply_style(p)
    }
    pub fn apply_style(&mut self, p: usize) {
        match p {
            1..=4 => self.restyle(
                [Theme::Auto, Theme::Light, Theme::Dark, Theme::Contrast][p - 1],
                self.zoom,
            ),
            9 => {
                self.extra.clear();
                self.widths.clear();
                self.panel.lens = 0;
                self.exact = false;
                self.restyle(Theme::Auto, 0)
            }
            10 => self.restyle(self.theme, 0),
            100 | 125 | 150 | 200 => self.restyle(self.theme, p as u32),
            _ => {}
        }
    }
    pub fn path_menu(&mut self) {
        let Some(i) = self.index.as_ref() else { return };
        let ids = i.ancestors(self.view.focus);
        let mut end = ids.len();
        loop {
            let start = end.saturating_sub(18);
            let labels: Vec<_> = ids[start..end]
                .iter()
                .map(|&k| {
                    if k == 0 {
                        i.root.display().to_string()
                    } else {
                        i.title(k)
                    }
                    .replace('&', "&&")
                })
                .collect();
            let mut items: Vec<_> = labels
                .iter()
                .enumerate()
                .map(|(n, s)| (n + 1, s.as_str()))
                .collect();
            if start > 0 {
                items.insert(0, (100, "Weiter nach oben …"));
            }
            items.extend([(0, ""), (101, "Pfad bearbeiten\tStrg+L")]);
            match popup(self.window, &items, anchor(self.ctl(CRUMB))) {
                0 => return,
                100 => end = start,
                101 => {
                    self.act(PATH_EDIT);
                    return;
                }
                id => {
                    self.go(ids[start + id - 1], Mode::Tree);
                    return;
                }
            }
        }
    }
    pub fn details(&self) {
        let Some(i) = self.index.as_ref() else { return };
        let n = i.node(0);
        let exact = |v| bytes(v, true);
        let mut s = format!(
            "{}\n{} bis {} UTC  ·  {}\nStandardscan · Verzeichnis- und Handle-Metadaten, keine Inhalte\n{}\n\n{} Dateipfade   ·   {} Identitäten   ·   {} Ordner\nUnbekannte Identitäten    {}\nGröße    {}\nBelegt    {}  (davon ADS {})\nEindeutig belegt    {}\n",
            i.root.display(),
            date(i.started),
            date(i.ended),
            if i.elevated {
                "erhöhte Rechte"
            } else {
                "Benutzerrechte"
            },
            if i.cancelled {
                "Abgebrochen · Teilergebnis"
            } else if n.incomplete() {
                "* Unvollständig · Hinweise und Zugriffslücken prüfen"
            } else {
                "Abgeschlossen · Kein atomarer Zeitpunkt"
            },
            number(n.files as u64),
            number(i.identities as u64),
            number(n.dirs as u64),
            number(i.unidentified as u64),
            exact(n.logical),
            exact(n.allocated),
            exact(n.ads),
            exact(n.unique)
        );
        if let Some(v) = i.volume.as_ref() {
            let used = v.total.saturating_sub(v.free);
            s.push_str(&format!("\nVolume {}   {}   {}\nKapazität    {}    Belegt    {}\nFrei    {}    Für das Konto    {}\n",
                v.root,v.label,v.fs,exact(v.total),exact(used),exact(v.free),exact(v.available)));
            if i.root.parent().is_none() {
                let diff = used as i128 - n.unique as i128;
                s.push_str(&format!("Volume minus erfasst (eindeutig)    {}{}\nMögliche Ursachen sind Metadaten, Schattenkopien, Zugriffslücken oder Änderungen.",if diff>=0{"+"}else{"−"},exact(diff.unsigned_abs() as u64)));
            } else {
                s.push_str("Teilbaum · keine Differenz zur gesamten Volumebelegung.");
            }
        }
        s.push_str("\n\nZuordnungen laut Dateisystem. Residente Daten, Deduplizierung und gemeinsame Blöcke können von physisch frei werdenden Bytes abweichen. Hardlinks werden pro Identität dem ersten nativen UTF-16-Pfad zugerechnet.");
        message(self.window, &s);
    }
    pub fn file_info(&self, id: u32) {
        let Some(i) = self.index.as_ref() else { return };
        let n = i.node(id);
        let val = |m| {
            if n.known(m) {
                bytes(n.value(m), true)
            } else {
                "unbekannt".into()
            }
        };
        let mut s = format!(
            "{}\n{}   ·   Attribute 0x{:04X}\n\nGröße    {}\nBelegt    {}\nEindeutig belegt    {}\nDavon benannte Datenströme (Belegt)    {}\nEigene benannte Datenströme    {}\nGeändert    {} UTC",
            i.path(id).display(),
            if !i.kind(id).is_empty() {
                i.kind(id)
            } else if n.is_dir() {
                "Ordner"
            } else {
                "Datei"
            },
            n.attr,
            val(Metric::Logical),
            val(Metric::Allocated),
            val(Metric::Unique),
            if n.ads_known() {
                bytes(n.ads, true)
            } else {
                "unbekannt".into()
            },
            if n.ads_known() {
                bytes(i.own_ads(id), true)
            } else {
                "unbekannt".into()
            },
            date(n.modified)
        );
        if !n.is_dir() {
            s.push_str(&format!(
                "\nAnzahl der Namen    {}\nIdentität    {}",
                if n.links == 0 {
                    "unbekannt".into()
                } else {
                    n.links.to_string()
                },
                n.id().map_or_else(
                    || "unbekannt".into(),
                    |x| format!("{:016X} / {:032X}", x.volume, u128::from_le_bytes(x.id))
                )
            ));
            if n.owner != id {
                s.push_str(&format!("\nZugeordnet an   {}", i.path(n.owner).display()));
            }
        }
        if n.incomplete() {
            s.push_str("\n\n* Werte sind unvollständig. Hinweise prüfen.");
        }
        if n.has_issue() {
            for p in i.problems.iter().filter(|p| p.node == id).take(4) {
                s.push('\n');
                s.push_str(&p.message)
            }
        }
        message(self.window, &s);
    }
    pub fn selection_info(&mut self) {
        let Some(i) = self.index.clone() else { return };
        let ids = self.file_keys();
        if ids.is_empty() {
            message(self.window, "Zuerst Dateien oder Ordner markieren.");
            return;
        }
        self.cancel_previous();
        self.busy = "Auswahl wird geprüft …".into();
        self.status();
        let seq = self.seq;
        let output = self.sender.clone();
        thread::spawn(move || {
            let s = i.selection(&ids);
            let b = |x| bytes(x, true);
            let result = if s.overflow {
                "Summenüberlauf · Freigabe nicht berechenbar".to_string()
            } else {
                format!(
                    "{} Markierungen · {} darin bereits enthalten\n\nErfasste Belegung    {}\n− Mehrfach belegte Pfade    {}\n− Verbleibende Hardlinks    {}\n− Unsichere Beiträge    {}\n\nSchätzungsweise freigebbar    {}\n\n{} Pfade ohne bekannte Belegung. {}\n\nJede Identität zählt höchstens einmal. Gemeinsame Blöcke, weitere Referenzen oder offene Handles können die tatsächliche Freigabe beeinflussen. Es wird nichts gelöscht.",
                    number(ids.len() as u64),
                    s.nested,
                    b(s.allocated),
                    b(s.duplicates),
                    b(s.retained),
                    b(s.uncertain),
                    b(s.releasable),
                    s.unknown,
                    if s.partial || i.cancelled {
                        "Messung unvollständig."
                    } else {
                        "Keine garantierte Ersparnis."
                    }
                )
            };
            output.send(Event::Notice(seq, Ok(result)));
        });
    }
}
