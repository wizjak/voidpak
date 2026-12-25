# voidpak (`vpak`)

[English](README.md)

Un wrapper diminuto y deliberadamente poco serio estilo `pacman` sobre **XBPS**
y **xbps-src** para **Void Linux**.

> **Esto no es un proyecto serio y no es un gestor de paquetes.**
> `voidpak` no tiene base de datos, ni repositorios, ni resolvedor de
> dependencias, ni motor de transacciones. `xbps-install`, `xbps-remove`,
> `xbps-query` y `xbps-src` siguen haciendo el 100% del trabajo real. `vpak`
> solo traduce banderas estilo pacman, elige `sudo`/`doas` por ti y habla
> inglés o español automáticamente. Es un proyecto de hobby, no está afiliado
> ni respaldado por Void Linux. Úsalo bajo tu propio riesgo.

El repositorio se llama **voidpak**; el comando es **`vpak`**.

## Características

- **Wrapper, no un reemplazo**: traduce banderas familiares de `pacman` a
  comandos nativos de XBPS, conservando los prompts, colores y barras de
  progreso de XBPS.
- **`vpak --src`**: compila paquetes de `void-packages` con `xbps-src` y los
  instala desde tu repositorio local. Lee la plantilla, maneja `restricted=yes`
  y agrega `hostdir/binpkgs/nonfree` automáticamente cuando hace falta. Así es
  como **`vpak --src discord`** funciona sin drama.
- **Auto sudo/doas inteligente**: nunca eleva permisos para consultas, no usa
  elevador si ya eres root, prefiere `sudo` y recurre a `doas`, y solo pide
  privilegios cuando la operación realmente modifica el sistema.
- **Inglés y español automáticos**: tanto el binario como el instalador de curl
  detectan tu locale y cambian de idioma solos (con overrides manuales).
- **Rápido y diminuto**: solo la biblioteca estándar de Rust, cero
  dependencias, binario release de ~450 KB sin símbolos. El wrapper suma apenas
  unos milisegundos; XBPS hace el mismo trabajo de siempre.
- **Extras de calidad de vida**: barra de carga animada para operaciones
  `xbps-query`, `--dry-run`, `--noconfirm`, `-q`/`--quiet`, `--art`/`--btw`,
  `--` para fin de opciones y arte ASCII aleatorio en la ayuda.

## ¿Qué tan rápido es `vpak fastfetch`?

`vpak fastfetch` ejecuta exactamente la misma transacción de XBPS que
`sudo xbps-install -S fastfetch`, así que la velocidad de instalación es la
misma. La ganancia está en todo lo que la rodea:

| | `vpak fastfetch` | `sudo xbps-install -S fastfetch` |
| --- | --- | --- |
| Pulsaciones de teclado | 14 | 30 |
| Recordar `sudo` y banderas | nunca | cada vez |
| Overhead de arranque del wrapper | unos milisegundos (Rust, sin deps) | ninguno |
| Instalación real | XBPS | XBPS |

En resumen: es igual de rápido que XBPS porque *es* XBPS, con menos tecleo y sin
momentos de "¿me olvidé de `sudo`/`doas`?". Las consultas de solo lectura como
`vpak -Ss` o `vpak -Q` además muestran una pequeña barra de carga animada
mientras corre `xbps-query`.

## Instalación por curl

```sh
curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh
```

- **Solo Void Linux**: el instalador revisa `/etc/os-release` (`ID=void`) y se
  niega a correr en cualquier otra distro.
- **Inglés y español automáticos**: mismo orden de detección que `vpak`
  (`VPAK_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANGUAGE`, `LANG`). Puedes forzar el
  idioma con `--lang` o `VPAK_LANG`:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --lang es
  # o
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | VPAK_LANG=es sh
  ```

- **¿Falta Rust? Te pregunta.** Si `cargo`/`rustc` no están instalados, el
  script pregunta `[S/n]` (o `[Y/n]` en inglés). Si aceptas, instala el paquete
  `cargo` con `xbps-install -Sy cargo`, usando auto `sudo`/`doas` inteligente.
  Si rechazas, se detiene sin tocar nada.
- Descarga el tarball del código desde `main`, compila con
  `cargo build --release --locked` e instala `vpak` en `/usr/local/bin/vpak`,
  elevando permisos solo si hace falta.
- Directorio de instalación personalizado y desinstalación:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | INSTALL_DIR="$HOME/.local/bin" sh
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --uninstall
  curl -fsSL https://raw.githubusercontent.com/wizjak/voidpak/main/install.sh | sh -s -- --help
  ```

## Compilar e instalar manualmente

```sh
git clone https://github.com/wizjak/voidpak.git
cd voidpak
./install.sh
```

Cuando se ejecuta desde un checkout, `install.sh` usa el código local (sin
descargar nada) y también verifica que estés en Void y ofrece instalar
Rust/Cargo si falta.

- Directorio personalizado: `INSTALL_DIR=/ruta/personalizada ./install.sh`
- Desinstalar: `./install.sh --uninstall` (respeta `INSTALL_DIR`)

## Uso

```sh
vpak fastfetch           # instala un paquete (auto sudo/doas)
vpak -Syu                # actualiza todo el sistema
vpak -Ss wayland         # busca en los repositorios
vpak -R paquete-viejo    # desinstala un paquete
vpak --src discord       # compila desde void-packages e instala
```

### Equivalencias XBPS

| `vpak` | Comando ejecutado | ¿Root? |
| --- | --- | --- |
| `vpak <pkgs>` | `xbps-install -S <pkgs>` | Sí |
| `vpak -S <pkgs>` | `xbps-install -S <pkgs>` | Sí |
| `vpak -Syu` / `-Su` | `xbps-install -Su` | Sí |
| `vpak -Sy` | `xbps-install -S` | Sí |
| `vpak -Sw <pkgs>` | `xbps-install -SD <pkgs>` | Sí |
| `vpak -R <pkgs>` | `xbps-remove <pkgs>` | Sí |
| `vpak -Rs <pkgs>` / `-Rns <pkgs>` | `xbps-remove -R <pkgs>` | Sí |
| `vpak -Rdt` / `-Ro` | `xbps-remove -o` | Sí |
| `vpak -Sc` | `xbps-remove -O` | Sí |
| `vpak -Scc` | `xbps-remove -O -O` | Sí |
| `vpak --src <pkgs>` | `./xbps-src pkg <pkgs>` + `xbps-install --repository=...` | Sí (paso de instalación) |
| `vpak -Ss <término>` | `xbps-query -Rs <término>` | No |
| `vpak -Qs <término>` | `xbps-query -s <término>` | No |
| `vpak -Q` | `xbps-query -l` | No |
| `vpak -Qi <pkg>` | `xbps-query -S <pkg>` | No |
| `vpak -Si <pkg>` | `xbps-query -RS <pkg>` | No |
| `vpak -Ql <pkg>` | `xbps-query -f <pkg>` | No |
| `vpak -Qo <ruta>` | `xbps-query -o <ruta>` | No |
| `vpak -Qdt` | `xbps-query -O` | No |
| `vpak -h` / `--help` | Muestra la ayuda de `vpak` | No |

Las banderas cortas se pueden combinar o separar (`-Syu` == `-S -y -u`). Usa `--`
antes de un paquete cuyo nombre empiece por `-` (por ejemplo `vpak -- -pkg`).

### Opciones adicionales

- `--dry-run`: imprime el comando exacto (incluyendo `sudo`/`doas` si aplica)
  sin ejecutarlo.
- `--noconfirm`: pasa `-y` a `xbps-install` / `xbps-remove`.
- `-q`, `--quiet`: oculta el banner de estado de `vpak` y la barra de carga de
  las consultas.
- `--lang <en|es>`: fuerza el idioma (también con `VPAK_LANG=en|es`).
- `--art`, `--btw`: muestra arte ASCII aleatorio.
- `--`: fin de opciones (para nombres de paquete que empiezan por `-`).

## `--src`: compilar desde `void-packages`

`vpak --src <pkg>` es el botón de "no está en los repos, lo compilamos":

1. Busca un checkout funcional de `void-packages` en `$VOID_PACKAGES_DIR`,
   `~/void-packages`, `~/src/void-packages`, `~/dev/void-packages`,
   `/opt/void-packages`, `/usr/src/void-packages` o
   `/var/lib/void-packages`.
2. Lee `srcpkgs/<pkg>/template` y detecta plantillas con `restricted=yes` y
   `repository=nonfree`.
3. Compila con `./xbps-src pkg <pkg>`, pasando `XBPS_ALLOW_RESTRICTED=yes` para
   esa compilación cuando hace falta. Pregunta antes, salvo que uses
   `--noconfirm` o que `etc/conf` ya permita paquetes restricted.
4. Instala desde `<void-packages>/hostdir/binpkgs`, agregando automáticamente
   `hostdir/binpkgs/nonfree` cuando se necesita.

Ejemplo: Discord es `repository=nonfree` y `restricted=yes`. En vez de editar
`etc/conf`, exportar variables y agregar repositorios locales a mano:

```sh
vpak --src discord
```

Igual necesitas un checkout funcional de `void-packages` (clónalo y ejecuta
`./xbps-src binary-bootstrap` una vez). `vpak` no lo clona ni lo inicializa por
ti; solo se encarga del manejo de restricted/nonfree y luego llama a `xbps-src`
y `xbps-install` por ti.

```sh
vpak --src --noconfirm google-chrome
vpak --src --dry-run discord   # muestra exactamente qué se ejecutaría
```

`--src` se puede combinar con `-S` simple, `--dry-run`, `--noconfirm`, `-q` y
`--quiet`; no se puede combinar con `-R`, `-Q` ni sub-banderas de `-S` (`-Ss`,
`-Su`, etc.).

## Auto sudo/doas inteligente

`vpak` decide si elevar permisos y cómo:

- ¿Ya eres root? Ejecuta el comando directo, sin `sudo` ni `doas`.
- Las consultas de solo lectura (`-Q`, `-Ss`, `-Si`, `-Qi`, ...) nunca usan
  elevador.
- Las operaciones que modifican el sistema (`-S`, `-R`, el paso de instalación
  de `--src`) usan `sudo` si está en `PATH`; si no, `doas`.
- ¿No encuentra ninguno? Muestra un error claro en el idioma activo en vez de
  fallar de forma críptica.
- `--dry-run` imprime el comando final, elevador incluido, así que no hay
  sorpresas.

`install.sh` sigue las mismas reglas al instalar Rust/Cargo y al copiar `vpak`
en `/usr/local/bin` (o `$INSTALL_DIR`).

## Inglés y español automáticos

Tanto `vpak` como `install.sh` detectan el idioma desde `VPAK_LANG`, `LC_ALL`,
`LC_MESSAGES`, `LANGUAGE` y `LANG`. Gana el primer valor no vacío que no sea
`C` ni `POSIX`: si empieza por `es` se usa español; si no, inglés. Puedes
forzarlo con `--lang en|es`, `VPAK_LANG=en|es`, o para el instalador
`curl ... | sh -s -- --lang es`.

La ayuda, los errores, los prompts, el spinner de consultas y los mensajes del
instalador están traducidos. La documentación está en [README.md](README.md) y
[README.es.md](README.es.md).

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Licencia

MIT. Ver [LICENSE](LICENSE).
