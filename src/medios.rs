use crate::tipos::{cmd, ImagenRgb, Msg, TipoArchivo};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use ratatui::{
    crossterm::{
        event::{self, Event, KeyCode},
        terminal,
    },
    style::{Color, Style},
    text::{Line, Span},
};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::Stdio,
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct MetaVisor {
    pub ruta: String,
    pub nombre: String,
    pub tipo: TipoArchivo,
    pub tamano_txt: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionVisor {
    Cerrar,
    AbrirSistema,
    Copiar,
}

pub fn abrir_en_sistema(ruta: &Path) {
    let target = ruta.to_string_lossy().to_string();
    thread::spawn(move || {
        #[cfg(target_os = "macos")]
        let _ = cmd("open").arg(&target).output();
        #[cfg(target_os = "linux")]
        let _ = cmd("xdg-open").arg(&target).output();
    });
}

pub fn decodificar_miniatura_async(
    clave: String,
    ruta: String,
    ancho_max: usize,
    alto_max: usize,
    tx: Sender<Msg>,
) {
    thread::spawn(move || {
        if let Some(img) = decodificar_con_ffmpeg(&ruta, ancho_max, alto_max) {
            let _ = tx.send(Msg::ImagenLista { clave, imagen: img });
        }
    });
}

fn decodificar_con_ffmpeg(ruta: &str, ancho_max: usize, alto_max: usize) -> Option<ImagenRgb> {
    if !Path::new(ruta).exists() {
        return None;
    }
    let (orig_w, orig_h) = dimensiones_con_ffprobe(ruta).unwrap_or((ancho_max, alto_max));
    let escala = (ancho_max as f64 / orig_w.max(1) as f64)
        .min(alto_max as f64 / orig_h.max(1) as f64)
        .min(1.0);
    let w = ((orig_w as f64 * escala).round() as usize).clamp(8, ancho_max);
    let mut h = ((orig_h as f64 * escala).round() as usize).clamp(4, alto_max);
    if h % 2 == 1 {
        h = (h + 1).min(alto_max);
    }

    let filtro = format!("scale={w}:{h}:flags=lanczos");
    let out = cmd("ffmpeg")
        .args([
            "-v", "error", "-i", ruta, "-frames:v", "1", "-vf", &filtro, "-f", "rawvideo",
            "-pix_fmt", "rgb24", "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < w * h * 3 {
        return None;
    }
    Some(ImagenRgb {
        ancho: w,
        alto: h,
        rgb: out.stdout[..w * h * 3].to_vec(),
    })
}

pub fn dimensiones_con_ffprobe(ruta: &str) -> Option<(usize, usize)> {
    let out = cmd("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=s=x:p=0",
            ruta,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let mut partes = s.trim().split('x');
    let w: usize = partes.next()?.parse().ok()?;
    let h: usize = partes.next()?.parse().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

pub fn imagen_a_lineas(img: &ImagenRgb) -> Vec<Line<'static>> {
    let mut lineas = Vec::with_capacity(img.alto.div_ceil(2));
    for y in (0..img.alto).step_by(2) {
        let mut spans = Vec::with_capacity(img.ancho);
        for x in 0..img.ancho {
            let i_top = (y * img.ancho + x) * 3;
            let top = Color::Rgb(img.rgb[i_top], img.rgb[i_top + 1], img.rgb[i_top + 2]);
            let bot = if y + 1 < img.alto {
                let i_bot = ((y + 1) * img.ancho + x) * 3;
                Color::Rgb(img.rgb[i_bot], img.rgb[i_bot + 1], img.rgb[i_bot + 2])
            } else {
                top
            };
            spans.push(Span::styled("▀", Style::default().fg(top).bg(bot)));
        }
        lineas.push(Line::from(spans));
    }
    lineas
}

fn kitty_escape(payload: &str, en_tmux: bool) -> String {
    if en_tmux {
        format!("\x1bPtmux;\x1b\x1b_G{payload}\x1b\x1b\\\x1b\\")
    } else {
        format!("\x1b_G{payload}\x1b\\")
    }
}

pub fn mostrar_imagen_hd(meta: &MetaVisor) -> io::Result<AccionVisor> {
    let en_tmux = std::env::var("TMUX").is_ok();
    let (cols, rows) = terminal::size().unwrap_or((120, 40));
    let png = convertir_a_png(&meta.ruta)
        .ok_or_else(|| io::Error::other("No se pudo decodificar la imagen"))?;
    let (img_w, img_h) = dimensiones_con_ffprobe(&meta.ruta).unwrap_or((800, 600));

    let max_cols = cols.saturating_sub(4).max(20) as f64;
    let max_rows = rows.saturating_sub(4).max(10) as f64;
    let aspect = img_w as f64 / img_h.max(1) as f64;
    let mut disp_rows = max_rows;
    let mut disp_cols = disp_rows * aspect * 2.0;
    if disp_cols > max_cols {
        disp_cols = max_cols;
        disp_rows = (disp_cols / (aspect * 2.0)).max(4.0);
    }
    let dc = (disp_cols.round() as u16).clamp(4, cols.saturating_sub(2));
    let dr = (disp_rows.round() as u16).clamp(3, rows.saturating_sub(4));
    let start_col = (cols.saturating_sub(dc) / 2) + 1;
    let start_row = 2 + (rows.saturating_sub(4).saturating_sub(dr) / 2);

    let mut out = io::stdout();
    write!(out, "\x1b[?25l\x1b[48;2;15;19;25m\x1b[2J")?;
    write!(
        out,
        "\x1b[1;1H\x1b[38;2;96;165;250m ◈ \x1b[1m\x1b[38;2;233;238;246mTERMI-FILES\x1b[0m\x1b[48;2;15;19;25m\x1b[38;2;136;150;171m  ·  {}  ({}×{} · {})",
        meta.nombre, img_w, img_h, meta.tamano_txt
    )?;
    write!(out, "\x1b[{start_row};{start_col}H")?;

    let b64 = B64.encode(&png);
    let chunks: Vec<&str> = b64
        .as_bytes()
        .chunks(4096)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    for (i, ch) in chunks.iter().enumerate() {
        let more = if i + 1 < chunks.len() { 1 } else { 0 };
        let payload = if i == 0 {
            format!("a=T,f=100,i=88,c={dc},r={dr},q=2,m={more};{ch}")
        } else {
            format!("m={more};{ch}")
        };
        write!(out, "{}", kitty_escape(&payload, en_tmux))?;
    }

    write!(
        out,
        "\x1b[{rows};1H\x1b[48;2;26;33;44m\x1b[2K\x1b[38;2;96;165;250m [c]\x1b[38;2;233;238;246m Copiar   \x1b[38;2;96;165;250m[o]\x1b[38;2;233;238;246m Abrir en sistema   \x1b[38;2;136;150;171m[Esc / Enter] Volver"
    )?;
    out.flush()?;

    let accion = loop {
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(k) = event::read()? {
                match k.code {
                    KeyCode::Char('c') | KeyCode::Char('C') => break AccionVisor::Copiar,
                    KeyCode::Char('o') | KeyCode::Char('O') => break AccionVisor::AbrirSistema,
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char(' ') => {
                        break AccionVisor::Cerrar
                    }
                    _ => {}
                }
            }
        }
    };

    write!(out, "{}", kitty_escape("a=d,d=i,i=88,q=2", en_tmux))?;
    write!(out, "\x1b[0m\x1b[2J\x1b[?25h")?;
    out.flush()?;
    Ok(accion)
}

pub fn reproducir_video_en_terminal(meta: &MetaVisor) -> io::Result<AccionVisor> {
    let (cols, rows) = terminal::size().unwrap_or((120, 40));
    let (vw, vh) = dimensiones_con_ffprobe(&meta.ruta).unwrap_or((1280, 720));

    let max_cols = cols.saturating_sub(4).max(20) as f64;
    let max_rows = rows.saturating_sub(4).max(10) as f64;
    let aspect = vw as f64 / vh.max(1) as f64;
    let mut dr = max_rows;
    let mut dc = dr * aspect * 2.0;
    if dc > max_cols {
        dc = max_cols;
        dr = (dc / (aspect * 2.0)).max(6.0);
    }
    let vid_cols = (dc.round() as u16).clamp(12, cols.saturating_sub(2));
    let vid_rows = (dr.round() as u16).clamp(6, rows.saturating_sub(4));
    let vid_left = (cols.saturating_sub(vid_cols) / 2) + 1;
    let vid_top = 2 + (rows.saturating_sub(4).saturating_sub(vid_rows) / 2);

    let input_conf = std::env::temp_dir().join("termi-files-mpv-input.conf");
    let _ = fs::write(
        &input_conf,
        "ESC quit 0\nq quit 0\nENTER quit 0\nSPACE cycle pause\nc quit 10\nC quit 10\no quit 11\nO quit 11\n",
    );

    let mut out = io::stdout();
    write!(out, "\x1b[?25l\x1b[48;2;15;19;25m\x1b[2J")?;
    write!(
        out,
        "\x1b[1;1H\x1b[38;2;96;165;250m ◈ \x1b[1m\x1b[38;2;233;238;246mTERMI-FILES\x1b[0m\x1b[48;2;15;19;25m\x1b[38;2;136;150;171m  ·  {}  ({}×{} · {})",
        meta.nombre, vw, vh, meta.tamano_txt
    )?;
    write!(
        out,
        "\x1b[{rows};1H\x1b[48;2;26;33;44m\x1b[2K\x1b[38;2;96;165;250m [Espacio]\x1b[38;2;233;238;246m Pausa   \x1b[38;2;96;165;250m[c]\x1b[38;2;233;238;246m Copiar   \x1b[38;2;96;165;250m[o]\x1b[38;2;233;238;246m Sistema   \x1b[38;2;136;150;171m[Esc / q] Volver"
    )?;
    out.flush()?;

    let status = cmd("mpv")
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::null())
        .args([
            "--no-config",
            "--really-quiet",
            "--vo=kitty",
            "--vo-kitty-use-shm=yes",
            "--vo-kitty-auto-multiplexer-passthrough=yes",
            "--vo-kitty-config-clear=no",
            &format!("--vo-kitty-left={vid_left}"),
            &format!("--vo-kitty-top={vid_top}"),
            &format!("--vo-kitty-cols={vid_cols}"),
            &format!("--vo-kitty-rows={vid_rows}"),
            "--loop-file=inf",
            &format!("--input-conf={}", input_conf.to_string_lossy()),
            &meta.ruta,
        ])
        .status();

    let _ = fs::remove_file(&input_conf);
    write!(out, "\x1b[0m\x1b[2J\x1b[?25h")?;
    out.flush()?;

    match status.ok().and_then(|s| s.code()) {
        Some(10) => Ok(AccionVisor::Copiar),
        Some(11) => Ok(AccionVisor::AbrirSistema),
        _ => Ok(AccionVisor::Cerrar),
    }
}

fn convertir_a_png(ruta: &str) -> Option<Vec<u8>> {
    if ruta.to_lowercase().ends_with(".png") {
        if let Ok(b) = fs::read(ruta) {
            if b.starts_with(&[0x89, b'P', b'N', b'G']) {
                return Some(b);
            }
        }
    }
    let out = cmd("ffmpeg")
        .args([
            "-v", "error", "-i", ruta, "-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}
