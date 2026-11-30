# B0016 — Two threads using the Windows clipboard at once corrupt the heap

| Field | Value |
|---|---|
| ID | B0016 |
| Status | Fixed |
| Severity | High |
| Milestone | M26 |
| Found on | 2026-11-28 |
| Platform | Windows |

## Summary

The test process stopped with `STATUS_HEAP_CORRUPTION` when two tests used the system clipboard at the same time, on two threads.

## Steps to reproduce

1. Run both ignored clipboard tests together: `cargo test -p dovetail-desktop --lib -- --ignored clipboard`.

## Expected

Both tests pass, or one fails because the other changed the clipboard.

## Actual

```text
process didn't exit successfully: ... (exit code: 0xc0000374, STATUS_HEAP_CORRUPTION)
```

## Notes

`WindowsClipboard` opens the clipboard with no window (`OpenClipboard(NULL)`), which opens it for the whole task. Windows then lets a second thread of the same process use the clipboard while the first has it open, so one thread could close it while the other was putting memory on it, and the memory could be freed twice.

An application uses the clipboard from its UI thread only, so it has not been seen outside tests. It was found when M26 added HTML and RTF, and a second test that uses the real clipboard.

## Fix

Fixed on 2026-11-28, on the M26 branch:

- `Open`, which holds the clipboard open, also holds a lock for the whole process, so only one thread has it open at a time.
- The two tests that use the real clipboard take turns, so neither reads what the other wrote.

`cargo test -p dovetail-desktop --lib -- --ignored clipboard` runs both, three times in a row, without the crash.
