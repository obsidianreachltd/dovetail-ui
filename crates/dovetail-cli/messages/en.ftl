# The Windows installer's words (dovetail-installer): its window, and the
# summary it shows when it has installed or removed an application. The
# dovetail command's own messages, for developers, stay in English.

# The window's title and heading when installing.
install-title = Install { $name }
# The window's title and heading when removing.
remove-title = Remove { $name }
# Asks to install. $publisher is who publishes the application, and
# $folder where it goes.
install-question = { $name } { $version }, from { $publisher }, will be installed for you in { $folder }. No administrator is needed.
# Asks to remove the application installed in $folder.
remove-question = { $name } will be removed from { $folder }. Your documents and settings are kept.
# The button that installs.
install = Install
# The button that removes the application.
remove = Remove
# The button that closes the installer without doing anything.
cancel = Cancel
# Shown while installing.
installing = Installing...
# Shown while removing.
removing = Removing...
# Shown when installing has finished.
installed = { $name } is installed, and is in the Start menu.
# Shown when removing has finished.
removed = { $name } was removed.
# The button that starts the application just installed.
open = Open { $name }
# The button that closes the installer when it has finished.
close = Close
# Shown above the reason, which is in English, when installing failed.
install-failed = { $name } could not be installed.
# Shown above the reason, which is in English, when removing failed.
remove-failed = { $name } could not be removed.
# Shown when the work was stopped before it finished.
cancelled = Cancelled.
# The summary after removing, when nothing was left.
everything-removed = Everything was removed.
# The summary after removing: one line for each registry key or file that
# could not be taken away.
left-behind = Left behind: { $item }
# The summary after installing: an older version was replaced.
step-replaced = version { $version } replaced
# The summary after installing: the files copied, and where to.
step-files = { $count ->
    [one] { $count } file in { $folder }
   *[other] { $count } files in { $folder }
}
# The summary after installing: a shortcut in the Start menu was made.
step-shortcut = a Start menu shortcut
# The summary after installing: files whose extension is $extension still
# open with another program, $other, as before.
step-open-with = .{ $extension } keeps opening with { $other }; this application is in its Open with list
# The summary after installing: files whose extension is $extension now
# have the name $name, and open with the application.
step-file-type = .{ $extension } files: { $name }
# The summary after installing: the application is listed in Settings,
# under Installed apps.
step-listed = an entry in Installed apps
