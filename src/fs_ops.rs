use crate::tipos::*;
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::mpsc::Sender,
    thread,
    time::UNIX_EPOCH,
};

pub fn leer_directorio(
    dir: &Path,
    mostrar_ocultos: bool,
    orden: CriterioOrden,
    desc: bool,
    git_mapa: &HashMap<String, String>,
) -> Vec<Entrada> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };

    for entry in rd.flatten() {
        let nombre = entry.file_name().to_string_lossy().to_string();
        if !mostrar_ocultos && nombre.starts_with('.') {
            continue;
        }
        let ruta = entry.path();
        let sym = fs::symlink_metadata(&ruta).ok();
        let meta = fs::metadata(&ruta).ok().or(sym.clone());
        let es_enlace = sym
            .as_ref()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let es_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let tamano = if es_dir {
            0
        } else {
            meta.as_ref().map(|m| m.len()).unwrap_or(0)
        };
        let modificado = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let mode = meta
            .as_ref()
            .map(|m| m.permissions().mode())
            .unwrap_or(0o644);
        let ejecutable = !es_dir && (mode & 0o111 != 0);
        let permisos = formato_permisos(mode, es_dir, es_enlace);
        let tipo = TipoArchivo::detectar(&ruta, es_dir, ejecutable);
        let git_estado = git_mapa.get(&nombre).cloned().unwrap_or_default();

        out.push(Entrada {
            nombre,
            ruta,
            es_dir,
            es_enlace,
            tamano,
            modificado,
            permisos,
            tipo,
            git_estado,
        });
    }

    out.sort_by(|a, b| {
        // Carpetas siempre primero
        b.es_dir.cmp(&a.es_dir).then_with(|| {
            let cmp = match orden {
                CriterioOrden::Nombre => a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()),
                CriterioOrden::Tamano => b.tamano.cmp(&a.tamano),
                CriterioOrden::Fecha => b.modificado.cmp(&a.modificado),
                CriterioOrden::Tipo => {
                    let ea = a.ruta.extension().and_then(|s| s.to_str()).unwrap_or("");
                    let eb = b.ruta.extension().and_then(|s| s.to_str()).unwrap_or("");
                    ea.to_lowercase()
                        .cmp(&eb.to_lowercase())
                        .then_with(|| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()))
                }
            };
            if desc { cmp.reverse() } else { cmp }
        })
    });

    out
}

pub fn git_info_directorio(dir: &Path) -> (Option<String>, HashMap<String, String>) {
    let mut mapa = HashMap::new();
    let rama_out = cmd("git")
        .args(["-C", &dir.to_string_lossy(), "rev-parse", "--abbrev-ref", "HEAD"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok();
    let rama = rama_out
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());

    if rama.is_none() {
        return (None, mapa);
    }

    if let Ok(out) = cmd("git")
        .args(["-C", &dir.to_string_lossy(), "status", "--porcelain", "--", "."])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for linea in txt.lines() {
                if linea.len() < 4 {
                    continue;
                }
                let st = linea[..2].trim();
                let rel = linea[3..].trim().trim_matches('"');
                let primero = rel.split('/').next().unwrap_or(rel).to_string();
                let badge = if st.contains('?') {
                    "?"
                } else if st.contains('A') {
                    "A"
                } else if st.contains('D') {
                    "D"
                } else if st.contains('R') {
                    "R"
                } else {
                    "M"
                };
                mapa.entry(primero).or_insert_with(|| badge.to_string());
            }
        }
    }
    (rama, mapa)
}

pub fn destino_sin_colision(dir: &Path, nombre: &str) -> PathBuf {
    let cand = dir.join(nombre);
    if !cand.exists() {
        return cand;
    }
    let p = Path::new(nombre);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(nombre);
    let ext = p.extension().and_then(|s| s.to_str());
    for i in 1..999 {
        let nuevo = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let r = dir.join(&nuevo);
        if !r.exists() {
            return r;
        }
    }
    dir.join(format!("{nombre}_{}", ahora_unix()))
}

pub fn copiar_recursivo(origen: &Path, destino: &Path) -> Result<(), String> {
    if origen.is_dir() {
        fs::create_dir_all(destino).map_err(|e| format!("Error creando carpeta: {e}"))?;
        for entry in fs::read_dir(origen).map_err(|e| e.to_string())?.flatten() {
            let src = entry.path();
            let dst = destino.join(entry.file_name());
            copiar_recursivo(&src, &dst)?;
        }
        Ok(())
    } else {
        fs::copy(origen, destino)
            .map(|_| ())
            .map_err(|e| format!("Error copiando archivo: {e}"))
    }
}

pub fn mover_elemento(origen: &Path, destino: &Path) -> Result<(), String> {
    if fs::rename(origen, destino).is_ok() {
        return Ok(());
    }
    // Si cruza sistemas de archivos (ej. /Volumes), copiar + borrar
    copiar_recursivo(origen, destino)?;
    if origen.is_dir() {
        fs::remove_dir_all(origen).map_err(|e| e.to_string())
    } else {
        fs::remove_file(origen).map_err(|e| e.to_string())
    }
}

pub fn mover_a_papelera(ruta: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(st) = cmd("/usr/bin/trash").arg(ruta).status() {
            if st.success() {
                return Ok(());
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let trash = PathBuf::from(home).join(".Trash");
        let nom = ruta
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archivo");
        let dest = destino_sin_colision(&trash, nom);
        mover_elemento(ruta, &dest)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(st) = cmd("gio").args(["trash", &ruta.to_string_lossy()]).status() {
            if st.success() {
                return Ok(());
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let trash = PathBuf::from(home).join(".local/share/Trash/files");
        let _ = fs::create_dir_all(&trash);
        let nom = ruta
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("archivo");
        let dest = destino_sin_colision(&trash, nom);
        mover_elemento(ruta, &dest)
    }
}

pub fn eliminar_permanente(ruta: &Path) -> Result<(), String> {
    if ruta.is_dir() {
        fs::remove_dir_all(ruta).map_err(|e| format!("Error eliminando carpeta: {e}"))
    } else {
        fs::remove_file(ruta).map_err(|e| format!("Error eliminando archivo: {e}"))
    }
}

pub fn comprimir_zip(dir_base: &Path, rutas: &[PathBuf], nombre_zip: &str) -> Result<PathBuf, String> {
    let nombre = if nombre_zip.ends_with(".zip") {
        nombre_zip.to_string()
    } else {
        format!("{nombre_zip}.zip")
    };
    let dest = destino_sin_colision(dir_base, &nombre);
    let mut c = cmd("zip");
    c.current_dir(dir_base).args(["-rq", &dest.to_string_lossy()]);
    for r in rutas {
        if let Ok(rel) = r.strip_prefix(dir_base) {
            c.arg(rel);
        } else {
            c.arg(r);
        }
    }
    let st = c.status().map_err(|e| format!("Error ejecutando zip: {e}"))?;
    if st.success() {
        Ok(dest)
    } else {
        Err("No se pudo crear el archivo .zip".into())
    }
}

pub fn descomprimir_archivo(ruta: &Path, dir_dest: &Path) -> Result<(), String> {
    let low = ruta.to_string_lossy().to_lowercase();
    if low.ends_with(".zip") {
        let st = cmd("unzip")
            .args(["-oq", &ruta.to_string_lossy(), "-d", &dir_dest.to_string_lossy()])
            .status()
            .map_err(|e| format!("Error ejecutando unzip: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err("No se pudo descomprimir el .zip".into())
        }
    } else if low.ends_with(".tar.gz") || low.ends_with(".tgz") || low.ends_with(".tar") || low.ends_with(".tar.xz") {
        let st = cmd("tar")
            .args(["-xf", &ruta.to_string_lossy(), "-C", &dir_dest.to_string_lossy()])
            .status()
            .map_err(|e| format!("Error ejecutando tar: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err("No se pudo extraer el archivo tar".into())
        }
    } else {
        Err("Formato comprimido no soportado (usa .zip o .tar.gz)".into())
    }
}

pub fn buscar_global_async(base: PathBuf, consulta: String, tx: Sender<Msg>) {
    thread::spawn(move || {
        let q = consulta.trim().to_string();
        if q.is_empty() {
            return;
        }
        let mut resultados = Vec::new();
        // Usar `fd` si está instalado (instantáneo), si no recorrido recursivo nativo
        if let Ok(out) = cmd("fd")
            .current_dir(&base)
            .args(["--max-results", "60", "--ignore-case", &q])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                for l in String::from_utf8_lossy(&out.stdout).lines() {
                    if !l.trim().is_empty() {
                        resultados.push(base.join(l.trim()));
                    }
                }
                let _ = tx.send(Msg::BusquedaGlobalLista {
                    consulta,
                    rutas: resultados,
                });
                return;
            }
        }

        let ql = q.to_lowercase();
        let mut pila = vec![(base, 0usize)];
        while let Some((d, prof)) = pila.pop() {
            if prof > 6 || resultados.len() >= 60 {
                continue;
            }
            if let Ok(rd) = fs::read_dir(&d) {
                for e in rd.flatten() {
                    let nom = e.file_name().to_string_lossy().to_string();
                    if nom.starts_with('.') || nom == "target" || nom == "node_modules" {
                        continue;
                    }
                    let p = e.path();
                    if nom.to_lowercase().contains(&ql) {
                        resultados.push(p.clone());
                        if resultados.len() >= 60 {
                            break;
                        }
                    }
                    if p.is_dir() {
                        pila.push((p, prof + 1));
                    }
                }
            }
        }
        let _ = tx.send(Msg::BusquedaGlobalLista {
            consulta,
            rutas: resultados,
        });
    });
}

/// Genera líneas de vista previa con resaltado de sintaxis ligero, contenido de carpetas o archivos comprimidos.
pub fn generar_vista_previa_texto(entrada: &Entrada, p: &Paleta, max_lineas: usize) -> Vec<Line<'static>> {
    if entrada.es_dir {
        let mut lineas = Vec::new();
        if let Ok(rd) = fs::read_dir(&entrada.ruta) {
            let mut items: Vec<(bool, String)> = rd
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with('.') {
                        return None;
                    }
                    let is_d = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    Some((is_d, n))
                })
                .collect();
            items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
            lineas.push(Line::from(Span::styled(
                format!("Carpeta · {} elementos", items.len()),
                Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
            )));
            lineas.push(Line::from(""));
            for (is_d, nom) in items.into_iter().take(max_lineas) {
                let (ico, col) = if is_d { ("▸ ", p.carpeta) } else { ("· ", p.texto) };
                lineas.push(Line::from(vec![
                    Span::styled(ico, Style::default().fg(col)),
                    Span::styled(nom, Style::default().fg(col)),
                ]));
            }
        } else {
            lineas.push(Line::from(Span::styled(
                "Sin permisos de lectura",
                Style::default().fg(p.peligro),
            )));
        }
        return lineas;
    }

    match entrada.tipo {
        TipoArchivo::Comprimido => {
            let low = entrada.nombre.to_lowercase();
            let out = if low.ends_with(".zip") {
                cmd("unzip")
                    .args(["-Z1", &entrada.ruta.to_string_lossy()])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .output()
                    .ok()
            } else {
                cmd("tar")
                    .args(["-tf", &entrada.ruta.to_string_lossy()])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .output()
                    .ok()
            };
            let mut lineas = vec![
                Line::from(Span::styled(
                    "Archivo comprimido · pulsa [u] para extraer",
                    Style::default().fg(p.aviso).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];
            if let Some(o) = out.filter(|o| o.status.success()) {
                for l in String::from_utf8_lossy(&o.stdout).lines().take(max_lineas) {
                    lineas.push(Line::from(Span::styled(
                        format!("  {l}"),
                        Style::default().fg(p.texto),
                    )));
                }
            }
            return lineas;
        }
        TipoArchivo::Pdf => {
            let mut lineas = vec![
                Line::from(Span::styled(
                    "Documento PDF · pulsa [o] o [Enter] para abrir",
                    Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];
            if let Ok(o) = cmd("pdftotext")
                .args([&entrada.ruta.to_string_lossy(), "-"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
            {
                if o.status.success() {
                    for l in String::from_utf8_lossy(&o.stdout).lines().take(max_lineas) {
                        lineas.push(Line::from(Span::styled(
                            l.to_string(),
                            Style::default().fg(p.texto),
                        )));
                    }
                    return lineas;
                }
            }
            lineas.push(Line::from(Span::styled(
                format!("Tamaño: {}", formato_tamano(entrada.tamano)),
                Style::default().fg(p.tenue),
            )));
            return lineas;
        }
        TipoArchivo::Audio => {
            return vec![
                Line::from(Span::styled(
                    "Archivo de audio · pulsa [Enter] o [o] para reproducir",
                    Style::default().fg(p.exito).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    format!("Tamaño: {}", formato_tamano(entrada.tamano)),
                    Style::default().fg(p.tenue),
                )),
            ];
        }
        _ => {}
    }

    // Lectura de texto/código (máx. 64 KB)
    let Ok(bytes) = fs::read(&entrada.ruta) else {
        return vec![Line::from(Span::styled(
            "No se puede leer el archivo",
            Style::default().fg(p.peligro),
        ))];
    };
    let muestra = &bytes[..bytes.len().min(65536)];
    if muestra.iter().take(512).any(|&b| b == 0) {
        return vec![
            Line::from(Span::styled(
                "Archivo binario",
                Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("Tamaño: {}  ·  Permisos: {}", formato_tamano(entrada.tamano), entrada.permisos),
                Style::default().fg(p.tenue),
            )),
        ];
    }

    let txt = String::from_utf8_lossy(muestra);
    let mut lineas = Vec::new();
    for (i, raw) in txt.lines().take(max_lineas).enumerate() {
        let mut spans = vec![Span::styled(
            format!("{:>4} ", i + 1),
            Style::default().fg(p.borde),
        )];
        spans.extend(resaltar_linea_codigo(raw, entrada.tipo, p));
        lineas.push(Line::from(spans));
    }
    lineas
}

fn resaltar_linea_codigo(linea: &str, tipo: TipoArchivo, p: &Paleta) -> Vec<Span<'static>> {
    let trim = linea.trim_start();
    if tipo == TipoArchivo::Markdown {
        if trim.starts_with('#') {
            return vec![Span::styled(
                linea.to_string(),
                Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
            )];
        }
        if trim.starts_with("- ") || trim.starts_with("* ") {
            return vec![Span::styled(linea.to_string(), Style::default().fg(p.exito))];
        }
    }
    if trim.starts_with("//") || trim.starts_with('#') || trim.starts_with("--") {
        return vec![Span::styled(linea.to_string(), Style::default().fg(p.tenue))];
    }

    const KEYWORDS: &[&str] = &[
        "fn", "pub", "let", "mut", "struct", "enum", "impl", "use", "mod", "match", "if", "else",
        "for", "while", "loop", "return", "async", "await", "func", "package", "import", "type",
        "def", "class", "from", "const", "var", "function", "export", "true", "false", "None",
        "Some", "Ok", "Err", "self", "Self",
    ];

    let mut spans = Vec::new();
    let mut buf = String::new();
    let mut en_str = false;
    let mut quote = '"';

    let volcar_palabra = |pal: &str, out: &mut Vec<Span<'static>>| {
        if pal.is_empty() {
            return;
        }
        let col = if KEYWORDS.contains(&pal) {
            p.morado
        } else if pal.chars().all(|c| c.is_ascii_digit() || c == '.') && pal.chars().any(|c| c.is_ascii_digit()) {
            p.aviso
        } else {
            p.texto
        };
        out.push(Span::styled(pal.to_string(), Style::default().fg(col)));
    };

    for ch in linea.chars() {
        if en_str {
            buf.push(ch);
            if ch == quote {
                spans.push(Span::styled(std::mem::take(&mut buf), Style::default().fg(p.exito)));
                en_str = false;
            }
        } else if ch == '"' || ch == '\'' {
            volcar_palabra(&buf, &mut spans);
            buf.clear();
            en_str = true;
            quote = ch;
            buf.push(ch);
        } else if ch.is_alphanumeric() || ch == '_' {
            buf.push(ch);
        } else {
            volcar_palabra(&buf, &mut spans);
            buf.clear();
            spans.push(Span::styled(ch.to_string(), Style::default().fg(p.tenue)));
        }
    }
    if !buf.is_empty() {
        if en_str {
            spans.push(Span::styled(buf, Style::default().fg(p.exito)));
        } else {
            volcar_palabra(&buf, &mut spans);
        }
    }
    spans
}
