use crate::tipos::{Msg, TipoArchivo};
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::Sender,
    thread,
};

pub fn copiar_rutas_texto_async(rutas: Vec<PathBuf>, tx: Sender<Msg>) {
    thread::spawn(move || {
        let texto = rutas
            .iter()
            .map(|p| {
                std::fs::canonicalize(p)
                    .unwrap_or_else(|_| p.clone())
                    .to_string_lossy()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let ok = escribir_texto(&texto);
        let msg = if ok {
            if rutas.len() == 1 {
                "Ruta copiada al portapapeles".into()
            } else {
                format!("{} rutas copiadas al portapapeles", rutas.len())
            }
        } else {
            "No se pudo acceder al portapapeles".into()
        };
        let _ = tx.send(Msg::Toast(msg));
    });
}

pub fn copiar_archivos_sistema_async(rutas: Vec<PathBuf>, tx: Sender<Msg>) {
    thread::spawn(move || {
        let abs: Vec<String> = rutas
            .iter()
            .map(|p| {
                std::fs::canonicalize(p)
                    .unwrap_or_else(|_| p.clone())
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        if abs.is_empty() {
            return;
        }

        #[cfg(target_os = "macos")]
        let ok = copiar_archivos_macos(&abs);

        #[cfg(not(target_os = "macos"))]
        let ok = escribir_texto(&abs.join("\n"));

        let msg = if ok {
            if abs.len() == 1 {
                let nom = rutas[0]
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("archivo");
                format!("Copiado al portapapeles: {nom}")
            } else {
                format!("{} elementos copiados al portapapeles", abs.len())
            }
        } else {
            "No se pudo copiar al portapapeles".into()
        };
        let _ = tx.send(Msg::Toast(msg));
    });
}

fn escribir_texto(texto: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut ch) = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut s) = ch.stdin.take() {
                let _ = s.write_all(texto.as_bytes());
            }
            return ch.wait().map(|st| st.success()).unwrap_or(false);
        }
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        for (bin, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--input"][..]),
        ] {
            if let Ok(mut ch) = Command::new(bin)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut s) = ch.stdin.take() {
                    let _ = s.write_all(texto.as_bytes());
                }
                if ch.wait().map(|st| st.success()).unwrap_or(false) {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(target_os = "macos")]
fn copiar_archivos_macos(rutas: &[String]) -> bool {
    let es_una_imagen = rutas.len() == 1
        && TipoArchivo::detectar(std::path::Path::new(&rutas[0]), false, false)
            == TipoArchivo::Imagen;

    let script = if es_una_imagen {
        let esc = rutas[0].replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            r#"ObjC.import('AppKit');
const pb = $.NSPasteboard.generalPasteboard;
pb.clearContents;
const p = "{esc}";
const url = $.NSURL.fileURLWithPath(p);
const img = $.NSImage.alloc.initWithContentsOfFile(p);
const item = $.NSPasteboardItem.alloc.init;
item.setStringForType(url.absoluteString, $.NSPasteboardTypeFileURL);
item.setStringForType(p, $.NSPasteboardTypeString);
if (img) {{
  const tiff = img.TIFFRepresentation;
  const rep = $.NSBitmapImageRep.imageRepWithData(tiff);
  const png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $.NSDictionary.dictionary);
  item.setDataForType(png, $.NSPasteboardTypePNG);
}}
pb.writeObjects($.NSArray.arrayWithObject(item));"#
        )
    } else {
        let items_js: Vec<String> = rutas
            .iter()
            .map(|r| {
                let esc = r.replace('\\', "\\\\").replace('"', "\\\"");
                format!(
                    r#"(() => {{ const it = $.NSPasteboardItem.alloc.init; it.setStringForType($.NSURL.fileURLWithPath("{esc}").absoluteString, $.NSPasteboardTypeFileURL); it.setStringForType("{esc}", $.NSPasteboardTypeString); return it; }})()"#
                )
            })
            .collect();
        format!(
            r#"ObjC.import('AppKit');
const pb = $.NSPasteboard.generalPasteboard;
pb.clearContents;
const arr = $.NSMutableArray.array;
for (const it of [{}]) {{ arr.addObject(it); }}
pb.writeObjects(arr);"#,
            items_js.join(", ")
        )
    };

    Command::new("osascript")
        .args(["-l", "JavaScript", "-e", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
