# Dovetail's commands: menus, the command palette, undo and redo, and key names.

## Built-in commands. Each is shown in menus, on buttons and in command search.

# Takes back the last edit.
command-undo = Undo
# Does the last undone edit again.
command-redo = Redo
# Puts the window into full screen, or takes it out again.
command-full-screen = Full Screen
# Opens the first menu of the menu bar, as F10 does.
command-open-menu-bar = Open the menu bar
# Goes to the next tool of a group in a tool palette. The groups are numbered from 1.
command-next-tool = Next tool in group { $group }

## Bars and menus, as assistive tools name them.

# A row of tool buttons.
toolbar = Toolbar
# The button at the end of a toolbar that shows the buttons that do not fit, and the panel it opens.
more-tools = More tools
# The bar of menu titles at the top of a window.
menu-bar = Menu bar
# A menu opened by a right-click.
context-menu = Context menu
# A palette of tools, as in drawing programs.
tools = Tools
# The menu of the other tools in a palette's group, opened by a long press.
tools-in-group = Tools in this group

## Command search: a box that finds commands by name as the user types.

# The command that opens command search, the search box and its panel.
search-commands = Search commands
# The list of commands found, as assistive tools name it.
commands-found = Commands found
# Shown in the list when no command's name matches what was typed.
no-commands-match = No commands match.
# Said by assistive tools for a command found that is switched on, such as Grid.
state-on = On
# Said by assistive tools for a command found that is switched off.
state-off = Off

## Tool palettes.

# A tool's tooltip: its name, then the key that chooses it, such as "Pen (P)" or "Pen (Shift+P)".
tool-tooltip = { $name } ({ $key })

## Key names in shortcuts, as menus show them on Windows and Linux, joined with "+" as in "Ctrl+Shift+Z".
## Write them as the system's own menus write them in the language. macOS shows symbols instead, and does not use these.

# The Control key, the main modifier of shortcuts.
key-ctrl = Ctrl
# The Windows key, or the Super key on Linux.
key-win = Win
# The Alt key.
key-alt = Alt
# The Shift key.
key-shift = Shift
# The Enter key.
key-enter = Enter
# The Escape key.
key-esc = Esc
# The Tab key.
key-tab = Tab
# The space bar.
key-space = Space
# The Backspace key.
key-backspace = Backspace
# The Delete key.
key-delete = Delete
# The Insert key.
key-insert = Insert
# The Left arrow key.
key-left = Left
# The Right arrow key.
key-right = Right
# The Up arrow key.
key-up = Up
# The Down arrow key.
key-down = Down
# The Home key.
key-home = Home
# The End key.
key-end = End
# The Page Up key.
key-page-up = PageUp
# The Page Down key.
key-page-down = PageDown
# The Menu key, which opens a context menu.
key-menu = Menu
# The "+" key, named because "+" joins the keys of a shortcut.
key-plus = Plus
