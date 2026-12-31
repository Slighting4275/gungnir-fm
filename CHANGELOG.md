# Changelog

## Unreleased

### Fixed

- Empty launch arguments are ignored. They no longer replace saved tabs with the working directory or open a second pane.
- Invalid launch arguments no longer replace saved tabs or open a second pane. Relative paths retain their original spelling for symlink resolution.
- Opening a file or folder from the command line no longer blocks window creation on a stalled filesystem.
- Session recovery checks directory listing results, including for live local Gungnir paths. It explains fallback, rejects stale replies and survives failed navigation.
- A failed directory read now reports an error instead of showing an empty folder.
- Restoring an unresponsive saved folder no longer holds up the window or the other pane. A selected folder that fails its check or misses the two-second deadline opens at Home.
- Inactive tabs retain their saved paths. A late check cannot redirect a tab after you navigate elsewhere.
- Directory write-access checks now run in the background. Results for an old location are ignored.

### Development

- Centralized tab recovery, launch argument resolution and startup deadlines. A tab accepts results only for its current load.
- Moved SFTP request tracking into a guard shared by the SSHFS relay and its tests. The fixture now starts the production relay directly.

### Added

- Added an optional SSHFS transport helper that reconnects after a stalled SFTP read when it can rule out pending writes and open writers.

### Tests

- Added deterministic checks for the 45-second read deadline, partial SFTP packets, out-of-order replies, failed writes and unknown requests.
- Added GUI checks for empty launch arguments and local SSHFS tests for reconnection and write protection. GitHub Actions runs the mount tests when FUSE is available.
- Added SSHFS regression tests for startup, failed navigation, directory access and saved tabs during a stall.
