use crate::tipos::{config_dir, CriterioOrden, Lugar, Tema};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug)]
pub struct ConfigUsuario {
    pub tema: Tema,
    pub mostrar_ocultos: bool,
    pub mostrar_lugares: bool,
    pub doble_panel: bool,
    pub orden: CriterioOrden,
    pub orden_desc: bool,
    pub favoritos: Vec<String>,
}

impl Default for ConfigUsuario {
    fn default() -> Self {
        Self {
            tema: Tema::FilesDark,
            mostrar_ocultos: false,
            mostrar_lugares: true,
            doble_panel: false,
            orden: CriterioOrden::Nombre,
            orden_desc: false,
            favoritos: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct ConfigDisco {
    tema: String,
    mostrar_ocultos: bool,
    mostrar_lugares: bool,
    doble_panel: bool,
    orden: String,
    orden_desc: bool,
    #[serde(default)]
    favoritos: Vec<String>,
}

pub fn cargar_config() -> ConfigUsuario {
    let ruta = config_dir().join("config.json");
    let Ok(raw) = fs::read_to_string(ruta) else {
        return ConfigUsuario::default();
    };
    let Ok(d) = serde_json::from_str::<ConfigDisco>(&raw) else {
        return ConfigUsuario::default();
    };
    ConfigUsuario {
        tema: Tema::desde_codigo(&d.tema),
        mostrar_ocultos: d.mostrar_ocultos,
        mostrar_lugares: d.mostrar_lugares,
        doble_panel: d.doble_panel,
        orden: CriterioOrden::desde_codigo(&d.orden),
        orden_desc: d.orden_desc,
        favoritos: d.favoritos,
    }
}

pub fn guardar_config(cfg: &ConfigUsuario) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let d = ConfigDisco {
        tema: cfg.tema.codigo().into(),
        mostrar_ocultos: cfg.mostrar_ocultos,
        mostrar_lugares: cfg.mostrar_lugares,
        doble_panel: cfg.doble_panel,
        orden: cfg.orden.codigo().into(),
        orden_desc: cfg.orden_desc,
        favoritos: cfg.favoritos.clone(),
    };
    if let Ok(txt) = serde_json::to_string_pretty(&d) {
        let _ = fs::write(dir.join("config.json"), txt);
    }
}

pub fn construir_lugares(favoritos: &[String]) -> Vec<Lugar> {
    let home = std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/"));

    let mut out = vec![Lugar {
        nombre: "Inicio".into(),
        icono: "⌂".into(),
        ruta: home.clone(),
        es_favorito: false,
    }];

    let estandar = [
        ("Escritorio", "◫", "Desktop"),
        ("Descargas", "↓", "Downloads"),
        ("Documentos", "▤", "Documents"),
        ("Música", "♪", "Music"),
        ("Imágenes", "▣", "Pictures"),
    ];
    for (nom, ico, sub) in estandar {
        let p = home.join(sub);
        if p.is_dir() {
            out.push(Lugar {
                nombre: nom.into(),
                icono: ico.into(),
                ruta: p,
                es_favorito: false,
            });
        }
    }

    // Carpeta Developer (directa o compartida)
    let dev_shared = PathBuf::from("/Users/Shared/Developer");
    let dev_home = home.join("Documents/Developer");
    if dev_shared.is_dir() {
        out.push(Lugar {
            nombre: "Developer".into(),
            icono: "‹›".into(),
            ruta: dev_shared,
            es_favorito: false,
        });
    } else if dev_home.is_dir() {
        out.push(Lugar {
            nombre: "Developer".into(),
            icono: "‹›".into(),
            ruta: dev_home,
            es_favorito: false,
        });
    }

    // Favoritos del usuario
    for fav in favoritos {
        let p = PathBuf::from(fav);
        if p.is_dir() {
            let nom = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(fav)
                .to_string();
            out.push(Lugar {
                nombre: nom,
                icono: "★".into(),
                ruta: p,
                es_favorito: true,
            });
        }
    }

    // Volúmenes externos en macOS (ocultando particiones internas del sistema)
    #[cfg(target_os = "macos")]
    if let Ok(rd) = fs::read_dir("/Volumes") {
        for e in rd.flatten() {
            let p = e.path();
            let nom = e.file_name().to_string_lossy().to_string();
            let interno = matches!(
                nom.as_str(),
                "Macintosh HD" | "Recovery" | "Preboot" | "VM" | "Update" | "Macintosh HD - Data"
            );
            if p.is_dir() && !interno && !nom.starts_with('.') {
                out.push(Lugar {
                    nombre: nom,
                    icono: "◎".into(),
                    ruta: p,
                    es_favorito: false,
                });
            }
        }
    }

    out.push(Lugar {
        nombre: "Raíz /".into(),
        icono: "/".into(),
        ruta: PathBuf::from("/"),
        es_favorito: false,
    });

    out
}
