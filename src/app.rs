use crate::{
    estado::{cargar_config, construir_lugares, guardar_config, ConfigUsuario},
    fs_ops::*,
    medios::{abrir_en_sistema, decodificar_miniatura_async, AccionVisor, MetaVisor},
    portapapeles::{copiar_archivos_sistema_async, copiar_rutas_texto_async},
    tipos::*,
};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::Rect,
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::Instant,
};

#[derive(Clone, Debug)]
pub struct HitLugar {
    pub rect: Rect,
    pub idx: usize,
}

#[derive(Clone, Debug)]
pub struct HitEntrada {
    pub rect: Rect,
    pub idx: usize,
    pub es_secundario: bool,
}

pub struct PanelDir {
    pub dir: PathBuf,
    pub entradas: Vec<Entrada>,
    pub sel: usize,
    pub marcados: BTreeSet<PathBuf>,
    pub filtro: String,
    pub git_rama: Option<String>,
    pub git_mapa: HashMap<String, String>,
}

impl PanelDir {
    pub fn nuevo(dir: PathBuf, cfg: &ConfigUsuario) -> Self {
        let mut p = Self {
            dir,
            entradas: Vec::new(),
            sel: 0,
            marcados: BTreeSet::new(),
            filtro: String::new(),
            git_rama: None,
            git_mapa: HashMap::new(),
        };
        p.recargar(cfg);
        p
    }

    pub fn recargar(&mut self, cfg: &ConfigUsuario) {
        let prev_ruta = self.actual().map(|e| e.ruta.clone());
        let (rama, mapa) = git_info_directorio(&self.dir);
        self.git_rama = rama;
        self.git_mapa = mapa;
        self.entradas = leer_directorio(
            &self.dir,
            cfg.mostrar_ocultos,
            cfg.orden,
            cfg.orden_desc,
            &self.git_mapa,
        );
        let vis = self.filtradas();
        if let Some(pr) = prev_ruta {
            if let Some(pos) = vis.iter().position(|e| e.ruta == pr) {
                self.sel = pos;
                return;
            }
        }
        if self.sel >= vis.len() && !vis.is_empty() {
            self.sel = vis.len() - 1;
        } else if vis.is_empty() {
            self.sel = 0;
        }
    }

    pub fn filtradas(&self) -> Vec<&Entrada> {
        let q = self.filtro.trim().to_lowercase();
        if q.is_empty() {
            return self.entradas.iter().collect();
        }
        self.entradas
            .iter()
            .filter(|e| e.nombre.to_lowercase().contains(&q))
            .collect()
    }

    pub fn actual(&self) -> Option<&Entrada> {
        self.filtradas().get(self.sel).copied()
    }

    pub fn objetivos(&self) -> Vec<PathBuf> {
        if !self.marcados.is_empty() {
            self.marcados.iter().cloned().collect()
        } else if let Some(e) = self.actual() {
            vec![e.ruta.clone()]
        } else {
            Vec::new()
        }
    }
}

pub struct App {
    pub salir: bool,
    pub salir_sin_cd: bool,
    pub dir_salida_override: Option<PathBuf>,
    pub modo: Modo,
    pub foco: PanelFoco,
    pub config: ConfigUsuario,

    pub lugares: Vec<Lugar>,
    pub sel_lugar: usize,
    pub panel_izq: PanelDir,
    pub panel_der: PanelDir,
    pub panel_activo_es_der: bool,

    pub portapapeles: Option<(AccionPortapapeles, Vec<PathBuf>)>,
    pub input_modal: String,
    pub borrar_permanente: bool,

    pub consulta_global: String,
    pub resultados_global: Vec<PathBuf>,
    pub sel_global: usize,

    pub scroll_previa: usize,
    pub imagenes: HashMap<String, ImagenRgb>,
    pub imagenes_pedidas: HashSet<String>,

    pub visor_pendiente: Option<MetaVisor>,
    pub editor_pendiente: Option<PathBuf>,
    pub subshell_pendiente: Option<PathBuf>,

    pub toast: Option<(String, Instant)>,

    pub area_lugares: Rect,
    pub area_principal: Rect,
    pub area_secundario: Rect,
    pub area_previa: Rect,
    pub hits_lugares: Vec<HitLugar>,
    pub hits_entradas: Vec<HitEntrada>,

    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl App {
    pub fn nuevo(dir_inicial: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let config = cargar_config();
        let lugares = construir_lugares(&config.favoritos);
        let dir_abs = fs::canonicalize(&dir_inicial).unwrap_or(dir_inicial);
        let panel_izq = PanelDir::nuevo(dir_abs.clone(), &config);
        let panel_der = PanelDir::nuevo(dir_abs, &config);

        let mut app = Self {
            salir: false,
            salir_sin_cd: false,
            dir_salida_override: None,
            modo: Modo::Normal,
            foco: PanelFoco::Principal,
            config,
            lugares,
            sel_lugar: 0,
            panel_izq,
            panel_der,
            panel_activo_es_der: false,
            portapapeles: None,
            input_modal: String::new(),
            borrar_permanente: false,
            consulta_global: String::new(),
            resultados_global: Vec::new(),
            sel_global: 0,
            scroll_previa: 0,
            imagenes: HashMap::new(),
            imagenes_pedidas: HashSet::new(),
            visor_pendiente: None,
            editor_pendiente: None,
            subshell_pendiente: None,
            toast: None,
            area_lugares: Rect::default(),
            area_principal: Rect::default(),
            area_secundario: Rect::default(),
            area_previa: Rect::default(),
            hits_lugares: Vec::new(),
            hits_entradas: Vec::new(),
            tx,
            rx,
        };
        app.solicitar_miniatura_actual();
        app
    }

    pub fn paleta(&self) -> Paleta {
        self.config.tema.paleta()
    }

    pub fn panel_activo(&self) -> &PanelDir {
        if self.config.doble_panel && self.panel_activo_es_der {
            &self.panel_der
        } else {
            &self.panel_izq
        }
    }

    pub fn panel_activo_mut(&mut self) -> &mut PanelDir {
        if self.config.doble_panel && self.panel_activo_es_der {
            &mut self.panel_der
        } else {
            &mut self.panel_izq
        }
    }

    pub fn dir_actual(&self) -> &PathBuf {
        &self.panel_activo().dir
    }

    pub fn mostrar_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn recargar_paneles(&mut self) {
        let cfg = self.config.clone();
        self.panel_izq.recargar(&cfg);
        if self.config.doble_panel {
            self.panel_der.recargar(&cfg);
        }
        self.solicitar_miniatura_actual();
    }

    pub fn navegar_a(&mut self, dir: PathBuf) {
        if !dir.is_dir() {
            return;
        }
        let canon = fs::canonicalize(&dir).unwrap_or(dir);
        let cfg = self.config.clone();
        let p = self.panel_activo_mut();
        p.dir = canon;
        p.sel = 0;
        p.filtro.clear();
        p.marcados.clear();
        p.recargar(&cfg);
        self.scroll_previa = 0;
        self.solicitar_miniatura_actual();
    }

    pub fn solicitar_miniatura_actual(&mut self) {
        let Some(e) = self.panel_activo().actual().cloned() else {
            return;
        };
        if matches!(e.tipo, TipoArchivo::Imagen | TipoArchivo::Video) {
            let clave = e.ruta.to_string_lossy().to_string();
            if !self.imagenes_pedidas.contains(&clave) {
                self.imagenes_pedidas.insert(clave.clone());
                decodificar_miniatura_async(clave.clone(), clave, 44, 24, self.tx.clone());
            }
        }
    }

    pub fn procesar_eventos_async(&mut self) {
        if let Some((_, t)) = &self.toast {
            if t.elapsed().as_secs() >= 4 {
                self.toast = None;
            }
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::ImagenLista { clave, imagen } => {
                    self.imagenes.insert(clave, imagen);
                }
                Msg::BusquedaGlobalLista { consulta, rutas } => {
                    if consulta == self.consulta_global {
                        self.resultados_global = rutas;
                        self.sel_global = 0;
                    }
                }
                Msg::Toast(t) => self.mostrar_toast(t),
            }
        }
    }

    pub fn manejar_tecla(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);

        if ctrl && k.code == KeyCode::Char('q') {
            self.salir = true;
            return;
        }
        if k.code == KeyCode::F(2) {
            self.config.tema = self.config.tema.siguiente();
            guardar_config(&self.config);
            self.mostrar_toast(format!("Tema: {}", self.config.tema.nombre()));
            return;
        }
        if k.code == KeyCode::F(4) {
            self.config.doble_panel = !self.config.doble_panel;
            if self.config.doble_panel {
                self.panel_der = PanelDir::nuevo(self.panel_izq.dir.clone(), &self.config);
            } else {
                self.panel_activo_es_der = false;
                if self.foco == PanelFoco::Secundario {
                    self.foco = PanelFoco::Principal;
                }
            }
            guardar_config(&self.config);
            self.mostrar_toast(if self.config.doble_panel {
                "Doble panel activado (Tab cambia de lado)"
            } else {
                "Vista clásica con vista previa"
            });
            return;
        }
        if k.code == KeyCode::F(1) {
            self.modo = if self.modo == Modo::Ayuda {
                Modo::Normal
            } else {
                Modo::Ayuda
            };
            return;
        }

        match self.modo {
            Modo::Ayuda => {
                if matches!(k.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?')) {
                    self.modo = Modo::Normal;
                }
            }
            Modo::Filtrar => self.tecla_filtrar(k),
            Modo::BuscarGlobal => self.tecla_buscar_global(k),
            Modo::Crear => self.tecla_crear(k),
            Modo::Renombrar => self.tecla_renombrar(k),
            Modo::Comprimir => self.tecla_comprimir(k),
            Modo::ConfirmarBorrar => self.tecla_confirmar_borrar(k),
            Modo::Normal => self.tecla_normal(k, ctrl, shift),
        }
    }

    fn tecla_normal(&mut self, k: KeyEvent, ctrl: bool, shift: bool) {
        if ctrl {
            match k.code {
                KeyCode::Char('y') => {
                    let rutas = self.panel_activo().objetivos();
                    if !rutas.is_empty() {
                        copiar_archivos_sistema_async(rutas, self.tx.clone());
                    }
                    return;
                }
                KeyCode::Char('k') => {
                    let rutas = self.panel_activo().objetivos();
                    if !rutas.is_empty() {
                        copiar_rutas_texto_async(rutas, self.tx.clone());
                    }
                    return;
                }
                KeyCode::Char('f') => {
                    self.consulta_global.clear();
                    self.resultados_global.clear();
                    self.sel_global = 0;
                    self.modo = Modo::BuscarGlobal;
                    return;
                }
                KeyCode::Char('l') => {
                    self.config.mostrar_lugares = !self.config.mostrar_lugares;
                    guardar_config(&self.config);
                    if !self.config.mostrar_lugares && self.foco == PanelFoco::Lugares {
                        self.foco = PanelFoco::Principal;
                    }
                    return;
                }
                KeyCode::Char('r') => {
                    self.recargar_paneles();
                    self.mostrar_toast("Carpeta actualizada");
                    return;
                }
                KeyCode::Char('a') => {
                    let p = self.panel_activo_mut();
                    let todas: Vec<PathBuf> = p.filtradas().iter().map(|e| e.ruta.clone()).collect();
                    if p.marcados.len() == todas.len() {
                        p.marcados.clear();
                    } else {
                        for r in todas {
                            p.marcados.insert(r);
                        }
                    }
                    return;
                }
                _ => return,
            }
        }

        match k.code {
            KeyCode::Char('q') => self.salir = true,
            KeyCode::Char('Q') => {
                self.salir_sin_cd = true;
                self.salir = true;
            }
            KeyCode::Char('g') => {
                let destino = match self.foco {
                    PanelFoco::Lugares => self
                        .lugares
                        .get(self.sel_lugar)
                        .map(|l| l.ruta.clone()),
                    PanelFoco::Principal | PanelFoco::Secundario => self
                        .panel_activo()
                        .actual()
                        .filter(|e| e.es_dir)
                        .map(|e| e.ruta.clone()),
                    PanelFoco::Previa => None,
                }
                .unwrap_or_else(|| self.dir_actual().to_path_buf());
                self.dir_salida_override = Some(destino);
                self.salir = true;
            }
            KeyCode::Tab => {
                if self.config.doble_panel {
                    self.panel_activo_es_der = !self.panel_activo_es_der;
                    self.foco = if self.panel_activo_es_der {
                        PanelFoco::Secundario
                    } else {
                        PanelFoco::Principal
                    };
                } else {
                    self.foco = match self.foco {
                        PanelFoco::Lugares => PanelFoco::Principal,
                        PanelFoco::Principal => PanelFoco::Previa,
                        PanelFoco::Previa | PanelFoco::Secundario => {
                            if self.config.mostrar_lugares {
                                PanelFoco::Lugares
                            } else {
                                PanelFoco::Principal
                            }
                        }
                    };
                }
                self.solicitar_miniatura_actual();
            }
            KeyCode::Up | KeyCode::Char('k') => match self.foco {
                PanelFoco::Lugares => self.sel_lugar = self.sel_lugar.saturating_sub(1),
                PanelFoco::Previa => self.scroll_previa = self.scroll_previa.saturating_sub(2),
                PanelFoco::Principal | PanelFoco::Secundario => {
                    self.mover_seleccion(-1, shift);
                }
            },
            KeyCode::Down | KeyCode::Char('j') => match self.foco {
                PanelFoco::Lugares => {
                    if self.sel_lugar + 1 < self.lugares.len() {
                        self.sel_lugar += 1;
                    }
                }
                PanelFoco::Previa => self.scroll_previa = self.scroll_previa.saturating_add(2),
                PanelFoco::Principal | PanelFoco::Secundario => {
                    self.mover_seleccion(1, shift);
                }
            },
            KeyCode::PageUp => self.scroll_previa = self.scroll_previa.saturating_sub(12),
            KeyCode::PageDown => self.scroll_previa = self.scroll_previa.saturating_add(12),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => match self.foco {
                PanelFoco::Lugares => {
                    if let Some(lug) = self.lugares.get(self.sel_lugar).cloned() {
                        self.navegar_a(lug.ruta);
                        self.foco = if self.panel_activo_es_der {
                            PanelFoco::Secundario
                        } else {
                            PanelFoco::Principal
                        };
                    }
                }
                PanelFoco::Principal | PanelFoco::Secundario | PanelFoco::Previa => {
                    self.abrir_elemento_actual(false);
                }
            },
            KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') => {
                if let Some(padre) = self.panel_activo().dir.parent().map(PathBuf::from) {
                    let anterior = self.panel_activo().dir.clone();
                    self.navegar_a(padre);
                    let pos = self
                        .panel_activo()
                        .filtradas()
                        .iter()
                        .position(|e| e.ruta == anterior);
                    if let Some(i) = pos {
                        self.panel_activo_mut().sel = i;
                    }
                    self.solicitar_miniatura_actual();
                }
            }
            KeyCode::Char(' ') => {
                if matches!(self.foco, PanelFoco::Principal | PanelFoco::Secundario) {
                    let ruta_opt = self.panel_activo().actual().map(|e| e.ruta.clone());
                    if let Some(r) = ruta_opt {
                        let p = self.panel_activo_mut();
                        if !p.marcados.remove(&r) {
                            p.marcados.insert(r);
                        }
                    }
                    self.mover_seleccion(1, false);
                }
            }
            KeyCode::Esc => {
                if !self.panel_activo().filtro.is_empty() {
                    self.panel_activo_mut().filtro.clear();
                } else if !self.panel_activo().marcados.is_empty() {
                    self.panel_activo_mut().marcados.clear();
                } else if self.portapapeles.is_some() {
                    self.portapapeles = None;
                    self.mostrar_toast("Portapapeles interno limpiado");
                }
            }
            KeyCode::Char('o') => self.abrir_elemento_actual(true),
            KeyCode::Char('e') => {
                if let Some(e) = self.panel_activo().actual().cloned() {
                    if !e.es_dir {
                        self.editor_pendiente = Some(e.ruta);
                    }
                }
            }
            KeyCode::Char('v') => {
                if let Some(e) = self.panel_activo().actual().cloned() {
                    if matches!(e.tipo, TipoArchivo::Imagen | TipoArchivo::Video) {
                        self.visor_pendiente = Some(MetaVisor {
                            ruta: e.ruta.to_string_lossy().to_string(),
                            nombre: e.nombre,
                            tipo: e.tipo,
                            tamano_txt: formato_tamano(e.tamano),
                        });
                    }
                }
            }
            KeyCode::Char('y') => {
                let rutas = self.panel_activo().objetivos();
                if !rutas.is_empty() {
                    let n = rutas.len();
                    self.portapapeles = Some((AccionPortapapeles::Copiar, rutas));
                    self.mostrar_toast(format!("{n} listo(s) para copiar · ve a destino y pulsa [p]"));
                }
            }
            KeyCode::Char('x') => {
                let rutas = self.panel_activo().objetivos();
                if !rutas.is_empty() {
                    let n = rutas.len();
                    self.portapapeles = Some((AccionPortapapeles::Cortar, rutas));
                    self.mostrar_toast(format!("{n} listo(s) para mover · ve a destino y pulsa [p]"));
                }
            }
            KeyCode::Char('p') => self.pegar_en_carpeta_actual(),
            KeyCode::Char('n') => {
                self.input_modal.clear();
                self.modo = Modo::Crear;
            }
            KeyCode::Char('r') => {
                if let Some(e) = self.panel_activo().actual() {
                    self.input_modal = e.nombre.clone();
                    self.modo = Modo::Renombrar;
                }
            }
            KeyCode::Char('d') => {
                let objetivos = self.panel_activo().objetivos();
                if objetivos.is_empty() {
                    return;
                }
                let mut ok = 0usize;
                for r in &objetivos {
                    if mover_a_papelera(r).is_ok() {
                        ok += 1;
                    }
                }
                self.panel_activo_mut().marcados.clear();
                self.recargar_paneles();
                self.mostrar_toast(format!("{ok} elemento(s) enviado(s) a la Papelera"));
            }
            KeyCode::Char('D') => {
                if !self.panel_activo().objetivos().is_empty() {
                    self.borrar_permanente = true;
                    self.modo = Modo::ConfirmarBorrar;
                }
            }
            KeyCode::Char('c') => {
                let obj = self.panel_activo().objetivos();
                if !obj.is_empty() {
                    let base = obj[0]
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("archivo");
                    self.input_modal = format!("{base}.zip");
                    self.modo = Modo::Comprimir;
                }
            }
            KeyCode::Char('u') => {
                if let Some(e) = self.panel_activo().actual().cloned() {
                    if e.tipo == TipoArchivo::Comprimido {
                        let dest = self.panel_activo().dir.clone();
                        match descomprimir_archivo(&e.ruta, &dest) {
                            Ok(()) => {
                                self.recargar_paneles();
                                self.mostrar_toast(format!("Extraído: {}", e.nombre));
                            }
                            Err(err) => self.mostrar_toast(err),
                        }
                    } else {
                        self.mostrar_toast("Selecciona un archivo .zip o .tar.gz para extraer");
                    }
                }
            }
            KeyCode::Char('.') => {
                self.config.mostrar_ocultos = !self.config.mostrar_ocultos;
                guardar_config(&self.config);
                self.recargar_paneles();
                self.mostrar_toast(if self.config.mostrar_ocultos {
                    "Mostrando archivos ocultos"
                } else {
                    "Archivos ocultos escondidos"
                });
            }
            KeyCode::Char('s') => {
                self.config.orden = self.config.orden.siguiente();
                guardar_config(&self.config);
                self.recargar_paneles();
                self.mostrar_toast(format!("Ordenar por: {}", self.config.orden.etiqueta()));
            }
            KeyCode::Char('S') => {
                self.config.orden_desc = !self.config.orden_desc;
                guardar_config(&self.config);
                self.recargar_paneles();
                self.mostrar_toast(if self.config.orden_desc {
                    "Orden descendente"
                } else {
                    "Orden ascendente"
                });
            }
            KeyCode::Char('b') => {
                let cur = self.panel_activo().dir.to_string_lossy().to_string();
                if let Some(pos) = self.config.favoritos.iter().position(|x| x == &cur) {
                    self.config.favoritos.remove(pos);
                    self.mostrar_toast("Carpeta quitada de favoritos");
                } else {
                    self.config.favoritos.push(cur);
                    self.mostrar_toast("Carpeta añadida a favoritos ★");
                }
                guardar_config(&self.config);
                self.lugares = construir_lugares(&self.config.favoritos);
            }
            KeyCode::Char('t') => {
                self.subshell_pendiente = Some(self.panel_activo().dir.clone());
            }
            KeyCode::Char('/') => {
                self.modo = Modo::Filtrar;
            }
            KeyCode::Char('?') => {
                self.modo = Modo::Ayuda;
            }
            _ => {}
        }
    }

    fn mover_seleccion(&mut self, delta: isize, extender: bool) {
        let len = self.panel_activo().filtradas().len();
        if len == 0 {
            return;
        }
        let cur = self.panel_activo().sel;
        let nuevo = (cur as isize + delta).clamp(0, (len - 1) as isize) as usize;
        if extender {
            let r_cur = self.panel_activo().filtradas().get(cur).map(|e| e.ruta.clone());
            let r_new = self.panel_activo().filtradas().get(nuevo).map(|e| e.ruta.clone());
            let p = self.panel_activo_mut();
            if let Some(r) = r_cur {
                p.marcados.insert(r);
            }
            if let Some(r) = r_new {
                p.marcados.insert(r);
            }
        }
        self.panel_activo_mut().sel = nuevo;
        self.scroll_previa = 0;
        self.solicitar_miniatura_actual();
    }

    fn abrir_elemento_actual(&mut self, forzar_sistema: bool) {
        let Some(e) = self.panel_activo().actual().cloned() else {
            return;
        };
        if forzar_sistema {
            abrir_en_sistema(&e.ruta);
            self.mostrar_toast(format!("Abriendo {}…", e.nombre));
            return;
        }
        if e.es_dir {
            self.navegar_a(e.ruta);
            return;
        }
        match e.tipo {
            TipoArchivo::Imagen | TipoArchivo::Video => {
                self.visor_pendiente = Some(MetaVisor {
                    ruta: e.ruta.to_string_lossy().to_string(),
                    nombre: e.nombre,
                    tipo: e.tipo,
                    tamano_txt: formato_tamano(e.tamano),
                });
            }
            TipoArchivo::Codigo | TipoArchivo::Markdown => {
                self.editor_pendiente = Some(e.ruta);
            }
            _ => {
                abrir_en_sistema(&e.ruta);
                self.mostrar_toast(format!("Abriendo {}…", e.nombre));
            }
        }
    }

    fn pegar_en_carpeta_actual(&mut self) {
        let Some((accion, rutas)) = self.portapapeles.clone() else {
            self.mostrar_toast("Nada en el portapapeles · usa [y] copiar o [x] cortar");
            return;
        };
        let dest_dir = self.panel_activo().dir.clone();
        let mut ok = 0usize;
        for src in &rutas {
            let nom = src
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("archivo");
            let dest = destino_sin_colision(&dest_dir, nom);
            let res = match accion {
                AccionPortapapeles::Copiar => copiar_recursivo(src, &dest),
                AccionPortapapeles::Cortar => mover_elemento(src, &dest),
            };
            if res.is_ok() {
                ok += 1;
            }
        }
        if accion == AccionPortapapeles::Cortar {
            self.portapapeles = None;
        }
        self.panel_activo_mut().marcados.clear();
        self.recargar_paneles();
        let verbo = if accion == AccionPortapapeles::Copiar {
            "copiado(s)"
        } else {
            "movido(s)"
        };
        self.mostrar_toast(format!("{ok} elemento(s) {verbo}"));
    }

    fn tecla_filtrar(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                self.panel_activo_mut().filtro.clear();
                self.panel_activo_mut().sel = 0;
                self.modo = Modo::Normal;
            }
            KeyCode::Enter => {
                self.modo = Modo::Normal;
                self.solicitar_miniatura_actual();
            }
            KeyCode::Backspace => {
                self.panel_activo_mut().filtro.pop();
                self.panel_activo_mut().sel = 0;
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.panel_activo_mut().filtro.push(c);
                self.panel_activo_mut().sel = 0;
            }
            _ => {}
        }
    }

    fn tecla_buscar_global(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Up => self.sel_global = self.sel_global.saturating_sub(1),
            KeyCode::Down => {
                if self.sel_global + 1 < self.resultados_global.len() {
                    self.sel_global += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(ruta) = self.resultados_global.get(self.sel_global).cloned() {
                    if ruta.is_dir() {
                        self.navegar_a(ruta);
                    } else if let Some(padre) = ruta.parent().map(PathBuf::from) {
                        self.navegar_a(padre);
                        let pos = self
                            .panel_activo()
                            .filtradas()
                            .iter()
                            .position(|e| e.ruta == ruta);
                        if let Some(i) = pos {
                            self.panel_activo_mut().sel = i;
                        }
                        self.solicitar_miniatura_actual();
                    }
                    self.modo = Modo::Normal;
                }
            }
            KeyCode::Backspace => {
                self.consulta_global.pop();
                buscar_global_async(
                    self.panel_activo().dir.clone(),
                    self.consulta_global.clone(),
                    self.tx.clone(),
                );
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.consulta_global.push(c);
                buscar_global_async(
                    self.panel_activo().dir.clone(),
                    self.consulta_global.clone(),
                    self.tx.clone(),
                );
            }
            _ => {}
        }
    }

    fn tecla_crear(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Backspace => {
                self.input_modal.pop();
            }
            KeyCode::Enter => {
                let raw = self.input_modal.trim().to_string();
                if !raw.is_empty() {
                    let base = self.panel_activo().dir.clone();
                    let es_dir = raw.ends_with('/');
                    let limpio = raw.trim_end_matches('/');
                    let target = base.join(limpio);
                    let res = if es_dir {
                        fs::create_dir_all(&target).map_err(|e| e.to_string())
                    } else {
                        if let Some(p) = target.parent() {
                            let _ = fs::create_dir_all(p);
                        }
                        fs::File::create(&target).map(|_| ()).map_err(|e| e.to_string())
                    };
                    match res {
                        Ok(()) => {
                            self.recargar_paneles();
                            self.mostrar_toast(if es_dir {
                                format!("Carpeta creada: {limpio}/")
                            } else {
                                format!("Archivo creado: {limpio}")
                            });
                        }
                        Err(e) => self.mostrar_toast(format!("Error: {e}")),
                    }
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_modal.push(c);
            }
            _ => {}
        }
    }

    fn tecla_renombrar(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Backspace => {
                self.input_modal.pop();
            }
            KeyCode::Enter => {
                let nuevo = self.input_modal.trim().to_string();
                if !nuevo.is_empty() {
                    if let Some(e) = self.panel_activo().actual().cloned() {
                        let dest = self.panel_activo().dir.join(&nuevo);
                        if dest.exists() {
                            self.mostrar_toast("Ya existe un elemento con ese nombre");
                        } else if let Err(err) = fs::rename(&e.ruta, &dest) {
                            self.mostrar_toast(format!("Error renombrando: {err}"));
                        } else {
                            self.recargar_paneles();
                            self.mostrar_toast(format!("Renombrado a {nuevo}"));
                        }
                    }
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_modal.push(c);
            }
            _ => {}
        }
    }

    fn tecla_comprimir(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Backspace => {
                self.input_modal.pop();
            }
            KeyCode::Enter => {
                let nom = self.input_modal.trim().to_string();
                let obj = self.panel_activo().objetivos();
                let base = self.panel_activo().dir.clone();
                if !nom.is_empty() && !obj.is_empty() {
                    match comprimir_zip(&base, &obj, &nom) {
                        Ok(dest) => {
                            self.panel_activo_mut().marcados.clear();
                            self.recargar_paneles();
                            self.mostrar_toast(format!(
                                "Creado: {}",
                                dest.file_name().unwrap_or_default().to_string_lossy()
                            ));
                        }
                        Err(e) => self.mostrar_toast(e),
                    }
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_modal.push(c);
            }
            _ => {}
        }
    }

    fn tecla_confirmar_borrar(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Enter => {
                let obj = self.panel_activo().objetivos();
                let mut ok = 0usize;
                for r in &obj {
                    if eliminar_permanente(r).is_ok() {
                        ok += 1;
                    }
                }
                self.panel_activo_mut().marcados.clear();
                self.recargar_paneles();
                self.mostrar_toast(format!("{ok} elemento(s) eliminado(s) permanentemente"));
                self.modo = Modo::Normal;
            }
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.modo = Modo::Normal;
            }
            _ => {}
        }
    }

    pub fn manejar_raton(&mut self, m: MouseEvent) {
        if self.modo != Modo::Normal {
            return;
        }
        let x = m.column;
        let y = m.row;
        let dentro = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;

        match m.kind {
            MouseEventKind::ScrollUp => {
                if dentro(self.area_previa) {
                    self.scroll_previa = self.scroll_previa.saturating_sub(3);
                } else if dentro(self.area_principal) || dentro(self.area_secundario) {
                    self.mover_seleccion(-1, false);
                }
            }
            MouseEventKind::ScrollDown => {
                if dentro(self.area_previa) {
                    self.scroll_previa = self.scroll_previa.saturating_add(3);
                } else if dentro(self.area_principal) || dentro(self.area_secundario) {
                    self.mover_seleccion(1, false);
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(h) = self.hits_entradas.iter().find(|h| dentro(h.rect)).cloned() {
                    self.panel_activo_es_der = h.es_secundario;
                    self.panel_activo_mut().sel = h.idx;
                    let rutas = self.panel_activo().objetivos();
                    if !rutas.is_empty() {
                        copiar_archivos_sistema_async(rutas, self.tx.clone());
                    }
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(h) = self.hits_lugares.iter().find(|h| dentro(h.rect)).cloned() {
                    if let Some(l) = self.lugares.get(h.idx).cloned() {
                        self.sel_lugar = h.idx;
                        self.navegar_a(l.ruta);
                    }
                    return;
                }
                if let Some(h) = self.hits_entradas.iter().find(|h| dentro(h.rect)).cloned() {
                    let ya_estaba = self.panel_activo_es_der == h.es_secundario
                        && self.panel_activo().sel == h.idx;
                    self.panel_activo_es_der = h.es_secundario;
                    self.foco = if h.es_secundario {
                        PanelFoco::Secundario
                    } else {
                        PanelFoco::Principal
                    };
                    self.panel_activo_mut().sel = h.idx;
                    self.scroll_previa = 0;
                    self.solicitar_miniatura_actual();
                    if ya_estaba {
                        self.abrir_elemento_actual(false);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn completar_visor(&mut self, ruta: String, accion: AccionVisor) {
        match accion {
            AccionVisor::AbrirSistema => {
                abrir_en_sistema(std::path::Path::new(&ruta));
                self.mostrar_toast("Abriendo en aplicación del sistema…");
            }
            AccionVisor::Copiar => {
                copiar_archivos_sistema_async(vec![PathBuf::from(ruta)], self.tx.clone());
            }
            AccionVisor::Cerrar => {}
        }
    }
}
