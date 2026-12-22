// No release (o que o Agendador executa) não abre janela de console; o log vai para arquivo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod copilot;
mod portal;
mod processo;
mod visualizacao;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::Local;
use clap::Parser;

use copilot::Copilot;
use portal::{NotaTecnica, Portal};

/// Baixa a nota técnica mais recente do Portal da NF-e e gera um resumo em Markdown e em PDF
/// com o GitHub Copilot. Se a nota (número + versão + data) já foi resumida, não chama o modelo.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Pasta onde ficam os resumos (.md e .pdf), os PDFs originais (pdf\) e o log (logs\).
    #[arg(long, default_value_os_t = pasta_padrao())]
    saida: PathBuf,

    /// Modelo do GitHub Copilot.
    #[arg(long, default_value = "claude-opus-5.5")]
    modelo: String,

    /// Janela de contexto do Copilot CLI (default ou long_context).
    #[arg(long, default_value = "long_context")]
    contexto: String,

    /// Gera o resumo de novo, mesmo que o .md da nota já exista.
    #[arg(long)]
    forcar: bool,

    /// Caminho do npm-loader.js do Copilot CLI.
    #[arg(long, default_value_os_t = loader_padrao())]
    copilot_loader: PathBuf,

    /// Executável do Node.js usado para rodar o Copilot CLI.
    #[arg(long, default_value_os_t = node_padrao())]
    node: PathBuf,

    /// Tempo máximo, em minutos, para o Copilot gerar o resumo.
    #[arg(long, default_value_t = 45)]
    timeout_min: u64,

    /// Edge ou Chrome usado para gerar o PDF do resumo (padrão: Edge instalado).
    #[arg(long)]
    navegador: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let log = Log(args.saida.join("logs").join("job.log"));

    log.info("início");
    match executar(&args, &log) {
        Ok(()) => {
            log.info("fim");
            ExitCode::SUCCESS
        }
        Err(erro) => {
            log.info(&format!("ERRO: {erro:#}"));
            ExitCode::FAILURE
        }
    }
}

fn executar(args: &Args, log: &Log) -> Result<()> {
    let pasta_pdf = args.saida.join("pdf");
    fs::create_dir_all(&pasta_pdf)
        .with_context(|| format!("não foi possível criar {}", pasta_pdf.display()))?;

    let portal = Portal::new()?;
    let notas = portal.listar_vigentes()?;
    let Some(nota) = portal::mais_recente(&notas) else {
        bail!(
            "nenhuma nota técnica vigente encontrada em {} (o layout da página mudou?)",
            portal::LISTA_URL
        );
    };
    log.info(&format!(
        "mais recente: {} - publicada em {} ({} vigentes)",
        nota.titulo,
        nota.publicada_em_texto(),
        notas.len()
    ));

    let arquivo_md = args.saida.join(format!("{}.md", nota.nome_base()));
    if arquivo_md.exists() && !args.forcar {
        log.info(&format!("já resumida: {}", arquivo_md.display()));
    } else {
        gerar_resumo(args, log, &portal, nota, &pasta_pdf, &arquivo_md)?;
    }

    // Também cobre resumos gerados antes do PDF existir ou editados à mão depois.
    if visualizacao::pdf_desatualizado(&arquivo_md) {
        let navegador = args
            .navegador
            .clone()
            .or_else(visualizacao::navegador_padrao)
            .context("Edge ou Chrome não encontrado para gerar o PDF (use --navegador)")?;
        let pdf = visualizacao::gerar_pdf(&arquivo_md, &navegador)?;
        log.info(&format!("PDF do resumo salvo: {}", pdf.display()));
    }
    Ok(())
}

fn gerar_resumo(
    args: &Args,
    log: &Log,
    portal: &Portal,
    nota: &NotaTecnica,
    pasta_pdf: &Path,
    arquivo_md: &Path,
) -> Result<()> {
    let pdf = portal.baixar(nota)?;
    let nome_pdf = pdf
        .nome_arquivo
        .unwrap_or_else(|| format!("{}.pdf", nota.nome_base()));
    let caminho_pdf = pasta_pdf.join(&nome_pdf);
    fs::write(&caminho_pdf, &pdf.bytes)?;
    log.info(&format!("PDF salvo: {} ({} KB)", caminho_pdf.display(), pdf.bytes.len() / 1024));

    log.info(&format!("gerando resumo com {}", args.modelo));
    let copilot = Copilot {
        node: args.node.clone(),
        loader: args.copilot_loader.clone(),
        modelo: args.modelo.clone(),
        contexto: args.contexto.clone(),
        timeout: Duration::from_secs(args.timeout_min * 60),
        pasta_log: args.saida.join("logs").join("copilot"),
    };
    let resumo = copilot.resumir(nota, &caminho_pdf)?;

    let conteudo = montar_markdown(nota, &nome_pdf, &args.modelo, &resumo);
    gravar_atomico(arquivo_md, &conteudo)?;
    log.info(&format!("resumo salvo: {}", arquivo_md.display()));
    Ok(())
}

fn montar_markdown(nota: &NotaTecnica, nome_pdf: &str, modelo: &str, resumo: &str) -> String {
    format!(
        "# {titulo}\n\n\
         > **Publicada em:** {data}  \n\
         > **Descrição no portal:** {descricao}  \n\
         > **PDF:** [{nome_pdf}](<pdf/{nome_pdf}>) · [link no portal]({url})  \n\
         > **Resumo gerado em:** {agora} pelo GitHub Copilot (`{modelo}`). Confira no PDF antes de usar como referência.\n\n\
         ---\n\n\
         {resumo}\n",
        titulo = nota.titulo,
        data = nota.publicada_em_texto(),
        descricao = nota.descricao,
        url = nota.url,
        agora = Local::now().format("%d/%m/%Y %H:%M"),
    )
}

/// Grava em .tmp e renomeia: um .md pela metade nunca fica com o nome final,
/// senão a próxima execução acharia que a nota já foi resumida.
fn gravar_atomico(destino: &Path, conteudo: &str) -> Result<()> {
    let temporario = destino.with_extension("md.tmp");
    fs::write(&temporario, conteudo)?;
    fs::rename(&temporario, destino)
        .with_context(|| format!("não foi possível gravar {}", destino.display()))
}

struct Log(PathBuf);

impl Log {
    fn info(&self, mensagem: &str) {
        let linha = format!("{} {mensagem}", Local::now().format("%Y-%m-%d %H:%M:%S"));
        eprintln!("{linha}");
        if let Some(pasta) = self.0.parent() {
            let _ = fs::create_dir_all(pasta);
        }
        if let Ok(mut arquivo) = OpenOptions::new().create(true).append(true).open(&self.0) {
            let _ = writeln!(arquivo, "{linha}");
        }
    }
}

fn pasta_padrao() -> PathBuf {
    let perfil = std::env::var_os("USERPROFILE").unwrap_or_else(|| ".".into());
    PathBuf::from(perfil).join("Documents").join("Notas Tecnicas NF-e")
}

fn npm_global() -> PathBuf {
    let appdata = std::env::var_os("APPDATA").unwrap_or_else(|| ".".into());
    PathBuf::from(appdata).join("npm")
}

fn loader_padrao() -> PathBuf {
    npm_global().join(r"node_modules\@github\copilot\npm-loader.js")
}

/// Mesma regra do copilot.cmd: usa o node.exe ao lado do npm global, se existir.
fn node_padrao() -> PathBuf {
    let local = npm_global().join("node.exe");
    if local.is_file() { local } else { PathBuf::from("node") }
}
