# Garden Planner's words, from chapter 9 of the guide on. English is the
# base: the other files translate it, and a message they lack is shown in
# English.

# guide: kinds
# The kinds of plant, in the Kind menu and the table.
vegetable = Vegetable
herb = Herb
fruit = Fruit
flower = Flower
# guide: end

# guide: count
# How many plants the garden has, shown above the table.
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
spacing-label = Spacing in centimetres
perennial = Comes back each year
across = Across in centimetres
down = Down in centimetres

# The commands, in the menus, the toolbar and command search.
add-plant = Add plant
duplicate-plant = Duplicate plant
remove-plant = Remove plant
settings = Settings...
# The menus.
menu-file = File
menu-edit = Edit
menu-plant = Plant

# The names of the steps that Undo and Redo take back and do again.
step-add = Add { $name }
step-duplicate = Duplicate { $name }
step-remove = Remove plant
step-rename = Rename
step-kind = Change kind
step-spacing = Change spacing
step-perennial = Change perennial
step-move = Move plant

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

# The kind of document, in the Open and Save dialogs.
garden = Garden
# Why a file could not be opened.
not-text = the file is not text
not-a-garden = this is not a garden file
not-a-plant = line { $line } is not a plant
