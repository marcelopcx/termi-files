# Termi-Files

Gestor de archivos para la terminal con vista previa en vivo de código, imágenes y video en alta definición, doble panel y operaciones seguras.

En lugar de saltar entre Finder, la terminal y utilidades sueltas, Termi-Files reúne todo en un binario de Rust (~1 MB) escrito con `ratatui`. Funciona en macOS y Linux, con teclado y ratón, se integra con tu shell para conservar la carpeta al salir (`--cwd-file`) y copia archivos e imágenes reales al portapapeles del sistema con una tecla.

| Explorador y vista previa | Vista previa de imágenes |
|---|---|
| ![Explorador con lugares, estado Git y vista previa de código](docs/img/explorador.png) | ![Vista previa Truecolor de imágenes con apertura HD](docs/img/imagen.png) |
| **Doble panel (`F4`) y temas** | **Atajos** |
| ![Modo doble panel en tema Catppuccin](docs/img/doble_panel.png) | ![Hoja de atajos en tema Tokyo Night](docs/img/atajos.png) |

## Instalación

### 1. Requisitos

- **Obligatorio**: Rust (`cargo`).
- **Opcionales recomendados**: `ffmpeg` (miniaturas e imágenes HD), `mpv` (reproducción de video en terminal) y `fd` (búsqueda recursiva instantánea con `Ctrl+F`).

En **macOS**:

```bash
brew install ffmpeg mpv fd
```

En **Linux** (Debian / Ubuntu):

```bash
sudo apt install ffmpeg mpv fd-find
```

### 2. Compilar e instalar

```bash
git clone https://github.com/marcelopcx/termi-files.git
cd termi-files
sh install.sh
```

Esto instala el binario en `~/.local/bin/termi-files`.

### 3. Abrir (con `cd` automático al salir)

Puedes ejecutarlo directo con `termi-files`, o añadir esta función en tu `~/.zshrc` / `~/.bashrc` para que tu terminal se quede en la carpeta que elegiste al salir:

```bash
function archivos() {
  local tmp="$(mktemp -t termi-files-cwd.XXXXXX)" cwd
  termi-files "$@" --cwd-file="$tmp"
  if [ -f "$tmp" ]; then
    cwd="$(cat "$tmp")"
    [ -n "$cwd" ] && [ "$cwd" != "$PWD" ] && builtin cd -- "$cwd"
    rm -f -- "$tmp"
  fi
}
```

### Si usas `tmux`

Para ver imágenes y videos en HD dentro de la terminal (Ghostty, Kitty, WezTerm), añade en tu `~/.tmux.conf`:

```tmux
set -g allow-passthrough on
```

## Qué incluye

- **Tres paneles o doble panel (`F4`)**: barra lateral de lugares y favoritos (`b`), lista con iconos, permisos, tamaño, fecha y estado Git (`⎇ rama`, `M`, `A`, `?`), y vista previa en vivo a la derecha.
- **Vista previa real**: código y Markdown con resaltado de sintaxis y números de línea, contenido de carpetas, archivos `.zip`/`.tar.gz`, PDFs e imágenes/fotogramas de video en Truecolor (`▀`).
- **Imágenes y video HD en la terminal**: pulsa `Enter` o `v` sobre cualquier imagen para verla en resolución real (Kitty Graphics Protocol) o sobre un video para reproducirlo directo en la terminal con `mpv`.
- **Operaciones seguras**: copiar (`y`), cortar (`x`), pegar (`p`) evitando sobrescribir colisiones automáticamente, renombrar (`r`), crear archivos o carpetas (`n`), enviar a la **Papelera del sistema** (`d`) o borrado permanente con confirmación (`D`).
- **Selección múltiple y compresión**: marca varios archivos con `Espacio`, `Shift+↑`/`↓` o `Ctrl+A`, comprímelos en `.zip` (`c`) o extrae `.zip`/`.tar.gz` (`u`).
- **Portapapeles del sistema**: `Ctrl+Y` (o clic derecho) copia el archivo real, la imagen real o el lote seleccionado al portapapeles de macOS (`NSPasteboard`), listo para pegar en cualquier app. `Ctrl+K` copia la ruta absoluta.
- **Búsqueda y flujo de terminal**: filtro rápido en la carpeta actual (`/`), búsqueda recursiva (`Ctrl+F`), edición inmediata en `$EDITOR` (`e`), subshell en la carpeta actual (`t`) y 5 temas truecolor (`F2`).

## Atajos

Todo funciona también con el ratón (clic en lugares, archivos, doble clic para abrir, scroll y clic derecho para copiar al portapapeles). Pulsa **`?`** dentro de la app para ver los atajos.

### Navegación y vistas

| Tecla | Acción |
|---|---|
| `↑` / `↓` o `j` / `k` | Moverse por archivos, lugares o hacer scroll en la vista previa |
| `Enter` / `→` / `l` | Entrar a carpeta, editar texto o ver imagen/video en HD |
| `←` / `Backspace` / `h` | Subir a la carpeta padre |
| `Tab` | Cambiar foco entre paneles (en doble panel alterna izquierda/derecha) |
| `F4` | Activar o desactivar **Doble Panel** |
| `/` / `Ctrl+F` | Filtrar carpeta actual / Búsqueda recursiva en subcarpetas |
| `.` | Mostrar u ocultar archivos ocultos (`dotfiles`) |
| `s` / `S` | Cambiar orden (Nombre / Fecha / Tamaño / Tipo) / Invertir orden |
| `b` | Añadir o quitar la carpeta actual de **Favoritos** |

### Operaciones con archivos

| Tecla | Acción |
|---|---|
| `Espacio` / `Shift+↑↓` | Seleccionar varios archivos o carpetas |
| `Ctrl+A` | Seleccionar o deseleccionar todos |
| `y` / `x` / `p` | Copiar / Cortar / Pegar en la carpeta actual (sin sobrescribir) |
| `n` | Crear nuevo archivo (o carpeta terminando el nombre en `/`) |
| `r` | Renombrar el archivo o carpeta seleccionado |
| `d` / `D` | Enviar a la **Papelera** / Eliminar permanentemente (pide confirmación) |
| `c` / `u` | Comprimir selección en `.zip` / Extraer `.zip` o `.tar.gz` |

### Portapapeles, multimedia y controles generales

| Tecla | Acción |
|---|---|
| `Ctrl+Y` / clic derecho | Copiar archivo, imagen o lote real al portapapeles del sistema |
| `Ctrl+K` | Copiar ruta(s) absoluta(s) al portapapeles |
| `v` / `o` / `e` | Visor HD en terminal / Abrir en app del sistema / Editar en `$EDITOR` |
| `t` | Abrir subshell temporal en la carpeta actual (`exit` vuelve a la app) |
| `Ctrl+R` / `Ctrl+L` | Recargar carpeta / Ocultar o mostrar panel de Lugares |
| `F2` / `?` / `q` | Cambiar tema (5 temas) / Ayuda / Salir |

## Cómo funciona

![Arquitectura de Termi-Files](docs/diagramas/arquitectura.svg)

`termi-files` lee el sistema de archivos directamente desde Rust sin procesos residentes ni bases de datos externas. Cuando abres una carpeta dentro de un repositorio Git consulta la rama y estado de los archivos; para imágenes y videos delega la decodificación y reproducción a `ffmpeg` y `mpv`, y usa la papelera nativa del sistema (`/usr/bin/trash` en macOS, `gio trash` en Linux).

- **Preferencias y favoritos**: `~/.config/termi-files/config.json`

## Estructura del código

```text
src/
  main.rs          arranque, CLI (--cwd-file), bucle principal, visor HD, $EDITOR y subshell
  app.rs           estado, doble panel, navegación, selección múltiple y operaciones
  ui.rs            paneles, breadcrumbs, vista previa, 5 temas y modales
  fs_ops.rs        lectura de carpetas, estado Git, copiar/mover/papelera/zip y resaltado
  medios.rs        miniaturas con ffmpeg, visor Kitty Graphics y video con mpv
  portapapeles.rs  copiado real de archivos, imágenes y rutas al portapapeles
  estado.rs        configuración persistente, favoritos y detección de lugares
  tipos.rs         modelos de datos, paletas truecolor y utilidades de formato
docs/              diagrama de arquitectura y capturas
install.sh         compila en release e instala en ~/.local/bin/termi-files
```

## Licencia

[GNU AGPL v3](LICENSE). Puedes usarlo, modificarlo y compartirlo libremente; si distribuyes una versión modificada o la ofreces como servicio en red, debes publicar también tus cambios bajo la misma licencia.
