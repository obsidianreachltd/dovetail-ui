# Dovetail's printing: the print dialog, preview, page setup and errors.
#
# Standard paper names (A3, A4, A5) are not messages: they are the same in
# every language. "Letter", "Legal" and "Tabloid" are not messages either:
# German Windows keeps them in English in its print dialogs, and Arabic
# Windows shows the printer driver's Latin names.

## Commands

# The File menu's command that shows the print dialog.
command-print = Print...
# The File menu's command that shows page setup.
command-page-setup = Page Setup...
# The File menu's command that saves the pages as a PDF file.
command-save-pdf = Save as PDF...

## Saving as PDF

# The title of the file dialog that asks where to save the PDF.
save-pdf-title = Save as PDF
# The file type in that dialog.
pdf-documents = PDF documents

## The print dialog and page setup

# Dovetail's own print dialog's title, where the system has none.
print-title = Print
# The button in that dialog that prints.
print-button = Print
# The list of printers.
printer = Printer
# The field for how many copies to print.
copies = Copies
# The list of paper sizes.
paper = Paper
# The choice of which way round the paper goes.
orientation = Orientation
# Taller than wide.
portrait = Portrait
# Wider than tall.
landscape = Landscape
# Dovetail's own page setup dialog's title.
page-setup-title = Page Setup
# The field for the margins, in millimetres.
margins-mm = Margins (mm)
# The field for the margins, in inches.
margins-in = Margins (in)
# A dialog's button that accepts.
ok = OK
# A dialog's button that closes it without doing anything.
cancel = Cancel
# A paper size of no standard name, measured in millimetres, such as
# "106 × 159 mm". The numbers come written in the locale's way.
paper-custom-mm = { $width } × { $height } mm
# A paper size of no standard name, measured in inches, such as
# "4.17 × 6.25 in".
paper-custom-in = { $width } × { $height } in

## Progress

# The title of the dialog shown while the pages are saved as a PDF.
busy-saving = Saving as PDF
# The title of the dialog shown while the pages are sent to the printer.
busy-printing = Printing
# What the progress dialog is doing: the page being written, of all of them.
busy-page = Page { $page } of { $count }

## Errors

# The title of the dialog that says printing or saving as PDF failed.
could-not-print = Could not print
# Why: there is no printer on this system.
error-no-printer = There is no printer to print with here. Save as PDF instead.
# Why: the system has no dialog to choose a file with.
error-no-file-dialog = There is no file dialog here to choose where to save.
# Why: the PDF could not be saved to a file. The system's reason, in
# English, shows below.
error-save = The PDF could not be saved to { $file }.
# Why: the pages could not be written out for the printer. The system's
# reason, in English, shows below.
error-write = The pages could not be written for the printer.
# Why: the system's printing failed. Its reason, in English, shows below.
error-system = The system could not print.
# Why: a fault in the application stopped printing. The details, in
# English, show below.
error-panicked = Printing stopped because of a fault in the application.

## The print preview

# The preview, and its toolbar, as assistive tools name them.
preview = Print preview
# A page in the preview, as assistive tools name it, and the toolbar's text
# when one page shows.
preview-page = Page { $page } of { $count }
# The toolbar's text when two pages show side by side.
preview-two-pages = Pages { $first } and { $second } of { $count }
# The toolbar's text when there is nothing to print.
preview-no-pages = No pages
# The button that goes back a page.
previous = Previous
# The button that goes on a page.
next = Next
# The button that shows one page at a time.
one-page = One page
# The button that shows two pages side by side.
two-pages = Two pages
# The button that makes the pages smaller.
zoom-out = Zoom out
# The button that makes the pages larger.
zoom-in = Zoom in
