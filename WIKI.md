# Gungnir FM session recovery

## Why a tab opened at Home

When Gungnir FM restores a session, each pane starts listing its selected saved directory in the background. Recovery applies to local paths and to local `gungnir:///` and `gungnir://localhost/` folders served by the live backend. You can use a healthy pane while another pane waits. Other tabs keep their saved paths until you select them.

If the selected directory is missing, inaccessible or still unresponsive after two seconds, that tab opens at Home. Gungnir explains why and saves the new location. A tab you leave during the check keeps its path for the next selection. If the check cannot start, the tab shows an error and retains its path.

The two-second limit covers the first listing result, including a successful empty listing. Once the first batch arrives, a slow remainder cannot trigger startup fallback. If you leave a tab and select it again, only the new load can trigger recovery. Checking metadata alone cannot establish that a directory is readable. It does not cancel a blocked kernel call or set a deadline for file transfers.

## Launch with a path

A valid path or URI replaces saved tabs for that launch. If every argument is invalid, FM restores the saved session. An invalid second argument leaves the saved split view preference in effect. A valid but inaccessible path reports an error in its pane.

An empty argument such as `gungnir-fm ''` restores the saved session. With `gungnir-fm /tmp ''`, FM opens `/tmp` and keeps your split view preference. Use `gungnir-fm .` to open the working directory.

## Reopen a remote folder

1. To start in a known local folder, run `gungnir-fm "$HOME"`. An explicit path replaces the saved tabs and keeps your display preferences. File detection runs in the background. A timeout or access failure leaves an explicit path in place and reports the error.
2. Check that the SSHFS service is connected. From a local directory, run `findmnt -rnC -t fuse.sshfs -o TARGET,FSTYPE`. A listed mount may still be unresponsive.
3. If the connection is down, pause transfers and check for pending writes. If a normal unmount reports that the mount is busy, let open files close before restarting the service that owns it. Confirm the remote folder is available before saving files there. An empty local mount point can look like an empty remote folder.
4. Navigate back to the remote folder. Check the destination of any interrupted transfer before retrying it.

## Optional SSHFS transport

The helper runs alongside OpenSSH and requires Node.js, SSHFS and SFTP version 3. Use it when starting a new mount. Keep your existing SSH options and add the following SSHFS options, replacing the path with the absolute path to the executable.

```sh
-o reconnect,ssh_command=/absolute/path/to/scripts/sshfs-transport
```

If a read or metadata request goes unanswered for 45 seconds, the helper can close the SSH connection so SSHFS reconnects on the next request. The blocked read can return an I/O error. Reopen the file or refresh the folder after reconnection.

The helper defers recovery while it sees an open writer, an outstanding mutation or an incomplete packet. Unknown operations disable automatic recovery for that connection. A frozen SSHFS process or a stalled write can still require manual recovery. Check pending transfers before restarting the service.

Run `node scripts/test-sshfs-guard.cjs` to check the deadline, packet boundaries and write protection without mounting a filesystem. Run `scripts/test-sshfs-transport` with FUSE access to run those checks and exercise a disposable writable mount with the production relay. The test uses a local SFTP server, shortens the deadline and verifies fresh reads, subsequent writes and protection of an open writer. Set `SFTP_SERVER` if needed.

## Reproduce a stalled restore locally

Build the release binary with `cargo build --release --locked -p gungnir-fm`, then run `bash scripts/test-stalled-restore` from the repository root. The test uses Xvfb, xdotool, jq, SSHFS, FUSE 3 and OpenSSH's SFTP server. The empty and first-only scenarios run without FUSE. Set `SFTP_SERVER` if the server executable is outside its default location.

The test uses a temporary home and a local read-only fixture. It checks empty launch arguments, frozen mounts, explicit paths, directory access errors, failed navigation during recovery and saved tabs after fallback. It does not need a remote login.
