# Darstellungsprobe · 1366 × 768 bei 150 %

Beide maßstäblichen Vorentwürfe lassen sich mit tools/Entwurf.ps1 erzeugen. Das sind Layoutproben mit 144 dpi, keine Aufnahmen des Programms. Größenverhältnisse 400, 240 und 120 GiB, Tagesarbeit mit langem Projektpfad.

| Anordnung | Vollständig sichtbare Datenzeilen | Breite der Lupe | Lesbarkeit |
|---|---:|---:|---|
| A · horizontal | 10 | 810 px | Alle vier führenden Namen lesbar. Ordner, Aufteilung und Scananteil liegen auf einer Linie. |
| B · seitlich | 14 | 282 px | Drei der ersten vier Namen sind gekürzt. Für die Zuordnung zur Zeile muss der Blick zusätzlich vertikal wandern. |

Entscheidung für A. Beim Überfliegen fällt die 50-%-Strecke der zweiten Zeile durch die größere Maßstabsbreite unmittelbar auf. Der größte Einzelverursacher bleibt mit voller Bezeichnung lesbar. Keine Zeitmessung mit Testpersonen. Die einklappbare Lupe entschärft den Nachteil von vier Zeilen. Die Umsetzung verwendet eine [virtuelle Win32-Liste](https://learn.microsoft.com/windows/win32/controls/list-view-controls-overview) und [Per-Monitor V2](https://learn.microsoft.com/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows).
