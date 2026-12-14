# The window's words in English.

app-name = Board Designer

panel-shapes = Shapes
panel-board = Board
panel-inspector = Inspector

command-add-pad = Add pad
command-add-via = Add via
command-add-trace = Add trace
command-delete = Delete
command-select-all = Select all
command-zoom-in = Zoom in
command-zoom-out = Zoom out
command-fit = Whole board

# Edits, as Undo names them: "Undo Add P9".
edit-add = Add { $shape }
edit-delete = Delete { $what }
# A field of a shape changed, such as "Change X of P1".
edit-change = Change { $field } of { $shape }
edit-move = { $count ->
    [one] Move a shape
   *[other] Move { $count } shapes
}

# What is selected, in the status line and the board's label.
selected-none = nothing
selected-many = { $count } shapes

status-zoom = Zoom { $percent }%
status-selected = Selected: { $what }

# The board, as a screen reader names it.
board-label = Board with { $shapes } shapes, { $selected } selected

inspector-none = Nothing is selected. Click a shape on the board.
inspector-many = { $count } shapes are selected. Select one to change it.
# The kind of the selected shape: pad, via or trace.
inspector-kind = { $kind ->
    [pad] Pad
    [via] Via
   *[trace] Trace
}

field-name = Name
field-x = X (mm)
field-y = Y (mm)
field-width = Width (mm)
field-height = Height (mm)
field-diameter = Diameter (mm)
field-end-x = End X (mm)
field-end-y = End Y (mm)

menu-file = File
menu-edit = Edit
menu-board = Board
menu-view = View

status-ready = Ready.

# Board > Check board, a long task.
command-check = Check board
check-title = Checking the board
check-running = Checking the board…
check-looking = Looking at { $shape }
check-ok = Board checked: { $shapes } shapes, no problems found.
check-problems = { $count ->
    [one] Board checked: { $first } and { $second } overlap.
   *[other] Board checked: { $count } problems, starting with { $first } and { $second }, which overlap.
}
check-cancelled = The check was cancelled.
check-failed = The check failed: { $error }
