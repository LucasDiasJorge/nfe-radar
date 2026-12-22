//! Prompt de estrutura fixa e validação da resposta, iguais para os dois provedores.

use anyhow::{Result, bail};

use crate::portal::NotaTecnica;

const PROMPT: &str = include_str!("prompt.md");
const SECOES: usize = 12;

pub fn montar_prompt(nota: &NotaTecnica) -> String {
    PROMPT
        .replace("{TITULO}", &nota.titulo)
        .replace("{PUBLICADA_EM}", &nota.publicada_em_texto())
        .replace("{DESCRICAO}", &nota.descricao)
}

/// Remove BOM e cercas de código que o modelo às vezes coloca em volta do Markdown.
pub fn limpar_resposta(texto: &str) -> String {
    let texto = texto.trim_start_matches('\u{feff}').trim();
    let sem_cerca = texto
        .strip_prefix("```markdown")
        .or_else(|| texto.strip_prefix("```md"))
        .and_then(|t| t.strip_suffix("```"));
    sem_cerca.unwrap_or(texto).trim().to_string()
}

pub fn validar_estrutura(resumo: &str) -> Result<()> {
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
    fn limpar_resposta_remove_bom_e_cerca_de_codigo() {
        assert_eq!(limpar_resposta("```markdown\n## 1. Identificação\n```\n"), "## 1. Identificação");
        assert_eq!(limpar_resposta("\u{feff}  ## 1. Identificação  "), "## 1. Identificação");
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
