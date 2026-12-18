# Log

The **Log** tool window shows the application's log while it runs: what the
application did, and the warnings and errors it ran into. It helps you find
out what went wrong without opening the log file.

## Open the Log

Click the **Log** button on a tool window bar, usually the bottom one, or
use the **Log** action. You find the action on the **Keymap** page of the
Settings dialog under **Main Menu**, **Window**, **Tool Windows**, where you
can also give it a shortcut.

## What the Log shows

Each row is one log record, with these columns:

- **Time**: when the record was written.
- **Level**: how important it is, from **Trace** and **Debug** (details for
  developers) through **Info** to **Warning**, **Error** and **Critical**.
- **Logger**: the part of the application that wrote it.
- **Message**: what happened.

The Log shows every record written since the application started, also those
written before you opened it, and adds new records as they are written. It
keeps the last 10,000 records; older ones are dropped. Records from earlier
sessions are only in the log file.

## Filter by level

Choose a level in the **Level** list to see only records of that level and
above. For example, **Warning** shows warnings, errors and critical records.
Choose **Trace** to see everything again. The filter changes only what you
see; no records are lost.

## Follow new records

While **Auto-scroll** is selected, the Log scrolls to each new record as it
arrives. To study older records in peace, scroll up: auto-scroll turns off by
itself, and the rows stay where they are. Scroll back to the end, or select
**Auto-scroll** again, to follow new records once more.
