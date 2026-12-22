use std::io::Read;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use regex::Regex;

const BASE_URL: &str = "https://www.nfe.fazenda.gov.br/portal/";
pub const LISTA_URL: &str =
    "https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=04BIflQt1aY=";
const LIMITE_PDF_BYTES: u64 = 200 * 1024 * 1024;

static RE_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?s)<a[^>]*href="(exibirArquivo\.aspx\?conteudo=[^"]+)"[^>]*>\s*<span class="tituloConteudo">(.*?)</span>\s*</a>(.*?)</p>"#,
    )
    .unwrap()
});
static RE_PUBLICADA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*-\s*Publicada em\s*(\d{2}/\d{2}/\d{4})").unwrap());
static RE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static RE_ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static RE_NAO_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9.]+").unwrap());

#[derive(Debug, Clone, PartialEq)]
pub struct NotaTecnica {
    /// Ex.: "Nota Técnica 2025.002 v.1.61"
    pub titulo: String,
    pub publicada_em: Option<NaiveDate>,
    pub descricao: String,
    pub url: String,
}

impl NotaTecnica {
    /// Nome estável usado para o .md; identifica número + versão + data, então
    /// uma nova versão da mesma NT gera um novo resumo.
    pub fn nome_base(&self) -> String {
        let titulo = self.titulo.replacen("Nota Técnica", "NT", 1);
        let mut nome = RE_NAO_SLUG
            .replace_all(&titulo, "_")
            .trim_matches(|c| c == '_' || c == '.')
            .to_string();
        if let Some(data) = self.publicada_em {
            nome.push('_');
            nome.push_str(&data.format("%Y-%m-%d").to_string());
        }
        nome
    }

    pub fn publicada_em_texto(&self) -> String {
        self.publicada_em
            .map(|d| d.format("%d/%m/%Y").to_string())
            .unwrap_or_else(|| "data não informada".into())
    }
}

pub struct PdfBaixado {
    pub bytes: Vec<u8>,
    pub nome_arquivo: Option<String>,
}

pub struct Portal {
    agent: ureq::Agent,
}

impl Portal {
    pub fn new() -> Result<Self> {
        // O servidor do portal recusa o handshake do rustls; o TLS nativo (Schannel) funciona.
        let tls = native_tls::TlsConnector::new().context("falha ao iniciar o TLS nativo")?;
        // O portal (ASP.NET) redireciona para testar suporte a cookie; sem cookie jar entra em loop.
        let agent = ureq::AgentBuilder::new()
            .tls_connector(Arc::new(tls))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) nfe-nota-tecnica-resumo")
            .timeout_connect(Duration::from_secs(30))
            .timeout(Duration::from_secs(300))
            .redirects(10)
            .build();
        Ok(Self { agent })
    }

    pub fn listar_vigentes(&self) -> Result<Vec<NotaTecnica>> {
        let resposta = self
            .agent
            .get(LISTA_URL)
            .call()
            .context("falha ao acessar a lista de notas técnicas do portal")?;
        let mut bytes = Vec::new();
        resposta.into_reader().read_to_end(&mut bytes)?;
        Ok(parse_vigentes(&decodificar(bytes)))
    }

    pub fn baixar(&self, nota: &NotaTecnica) -> Result<PdfBaixado> {
        let resposta = self
            .agent
            .get(&nota.url)
            .call()
            .with_context(|| format!("falha ao baixar {}", nota.url))?;
        let tipo = resposta.content_type().to_ascii_lowercase();
        if !tipo.contains("pdf") {
            bail!("o portal devolveu '{tipo}' em vez de PDF para {}", nota.url);
        }
        let nome_arquivo = resposta
            .header("Content-Disposition")
            .and_then(nome_do_content_disposition);
        let mut bytes = Vec::new();
        resposta
            .into_reader()
            .take(LIMITE_PDF_BYTES)
            .read_to_end(&mut bytes)?;
        if !bytes.starts_with(b"%PDF") {
            bail!("o arquivo baixado de {} não é um PDF válido", nota.url);
        }
        Ok(PdfBaixado { bytes, nome_arquivo })
    }
}

/// A página declara ISO-8859-1, mas hoje entrega UTF-8.
fn decodificar(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| {
        encoding_rs::WINDOWS_1252
            .decode(e.as_bytes())
            .0
            .into_owned()
    })
}

fn nome_do_content_disposition(valor: &str) -> Option<String> {
    let nome = valor.split("filename=").nth(1)?.split(';').next()?;
    let nome = nome.trim().trim_matches('"');
    let nome = nome.rsplit(['/', '\\']).next()?.trim();
    (!nome.is_empty()).then(|| nome.to_string())
}

pub fn parse_vigentes(html: &str) -> Vec<NotaTecnica> {
    let Some(inicio) = html.find("Documentos vigentes") else {
        return Vec::new();
    };
    let resto = &html[inicio..];
    let fim = resto.find("class=\"tituloSessao\"").unwrap_or(resto.len());

    RE_ITEM
        .captures_iter(&resto[..fim])
        .map(|c| {
            let titulo_bruto = texto_limpo(&c[2]);
            let publicada_em = RE_PUBLICADA
                .captures(&titulo_bruto)
                .and_then(|d| NaiveDate::parse_from_str(&d[1], "%d/%m/%Y").ok());
            let titulo = RE_PUBLICADA.replace(&titulo_bruto, "").trim().to_string();
            let href = decodificar_entidades(&c[1]).replace(' ', "%20");
            NotaTecnica {
                titulo,
                publicada_em,
                descricao: texto_limpo(&c[3]),
                url: format!("{BASE_URL}{href}"),
            }
        })
        .collect()
}

/// Mais recente pela data de publicação; no empate vale a ordem da página.
pub fn mais_recente(notas: &[NotaTecnica]) -> Option<&NotaTecnica> {
    notas.iter().fold(None, |melhor: Option<&NotaTecnica>, nota| match melhor {
        Some(m) if nota.publicada_em <= m.publicada_em => Some(m),
        _ => Some(nota),
    })
}

fn texto_limpo(html: &str) -> String {
    let sem_tags = RE_TAG.replace_all(html, " ");
    let texto = decodificar_entidades(&sem_tags);
    RE_ESPACOS.replace_all(&texto, " ").trim().to_string()
}

fn decodificar_entidades(texto: &str) -> String {
    texto
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r#"<p class="tituloSessao">Documentos vigentes</p><div class="indentacaoNormal">
<p><a target="_blank" href="exibirArquivo.aspx?conteudo=bKlqICSxX2g="><span class="tituloConteudo">Nota Técnica 2026.010 v.1.10 - Publicada em 07/12/2026 </span></a><br />Divulga modelo do Danfe(modelo 55) pra RTC<br /></p>
<p><a target="_blank" href="exibirArquivo.aspx?conteudo=YtdheW9Fohk="><span class="tituloConteudo">Nota Técnica 2025.002 v.1.61 - Publicada em 09/12/2026 </span></a><br />Simplificação Operacional: <br />campos &amp; regras<br /></p>
<p><a target="_blank" href="exibirArquivo.aspx?conteudo=cjp9G N7Xew="><span class="tituloConteudo">Nota Técnica 2026.011 v.1.00 - Publicada em 09/12/2026 </span></a><br />Eventos<br /></p>
</div><p class="tituloSessao">Documentos não vigentes</p><div class="indentacaoNormal">
<p><a target="_blank" href="exibirArquivo.aspx?conteudo=ZZZ="><span class="tituloConteudo">Nota Técnica 2099.001 v.1.00 - Publicada em 01/01/2099 </span></a><br />Antiga<br /></p>
</div>"#;

    #[test]
    fn parse_considera_apenas_documentos_vigentes() {
        let notas = parse_vigentes(HTML);

        assert_eq!(notas.len(), 3);
        assert_eq!(notas[1].titulo, "Nota Técnica 2025.002 v.1.61");
        assert_eq!(notas[1].publicada_em, NaiveDate::from_ymd_opt(2026, 12, 9));
        assert_eq!(notas[1].descricao, "Simplificação Operacional: campos & regras");
        assert_eq!(
            notas[2].url,
            "https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=cjp9G%20N7Xew="
        );
    }

    #[test]
    fn mais_recente_usa_a_data_e_desempata_pela_ordem_da_pagina() {
        let notas = parse_vigentes(HTML);

        assert_eq!(mais_recente(&notas).unwrap().titulo, "Nota Técnica 2025.002 v.1.61");
    }

    #[test]
    fn nome_base_identifica_numero_versao_e_data() {
        let notas = parse_vigentes(HTML);

        assert_eq!(notas[1].nome_base(), "NT_2025.002_v.1.61_2026-12-09");
    }

    #[test]
    fn nome_do_pdf_vem_do_content_disposition() {
        assert_eq!(
            nome_do_content_disposition("attachment; filename=NT_2025.002_v1.61_RTC.pdf"),
            Some("NT_2025.002_v1.61_RTC.pdf".into())
        );
        assert_eq!(
            nome_do_content_disposition("attachment; filename=\"..\\x.pdf\""),
            Some("x.pdf".into())
        );
    }
}
