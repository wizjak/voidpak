# voidpak (`vpak`)

[Español](README.es.md)

A tiny, deliberately unserious `pacman`-style wrapper around **XBPS** and
**xbps-src** for **Void Linux**.

> **This is not a serious project, and it is not a package manager.**
> `voidpak` has no database, no repositories, no dependency solver, and no
> transaction engine. `xbps-install`, `xbps-remove`, `xbps-query` and `xbps-src`
> still do 100% of the real work. `vpak` only translates pacman-ish flags,
> chooses `sudo`/`doas` for you, and speaks English or Spanish automatically.
> It is a hobby project, not affiliated with or endorsed by Void Linux. Use at
> your own risk.

The repository is called **voidpak**; the command is **`vpak`**.

## Features

- **Wrapper, not a replacement**: maps familiar `pacman`-style flags to native
  XBPS commands, keeping XBPS prompts, colors and progress bars intact.
- **`vpak --src`**: builds packages from `void-packages` with `xbps-src` and
  installs them from your local repo. It reads the template, handles
  `restricted=yes` and adds `hostdir/binpkgs/nonfree` automatically when needed.
  That is how something like **`vpak --src discord`** just works.
- **Smart auto sudo/doas**: never elevates for queries, skips elevation when
  you are already root, prefers `sudo` and falls back to `doas`, and only asks
  for privileges when an operation actually modifies the system.
- **Automatic English / Spanish**: the binary *and* the curl installer detect
  your locale and switch language on their own (with manual overrides).
- **Fast and tiny**: pure Rust standard library, zero dependencies, ~450 KB
  stripped release binary. The wrapper adds only a few milliseconds; XBPS does
  the same work it always did.
- **Quality-of-life extras**: animated loading bar for `xbps-query` operations,
  `--dry-run`, `--noconfirm`, `-q`/`--quiet`, `--art`/`--btw`, `--` end of
  options, and automatic help art.

## How fast is `vpak fastfetch`?

`vpak fastfetch` runs exactly the same XBPS transaction as
`sudo xbps-install -S fastfetch`, so the actual installation speed is identical.
The win is everything around it:

| | `vpak fastfetch` | `sudo xbps-install -S fastfetch` |
| --- | --- | --- |
| Keystrokes | 14 | 30 |
| Remembering `sudo` and flags | never | every time |
| Wrapper startup overhead | a few milliseconds (Rust, no deps) | none |
| Actual installation | XBPS | XBPS |

In short: it is as fast as XBPS because it *is* XBPS, with less typing and no
"did I forget `sudo`/`doas`?" moments. Read-only queries such as `vpak -Ss` or
`vpak -Q` also get a small animated loading bar while `xbps-query` runs.

## Install via curl

```sh
curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh
```

- **Void Linux only**: the installer checks `/etc/os-release` (`ID=void`) and
  refuses to run on anything else.
- **Automatic English / Spanish**: same detection order as `vpak`
  (`VPAK_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANGUAGE`, `LANG`). You can force a
  language with `--lang` or `VPAK_LANG`:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --lang es
  # or
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | VPAK_LANG=es sh
  ```

- **Rust missing? It asks.** If `cargo`/`rustc` are not installed, the script
  asks `[Y/n]` (or `[S/n]` in Spanish). If you accept, it installs the `cargo`
  package with `xbps-install -Sy cargo`, using smart auto `sudo`/`doas`. If you
  decline, it stops without touching anything.
- It downloads the source tarball from `main`, builds with
  `cargo build --release --locked`, and installs `vpak` to
  `/usr/local/bin/vpak`, elevating only when needed.
- Custom install directory and uninstall:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | INSTALL_DIR="$HOME/.local/bin" sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --uninstall
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --help
  ```

## Build and install manually

```sh
git clone https://github.com/wizjak/voidpak.git
cd voidpak
./install.sh
```

When run from a checkout, `install.sh` uses the local sources (no download) and
still checks that you are on Void and offers to install Rust/Cargo if missing.

- Custom directory: `INSTALL_DIR=/custom/path ./install.sh`
- Uninstall: `./install.sh --uninstall` (respects `INSTALL_DIR`)

## Usage

```sh
vpak fastfetch          # install a package (auto sudo/doas)
vpak -Syu               # upgrade the whole system
vpak -Ss wayland        # search repositories
vpak -R old-package     # remove a package
vpak --src discord      # build from void-packages and install
```

### XBPS equivalents

| `vpak` | Executed command | Root? |
| --- | --- | --- |
| `vpak <pkgs>` | `xbps-install -S <pkgs>` | Yes |
| `vpak -S <pkgs>` | `xbps-install -S <pkgs>` | Yes |
| `vpak -Syu` / `-Su` | `xbps-install -Su` | Yes |
| `vpak -Sy` | `xbps-install -S` | Yes |
| `vpak -Sw <pkgs>` | `xbps-install -SD <pkgs>` | Yes |
| `vpak -R <pkgs>` | `xbps-remove <pkgs>` | Yes |
| `vpak -Rs <pkgs>` / `-Rns <pkgs>` | `xbps-remove -R <pkgs>` | Yes |
| `vpak -Rdt` / `-Ro` | `xbps-remove -o` | Yes |
| `vpak -Sc` | `xbps-remove -O` | Yes |
| `vpak -Scc` | `xbps-remove -O -O` | Yes |
| `vpak --src <pkgs>` | `./xbps-src pkg <pkgs>` + `xbps-install --repository=...` | Yes (install step) |
| `vpak -Ss <term>` | `xbps-query -Rs <term>` | No |
| `vpak -Qs <term>` | `xbps-query -s <term>` | No |
| `vpak -Q` | `xbps-query -l` | No |
| `vpak -Qi <pkg>` | `xbps-query -S <pkg>` | No |
| `vpak -Si <pkg>` | `xbps-query -RS <pkg>` | No |
| `vpak -Ql <pkg>` | `xbps-query -f <pkg>` | No |
| `vpak -Qo <path>` | `xbps-query -o <path>` | No |
| `vpak -Qdt` | `xbps-query -O` | No |
| `vpak -h` / `--help` | Show `vpak` help | No |

Short flags can be combined or separated (`-Syu` == `-S -y -u`). Use `--` before
a package name starting with `-` (for example `vpak -- -pkg`).

### Extra options

- `--dry-run`: print the exact command (including `sudo`/`doas` if needed)
  without running it.
- `--noconfirm`: pass `-y` to `xbps-install` / `xbps-remove`.
- `-q`, `--quiet`: suppress the `vpak` status banner and query loading bar.
- `--lang <en|es>`: override the auto-detected language (also via
  `VPAK_LANG=en|es`).
- `--art`, `--btw`: print random ASCII art.
- `--`: end of options (for package names starting with `-`).

## `--src`: build from `void-packages`

`vpak --src <pkg>` is the "not in the repos, let's build it" button:

1. Finds a working `void-packages` checkout in `$VOID_PACKAGES_DIR`,
   `~/void-packages`, `~/src/void-packages`, `~/dev/void-packages`,
   `/opt/void-packages`, `/usr/src/void-packages`, or
   `/var/lib/void-packages`.
2. Reads `srcpkgs/<pkg>/template` and notices `restricted=yes` and
   `repository=nonfree` templates.
3. Builds with `./xbps-src pkg <pkg>`, passing `XBPS_ALLOW_RESTRICTED=yes` for
   that build when needed. It asks first unless you pass `--noconfirm` or
   `etc/conf` already allows restricted packages.
4. Installs from `<void-packages>/hostdir/binpkgs`, automatically adding
   `hostdir/binpkgs/nonfree` when required.

Example: Discord is `repository=nonfree` and `restricted=yes`. Instead of
editing `etc/conf`, exporting variables and adding local repositories by hand:

```sh
vpak --src discord
```

You still need a working `void-packages` checkout (clone it and run
`./xbps-src binary-bootstrap` once). `vpak` does not clone or bootstrap it for
you; it just handles the restricted/nonfree plumbing and then calls `xbps-src`
and `xbps-install` for you.

```sh
vpak --src --noconfirm google-chrome
vpak --src --dry-run discord   # show exactly what would run
```

`--src` can be combined with plain `-S`, `--dry-run`, `--noconfirm`, `-q` and
`--quiet`; it cannot be combined with `-R`, `-Q` or `-S` sub-flags (`-Ss`, `-Su`,
etc.).

## Smart auto sudo/doas

`vpak` decides whether and how to elevate:

- Already root? It runs the command directly, with no `sudo` or `doas`.
- Read-only queries (`-Q`, `-Ss`, `-Si`, `-Qi`, ...) never use an elevator.
- Mutating operations (`-S`, `-R`, the install step of `--src`) use `sudo` if it
  is in `PATH`, otherwise `doas`.
- Neither found? You get a clear bilingual error instead of a cryptic failure.
- `--dry-run` prints the final command, elevator included, so there are no
  surprises.

`install.sh` follows the same rules when installing Rust/Cargo and when copying
`vpak` into `/usr/local/bin` (or `$INSTALL_DIR`).

## Automatic English / Spanish

Both `vpak` and `install.sh` detect the language from `VPAK_LANG`, `LC_ALL`,
`LC_MESSAGES`, `LANGUAGE` and `LANG`. The first non-empty value that is not
`C` or `POSIX` wins: anything starting with `es` selects Spanish, otherwise
English. Override it with `--lang en|es`, `VPAK_LANG=en|es`, or for the
installer `curl ... | sh -s -- --lang es`.

Help, errors, prompts, the query spinner and installer messages are all
translated. Documentation lives in [README.md](README.md) and
[README.es.md](README.es.md).

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

MIT. See [LICENSE](LICENSE).
