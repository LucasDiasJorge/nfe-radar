use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use pulldown_cmark::{Options, Parser, html};

use crate::processo::{self, ultimas_linhas};

const CSS: &str = include_str!("resumo.css");
const TIMEOUT: Duration = Duration::from_secs(120);

/// Gera `<resumo>.pdf` ao lado do `.md`, imprimindo o HTML com o Edge/Chrome headless.
pub fn gerar_pdf(md: &Path, navegador: &Path) -> Result<PathBuf> {
    let markdown =
        fs::read_to_string(md).with_context(|| format!("não foi possível ler {}", md.display()))?;
    // O HTML fica na mesma pasta do .md para os links relativos (pdf/...) continuarem válidos.
    let html = md.with_extension("render.html");
    let destino = md.with_extension("pdf");
    let temporario = md.with_extension("pdf.tmp");
    let _ = fs::remove_file(&temporario);

    fs::write(&html, montar_html(&markdown))?;
    let impressao = imprimir(navegador, &html, &temporario);
    let _ = fs::remove_file(&html);
    impressao?;

    fs::rename(&temporario, &destino)
        .with_context(|| format!("não foi possível gravar {}", destino.display()))?;
    Ok(destino)
}

/// O PDF precisa ser refeito quando não existe ou é mais antigo que o .md.
pub fn pdf_desatualizado(md: &Path) -> bool {
    let modificado = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    match (modificado(md), modificado(&md.with_extension("pdf"))) {
        (Some(md), Some(pdf)) => pdf < md,
        _ => true,
    }
}

pub fn navegador_padrao() -> Option<PathBuf> {
    [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}

fn imprimir(navegador: &Path, html: &Path, destino: &Path) -> Result<()> {
    let url = url::Url::from_file_path(html)
        .map_err(|_| anyhow!("caminho inválido para o HTML: {}", html.display()))?;
    // Perfil próprio: sem ele o headless se conecta ao Edge aberto do usuário e sai sem imprimir.
    let perfil = std::env::temp_dir().join("nfe-nota-tecnica-resumo-navegador");

    let mut comando = Command::new(navegador);
    comando
        .args(["--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions"])
        .arg("--no-pdf-header-footer")
        .arg(format!("--user-data-dir={}", perfil.display()))
        .arg(format!("--print-to-pdf={}", destino.display()))
        .arg(url.as_str());

    let saida = processo::executar(comando, "navegador para gerar o PDF", TIMEOUT)?;
    if !saida.sucesso {
        bail!(
            "o navegador terminou com erro ({}): {}",
            saida.codigo,
            ultimas_linhas(&saida.stderr, 10)
        );
    }
    // O msedge.exe encerra antes do processo filho terminar de gravar o PDF.
    let inicio = Instant::now();
    while inicio.elapsed() < TIMEOUT {
        if pdf_completo(destino) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    bail!("o navegador não gerou o PDF em {} s", TIMEOUT.as_secs())
}

fn pdf_completo(caminho: &Path) -> bool {
    fs::read(caminho).is_ok_and(|bytes| {
        bytes.starts_with(b"%PDF") && bytes.trim_ascii_end().ends_with(b"%%EOF")
    })
}

fn montar_html(markdown: &str) -> String {
    let titulo = markdown
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or("Resumo da nota técnica");
    let opcoes = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let mut corpo = String::new();
    html::push_html(&mut corpo, Parser::new_ext(markdown, opcoes));

    format!(
        "<!DOCTYPE html>\n<html lang=\"pt-BR\"><head><meta charset=\"utf-8\">\
         <title>{}</title><style>{CSS}</style></head><body>\n{corpo}</body></html>\n",
        escapar(titulo)
    )
}

fn escapar(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montar_html_renderiza_tabelas_checklist_e_titulo() {
        let html = montar_html(
            "# NT 2025.002 <RTC>\n\n| Regra | cStat |\n|---|---|\n| UB12-10 | 1000 |\n\n- [ ] Atualizar schema\n",
        );

        assert!(html.contains("<title>NT 2025.002 &lt;RTC&gt;</title>"), "{html}");
        assert!(html.contains("<td>UB12-10</td>"), "{html}");
        assert!(html.contains("type=\"checkbox\""), "{html}");
    }
}
