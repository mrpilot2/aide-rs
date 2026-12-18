# The user interface owns the settings while the application runs

The native side reads the settings files once and hands them over at the start. After that the user interface holds the only current copy and sends every change back to be written. Reading a setting is therefore immediate, as with `QSettings`, instead of an asynchronous call in every view.

This works because aIDE has one window. If the files are changed from outside while the application runs, the change is not noticed and may be overwritten.
