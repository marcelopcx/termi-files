use crate::{
    app::{App, HitEntrada, HitLugar, PanelDir},
    fs_ops::generar_vista_previa_texto,
    medios::imagen_a_lineas,
    tipos::*,
};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};
use std::path::Path;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn dibujar(f: &mut Frame, app: &mut App) {
    let p = app.paleta();
    let area = f.area();

    f.render_widget(
        Block::default().style(Style::default().bg(p.canvas).fg(p.texto)),
        area,
    );

    app.hits_lugares.clear();
    app.hits_entradas.clear();

    let filas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Top bar
            Constraint::Min(8),    // Cuerpo
            Constraint::Length(1), // Barra inferior
        ])
        .split(area);

    dibujar_top_bar(f, app, filas[0], &p);
    dibujar_cuerpo(f, app, filas[1], &p);
    dibujar_barra_inferior(f, app, filas[2], &p);

    match app.modo {
        Modo::Crear => dibujar_modal_input(
            f,
            " Nuevo archivo o carpeta ",
            "Escribe el nombre (termina en / para crear una carpeta):",
            &app.input_modal,
            area,
            &p,
        ),
        Modo::Renombrar => dibujar_modal_input(
            f,
            " Renombrar ",
            "Nuevo nombre para el elemento seleccionado:",
            &app.input_modal,
            area,
            &p,
        ),
        Modo::Comprimir => dibujar_modal_input(
            f,
            " Comprimir en .zip ",
            "Nombre del archivo comprimido:",
            &app.input_modal,
            area,
            &p,
        ),
        Modo::ConfirmarBorrar => dibujar_modal_confirmar_borrar(f, app, area, &p),
        Modo::BuscarGlobal => dibujar_modal_busqueda_global(f, app, area, &p),
        Modo::Ayuda => dibujar_modal_ayuda(f, area, &p),
        _ => {}
    }
}

fn formato_ruta_corta(ruta: &Path) -> String {
    let s = ruta.to_string_lossy().to_string();
    if let Ok(home) = std::env::var("HOME") {
        if let Some(rel) = s.strip_prefix(&home) {
            if rel.is_empty() {
                return "~".into();
            }
            return format!("~{}", rel.replace('/', " › "));
        }
    }
    if s == "/" {
        "/".into()
    } else {
        s.replace('/', " › ")
    }
}

fn dibujar_top_bar(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let st_bg = Style::default().bg(p.panel).fg(p.texto);
    f.render_widget(Block::default().style(st_bg), area);

    let ruta_txt = formato_ruta_corta(app.dir_actual());
    let mut izq = vec![
        Span::styled(" ◈ ", Style::default().fg(p.acento).bg(p.panel)),
        Span::styled(
            "TERMI-FILES",
            Style::default()
                .fg(p.texto)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", st_bg),
        Span::styled(
            recortar_ancho(&ruta_txt, (area.width as usize / 2).max(20)),
            Style::default().fg(p.carpeta).bg(p.panel),
        ),
    ];
    if let Some(rama) = &app.panel_activo().git_rama {
        izq.push(Span::styled("  ", st_bg));
        izq.push(Span::styled(
            format!(" ⎇ {rama} "),
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.exito)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let centro = if let Some((msg, _)) = &app.toast {
        vec![Span::styled(
            format!(" {msg} "),
            Style::default()
                .fg(p.aviso)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        )]
    } else if let Some((acc, rutas)) = &app.portapapeles {
        let lbl = if *acc == AccionPortapapeles::Copiar {
            "Copiando"
        } else {
            "Moviendo"
        };
        vec![Span::styled(
            format!(" {lbl} {} elemento(s) · [p] Pegar ", rutas.len()),
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.aviso)
                .add_modifier(Modifier::BOLD),
        )]
    } else {
        Vec::new()
    };

    let flecha_ord = if app.config.orden_desc { "↓" } else { "↑" };
    let der = vec![
        Span::styled(
            format!("{} {flecha_ord}  ", app.config.orden.etiqueta()),
            Style::default().fg(p.tenue).bg(p.panel),
        ),
        Span::styled(
            format!("{} ", app.config.tema.nombre()),
            Style::default().fg(p.acento).bg(p.panel),
        ),
    ];

    let izq_w: u16 = izq.iter().map(|s| s.width()).sum::<usize>() as u16 + 1;
    let der_w: u16 = der.iter().map(|s| s.width()).sum::<usize>() as u16 + 1;

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(izq_w.min(area.width.saturating_sub(der_w + 4))),
            Constraint::Min(0),
            Constraint::Length(der_w),
        ])
        .split(area);

    f.render_widget(Paragraph::new(Line::from(izq)).style(st_bg), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(centro))
            .alignment(Alignment::Center)
            .style(st_bg),
        cols[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(der))
            .alignment(Alignment::Right)
            .style(st_bg),
        cols[2],
    );
}

fn dibujar_cuerpo(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    let mostrar_lug = app.config.mostrar_lugares && area.width >= 82;

    if app.config.doble_panel {
        app.area_previa = Rect::default();
        if mostrar_lug {
            let w_lug = (area.width / 6).clamp(18, 22);
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(w_lug),
                    Constraint::Percentage(50),
                    Constraint::Percentage(50),
                ])
                .split(area);
            dibujar_lugares(f, app, cols[0], p);
            dibujar_panel_archivos(f, app, cols[1], false, p);
            dibujar_panel_archivos(f, app, cols[2], true, p);
        } else {
            app.area_lugares = Rect::default();
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(area);
            dibujar_panel_archivos(f, app, cols[0], false, p);
            dibujar_panel_archivos(f, app, cols[1], true, p);
        }
        return;
    }

    app.area_secundario = Rect::default();
    if mostrar_lug {
        let w_lug = (area.width / 6).clamp(18, 22);
        let resto = area.width.saturating_sub(w_lug);
        let w_lista = (resto * 52 / 100).max(30);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(w_lug),
                Constraint::Length(w_lista),
                Constraint::Min(24),
            ])
            .split(area);
        dibujar_lugares(f, app, cols[0], p);
        dibujar_panel_archivos(f, app, cols[1], false, p);
        dibujar_panel_previa(f, app, cols[2], p);
    } else {
        app.area_lugares = Rect::default();
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(area);
        dibujar_panel_archivos(f, app, cols[0], false, p);
        dibujar_panel_previa(f, app, cols[1], p);
    }
}

fn dibujar_lugares(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_lugares = area;
    let enf = app.foco == PanelFoco::Lugares;
    let bloque = Block::default()
        .title(" Lugares ")
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.sidebar).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let dir_act = app.dir_actual().clone();
    let w = inner.width as usize;

    for (idx, lug) in app.lugares.iter().enumerate() {
        let y = inner.y + idx as u16;
        if y >= inner.y + inner.height {
            break;
        }
        let activa = lug.ruta == dir_act;
        let sel = enf && idx == app.sel_lugar;
        let bg = if sel || activa { p.sel } else { p.sidebar };
        let rect = Rect::new(inner.x, y, inner.width, 1);
        app.hits_lugares.push(HitLugar { rect, idx });

        let col_ico = if lug.es_favorito {
            p.aviso
        } else if activa {
            p.acento
        } else {
            p.carpeta
        };
        let nom = recortar_ancho(&lug.nombre, w.saturating_sub(5));
        let pad = w.saturating_sub(4 + nom.width());
        let linea = Line::from(vec![
            Span::styled(
                if activa || sel { "▌" } else { " " },
                Style::default().fg(p.acento).bg(bg),
            ),
            Span::styled(format!(" {} ", lug.icono), Style::default().fg(col_ico).bg(bg)),
            Span::styled(
                nom,
                Style::default()
                    .fg(if activa || sel { p.texto } else { p.tenue })
                    .bg(bg)
                    .add_modifier(if activa { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
        ]);
        f.render_widget(Paragraph::new(linea), rect);
    }
}

fn color_tipo(tipo: TipoArchivo, p: &Paleta) -> Color {
    match tipo {
        TipoArchivo::Carpeta => p.carpeta,
        TipoArchivo::Imagen => p.morado,
        TipoArchivo::Video => p.peligro,
        TipoArchivo::Audio => p.exito,
        TipoArchivo::Codigo => p.acento,
        TipoArchivo::Markdown => p.texto,
        TipoArchivo::Comprimido => p.aviso,
        TipoArchivo::Pdf => p.peligro,
        TipoArchivo::Ejecutable => p.exito,
        TipoArchivo::Otro => p.tenue,
    }
}

fn dibujar_panel_archivos(
    f: &mut Frame,
    app: &mut App,
    area: Rect,
    es_secundario: bool,
    p: &Paleta,
) {
    if es_secundario {
        app.area_secundario = area;
    } else {
        app.area_principal = area;
    }

    let es_panel_activo = app.panel_activo_es_der == es_secundario;
    let enf = if es_secundario {
        app.foco == PanelFoco::Secundario
    } else {
        app.foco == PanelFoco::Principal
    };

    let (dir_clone, filtro, entradas, sel, marcados): (
        String,
        String,
        Vec<Entrada>,
        usize,
        std::collections::BTreeSet<std::path::PathBuf>,
    ) = {
        let pd: &PanelDir = if es_secundario {
            &app.panel_der
        } else {
            &app.panel_izq
        };
        (
            pd.dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("/")
                .to_string(),
            pd.filtro.clone(),
            pd.filtradas().into_iter().cloned().collect(),
            pd.sel,
            pd.marcados.clone(),
        )
    };

    let filtrando = app.modo == Modo::Filtrar && es_panel_activo;
    let partes = if filtrando || !filtro.is_empty() {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(4)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(0), Constraint::Min(4)])
            .split(area)
    };

    if filtrando || !filtro.is_empty() {
        let bf = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if filtrando { p.borde_activo } else { p.borde }))
            .style(Style::default().bg(p.sidebar).fg(p.texto));
        let inn = bf.inner(partes[0]);
        f.render_widget(bf, partes[0]);
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ⌕ ", Style::default().fg(p.acento)),
                Span::styled(filtro.clone(), Style::default().fg(p.texto)),
            ])),
            inn,
        );
        if filtrando {
            let cx = inn.x + 3 + filtro.width() as u16;
            f.set_cursor_position(Position::new(
                cx.min(inn.x + inn.width.saturating_sub(1)),
                inn.y,
            ));
        }
    }

    let sel_info = if !marcados.is_empty() {
        format!(" · {} sel.", marcados.len())
    } else {
        String::new()
    };
    let titulo = format!(" {dir_clone} ({}){sel_info} ", entradas.len());

    let bloque = Block::default()
        .title(titulo)
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.canvas).fg(p.texto));
    let inner = bloque.inner(partes[1]);
    f.render_widget(bloque, partes[1]);

    if entradas.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "  Carpeta vacía",
                Style::default().fg(p.tenue),
            )),
            inner,
        );
        return;
    }

    let vis = inner.height as usize;
    let sel_clamped = sel.min(entradas.len().saturating_sub(1));
    let offset = sel_clamped
        .saturating_sub(vis / 2)
        .min(entradas.len().saturating_sub(vis));
    let w = inner.width as usize;

    for (slot, (idx, e)) in entradas
        .iter()
        .enumerate()
        .skip(offset)
        .take(vis)
        .enumerate()
    {
        let y = inner.y + slot as u16;
        let es_sel = idx == sel_clamped && es_panel_activo;
        let marcado = marcados.contains(&e.ruta);
        let bg = if es_sel {
            p.sel
        } else if marcado {
            p.marca_bg
        } else {
            p.canvas
        };

        let rect = Rect::new(inner.x, y, inner.width, 1);
        app.hits_entradas.push(HitEntrada {
            rect,
            idx,
            es_secundario,
        });

        let tam_txt = if e.es_dir {
            "   dir".to_string()
        } else {
            format!("{:>6}", formato_tamano(e.tamano))
        };
        let fecha_txt = if w >= 44 {
            format!("  {}", formato_fecha_corta(e.modificado))
        } else {
            String::new()
        };
        let git_txt = if !e.git_estado.is_empty() {
            format!(" {}", e.git_estado)
        } else {
            String::new()
        };
        let git_col = match e.git_estado.as_str() {
            "M" => p.aviso,
            "A" | "?" => p.exito,
            "D" => p.peligro,
            _ => p.tenue,
        };

        let ico = e.tipo.icono();
        let col_ico = color_tipo(e.tipo, p);
        let marca_ch = if marcado { "●" } else { " " };
        let nom_suf = if e.es_dir {
            format!("{}/", e.nombre)
        } else if e.es_enlace {
            format!("{} →", e.nombre)
        } else {
            e.nombre.clone()
        };

        let der_w = git_txt.width() + tam_txt.width() + fecha_txt.width() + 2;
        let izq_pref = 2 + ico.width() + 2; // "▌●" + ico + "  "
        let max_nom = w.saturating_sub(izq_pref + der_w);
        let nom_rec = recortar_ancho(&nom_suf, max_nom);
        let pad = w.saturating_sub(izq_pref + nom_rec.width() + der_w);

        let mut spans = vec![
            Span::styled(
                if es_sel { "▌" } else { " " },
                Style::default().fg(p.acento).bg(bg),
            ),
            Span::styled(
                marca_ch,
                Style::default().fg(p.aviso).bg(bg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {ico} "), Style::default().fg(col_ico).bg(bg)),
            Span::styled(
                nom_rec,
                Style::default()
                    .fg(if e.es_dir { p.carpeta } else { p.texto })
                    .bg(bg)
                    .add_modifier(if es_sel || e.es_dir {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
        ];
        if !git_txt.is_empty() {
            spans.push(Span::styled(
                git_txt,
                Style::default().fg(git_col).bg(bg).add_modifier(Modifier::BOLD),
            ));
        }
        spans.push(Span::styled(
            format!(" {tam_txt}"),
            Style::default().fg(p.tenue).bg(bg),
        ));
        if !fecha_txt.is_empty() {
            spans.push(Span::styled(fecha_txt, Style::default().fg(p.tenue).bg(bg)));
        }
        spans.push(Span::styled(" ", Style::default().bg(bg)));

        f.render_widget(Paragraph::new(Line::from(spans)), rect);
    }
}

fn dibujar_panel_previa(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_previa = area;
    let enf = app.foco == PanelFoco::Previa;
    let bloque = Block::default()
        .title(" Vista previa ")
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.sidebar).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let Some(e) = app.panel_activo().actual().cloned() else {
        return;
    };

    let partes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Cabecera metadatos
            Constraint::Min(4),    // Contenido vista previa
        ])
        .split(inner);

    // Cabecera de archivo
    let cab = vec![
        Line::from(vec![
            Span::styled(" ", Style::default().bg(p.panel)),
            Span::styled(
                recortar_ancho(&e.nombre, partes[0].width.saturating_sub(2) as usize),
                Style::default()
                    .fg(p.texto)
                    .bg(p.panel)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                format!(
                    " {}  ·  {}  ·  {}",
                    e.permisos,
                    if e.es_dir {
                        "Carpeta".into()
                    } else {
                        formato_tamano(e.tamano)
                    },
                    formato_fecha_corta(e.modificado)
                ),
                Style::default().fg(p.tenue).bg(p.panel),
            ),
        ]),
        Line::from(Span::styled(
            "─".repeat(partes[0].width as usize),
            Style::default().fg(p.borde),
        )),
    ];
    f.render_widget(
        Block::default().style(Style::default().bg(p.panel)),
        Rect::new(partes[0].x, partes[0].y, partes[0].width, 2),
    );
    f.render_widget(Paragraph::new(cab), partes[0]);

    let area_body = Rect::new(
        partes[1].x + 1,
        partes[1].y,
        partes[1].width.saturating_sub(2),
        partes[1].height,
    );

    // Imagen o fotograma de video
    if matches!(e.tipo, TipoArchivo::Imagen | TipoArchivo::Video) {
        let clave = e.ruta.to_string_lossy().to_string();
        if let Some(img) = app.imagenes.get(&clave) {
            let mut lineas = imagen_a_lineas(img);
            lineas.push(Line::from(""));
            let hint = if e.tipo == TipoArchivo::Video {
                "[Enter / v] Reproducir video HD en terminal · [o] Sistema"
            } else {
                "[Enter / v] Ver imagen HD en terminal · [^Y] Copiar"
            };
            lineas.push(Line::from(Span::styled(
                recortar_ancho(hint, area_body.width as usize),
                Style::default().fg(p.acento),
            )));
            f.render_widget(
                Paragraph::new(lineas).alignment(Alignment::Center),
                area_body,
            );
            return;
        }
    }

    let lineas = generar_vista_previa_texto(&e, p, 200);
    let max_scroll = lineas.len().saturating_sub(area_body.height as usize);
    if app.scroll_previa > max_scroll {
        app.scroll_previa = max_scroll;
    }
    let vis: Vec<Line> = lineas
        .into_iter()
        .skip(app.scroll_previa)
        .take(area_body.height as usize)
        .collect();
    f.render_widget(Paragraph::new(vis), area_body);
}

fn dibujar_barra_inferior(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let st = Style::default().bg(p.sidebar).fg(p.tenue);
    let items: &[(&str, &str)] = match app.modo {
        Modo::Filtrar => &[("⏎", "Aplicar filtro"), ("Esc", "Limpiar")],
        Modo::BuscarGlobal => &[("↑↓", "Elegir"), ("⏎", "Ir al archivo"), ("Esc", "Cerrar")],
        Modo::Crear | Modo::Renombrar | Modo::Comprimir => &[("⏎", "Confirmar"), ("Esc", "Cancelar")],
        Modo::ConfirmarBorrar => &[("s / ⏎", "Eliminar definitivamente"), ("n / Esc", "Cancelar")],
        _ => &[
            ("⏎/→", "Abrir"),
            ("g", "Ir aquí"),
            ("t", "Shell"),
            ("Espacio", "Sel."),
            ("y/x/p", "Cop/Mov"),
            ("n/r", "Nuevo/Ren."),
            ("d", "Papelera"),
            ("^Y", "Portapap."),
            ("/", "Filtrar"),
            ("^F", "Buscar"),
            ("F4", "2P"),
            ("F2", "Tema"),
            ("?", "Ayuda"),
            ("q/Q", "Salir"),
        ],
    };

    let mut spans = vec![Span::styled(" ", st)];
    for (i, (k, d)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::default().fg(p.borde).bg(p.sidebar)));
        }
        spans.push(Span::styled(
            *k,
            Style::default()
                .fg(p.acento)
                .bg(p.sidebar)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {d}"), st));
    }
    f.render_widget(Paragraph::new(Line::from(spans)).style(st), area);
}

fn dibujar_modal_input(f: &mut Frame, titulo: &str, desc: &str, val: &str, area: Rect, p: &Paleta) {
    let r = centrar_rect(area, 62.min(area.width.saturating_sub(4)), 7);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(titulo)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let lineas = vec![
        Line::from(Span::styled(format!("  {desc}"), Style::default().fg(p.tenue))),
        Line::from(""),
        Line::from(Span::styled(
            format!("  {val}▍"),
            Style::default().fg(p.texto).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  [⏎] Confirmar   ·   [Esc] Cancelar",
            Style::default().fg(p.tenue),
        )),
    ];
    f.render_widget(Paragraph::new(lineas), inner);
}

fn dibujar_modal_confirmar_borrar(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let obj = app.panel_activo().objetivos();
    let r = centrar_rect(area, 58.min(area.width.saturating_sub(4)), 8);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Eliminar permanentemente ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.peligro))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let desc = if obj.len() == 1 {
        format!(
            "¿Eliminar permanentemente '{}'?",
            obj[0].file_name().unwrap_or_default().to_string_lossy()
        )
    } else {
        format!("¿Eliminar permanentemente {} elementos?", obj.len())
    };
    let lineas = vec![
        Line::from(""),
        Line::from(Span::styled(
            desc,
            Style::default().fg(p.peligro).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "Esta acción no se puede deshacer (usa [d] para Papelera).",
            Style::default().fg(p.tenue),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("[s / ⏎] ", Style::default().fg(p.peligro).add_modifier(Modifier::BOLD)),
            Span::styled("Sí, eliminar   ·   ", Style::default().fg(p.texto)),
            Span::styled("[n / Esc] ", Style::default().fg(p.acento).add_modifier(Modifier::BOLD)),
            Span::styled("Cancelar", Style::default().fg(p.tenue)),
        ]),
    ];
    f.render_widget(Paragraph::new(lineas).alignment(Alignment::Center), inner);
}

fn dibujar_modal_busqueda_global(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let r = centrar_rect(
        area,
        (area.width * 3 / 4).clamp(52, 86),
        (area.height * 3 / 4).clamp(14, 24),
    );
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Búsqueda recursiva (^F) ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let mut lineas = vec![
        Line::from(vec![
            Span::styled(" ⌕ ", Style::default().fg(p.acento).add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("{}▍", app.consulta_global),
                Style::default().fg(p.texto).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            "─".repeat(inner.width as usize),
            Style::default().fg(p.borde),
        )),
    ];

    let base = app.dir_actual();
    let max_vis = inner.height.saturating_sub(3) as usize;
    let off = app
        .sel_global
        .saturating_sub(max_vis / 2)
        .min(app.resultados_global.len().saturating_sub(max_vis));
    for (i, ruta) in app
        .resultados_global
        .iter()
        .enumerate()
        .skip(off)
        .take(max_vis)
    {
        let sel = i == app.sel_global;
        let rel = ruta
            .strip_prefix(base)
            .unwrap_or(ruta)
            .to_string_lossy()
            .to_string();
        let st = if sel {
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.acento)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(p.texto).bg(p.panel)
        };
        lineas.push(Line::from(Span::styled(
            format!(" {} ", recortar_ancho(&rel, inner.width as usize - 2)),
            st,
        )));
    }
    f.render_widget(Paragraph::new(lineas), inner);
}

fn dibujar_modal_ayuda(f: &mut Frame, area: Rect, p: &Paleta) {
    let r = centrar_rect(area, 78.min(area.width.saturating_sub(4)), 25);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Atajos de termi-files ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let atajos = [
        ("↑ / ↓  (o j / k)", "Moverse por archivos, lugares o vista previa"),
        ("Enter / →  |  ←", "Entrar / abrir (HD o editor)  |  Subir carpeta"),
        ("Tab  |  F4", "Cambiar foco de panel  |  Activar Doble Panel"),
        ("Espacio / Shift+↑↓", "Seleccionar varios archivos o carpetas"),
        ("Ctrl+A", "Seleccionar o deseleccionar todos"),
        ("y / x / p", "Copiar / Cortar / Pegar (sin sobrescribir)"),
        ("n / r", "Crear archivo o carpeta (termina en /) / Renombrar"),
        ("d / D", "Enviar a la Papelera / Eliminar permanentemente"),
        ("c / u", "Comprimir en .zip / Extraer .zip o .tar.gz"),
        ("Ctrl+Y / Clic der.", "Copiar archivo o imagen real al portapapeles"),
        ("Ctrl+K", "Copiar ruta absoluta al portapapeles"),
        ("v / o / e", "Ver imagen/video HD / Abrir sistema / Editar $EDITOR"),
        ("/  |  Ctrl+F", "Filtrar carpeta actual  |  Búsqueda recursiva"),
        (".  |  s / S", "Mostrar ocultos  |  Cambiar orden / Invertir"),
        ("b / g / t", "Favorito ★ / Dejar terminal aquí / Subshell aquí"),
        ("F2 / ^L / q / Q", "Tema / Lugares / Salir aquí (cd) / Salir sin cd"),
    ];

    let mut lineas = Vec::new();
    for (k, d) in atajos {
        lineas.push(Line::from(vec![
            Span::styled(
                format!("  {k:<21}"),
                Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(p.texto)),
        ]));
    }
    lineas.push(Line::from(""));
    lineas.push(Line::from(Span::styled(
        "  Pulsa Esc o Enter para cerrar",
        Style::default().fg(p.tenue),
    )));
    f.render_widget(Paragraph::new(lineas), inner);
}

fn centrar_rect(area: Rect, w: u16, h: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w.min(area.width), h.min(area.height))
}

fn recortar_ancho(s: &str, max_w: usize) -> String {
    if max_w == 0 {
        return String::new();
    }
    if s.width() <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    let lim = max_w.saturating_sub(1);
    for ch in s.chars() {
        let cw = ch.width().unwrap_or(0);
        if w + cw > lim {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}
