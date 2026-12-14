mod app;
mod estado;
mod fs_ops;
mod medios;
mod portapapeles;
mod tipos;
mod ui;

use app::App;
use ratatui::{
    backend::CrosstermBackend,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    Terminal,
};
use std::{fs, io, path::PathBuf, process::Command, time::Duration};
use tipos::TipoArchivo;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "termi-files {} — Gestor de archivos para la terminal\n\n\
             Uso:\n  termi-files [ruta]                Abre el gestor en la carpeta actual o indicada\n  \
             termi-files --cwd-file <archivo>  Guarda la última carpeta al salir (para cd en shell)\n",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("termi-files {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let mut cwd_file: Option<PathBuf> = None;
    let mut dir_inicial: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if let Some(val) = args[i].strip_prefix("--cwd-file=") {
            cwd_file = Some(PathBuf::from(val));
        } else if args[i] == "--cwd-file" && i + 1 < args.len() {
            cwd_file = Some(PathBuf::from(&args[i + 1]));
            i += 1;
        } else if !args[i].starts_with('-') {
            let p = PathBuf::from(&args[i]);
            if p.is_dir() {
                dir_inicial = Some(p);
            }
        }
        i += 1;
    }

    let start_dir = dir_inicial
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut app = App::nuevo(start_dir);

    loop {
        app.procesar_eventos_async();

        // Visor HD de imágenes o video directo en terminal
        if let Some(meta) = app.visor_pendiente.take() {
            execute!(terminal.backend_mut(), DisableMouseCapture)?;
            let accion = if meta.tipo == TipoArchivo::Video {
                medios::reproducir_video_en_terminal(&meta)
                    .unwrap_or(medios::AccionVisor::Cerrar)
            } else {
                medios::mostrar_imagen_hd(&meta).unwrap_or(medios::AccionVisor::Cerrar)
            };
            execute!(terminal.backend_mut(), EnableMouseCapture)?;
            terminal.clear()?;
            app.completar_visor(meta.ruta, accion);
            continue;
        }

        // Abrir archivo en $EDITOR
        if let Some(ruta) = app.editor_pendiente.take() {
            let _ = execute!(
                terminal.backend_mut(),
                DisableMouseCapture,
                LeaveAlternateScreen
            );
            let _ = disable_raw_mode();
            let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".into());
            let _ = Command::new(&editor).arg(&ruta).status();
            let _ = enable_raw_mode();
            let _ = execute!(
                terminal.backend_mut(),
                EnterAlternateScreen,
                EnableMouseCapture
            );
            terminal.clear()?;
            app.recargar_paneles();
            continue;
        }

        // Subshell temporal en la carpeta actual (`t`)
        if let Some(dir) = app.subshell_pendiente.take() {
            let _ = execute!(
                terminal.backend_mut(),
                DisableMouseCapture,
                LeaveAlternateScreen
            );
            let _ = disable_raw_mode();
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let _ = Command::new(&shell).current_dir(&dir).status();
            let _ = enable_raw_mode();
            let _ = execute!(
                terminal.backend_mut(),
                EnterAlternateScreen,
                EnableMouseCapture
            );
            terminal.clear()?;
            app.recargar_paneles();
            continue;
        }

        terminal.draw(|f| ui::dibujar(f, &mut app))?;

        if app.salir {
            break;
        }

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.manejar_tecla(k),
                Event::Mouse(m) => app.manejar_raton(m),
                _ => {}
            }
        }
    }

    if let Some(cf) = cwd_file {
        if !app.salir_sin_cd {
            let destino = app
                .dir_salida_override
                .as_deref()
                .unwrap_or_else(|| app.dir_actual());
            let _ = fs::write(cf, destino.to_string_lossy().as_bytes());
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), DisableMouseCapture, LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
