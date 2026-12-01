# The main window's own cards over the terminal area: the reconnecting card
# and the daemon's product announcement. Host names and the announcement's
# title and body come from the user and the daemon.

# The card over a dropped connection; $host is the device's name.
window-reconnecting = Reconnecting to { $host }
window-reconnect-now = Reconnect now
# The same card while the device is being removed on purpose.
window-removing = Removing { $host }
window-device-being-removed = It is being removed.
# The announcement's caption; $version is the Sheprd release it is about.
window-announcement = Sheprd { $version }
window-announcement-preview = Sheprd { $version } · preview
window-dismiss = Dismiss
# $error is why the daemon could not mark the announcement seen.
window-dismiss-announcement-failed = Dismiss announcement: { $error }

window-create-title = Create window
window-create-description = Enter a title for the new window, or leave it blank for the default title.
window-create-confirm = Create
window-rename-title = Rename window
window-rename-description = This name appears in the native window title.
window-rename-name = Window name
window-rename-placeholder = Enter a window name
window-rename-invalid = Enter a non-empty name of at most { $max } UTF-8 bytes without control characters.
window-rename-save = Save
window-destroy-title = Destroy window
window-destroy-description = Destroy Window { $id } and move its { $spaces } Spaces back to the main window?
window-destroy-failed = This window could not be destroyed. It may already have been removed.
window-destroy-confirm = Destroy
window-dialog-cancel = Cancel
