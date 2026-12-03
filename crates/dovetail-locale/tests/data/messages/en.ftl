# Messages for the tests of messages.rs.
hello = Hello, { $name }!
save = Save
    .tooltip = Save the document
files = { $count ->
    [0] No files
    [one] One file
   *[other] { $count } files
}
kind = { $kind ->
    [pcb] A board
   *[other] A document
}
