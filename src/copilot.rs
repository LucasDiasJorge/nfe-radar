use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::portal::NotaTecnica;
use crate::processo::{self, ultimas_linhas};

const PROMPT: &str = include_str!("prompt.md");
const SECOES: usize = 12;

pub struct Copilot {
    pub node: PathBuf,
    pub loader: PathBuf,
    pub modelo: String,
    pub contexto: String,
    pub timeout: Duration,
    pub pasta_log: PathBuf,
}

impl Copilot {
    pub fn resumir(&self, nota: &NotaTecnica, pdf: &Path) -> Result<String> {
        if !self.loader.is_file() {
            bail!(
                "Copilot CLI não encontrado em {} (instale com `npm i -g @github/copilot` ou use --copilot-loader)",
                self.loader.display()
            );
        }
        let pasta = pdf.parent().context("PDF sem pasta")?;

        let mut comando = Command::new(&self.node);
        comando
            .arg(&self.loader)
            .arg("-C")
            .arg(pasta)
            .args(["-p", &montar_prompt(nota)])
            .arg("--attachment")
            .arg(pdf)
            .args(["--model", &self.modelo])
            // O PDF entra como páginas (texto + imagem); NT grande enche a janela padrão e o CLI
            // compacta o histórico, perdendo o anexo no meio da resposta.
            .args(["--context", &self.contexto])
            // Streaming ligado: com --stream off, respostas longas estouram o timeout HTTP do modelo.
            .args(["-s", "--no-color", "--no-auto-update"])
            .args(["--no-custom-instructions", "--no-ask-user", "--disable-builtin-mcps"])
            // Só lê o anexo: nenhuma ferramenta (shell, escrita, web) fica disponível ao modelo.
            .args(["--available-tools", ""])
            .arg("--log-dir")
            .arg(&self.pasta_log);

        let saida = processo::executar(comando, "Copilot CLI (o Node.js está no PATH?)", self.timeout)?;
        if !saida.sucesso {
            bail!(
                "Copilot CLI terminou com erro ({}): {}",
                saida.codigo,
                ultimas_linhas(&saida.stderr, 20)
            );
        }
        let resumo = limpar_resposta(&saida.stdout);
        if let Err(erro) = validar_estrutura(&resumo) {
            let arquivo = self.pasta_log.join("ultima-resposta-invalida.md");
            let _ = std::fs::create_dir_all(&self.pasta_log);
            let _ = std::fs::write(&arquivo, &resumo);
            return Err(erro.context(format!("resposta completa em {}", arquivo.display())));
        }
        Ok(resumo)
    }
}

fn montar_prompt(nota: &NotaTecnica) -> String {
    PROMPT
        .replace("{TITULO}", &nota.titulo)
        .replace("{PUBLICADA_EM}", &nota.publicada_em_texto())
        .replace("{DESCRICAO}", &nota.descricao)
}

/// Remove cercas de código que o modelo às vezes coloca em volta do Markdown.
fn limpar_resposta(texto: &str) -> String {
    let texto = texto.trim();
    let sem_cerca = texto
        .strip_prefix("```markdown")
        .or_else(|| texto.strip_prefix("```md"))
        .and_then(|t| t.strip_suffix("```"));
    sem_cerca.unwrap_or(texto).trim().to_string()
}

fn validar_estrutura(resumo: &str) -> Result<()> {
    let faltando: Vec<String> = (1..=SECOES)
        .filter(|n| !resumo.contains(&format!("## {n}.")))
        .map(|n| n.to_string())
        .collect();
    if !faltando.is_empty() {
        bail!(
            "resposta do modelo sem a estrutura fixa (faltam as seções {})",
            faltando.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpar_resposta_remove_cerca_de_codigo() {
        assert_eq!(limpar_resposta("```markdown\n## 1. Identificação\n```\n"), "## 1. Identificação");
        assert_eq!(limpar_resposta("  ## 1. Identificação  "), "## 1. Identificação");
    }

    #[test]
    fn validar_estrutura_exige_as_doze_secoes() {
        let completo: String = (1..=SECOES).map(|n| format!("## {n}. Seção\n")).collect();
        assert!(validar_estrutura(&completo).is_ok());

        let incompleto = completo.replace("## 9.", "## Nove");
        let erro = validar_estrutura(&incompleto).unwrap_err().to_string();
        assert!(erro.contains("faltam as seções 9"), "{erro}");
    }
}
