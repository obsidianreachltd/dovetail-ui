vegetable = Gemüse
herb = Kraut
fruit = Obst
flower = Blume

# guide: count
plant-count = { $count ->
    [0] Noch keine Pflanzen
    [one] { $count } Pflanze
   *[other] { $count } Pflanzen
}
# guide: end

plant-name = Name der Pflanze
new-plant = Neue Pflanze

plants = Pflanzen
plan-panel = Plan
details = Details
choose-hint = Wählen Sie eine Pflanze, um sie hier zu sehen.

name = Name
kind = Art
spacing = Abstand
spacing-cm = { $spacing } cm
spacing-in = { $spacing } in
spacing-label = Abstand in Zentimetern
spacing-tip = Wie weit auseinander sie gepflanzt werden
perennial = Kommt jedes Jahr wieder
across = Von links in Zentimetern
down = Von oben in Zentimetern

add-plant = Pflanze hinzufügen
duplicate-plant = Pflanze duplizieren
remove-plant = Pflanze entfernen
copy-plant = Pflanze kopieren
paste-plant = Pflanze einfügen
export-csv = Als CSV exportieren...
export-csv-title = Als CSV exportieren
csv-files = CSV-Dateien
csv-header = Name,Art,Abstand (cm),Mehrjährig
yes = ja
no = nein
exported = { $name } exportiert
export-failed = { $name } konnte nicht exportiert werden: { $error }
no-file-dialog = Hier gibt es keinen Dateidialog.
plant-menu = Pflanzenmenü
status-bar = Statusleiste
centimetres = Zentimeter
inches = Zoll
settings = Einstellungen …
menu-file = Datei
menu-edit = Bearbeiten
menu-plant = Pflanze
menu-view = Ansicht

step-add = { $name } hinzufügen
step-duplicate = { $name } duplizieren
step-remove = Pflanze entfernen
step-rename = Umbenennen
step-kind = Art ändern
step-spacing = Abstand ändern
step-perennial = Mehrjährigkeit ändern
step-move = Pflanze verschieben
step-reorder = Pflanzen verschieben
step-paste = Pflanze einfügen

plan = { $count ->
    [0] Plan des Gartens: noch keine Pflanzen
    [one] Plan des Gartens: { $count } Pflanze
   *[other] Plan des Gartens: { $count } Pflanzen
}
plan-chosen = { $plan }. { $name } ausgewählt, { $x } von links und { $y } von oben
plan-help = Die Pfeiltasten verschieben die ausgewählte Pflanze, mit Umschalt um weniger. Plus und Minus zoomen, 0 zeigt das ganze Beet, Escape hebt die Auswahl auf.

settings-title = Einstellungen
theme = Design
theme-system = System
theme-light = Hell
theme-dark = Dunkel
done = Fertig
command = Befehl
shortcut-now = Tastenkürzel: { $keys }
shortcut-none = keines
new-shortcut = Neues Tastenkürzel
set-shortcut = Festlegen
reset-shortcut = Zurücksetzen
shortcut-taken = { $keys } ist schon das Tastenkürzel für { $command }

garden = Garten
not-text = die Datei ist kein Text
not-a-garden = dies ist keine Gartendatei
not-a-plant = Zeile { $line } ist keine Pflanze

# Die Prüfung der Abstände.
check-spacing = Abstände prüfen
checking-spacing = Abstände werden geprüft
spacing-title = Abstände
spacing-fine = Keine Pflanzen stehen zu dicht.
spacing-pair = { $first } und { $second }
spacing-crowded = Zu dicht: { $pairs }.
spacing-failed = Die Prüfung brach mit einem Fehler ab.
ok = OK
