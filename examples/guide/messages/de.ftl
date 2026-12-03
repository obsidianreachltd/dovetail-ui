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
spacing-label = Abstand in Zentimetern
perennial = Kommt jedes Jahr wieder
across = Von links in Zentimetern
down = Von oben in Zentimetern

add-plant = Pflanze hinzufügen
duplicate-plant = Pflanze duplizieren
remove-plant = Pflanze entfernen
settings = Einstellungen …
menu-file = Datei
menu-edit = Bearbeiten
menu-plant = Pflanze

step-add = { $name } hinzufügen
step-duplicate = { $name } duplizieren
step-remove = Pflanze entfernen
step-rename = Umbenennen
step-kind = Art ändern
step-spacing = Abstand ändern
step-perennial = Mehrjährigkeit ändern
step-move = Pflanze verschieben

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

garden = Garten
not-text = die Datei ist kein Text
not-a-garden = dies ist keine Gartendatei
not-a-plant = Zeile { $line } ist keine Pflanze
