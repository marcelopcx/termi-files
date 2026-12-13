#!/usr/bin/env sh
# Compila e instala termi-files en ~/.local/bin/termi-files (macOS y Linux)
set -eu

DEST="${TERMI_FILES_BIN:-$HOME/.local/bin/termi-files}"

comprobar() {
  if ! command -v "$1" >/dev/null 2>&1; then
    printf '  ! Falta %s%s\n' "$1" "${2:+ ($2)}"
    return 1
  fi
  return 0
}

printf 'Comprobando dependencias...\n'
faltan=0
comprobar cargo "instala Rust desde https://rustup.rs" || faltan=1
comprobar ffmpeg "opcional, necesario para miniaturas y visor HD de imágenes" || true
comprobar mpv "opcional, necesario para reproducir videos en terminal" || true
comprobar fd "opcional, acelera la búsqueda recursiva (^F)" || true

if [ "$faltan" -ne 0 ]; then
  printf '\nInstala las dependencias obligatorias y vuelve a ejecutar este script.\n' >&2
  exit 1
fi

printf '\nCompilando termi-files (release)...\n'
cargo build --release

mkdir -p "$(dirname "$DEST")"
# Eliminar antes de copiar evita SIGKILL por caché de firma en Apple Silicon
rm -f "$DEST"
cp target/release/termi-files "$DEST"
chmod +x "$DEST"

printf '\n✔ Instalado en %s\n' "$DEST"

case ":$PATH:" in
  *":$(dirname "$DEST"):"*) ;;
  *)
    printf '\nAñade %s a tu PATH para ejecutar `termi-files` desde cualquier carpeta:\n' "$(dirname "$DEST")"
    printf '  export PATH="%s:$PATH"\n' "$(dirname "$DEST")"
    ;;
esac
