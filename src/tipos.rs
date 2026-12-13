use ratatui::prelude::Color;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tema {
    FilesDark,
    CatppuccinMocha,
    TokyoNight,
    GruvboxDark,
    Nord,
}

impl Tema {
    pub const TODOS: [Self; 5] = [
        Self::FilesDark,
        Self::CatppuccinMocha,
        Self::TokyoNight,
        Self::GruvboxDark,
        Self::Nord,
    ];

    pub fn siguiente(self) -> Self {
        let idx = Self::TODOS.iter().position(|&t| t == self).unwrap_or(0);
        Self::TODOS[(idx + 1) % Self::TODOS.len()]
    }

    pub fn codigo(self) -> &'static str {
        match self {
            Self::FilesDark => "files-dark",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::TokyoNight => "tokyo-night",
            Self::GruvboxDark => "gruvbox-dark",
            Self::Nord => "nord",
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "catppuccin-mocha" => Self::CatppuccinMocha,
            "tokyo-night" => Self::TokyoNight,
            "gruvbox-dark" => Self::GruvboxDark,
            "nord" => Self::Nord,
            _ => Self::FilesDark,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::FilesDark => "Files Dark",
            Self::CatppuccinMocha => "Catppuccin",
            Self::TokyoNight => "Tokyo Night",
            Self::GruvboxDark => "Gruvbox",
            Self::Nord => "Nord",
        }
    }

    pub fn paleta(self) -> Paleta {
        match self {
            Self::FilesDark => Paleta {
                canvas: Color::Rgb(15, 19, 25),
                sidebar: Color::Rgb(19, 24, 32),
                panel: Color::Rgb(26, 33, 44),
                sel: Color::Rgb(35, 48, 66),
                borde: Color::Rgb(46, 57, 74),
                borde_activo: Color::Rgb(96, 165, 250),
                texto: Color::Rgb(233, 238, 246),
                tenue: Color::Rgb(136, 150, 171),
                acento: Color::Rgb(96, 165, 250),
                acento_oscuro: Color::Rgb(15, 22, 33),
                carpeta: Color::Rgb(116, 199, 236),
                exito: Color::Rgb(74, 222, 128),
                aviso: Color::Rgb(251, 191, 36),
                peligro: Color::Rgb(248, 113, 113),
                morado: Color::Rgb(192, 132, 252),
                marca_bg: Color::Rgb(45, 40, 24),
            },
            Self::CatppuccinMocha => Paleta {
                canvas: Color::Rgb(30, 30, 46),
                sidebar: Color::Rgb(24, 24, 37),
                panel: Color::Rgb(39, 40, 58),
                sel: Color::Rgb(54, 56, 78),
                borde: Color::Rgb(88, 91, 112),
                borde_activo: Color::Rgb(203, 166, 247),
                texto: Color::Rgb(205, 214, 244),
                tenue: Color::Rgb(147, 153, 178),
                acento: Color::Rgb(203, 166, 247),
                acento_oscuro: Color::Rgb(24, 24, 37),
                carpeta: Color::Rgb(137, 180, 250),
                exito: Color::Rgb(166, 227, 161),
                aviso: Color::Rgb(249, 226, 175),
                peligro: Color::Rgb(243, 139, 168),
                morado: Color::Rgb(245, 194, 231),
                marca_bg: Color::Rgb(60, 52, 42),
            },
            Self::TokyoNight => Paleta {
                canvas: Color::Rgb(26, 27, 38),
                sidebar: Color::Rgb(22, 22, 30),
                panel: Color::Rgb(36, 40, 59),
                sel: Color::Rgb(49, 56, 86),
                borde: Color::Rgb(65, 72, 104),
                borde_activo: Color::Rgb(122, 162, 247),
                texto: Color::Rgb(192, 202, 245),
                tenue: Color::Rgb(120, 128, 168),
                acento: Color::Rgb(122, 162, 247),
                acento_oscuro: Color::Rgb(22, 22, 30),
                carpeta: Color::Rgb(125, 207, 255),
                exito: Color::Rgb(115, 218, 202),
                aviso: Color::Rgb(224, 175, 104),
                peligro: Color::Rgb(247, 118, 142),
                morado: Color::Rgb(187, 154, 247),
                marca_bg: Color::Rgb(54, 46, 36),
            },
            Self::GruvboxDark => Paleta {
                canvas: Color::Rgb(29, 32, 33),
                sidebar: Color::Rgb(40, 40, 40),
                panel: Color::Rgb(50, 48, 47),
                sel: Color::Rgb(69, 64, 61),
                borde: Color::Rgb(80, 73, 69),
                borde_activo: Color::Rgb(250, 189, 47),
                texto: Color::Rgb(235, 219, 178),
                tenue: Color::Rgb(168, 153, 132),
                acento: Color::Rgb(250, 189, 47),
                acento_oscuro: Color::Rgb(29, 32, 33),
                carpeta: Color::Rgb(131, 165, 152),
                exito: Color::Rgb(184, 187, 38),
                aviso: Color::Rgb(254, 128, 25),
                peligro: Color::Rgb(251, 73, 52),
                morado: Color::Rgb(211, 134, 155),
                marca_bg: Color::Rgb(66, 56, 34),
            },
            Self::Nord => Paleta {
                canvas: Color::Rgb(46, 52, 64),
                sidebar: Color::Rgb(38, 44, 54),
                panel: Color::Rgb(59, 66, 82),
                sel: Color::Rgb(67, 76, 94),
                borde: Color::Rgb(76, 86, 106),
                borde_activo: Color::Rgb(136, 192, 208),
                texto: Color::Rgb(236, 239, 244),
                tenue: Color::Rgb(148, 160, 180),
                acento: Color::Rgb(136, 192, 208),
                acento_oscuro: Color::Rgb(38, 44, 54),
                carpeta: Color::Rgb(129, 161, 193),
                exito: Color::Rgb(163, 190, 140),
                aviso: Color::Rgb(235, 203, 139),
                peligro: Color::Rgb(191, 97, 106),
                morado: Color::Rgb(180, 142, 173),
                marca_bg: Color::Rgb(64, 62, 50),
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Paleta {
    pub canvas: Color,
    pub sidebar: Color,
    pub panel: Color,
    pub sel: Color,
    pub borde: Color,
    pub borde_activo: Color,
    pub texto: Color,
    pub tenue: Color,
    pub acento: Color,
    pub acento_oscuro: Color,
    pub carpeta: Color,
    pub exito: Color,
    pub aviso: Color,
    pub peligro: Color,
    pub morado: Color,
    pub marca_bg: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoArchivo {
    Carpeta,
    Imagen,
    Video,
    Audio,
    Codigo,
    Markdown,
    Comprimido,
    Pdf,
    Ejecutable,
    Otro,
}

impl TipoArchivo {
    pub fn detectar(ruta: &Path, es_dir: bool, ejecutable: bool) -> Self {
        if es_dir {
            return Self::Carpeta;
        }
        let ext = ruta
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "ico" | "tiff" | "avif" => {
                Self::Imagen
            }
            "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Self::Video,
            "mp3" | "m4a" | "ogg" | "opus" | "flac" | "wav" | "aac" => Self::Audio,
            "md" | "markdown" | "mdx" | "txt" | "rst" | "org" => Self::Markdown,
            "pdf" => Self::Pdf,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" => Self::Comprimido,
            "rs" | "go" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "h" | "cpp" | "hpp"
            | "java" | "kt" | "swift" | "rb" | "php" | "sh" | "zsh" | "bash" | "toml" | "yaml"
            | "yml" | "json" | "xml" | "html" | "css" | "scss" | "sql" | "lua" | "zig" | "dart"
            | "conf" | "ini" | "env" | "dockerfile" => Self::Codigo,
            _ => {
                if ejecutable {
                    Self::Ejecutable
                } else {
                    Self::Otro
                }
            }
        }
    }

    pub fn icono(self) -> &'static str {
        match self {
            Self::Carpeta => "▸",
            Self::Imagen => "▣",
            Self::Video => "▶",
            Self::Audio => "♪",
            Self::Codigo => "‹›",
            Self::Markdown => "≡",
            Self::Comprimido => "◫",
            Self::Pdf => "▤",
            Self::Ejecutable => "⚡",
            Self::Otro => "·",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub nombre: String,
    pub ruta: PathBuf,
    pub es_dir: bool,
    pub es_enlace: bool,
    pub tamano: u64,
    pub modificado: i64,
    pub permisos: String,
    pub tipo: TipoArchivo,
    pub git_estado: String, // "", "M", "A", "?", "D", "R"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CriterioOrden {
    Nombre,
    Tamano,
    Fecha,
    Tipo,
}

impl CriterioOrden {
    pub fn siguiente(self) -> Self {
        match self {
            Self::Nombre => Self::Fecha,
            Self::Fecha => Self::Tamano,
            Self::Tamano => Self::Tipo,
            Self::Tipo => Self::Nombre,
        }
    }

    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Nombre => "Nombre",
            Self::Fecha => "Fecha",
            Self::Tamano => "Tamaño",
            Self::Tipo => "Tipo",
        }
    }

    pub fn codigo(self) -> &'static str {
        match self {
            Self::Nombre => "nombre",
            Self::Fecha => "fecha",
            Self::Tamano => "tamano",
            Self::Tipo => "tipo",
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "fecha" => Self::Fecha,
            "tamano" => Self::Tamano,
            "tipo" => Self::Tipo,
            _ => Self::Nombre,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionPortapapeles {
    Copiar,
    Cortar,
}

#[derive(Clone, Debug)]
pub struct Lugar {
    pub nombre: String,
    pub icono: String,
    pub ruta: PathBuf,
    pub es_favorito: bool,
}

#[derive(Clone, Debug)]
pub struct ImagenRgb {
    pub ancho: usize,
    pub alto: usize,
    pub rgb: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelFoco {
    Lugares,
    Principal,
    Secundario,
    Previa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Normal,
    Filtrar,
    BuscarGlobal,
    Crear,
    Renombrar,
    ConfirmarBorrar,
    Comprimir,
    Ayuda,
}

pub enum Msg {
    ImagenLista { clave: String, imagen: ImagenRgb },
    BusquedaGlobalLista { consulta: String, rutas: Vec<PathBuf> },
    Toast(String),
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("termi-files")
}

pub fn cmd(prog: &str) -> Command {
    let mut c = Command::new(prog);
    let path_actual = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let extra = format!("{home}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin");
    c.env("PATH", format!("{extra}:{path_actual}"));
    c.stdin(Stdio::null());
    c
}

pub fn ahora_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn offset_local_seg() -> i64 {
    use std::sync::OnceLock;
    static OFF: OnceLock<i64> = OnceLock::new();
    *OFF.get_or_init(|| {
        let out = Command::new("date").arg("+%z").output().ok();
        if let Some(o) = out {
            let s = String::from_utf8_lossy(&o.stdout);
            let s = s.trim();
            if s.len() == 5 {
                let sign: i64 = if s.starts_with('-') { -1 } else { 1 };
                let hh: i64 = s[1..3].parse().unwrap_or(0);
                let mm: i64 = s[3..5].parse().unwrap_or(0);
                return sign * (hh * 3600 + mm * 60);
            }
        }
        0
    })
}

fn civil_desde_dias(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m as u32, d as u32)
}

pub fn formato_fecha_corta(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let off = offset_local_seg();
    let d_msg = (ts + off).div_euclid(86400);
    let d_hoy = (ahora_unix() + off).div_euclid(86400);
    if d_msg == d_hoy {
        let seg = (ts + off).rem_euclid(86400);
        return format!("{:02}:{:02}", seg / 3600, (seg % 3600) / 60);
    }
    const MESES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let (_, m, d) = civil_desde_dias(d_msg);
    let mes = MESES.get(m.saturating_sub(1) as usize).copied().unwrap_or("");
    format!("{d:02} {mes}")
}

pub fn formato_tamano(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} K", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} M", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} G", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn formato_permisos(mode: u32, es_dir: bool, es_enlace: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if es_enlace {
        'l'
    } else if es_dir {
        'd'
    } else {
        '-'
    });
    const BITS: [(u32, char); 9] = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    for (b, ch) in BITS {
        s.push(if mode & b != 0 { ch } else { '-' });
    }
    s
}
