# Gungnir FM session recovery

## Why a tab opened at Home

When Gungnir FM restores a session, each pane checks its selected saved directory in the background. You can use a healthy pane while another pane waits. Other tabs keep their saved paths until you select them.

If the selected directory is missing, inaccessible or still unresponsive after two seconds, that tab opens at Home. Gungnir saves the new location. A tab you leave during the check keeps its path for the next selection. If the check cannot start, the tab shows an error and retains its path.

The two-second limit applies to the saved directory check. It does not cancel a blocked kernel call or set a deadline for file transfers.

## Reopen a remote folder

1. To start in a known local folder, run `gungnir-fm "$HOME"`. An explicit path replaces the saved tabs for that launch and keeps your display preferences.
2. Check that the SSHFS service is connected. From a local directory, run `findmnt -rnC -t fuse.sshfs -o TARGET,FSTYPE`. A listed mount may still be unresponsive.
3. If the connection is down, check for pending writes before restarting the service that owns the mount. Confirm the remote folder is available before saving files there. An empty local mount point can look like an empty remote folder.
4. Navigate back to the remote folder. Check the destination of any interrupted transfer before retrying it.

## Reproduce a stalled restore locally

Build the release binary with `cargo build --release --locked -p gungnir-fm`, then run `bash scripts/test-stalled-restore` from the repository root. The test uses Xvfb, xdotool, SSHFS, FUSE 3 and OpenSSH's SFTP server. Set `SFTP_SERVER` if the server executable is outside its default location.

The test uses a temporary home and a local read-only fixture. It stalls the mount, checks the window and the healthy pane, and verifies the saved tabs after fallback. It does not need a remote login.
