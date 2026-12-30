# Dovetail's documents: saving, recovering, recent files and their questions.

# The name of a document that has not been saved to a file yet. Also the
# name a new file gets in the Save dialog, before its extension.
untitled = Untitled
# The window's title: the document's name, then the application's name.
window-title = { $name } - { $app }
# The window's title while the document has unsaved changes: a star after
# its name.
window-title-unsaved = { $name }* - { $app }

# The file commands, as menus and the command palette show them. The dots
# mean that a dialog opens.
command-new = New
command-open = Open...
command-save = Save
command-save-as = Save As...

# The title of the dialog for choosing a file to open. $kind is the
# application's name for the kind of document, such as "Board".
open-title = Open { $kind }
# The title of the dialog for choosing where to save. $kind is the
# application's name for the kind of document, such as "Board".
save-title = Save { $kind }
# The file dialogs' filter for this kind of document, such as "Board files".
filter-kind = { $kind } files
# The file dialogs' filter that shows every file.
filter-all = All files

# The title of the question asked before unsaved changes would be lost.
unsaved-title = Unsaved changes
# The question asked before starting a new document over unsaved changes.
# $name is the document's name.
unsaved-new = Save the changes to { $name } before starting a new one?
# The question asked before choosing another file to open over unsaved
# changes. $name is the document's name.
unsaved-open = Save the changes to { $name } before opening another?
# The question asked before opening a given file, such as a recent one,
# over unsaved changes. $name is the document's name, $other the file's.
unsaved-open-file = Save the changes to { $name } before opening { $other }?
# The question asked before closing the window with unsaved changes.
# $name is the document's name.
unsaved-close = Save the changes to { $name } before closing?

# Buttons in the documents' dialogs.
save = Save
dont-save = Don't save
cancel = Cancel
open = Open
choose = Choose
ok = OK

# The title of the dialog that says saving, opening or recovering failed.
failed-title = Something went wrong
# Saving failed. The system's reason shows below, in English.
error-save = The file could not be saved.
# Opening failed: the file could not be read from the disk. The system's
# reason shows below, in English.
error-open = The file could not be opened.
# Opening failed: the file was read, but it is not a document the program
# understands. The reason shows below, in English.
error-read = The file could not be read.
# Recovering unsaved work failed. The reason shows below, in English.
error-recover = The work could not be recovered.

# The title of the question that offers back work left unsaved when the
# program stopped unexpectedly.
recover-title = Recover unsaved work
# The question, when the program stopped less than a minute ago. $name is
# the document's name.
recover-now = { $name } was not saved when the program stopped less than a minute ago. Recover the work?
# The question, when the program stopped $minutes minutes ago (1 to 59).
# $name is the document's name.
recover-minutes = { $minutes ->
    [one] { $name } was not saved when the program stopped a minute ago. Recover the work?
   *[other] { $name } was not saved when the program stopped { $minutes } minutes ago. Recover the work?
}
# The question, when the program stopped $hours hours ago (1 or more).
# $name is the document's name.
recover-hours = { $hours ->
    [one] { $name } was not saved when the program stopped an hour ago. Recover the work?
   *[other] { $name } was not saved when the program stopped { $hours } hours ago. Recover the work?
}
# The button that takes the unsaved work back.
recover = Recover
# The button that throws the unsaved work away.
discard = Discard

# The list of files in Dovetail's own file dialog, as assistive tools name
# it. $folder is the folder's path.
files-in = Files in { $folder }
# Shown in Dovetail's own file dialog when the folder has no files to
# choose.
no-files = No files here.
# The text field in Dovetail's own file dialog, where a path is typed.
file-field = File
# The same three, when the dialog chooses a folder: the list of the folders
# in $folder, what is shown when it has none, and the text field.
folders-in = Folders in { $folder }
no-folders = No folders here.
folder-field = Folder

# A task's progress line: what it is doing, then how much is done, such
# as "Checking parts (40%)".
progress-line = { $message } ({ $percent })

# The Recent Files menu when it is empty.
recent-none = No recent files
# A recent file in the menu: its number, then its name.
recent-file = { $number } { $name }
    .label = { $name }, in { $folder }
# A recent file that no longer exists: its number, then its name.
recent-missing = { $number } { $name } (missing)
    .label = { $name }, in { $folder }, missing
# The menu item that empties the Recent Files menu.
recent-clear = Clear Recent
