# Dovetail's controls: buttons, fields, pickers, dialogs and status.

# The colour picker and colour button, as assistive tools name them when
# the application gives no name.
colour = Colour
# The square in the colour picker where the saturation and brightness
# are chosen, as assistive tools name it.
saturation-brightness = Saturation and brightness
# What assistive tools read for that square: two percentages.
saturation-brightness-value = Saturation { $saturation }%, brightness { $brightness }%
# The colour picker's slider for the hue.
hue = Hue
# The colour picker's slider for how see-through the colour is.
opacity = Opacity
# The colour picker's field for the colour's hexadecimal code, such as
# #1e90ff. Shown above the field.
hex = Hex
# Shown under the hex field when what was typed is not a colour. Keep
# "#rrggbb" as it is.
hex-refused = Type a colour as #rrggbb.
# Short names shown above the colour picker's number fields: red, green
# and blue, then hue, saturation and value (brightness). Keep them short.
red-short = R
green-short = G
blue-short = B
hue-short = H
saturation-short = S
value-short = V
# A row of colours the application suggests, as assistive tools name it.
colours = Colours
# A row of colours chosen lately, as assistive tools name it.
recent-colours = Recent colours

# A calendar, as assistive tools name it when the application gives no
# name.
calendar = Calendar
# The calendar's buttons that show the month before and after.
previous-month = Previous month
next-month = Next month
# Read by assistive tools for today's day in the calendar.
today = Today
# The button beside a date field that opens the calendar.
choose-a-date = Choose a date
# Shown under a date field when the date typed is outside the dates
# allowed. The dates are written in the locale's way, such as 20.01.2026.
date-from-to = Choose a date from { $first } to { $last }.
date-from = Choose a date from { $first } on.
date-up-to = Choose a date up to { $last }.
# Shown under a date field when what was typed is not a date. The example
# is today's date, written in the locale's way.
date-example = Type a date such as { $example }.
# The buttons beside a time field that move the chosen part of the time
# later or earlier.
later = Later
earlier = Earlier

# The small buttons on a number field that make the number larger or
# smaller.
increase = Increase
decrease = Decrease
# A progress bar, as assistive tools name it when the application gives
# no name.
progress = Progress
# The status bar at the bottom of a window, as assistive tools name it.
status = Status
# The button at the end of a row of tabs that lists the ones that do not
# fit, and the list it opens. Shown as the button's tooltip.
hidden-tabs = Hidden tabs

# The dialog shown at start when the application stopped unexpectedly the
# last time it ran (M29). $app is the application's name, such as "Board
# Editor".
crash-title = { $app } stopped unexpectedly
crash-message = It saved what it could before it stopped. The report below says what went wrong. To help fix it, copy the report and send it to the people who make { $app }.
# Used for $app when the application has no name.
crash-the-program = The program
# The read-only box that holds the report, as assistive tools name it.
crash-report = Report
crash-close = Close
crash-copy = Copy
# The Copy button, once the report is on the clipboard.
crash-copied = Copied
# Shows the folder the report is in, in the file manager.
crash-open-folder = Open folder
