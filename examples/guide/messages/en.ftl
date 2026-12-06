# Garden Planner's words. Chapter 1's are at the end, as `dovetail new`
# makes them; chapters 2 to 8 write their words in the code, and chapter 9
# brings them here. English is the base: the other files translate it, and
# a message they lack is shown in English.

# guide: kinds
# The kinds of plant, in the Kind menu and the table.
vegetable = Vegetable
herb = Herb
fruit = Fruit
flower = Flower
# guide: end

# guide: count
# How many plants the garden has, shown in the status bar.
plant-count = { $count ->
    [0] No plants yet
    [one] { $count } plant
   *[other] { $count } plants
}
# guide: end

# The field where a new plant's name is typed, as assistive tools name it.
plant-name = Plant name
# The name a plant gets when none was typed.
new-plant = New plant

# The panels' titles. "Plants" also names the table of plants.
plants = Plants
plan-panel = Plan
details = Details
# Shown in the Details panel when no plant is chosen.
choose-hint = Choose a plant to see it here.

# The table's columns, and the fields of the chosen plant's details.
name = Name
kind = Kind
spacing = Spacing
# A plant's spacing in the table, such as "30 cm".
spacing-cm = { $spacing } cm
# A plant's spacing in the table, in inches, when the View menu says so.
spacing-in = { $spacing } in
spacing-label = Spacing in centimetres
# The spacing field's tooltip.
spacing-tip = How far apart to plant them
perennial = Comes back each year
across = Across in centimetres
down = Down in centimetres

# The commands, in the menus, the toolbar and command search.
add-plant = Add plant
duplicate-plant = Duplicate plant
remove-plant = Remove plant
copy-plant = Copy plant
paste-plant = Paste plant
export-csv = Export as CSV...
# Exporting a garden as CSV, which spreadsheets open.
export-csv-title = Export as CSV
csv-files = CSV files
# The CSV file's first line: the names of its columns, between commas.
csv-header = Name,Kind,Spacing (cm),Comes back
yes = yes
no = no
# What the status bar says after an export. $name is the file's name.
exported = Exported { $name }
export-failed = Could not export { $name }: { $error }
no-file-dialog = There is no file dialog here.
# The table's context menu, as assistive tools name it.
plant-menu = Plant menu
# The View menu's commands.
status-bar = Status bar
centimetres = Centimetres
inches = Inches
settings = Settings...
# The menus.
menu-file = File
menu-edit = Edit
menu-plant = Plant
menu-view = View

# guide: check
# The spacing check.
check-spacing = Check spacing
checking-spacing = Checking spacing
spacing-title = Spacing
spacing-fine = No plants are too close.
spacing-pair = { $first } and { $second }
spacing-crowded = Too close: { $pairs }.
spacing-failed = The check stopped with an error.
ok = OK
# guide: end

# The names of the steps that Undo and Redo take back and do again.
step-add = Add { $name }
step-duplicate = Duplicate { $name }
step-remove = Remove plant
step-rename = Rename
step-kind = Change kind
step-spacing = Change spacing
step-perennial = Change perennial
step-move = Move plant
step-reorder = Move plants
step-paste = Paste plant

# guide: plan
# The plan, as assistive tools name it: what it shows.
plan = { $count ->
    [0] Plan of the garden: no plants yet
    [one] Plan of the garden: { $count } plant
   *[other] Plan of the garden: { $count } plants
}
# The plan's name when a plant is chosen. $plan is what `plan` says; $x
# and $y are how far the plant is across and down the bed, in centimetres.
plan-chosen = { $plan }. { $name } chosen, { $x } across and { $y } down
# guide: end

# How to use the plan from the keyboard, which assistive tools read after
# its name.
plan-help = Arrow keys move the chosen plant; Shift moves it less. Plus and minus zoom, 0 shows the whole bed, Escape chooses nothing.

# The settings window.
settings-title = Settings
theme = Theme
theme-system = System
theme-light = Light
theme-dark = Dark
done = Done
command = Command
# $keys is the command's shortcut, as the system shows it.
shortcut-now = Shortcut: { $keys }
shortcut-none = none
new-shortcut = New shortcut
set-shortcut = Set
reset-shortcut = Reset
# $keys is a shortcut, and $command the name of the command that has it.
shortcut-taken = { $keys } is already the shortcut for { $command }

# The kind of document, in the Open and Save dialogs.
garden = Garden
# Why a file could not be opened.
not-text = the file is not text
not-a-garden = this is not a garden file
not-a-plant = line { $line } is not a plant

# guide: first
# How many times the button was clicked: one or more.
clicked = { $count ->
    [one] Clicked { $count } time
   *[other] Clicked { $count } times
}

click-me = Click me
# guide: end
