# Updates

[Español](es/actualizaciones.md)

When there is a new version, the desktop says so in a floating notice. To check by hand, use
**Help › Updates** or **Settings › Updates**. The CLI and desktop run the checks.
The daemon stays offline.

## What is checked

| Piece | Who checks it | Where its latest version comes from |
|---|---|---|
| Core (`meltemi`, `meltemid` and the two adapters) | the CLI and the desktop | the manifest of the IDE's latest release |
| Desktop | the desktop | the same manifest |
| Diagrams CLI (`mdg`) | both, when `mdg` is on your `PATH` | the `latest` tag of `@meltemi/diagrams-cli` on npm |

The website, the documentation, the hosted MCP, the editor extension and the agent store plugins
update by themselves, so they are only named as up to date.

A piece inside a Forge bundle is updated with its bundle and is never offered on its own. A build
from source (a `target/debug` or `target/release` folder) is named and never offered.

## What is sent

A check makes at most two requests, each an unauthenticated HTTPS `GET` of a public address:

```
https://github.com/askenaz-dev/meltemi/releases/latest/download/release-manifest.json
https://registry.npmjs.org/@meltemi/diagrams-cli/latest
```

The second is made only if `mdg` is installed. Both go through the `curl` your system ships
(`System32\curl.exe` on Windows), with `curl`'s own default user agent. Meltemi adds nothing:
no installed version, no machine name, no account and no header of its own. GitHub and npm see
your IP address, as with any download.

When you choose to update, the files come from the same release the check named: the asset, its
`SHA256SUMS` and, if `gh` is installed, `attestation.sigstore.json`.

## When it is checked

- **The desktop** checks when it opens and while it stays open, at most once a day. It remembers the last answer in
  `updates.json`, in Meltemi's data folder, and compares it with what is installed now, so the
  notice does not come back after you update.
- **`meltemi update` and "Check now"** in Settings always ask, because you asked.
- **"Later"** in the notice puts it away. The status bar keeps **New version** at hand while
  there is one to apply, and the notice does not open on its own again until a different
  version is published.
- **Left alone**, the notice goes away at the end of its life like any other notice, and that
  counts as "Later". While an update runs, and until you have read its result, it stays.

## Prepare the installer on exit

For standalone Windows MSI and macOS DMG installations, you can enable
**Download and open the IDE installer on exit**. It is off by default.
When you close Meltemi after a newer version is detected, it checks for live sessions,
unsaved edits and drafts. If the workspace is idle, it downloads and verifies the
desktop installer. Complete installation in the system window. Forge bundles update
as a unit.

## Turning it off

In **Settings › Updates**, clear **Automatically check for updates on startup**.
This also turns off installer preparation on exit.

For every client at once, in your `config.toml`:

```toml
[updates]
check = false
```

With it, the desktop shows the switch off and says why. A check you ask for still runs.

To use a mirror, set `MELTEMI_BASE_URL` (the same variable the installers read) and
`MELTEMI_NPM_REGISTRY`.

## From the terminal

```
meltemi update --check
meltemi update
meltemi update --yes
```

- `--check` lists each piece with its installed and latest version and changes nothing.
- Without `--check`, it lists, asks and applies what Meltemi can apply. Without a terminal it
  needs `--yes`.
- `--json` prints the same report as data.

| Exit code | Meaning |
|---|---|
| `0` | everything is up to date, or everything asked for was applied |
| `16` | `--check` found a newer version |
| `13` | nothing was confirmed, or live sessions held the core back |
| `1` | a piece could not be updated |

## How each installation is updated

| Installed with | What "Update" does |
|---|---|
| `install.ps1`, `install.sh` or the core archive | replaces the binaries in their folder |
| The MSI | downloads and verifies the MSI, opens it and closes Meltemi |
| The DMG | downloads and verifies the DMG and opens it; drag Meltemi to Applications |
| The deb | downloads and verifies it, and shows the `sudo apt install` command |
| npm (`mdg`) | runs `npm install --global @meltemi/diagrams-cli@<version>` |
| Homebrew, Scoop or winget | shows that manager's command and touches nothing |
| A Forge bundle | nothing for now: the bundle updates as a whole |
| Anything else | shows the releases page |

Updating the core stops the daemon, and that ends its live sessions. Meltemi names them and waits
for you to confirm; `--yes` is not enough. If replacing a binary fails part way, the ones already
replaced are put back.

## How downloads are verified

- Every file is checked against the `SHA256SUMS` of the release it came from before it is opened,
  installed or unpacked. If it does not match, it is deleted and nothing is opened.
- If `gh` is installed, the release's attestation is verified too, without needing a `gh` login.
  If it does not verify, the file is refused the same way.
- The MSI and the DMG are not signed by Windows or Apple yet, so the system may warn when they
  open, as it does when you download them yourself. See [Downloads and verification](release.md).
