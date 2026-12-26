# Darstellungsprobe bei 144 dpi
param([string]$OutDir='qa')
Add-Type -AssemblyName System.Drawing
$null=New-Item $OutDir -ItemType Directory -Force
foreach ($variant in 'A','B') {
  $b=[Drawing.Bitmap]::new(1366,768)
  $g=[Drawing.Graphics]::FromImage($b)
  $g.TextRenderingHint='ClearTypeGridFit'
  $g.Clear([Drawing.Color]::White)
  $g.ScaleTransform(1.5,1.5)
  function Box([int]$x,[int]$y,[int]$w,[int]$h,[string]$c){
    $br=[Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($c))
    $g.FillRectangle($br,$x,$y,$w,$h)
    $br.Dispose()
  }
  function Txt([string]$s,[int]$x,[int]$y,[int]$w,[bool]$right=$false){
    $br=[Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#193648'))
    $font=[Drawing.Font]::new('Segoe UI',13,[Drawing.GraphicsUnit]::Pixel)
    $fmt=[Drawing.StringFormat]::new()
    $fmt.FormatFlags='NoWrap'
    $fmt.Trimming='EllipsisPath'
    if($right){$fmt.Alignment='Far'}
    $g.DrawString($s,$font,$br,[Drawing.RectangleF]::new($x,$y,$w,24),$fmt)
    $fmt.Dispose();$font.Dispose();$br.Dispose()
  }
  $path='C:\Daten\Standorte\Niederlassung Hamburg\Benutzer\Ben\Projekte\2026\Angebote'
  Box 0 0 911 32 '#EEF2F5'
  Txt 'RustyTree' 11 6 260
  Txt '─        □         ×' 790 5 120
  Txt '←    →    ↑' 12 41 92
  Box 103 37 537 29 '#F3F6F8'
  Txt $path 109 42 526
  Txt '↻     Suche      Größe   ▾      Menü' 655 42 250
  $a=$variant -eq 'A'
  if($a){
    Txt 'Ordner     Größte Dateien     Dateitypen     Alter     Speicherkarte                     Größtem Zweig folgen' 12 78 889
    Box 10 101 55 2 '#007965'
    $x=0;$start=195;$step=26
  }else{
    Box 0 75 213 437 '#F1F5F7'
    $j=0;foreach($s in 'Ordner','Größte Dateien','Dateitypen','Alter','Speicherkarte','Größtem Zweig folgen'){
      Txt $s 10 (85+27*$j) 195; $j++
    }
    $x=213;$start=75;$step=26
  }
  $i=0
  foreach($label in 'Projekte','2026','Angebote'){
    $y=if($a){109+27*$i}else{269+68*$i}
    $left=if($a){158}else{12}
    $wide=if($a){540}else{188}
    Txt $label 10 $y 145
    if(!$a){$y+=20}
    Box $left ($y+1) $wide 17 '#CDDFE4'
    Box $left ($y+1) ([int]($wide*@(0.60,0.50,0.38)[$i])) 17 '#057866'
    Box ($left+[int]($wide*.78)) ($y+1) ([int]($wide*.22)) 17 '#7A9FB9'
    if(!$a){$y+=20}
    $column=if($a){706}else{12}
    Txt @('400 GiB   ·   100 %','240 GiB   ·     60 %','120 GiB   ·     30 %')[$i] $column $y 185 $true
    $i++
  }
  Box $x $start (911-$x) 27 '#E9EFF3'
  $items=@('Projektdateien und Architekturskizzen','Sicherung · Freigabe am 12. Dezember','Berechnungen','Abgabe_Neubau_Hafen_2026_Entwurf_004.dwg','Auftragsunterlagen','Interne Dokumentation','Ausschreibungen','Nachträge','Fotos','Rückfragen','Gutachten','Notizen','Vorlagen','Abnahme','Verträge')
  for($i=-1;($start+($i+2)*$step+1) -le 483;$i++){
    $y=$start+($i+1)*$step+4
    if($i -eq -1){$row='Name','Größe ↓','Im Ordner','Dateien','Geändert'}
    else{
      $row=$items[$i],('{0:N2} GiB' -f (45.6*[math]::Pow(.61,$i))), ('{0:N1} %' -f (38*[math]::Pow(.61,$i))), ('{0:N0}' -f (19651/($i+1))),'21.12.2026  14:36'
      if($i -eq 0){Box $x ($y-3) (911-$x) $step '#DCF3EF'}
      Box 506 ($y+3) ([int](116*.38*[math]::Pow(.61,$i))) 12 '#83CFC2'
    }
    Txt $row[0] ($x+12) $y (366-$x)
    Txt $row[1] 377 $y 110 $true
    Txt $row[2] 506 $y 115 $true
    Txt $row[3] 626 $y 93 $true
    Txt $row[4] 724 $y 170 $true
  }
  Box 0 483 911 29 '#EAF0F3'
  Txt "Fertig     120 GiB      88.613 Dateien      4.603 Ordner      3,48 s                                             2 Hinweise" 12 489 889
  $b.Save((Join-Path $OutDir "Layout-$variant.png"))
  $g.Dispose();$b.Dispose()
}
