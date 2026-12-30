# Changelog

## Unreleased

### Fixed

- Restoring an unresponsive saved folder no longer holds up the window or the other pane. A selected folder that fails its check or misses the two-second deadline opens at Home.
- Inactive tabs retain their saved paths. A late check cannot redirect a tab after you navigate elsewhere.
- Directory write-access checks now run in the background. Results for an old location are ignored.

### Tests

- Added a local SSHFS regression test for startup, independent panes and saved tabs during a stall.
