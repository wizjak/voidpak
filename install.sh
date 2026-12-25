#!/bin/sh
# voidpak (vpak) installer for Void Linux.
# Works both from a local checkout (./install.sh) and piped from curl:
#   curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh
set -eu

REPO="wizjak/voidpak"
DEFAULT_REF="main"
TARBALL_URL="${VPAK_TARBALL_URL:-https://github.com/${REPO}/archive/refs/heads/${DEFAULT_REF}.tar.gz}"

INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
TARGET="${INSTALL_DIR}/vpak"
LANG_CODE="en"
MODE="install"
TMP_DIR=""
SRC_DIR=""

detect_lang() {
    for loc in "${VPAK_LANG:-}" "${LC_ALL:-}" "${LC_MESSAGES:-}" "${LANGUAGE:-}" "${LANG:-}"; do
        [ -n "$loc" ] || continue
        case "$loc" in
            C|POSIX) continue ;;
        esac
        first=${loc%%:*}
        case "$first" in
            es|es_*|es-*) LANG_CODE="es" ;;
            *) LANG_CODE="en" ;;
        esac
        return 0
    done
    LANG_CODE="en"
}

msg() {
    key=$1
    shift || true
    if [ "$LANG_CODE" = "es" ]; then
        case "$key" in
            void_only) echo "error: vpak (voidpak) solo funciona en Void Linux (detectado: ${1:-desconocido})." ;;
            no_os_release) echo "error: no se pudo detectar la distro (/etc/os-release no existe). vpak solo funciona en Void Linux." ;;
            rust_prompt1) echo "Rust/Cargo no está instalado." ;;
            rust_prompt2) echo "¿Lo instalo ahora con 'xbps-install -Sy cargo'? [S/n]" ;;
            rust_installing) echo "==> Instalando Rust/Cargo vía XBPS..." ;;
            rust_install_failed) echo "error: no se pudo instalar Rust/Cargo vía XBPS." ;;
            rust_cancelled) echo "error: instalación cancelada; se necesita Rust/Cargo para compilar vpak." ;;
            rust_still_missing) echo "error: cargo/rustc sigue sin aparecer en PATH. Abre una shell nueva o revisa tu PATH." ;;
            no_xbps) echo "error: no se encontró xbps-install; esto no parece un Void Linux funcional." ;;
            downloading) echo "==> Descargando el código desde GitHub..." ;;
            no_downloader) echo "error: no hay curl ni wget disponibles para descargar el código." ;;
            download_failed) echo "error: no se pudo descargar el código desde $1" ;;
            extract_failed) echo "error: no se pudo extraer el código descargado." ;;
            tmp_failed) echo "error: no se pudo crear un directorio temporal." ;;
            building) echo "==> Compilando vpak (release)..." ;;
            build_failed) echo "error: falló la compilación con cargo." ;;
            no_bin) echo "error: no se encontró el binario compilado en $1" ;;
            no_priv) echo "error: se necesitan privilegios para instalar en $1 y no se encontró ni sudo ni doas" ;;
            installing) echo "==> Instalando vpak en $1..." ;;
            installed) echo "==> Instalación completada: $1" ;;
            path_warn1) echo "aviso: vpak se instaló en $1, pero $2 no está en tu PATH." ;;
            path_warn2) echo "         Agrega: export PATH=\"$1:\$PATH\"" ;;
            uninstalling) echo "==> Desinstalando $1..." ;;
            uninstalled) echo "==> vpak desinstalado." ;;
            not_installed) echo "==> vpak no está instalado en $1." ;;
            unknown_arg) echo "error: argumento desconocido: $1" ;;
            missing_lang) echo "error: falta el valor para --lang (usa 'en' o 'es')" ;;
            invalid_lang) echo "error: idioma no soportado '$1' (usa 'en' o 'es')" ;;
        esac
    else
        case "$key" in
            void_only) echo "error: vpak (voidpak) only supports Void Linux (detected: ${1:-unknown})." ;;
            no_os_release) echo "error: cannot detect the distribution (/etc/os-release not found). vpak only supports Void Linux." ;;
            rust_prompt1) echo "Rust/Cargo is not installed." ;;
            rust_prompt2) echo "Install it now with 'xbps-install -Sy cargo'? [Y/n]" ;;
            rust_installing) echo "==> Installing Rust/Cargo via XBPS..." ;;
            rust_install_failed) echo "error: failed to install Rust/Cargo via XBPS." ;;
            rust_cancelled) echo "error: installation cancelled; Rust/Cargo is required to build vpak." ;;
            rust_still_missing) echo "error: cargo/rustc still not found in PATH. Open a new shell or check your PATH." ;;
            no_xbps) echo "error: xbps-install not found; this does not look like a working Void Linux system." ;;
            downloading) echo "==> Downloading source from GitHub..." ;;
            no_downloader) echo "error: neither curl nor wget is available to download the source." ;;
            download_failed) echo "error: failed to download source from $1" ;;
            extract_failed) echo "error: failed to extract the downloaded source." ;;
            tmp_failed) echo "error: failed to create a temporary directory." ;;
            building) echo "==> Building vpak (release)..." ;;
            build_failed) echo "error: cargo build failed." ;;
            no_bin) echo "error: compiled binary not found at $1" ;;
            no_priv) echo "error: root privileges are required to install to $1, and neither sudo nor doas was found" ;;
            installing) echo "==> Installing vpak to $1..." ;;
            installed) echo "==> Installation complete: $1" ;;
            path_warn1) echo "warning: vpak was installed to $1, but $2 is not in your PATH." ;;
            path_warn2) echo "         Add: export PATH=\"$1:\$PATH\"" ;;
            uninstalling) echo "==> Uninstalling $1..." ;;
            uninstalled) echo "==> vpak uninstalled." ;;
            not_installed) echo "==> vpak is not installed at $1." ;;
            unknown_arg) echo "error: unknown argument: $1" ;;
            missing_lang) echo "error: missing value for --lang (use 'en' or 'es')" ;;
            invalid_lang) echo "error: unsupported language '$1' (use 'en' or 'es')" ;;
        esac
    fi
}

print_help() {
    if [ "$LANG_CODE" = "es" ]; then
        cat <<'EOF'
Instalador de voidpak (vpak) para Void Linux

Uso:
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh
  ./install.sh

Opciones:
  --uninstall     Desinstala vpak de $INSTALL_DIR (/usr/local/bin por defecto)
  --lang en|es    Fuerza el idioma (también VPAK_LANG=en|es)
  -h, --help      Muestra esta ayuda

Variables:
  INSTALL_DIR     Directorio de instalación (por defecto /usr/local/bin)
  VPAK_LANG       Fuerza el idioma (en|es)

Si cargo/rustc no están instalados, el instalador te preguntará si quiere
instalarlos con 'xbps-install -Sy cargo'. Usa sudo o doas automáticamente.
EOF
    else
        cat <<'EOF'
voidpak (vpak) installer for Void Linux

Usage:
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh
  ./install.sh

Options:
  --uninstall     Uninstall vpak from $INSTALL_DIR (/usr/local/bin by default)
  --lang en|es    Force the language (also VPAK_LANG=en|es)
  -h, --help      Show this help

Environment:
  INSTALL_DIR     Installation directory (default /usr/local/bin)
  VPAK_LANG       Force the language (en|es)

If cargo/rustc are missing, the installer asks whether it should install them
with 'xbps-install -Sy cargo'. It uses sudo or doas automatically.
EOF
    fi
}

cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR" 2>/dev/null || true
    fi
}
trap cleanup 0

run_privileged() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    elif command -v doas >/dev/null 2>&1; then
        doas "$@"
    else
        msg no_priv "$INSTALL_DIR" >&2
        exit 1
    fi
}

check_void() {
    if [ ! -r /etc/os-release ]; then
        msg no_os_release >&2
        exit 1
    fi
    distro_id=""
    while IFS='=' read -r key value; do
        [ "$key" = "ID" ] || continue
        value=${value#\"}
        value=${value%\"}
        value=${value#\'}
        value=${value%\'}
        distro_id=$value
    done < /etc/os-release
    if [ "$distro_id" != "void" ]; then
        msg void_only "${distro_id:-unknown}" >&2
        exit 1
    fi
}

locate_local_source() {
    if [ -n "${0:-}" ] && [ -f "$0" ]; then
        dir=$(CDPATH= cd -- "$(dirname -- "$0")" 2>/dev/null && pwd) || dir=""
        if [ -n "$dir" ] && [ -f "$dir/Cargo.toml" ] && [ -f "$dir/src/main.rs" ]; then
            SRC_DIR="$dir"
            return 0
        fi
    fi
    if [ -f "./Cargo.toml" ] && [ -f "./src/main.rs" ]; then
        SRC_DIR=$(pwd)
        return 0
    fi
    return 1
}

download_source() {
    TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/vpak-install.XXXXXX") || {
        msg tmp_failed >&2
        exit 1
    }
    tarball="$TMP_DIR/vpak.tar.gz"
    msg downloading
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$TARBALL_URL" -o "$tarball" || {
            msg download_failed "$TARBALL_URL" >&2
            exit 1
        }
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$tarball" "$TARBALL_URL" || {
            msg download_failed "$TARBALL_URL" >&2
            exit 1
        }
    else
        msg no_downloader >&2
        exit 1
    fi
    mkdir -p "$TMP_DIR/src"
    tar -xzf "$tarball" -C "$TMP_DIR/src" --strip-components=1 || {
        msg extract_failed >&2
        exit 1
    }
    if [ ! -f "$TMP_DIR/src/Cargo.toml" ] || [ ! -f "$TMP_DIR/src/src/main.rs" ]; then
        msg extract_failed >&2
        exit 1
    fi
    SRC_DIR="$TMP_DIR/src"
}

ask_yes_no() {
    answer="q"
    if [ -t 0 ]; then
        IFS= read -r answer || answer="q"
    elif (exec < /dev/tty) 2>/dev/null; then
        IFS= read -r answer < /dev/tty 2>/dev/null || answer="q"
    else
        return 1
    fi
    case "$answer" in
        ""|y|Y|yes|YES|Yes|s|S|si|SI|Si|sí|SÍ|Sí) return 0 ;;
        *) return 1 ;;
    esac
}

ensure_rust() {
    if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
        return 0
    fi
    if ! command -v xbps-install >/dev/null 2>&1; then
        msg no_xbps >&2
        exit 1
    fi
    msg rust_prompt1
    msg rust_prompt2
    if ! ask_yes_no; then
        msg rust_cancelled >&2
        exit 1
    fi
    msg rust_installing
    if ! run_privileged xbps-install -Sy cargo; then
        msg rust_install_failed >&2
        exit 1
    fi
    hash -r 2>/dev/null || true
    if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
        msg rust_still_missing >&2
        exit 1
    fi
}

detect_lang

while [ $# -gt 0 ]; do
    case "$1" in
        --uninstall) MODE="uninstall" ;;
        -h|--help) MODE="help" ;;
        --lang)
            if [ $# -lt 2 ]; then
                msg missing_lang >&2
                exit 2
            fi
            case "$2" in
                en|es) LANG_CODE="$2" ;;
                *)
                    msg invalid_lang "$2" >&2
                    exit 2
                    ;;
            esac
            shift
            ;;
        --lang=en|--lang=es) LANG_CODE="${1#--lang=}" ;;
        --lang=*)
            msg invalid_lang "${1#--lang=}" >&2
            exit 2
            ;;
        *)
            msg unknown_arg "$1" >&2
            exit 2
            ;;
    esac
    shift
done

if [ "$MODE" = "help" ]; then
    print_help
    exit 0
fi

check_void

if [ "$MODE" = "uninstall" ]; then
    if [ -e "$TARGET" ]; then
        msg uninstalling "$TARGET"
        if [ -w "$(dirname -- "$TARGET")" ]; then
            rm -f "$TARGET"
        else
            run_privileged rm -f "$TARGET"
        fi
        msg uninstalled
    else
        msg not_installed "$TARGET"
    fi
    exit 0
fi

if ! locate_local_source; then
    download_source
fi

ensure_rust

msg building
if ! (cd "$SRC_DIR" && cargo build --release --locked); then
    msg build_failed >&2
    exit 1
fi

BIN="${SRC_DIR}/target/release/vpak"
if [ ! -x "$BIN" ]; then
    msg no_bin "$BIN" >&2
    exit 1
fi

msg installing "$TARGET"
if [ -d "$INSTALL_DIR" ] && [ -w "$INSTALL_DIR" ]; then
    install -m 755 "$BIN" "$TARGET"
elif [ ! -e "$INSTALL_DIR" ] && [ -w "$(dirname -- "$INSTALL_DIR")" ]; then
    mkdir -p "$INSTALL_DIR"
    install -m 755 "$BIN" "$TARGET"
else
    run_privileged install -d -m 755 "$INSTALL_DIR"
    run_privileged install -m 755 "$BIN" "$TARGET"
fi

hash -r 2>/dev/null || true
if command -v vpak >/dev/null 2>&1; then
    msg installed "$(command -v vpak)"
    vpak --version
else
    msg path_warn1 "$TARGET" "$INSTALL_DIR" >&2
    msg path_warn2 "$INSTALL_DIR" >&2
    exit 1
fi
