//! Integração com o Microsoft Copilot Cowork, que não tem API: a troca é por arquivos no
//! OneDrive de trabalho. O job coloca PDF + prompt na fila; um prompt agendado no Cowork
//! (skill em `cowork/SKILL.md`) grava o resumo em Markdown; o job importa na execução seguinte.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;

use crate::portal::NotaTecnica;

/// Pasta dentro da raiz do Cowork no OneDrive onde ficam a fila e os resumos.
const PASTA: &str = "nfe-notas-tecnicas";
const PROFUNDIDADE_BUSCA: usize = 6;

pub struct Cowork {
    raiz: PathBuf,
}

impl Cowork {
    pub fn new(raiz: PathBuf) -> Result<Self> {
        if !raiz.is_dir() {
            bail!(
                "pasta do Cowork não encontrada: {} (sincronize o OneDrive de trabalho ou use --pasta-cowork)",
                raiz.display()
            );
        }
        let cowork = Self { raiz };
        // Criadas já na primeira execução, para o Cowork achar a estrutura mesmo sem nota na fila.
        for pasta in [cowork.fila(), cowork.raiz.join(PASTA).join("resumos")] {
            fs::create_dir_all(&pasta)
                .with_context(|| format!("não foi possível criar {}", pasta.display()))?;
        }
        Ok(cowork)
    }

    pub fn fila(&self) -> PathBuf {
        self.raiz.join(PASTA).join("fila")
    }

    /// Grava o PDF e, por último, o prompt: o Cowork só processa quando o `.prompt.md` existe.
    pub fn enfileirar(&self, nome_base: &str, pdf: &Path, prompt: &str) -> Result<()> {
        let fila = self.fila();
        fs::create_dir_all(&fila)
            .with_context(|| format!("não foi possível criar {}", fila.display()))?;
        fs::copy(pdf, fila.join(format!("{nome_base}.pdf")))?;
        let temporario = fila.join(format!("{nome_base}.prompt.tmp"));
        fs::write(&temporario, prompt)?;
        fs::rename(&temporario, fila.join(format!("{nome_base}.prompt.md")))?;
        Ok(())
    }

    pub fn limpar_fila(&self, nome_base: &str) {
        for extensao in ["pdf", "prompt.md"] {
            let _ = fs::remove_file(self.fila().join(format!("{nome_base}.{extensao}")));
        }
    }

    /// Procura `<nome_base>.md` em toda a pasta do Cowork, porque o Cowork pode salvar a saída
    /// numa subpasta da sessão em vez de `nfe-notas-tecnicas/resumos/`.
    pub fn buscar_resumo(&self, nome_base: &str) -> Option<PathBuf> {
        buscar(&self.raiz, &format!("{nome_base}.md"), PROFUNDIDADE_BUSCA)
    }
}

fn buscar(pasta: &Path, nome: &str, profundidade: usize) -> Option<PathBuf> {
    let entradas: Vec<_> = fs::read_dir(pasta).ok()?.flatten().collect();
    if let Some(arquivo) = entradas
        .iter()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(nome) && e.path().is_file())
    {
        return Some(arquivo.path());
    }
    if profundidade == 0 {
        return None;
    }
    entradas
        .iter()
        .filter(|e| e.path().is_dir() && e.file_name() != "skills")
        .find_map(|e| buscar(&e.path(), nome, profundidade - 1))
}

/// Dados de uma nota enviada ao Cowork, guardados localmente para montar o cabeçalho do resumo.
pub struct Pendente {
    pub nota: NotaTecnica,
    pub nome_pdf: String,
}

impl Pendente {
    pub fn salvar(&self, arquivo: &Path) -> Result<()> {
        let data = self
            .nota
            .publicada_em
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        // Uma linha por campo: título e descrição já vêm do portal sem quebras de linha.
        let conteudo = [
            self.nota.titulo.as_str(),
            &data,
            &self.nota.descricao,
            &self.nota.url,
            &self.nome_pdf,
        ]
        .join("\n");
        fs::write(arquivo, conteudo)
            .with_context(|| format!("não foi possível gravar {}", arquivo.display()))
    }

    pub fn carregar(arquivo: &Path) -> Result<Self> {
        let conteudo = fs::read_to_string(arquivo)?;
        let campos: Vec<&str> = conteudo.lines().collect();
        let [titulo, data, descricao, url, nome_pdf] = campos[..] else {
            bail!("arquivo de pendência inválido: {}", arquivo.display());
        };
        Ok(Self {
            nota: NotaTecnica {
                titulo: titulo.into(),
                publicada_em: NaiveDate::parse_from_str(data, "%Y-%m-%d").ok(),
                descricao: descricao.into(),
                url: url.into(),
            },
            nome_pdf: nome_pdf.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_teste(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("nfe-resumo-teste-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pasta);
        fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn enfileirar_grava_pdf_e_prompt_e_buscar_acha_resumo_em_subpasta() {
        let raiz = pasta_teste("cowork");
        let pdf = raiz.join("origem.pdf");
        fs::write(&pdf, b"%PDF-1.7").unwrap();
        let cowork = Cowork::new(raiz.clone()).unwrap();

        cowork.enfileirar("NT_2025.002_v.1.61_2026-12-09", &pdf, "prompt").unwrap();

        let fila = cowork.fila();
        assert!(fila.join("NT_2025.002_v.1.61_2026-12-09.pdf").is_file());
        assert_eq!(
            fs::read_to_string(fila.join("NT_2025.002_v.1.61_2026-12-09.prompt.md")).unwrap(),
            "prompt"
        );
        assert_eq!(cowork.buscar_resumo("NT_2025.002_v.1.61_2026-12-09"), None);

        let sessao = raiz.join("Sessao 123").join("saida");
        fs::create_dir_all(&sessao).unwrap();
        fs::write(sessao.join("NT_2025.002_v.1.61_2026-12-09.md"), "## 1.").unwrap();
        assert_eq!(
            cowork.buscar_resumo("NT_2025.002_v.1.61_2026-12-09"),
            Some(sessao.join("NT_2025.002_v.1.61_2026-12-09.md"))
        );

        cowork.limpar_fila("NT_2025.002_v.1.61_2026-12-09");
        assert_eq!(fs::read_dir(&fila).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn pendente_sobrevive_a_gravacao_e_leitura() {
        let pasta = pasta_teste("pendente");
        let arquivo = pasta.join("NT.txt");
        let pendente = Pendente {
            nota: NotaTecnica {
                titulo: "Nota Técnica 2025.002 v.1.61".into(),
                publicada_em: NaiveDate::from_ymd_opt(2026, 12, 9),
                descricao: "Reforma Tributária".into(),
                url: "https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=x".into(),
            },
            nome_pdf: "NT_2025.002_v1.61_RTC.pdf".into(),
        };

        pendente.salvar(&arquivo).unwrap();
        let lido = Pendente::carregar(&arquivo).unwrap();

        assert_eq!(lido.nota, pendente.nota);
        assert_eq!(lido.nome_pdf, pendente.nome_pdf);
        let _ = fs::remove_dir_all(&pasta);
    }
}
