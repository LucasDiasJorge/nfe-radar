use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::portal::NotaTecnica;
use crate::processo::{self, ultimas_linhas};
use crate::resumo::{limpar_resposta, montar_prompt, validar_estrutura};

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
