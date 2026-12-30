untitled = Unbenannt
window-title = { $name } - { $app }
window-title-unsaved = { $name }* - { $app }

command-new = Neu
command-open = Öffnen...
command-save = Speichern
command-save-as = Speichern unter...

open-title = { $kind } öffnen
save-title = { $kind } speichern
filter-kind = { $kind }-Dateien
filter-all = Alle Dateien

unsaved-title = Nicht gespeicherte Änderungen
unsaved-new = Möchten Sie die Änderungen an { $name } speichern, bevor ein neues Dokument erstellt wird?
unsaved-open = Möchten Sie die Änderungen an { $name } speichern, bevor ein anderes Dokument geöffnet wird?
unsaved-open-file = Möchten Sie die Änderungen an { $name } speichern, bevor { $other } geöffnet wird?
unsaved-close = Möchten Sie die Änderungen an { $name } vor dem Schließen speichern?

save = Speichern
dont-save = Nicht speichern
cancel = Abbrechen
open = Öffnen
choose = Auswählen
ok = OK

failed-title = Ein Fehler ist aufgetreten
error-save = Die Datei konnte nicht gespeichert werden.
error-open = Die Datei konnte nicht geöffnet werden.
error-read = Die Datei konnte nicht gelesen werden.
error-recover = Die Arbeit konnte nicht wiederhergestellt werden.

recover-title = Nicht gespeicherte Arbeit wiederherstellen
recover-now = { $name } wurde nicht gespeichert, als das Programm vor weniger als einer Minute beendet wurde. Möchten Sie die Arbeit wiederherstellen?
recover-minutes = { $minutes ->
    [one] { $name } wurde nicht gespeichert, als das Programm vor einer Minute beendet wurde. Möchten Sie die Arbeit wiederherstellen?
   *[other] { $name } wurde nicht gespeichert, als das Programm vor { $minutes } Minuten beendet wurde. Möchten Sie die Arbeit wiederherstellen?
}
recover-hours = { $hours ->
    [one] { $name } wurde nicht gespeichert, als das Programm vor einer Stunde beendet wurde. Möchten Sie die Arbeit wiederherstellen?
   *[other] { $name } wurde nicht gespeichert, als das Programm vor { $hours } Stunden beendet wurde. Möchten Sie die Arbeit wiederherstellen?
}
recover = Wiederherstellen
discard = Verwerfen

files-in = Dateien in { $folder }
no-files = Hier sind keine Dateien.
file-field = Datei
folders-in = Ordner in { $folder }
no-folders = Hier sind keine Ordner.
folder-field = Ordner

progress-line = { $message } ({ $percent })

recent-none = Keine zuletzt verwendeten Dateien
recent-file = { $number } { $name }
    .label = { $name }, in { $folder }
recent-missing = { $number } { $name } (nicht gefunden)
    .label = { $name }, in { $folder }, nicht gefunden
recent-clear = Liste leeren
