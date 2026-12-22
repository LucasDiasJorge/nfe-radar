// No release (o que o Agendador executa) não abre janela de console; o log vai para arquivo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod copilot;
mod cowork;
mod portal;
mod processo;
mod resumo;
mod visualizacao;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::Local;
use clap::{Parser, ValueEnum};

use copilot::Copilot;
use cowork::{Cowork, Pendente};
use portal::{NotaTecnica, Portal};
use resumo::{limpar_resposta, montar_prompt, validar_estrutura};

/// Baixa a nota técnica mais recente do Portal da NF-e e gera um resumo em Markdown e em PDF
/// com o GitHub Copilot ou o Microsoft Copilot Cowork. Se a nota (número + versão + data) já
/// foi resumida, não chama o modelo.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Pasta onde ficam os resumos (.md e .pdf), os PDFs originais (pdf\) e o log (logs\).
    #[arg(long, default_value_os_t = pasta_padrao())]
    saida: PathBuf,

    /// Quem gera o resumo.
    #[arg(long, value_enum, default_value_t = Provedor::Copilot)]
    provedor: Provedor,

    /// [cowork] Pasta do Cowork no OneDrive de trabalho sincronizado (padrão: %OneDriveCommercial%\Documents\Cowork).
    #[arg(long)]
    pasta_cowork: Option<PathBuf>,

    /// [copilot] Modelo do GitHub Copilot.
    #[arg(long, default_value = "claude-opus-5.5")]
    modelo: String,

    /// [copilot] Janela de contexto do Copilot CLI (default ou long_context).
    #[arg(long, default_value = "long_context")]
    contexto: String,

    /// [copilot] Gera o resumo de novo, mesmo que o .md da nota já exista.
    #[arg(long)]
    forcar: bool,

    /// [copilot] Caminho do npm-loader.js do Copilot CLI.
    #[arg(long, default_value_os_t = loader_padrao())]
    copilot_loader: PathBuf,

    /// [copilot] Executável do Node.js usado para rodar o Copilot CLI.
    #[arg(long, default_value_os_t = node_padrao())]
    node: PathBuf,

    /// [copilot] Tempo máximo, em minutos, para o Copilot gerar o resumo.
    #[arg(long, default_value_t = 45)]
    timeout_min: u64,

    /// Edge ou Chrome usado para gerar o PDF do resumo (padrão: Edge instalado).
    #[arg(long)]
    navegador: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Provedor {
    /// GitHub Copilot CLI, chamado pelo job (resumo na mesma execução).
    Copilot,
    /// Microsoft Copilot Cowork: o job põe o PDF na fila do OneDrive e importa o resumo depois.
    Cowork,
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

    let cowork = match args.provedor {
        Provedor::Copilot => None,
        Provedor::Cowork => Some(abrir_cowork(args)?),
    };
    let resumos_invalidos = match &cowork {
        Some(cowork) => importar_do_cowork(args, log, cowork)?,
        None => 0,
    };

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
        match &cowork {
            None => resumir_com_copilot(args, log, &portal, nota, &pasta_pdf, &arquivo_md)?,
            Some(cowork) => enviar_ao_cowork(args, log, &portal, nota, &pasta_pdf, cowork)?,
        }
    }
    if arquivo_md.exists() {
        atualizar_pdf(args, log, &arquivo_md)?;
    }

    if resumos_invalidos > 0 {
        bail!("{resumos_invalidos} resumo(s) do Cowork sem a estrutura fixa; veja as linhas acima no log");
    }
    Ok(())
}

fn resumir_com_copilot(
    args: &Args,
    log: &Log,
    portal: &Portal,
    nota: &NotaTecnica,
    pasta_pdf: &Path,
    arquivo_md: &Path,
) -> Result<()> {
    let (caminho_pdf, nome_pdf) = baixar_pdf(log, portal, nota, pasta_pdf)?;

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

    let autor = format!("GitHub Copilot (`{}`)", args.modelo);
    gravar_atomico(arquivo_md, &montar_markdown(nota, &nome_pdf, &autor, &resumo))?;
    log.info(&format!("resumo salvo: {}", arquivo_md.display()));
    Ok(())
}

fn abrir_cowork(args: &Args) -> Result<Cowork> {
    if args.forcar {
        bail!(
            "--forcar não se aplica ao Cowork: para refazer, apague o .md do resumo nesta pasta e na pasta do Cowork"
        );
    }
    let raiz = args
        .pasta_cowork
        .clone()
        .or_else(|| {
            std::env::var_os("OneDriveCommercial")
                .map(|p| PathBuf::from(p).join("Documents").join("Cowork"))
        })
        .context("OneDrive de trabalho não sincronizado nesta máquina (OneDriveCommercial não definida): use --pasta-cowork")?;
    Cowork::new(raiz)
}

fn enviar_ao_cowork(
    args: &Args,
    log: &Log,
    portal: &Portal,
    nota: &NotaTecnica,
    pasta_pdf: &Path,
    cowork: &Cowork,
) -> Result<()> {
    let nome = nota.nome_base();
    let arquivo_pendente = pasta_pendentes(args).join(format!("{nome}.txt"));
    if arquivo_pendente.exists() {
        log.info(&format!("já está na fila do Cowork: {nome}"));
        return Ok(());
    }

    let (caminho_pdf, nome_pdf) = baixar_pdf(log, portal, nota, pasta_pdf)?;
    cowork.enfileirar(&nome, &caminho_pdf, &montar_prompt(nota))?;
    fs::create_dir_all(pasta_pendentes(args))?;
    Pendente { nota: nota.clone(), nome_pdf }.salvar(&arquivo_pendente)?;
    log.info(&format!("enviada para a fila do Cowork: {}", cowork.fila().display()));
    Ok(())
}

/// Traz para a pasta de saída os resumos que o Cowork já gravou. Devolve quantos vieram fora
/// da estrutura: esses ficam pendentes e são relidos na próxima execução.
fn importar_do_cowork(args: &Args, log: &Log, cowork: &Cowork) -> Result<usize> {
    let Ok(entradas) = fs::read_dir(pasta_pendentes(args)) else {
        return Ok(0);
    };
    let mut invalidos = 0;
    for arquivo_pendente in entradas.flatten().map(|e| e.path()) {
        if arquivo_pendente.extension().is_none_or(|e| e != "txt") {
            continue;
        }
        let Some(nome) = arquivo_pendente.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        let destino = args.saida.join(format!("{nome}.md"));
        if !destino.exists() {
            let Some(arquivo_cowork) = cowork.buscar_resumo(&nome) else {
                log.info(&format!("aguardando o Cowork: {nome}"));
                continue;
            };
            let resumo = limpar_resposta(&fs::read_to_string(&arquivo_cowork)?);
            if let Err(erro) = validar_estrutura(&resumo) {
                log.info(&format!(
                    "ERRO: {erro} em {} (se persistir, apague o arquivo para o Cowork refazer)",
                    arquivo_cowork.display()
                ));
                invalidos += 1;
                continue;
            }
            let pendente = Pendente::carregar(&arquivo_pendente)?;
            let conteudo =
                montar_markdown(&pendente.nota, &pendente.nome_pdf, "Microsoft Copilot Cowork", &resumo);
            gravar_atomico(&destino, &conteudo)?;
            log.info(&format!("resumo importado do Cowork: {}", destino.display()));
            atualizar_pdf(args, log, &destino)?;
        }
        cowork.limpar_fila(&nome);
        fs::remove_file(&arquivo_pendente)?;
    }
    Ok(invalidos)
}

fn baixar_pdf(log: &Log, portal: &Portal, nota: &NotaTecnica, pasta_pdf: &Path) -> Result<(PathBuf, String)> {
    let pdf = portal.baixar(nota)?;
    let nome_pdf = pdf
        .nome_arquivo
        .unwrap_or_else(|| format!("{}.pdf", nota.nome_base()));
    let caminho_pdf = pasta_pdf.join(&nome_pdf);
    fs::write(&caminho_pdf, &pdf.bytes)?;
    log.info(&format!("PDF salvo: {} ({} KB)", caminho_pdf.display(), pdf.bytes.len() / 1024));
    Ok((caminho_pdf, nome_pdf))
}

/// Também cobre resumos gerados antes do PDF existir ou editados à mão depois.
fn atualizar_pdf(args: &Args, log: &Log, arquivo_md: &Path) -> Result<()> {
    if !visualizacao::pdf_desatualizado(arquivo_md) {
        return Ok(());
    }
    let navegador = args
        .navegador
        .clone()
        .or_else(visualizacao::navegador_padrao)
        .context("Edge ou Chrome não encontrado para gerar o PDF (use --navegador)")?;
    let pdf = visualizacao::gerar_pdf(arquivo_md, &navegador)?;
    log.info(&format!("PDF do resumo salvo: {}", pdf.display()));
    Ok(())
}

fn montar_markdown(nota: &NotaTecnica, nome_pdf: &str, autor: &str, resumo: &str) -> String {
    format!(
        "# {titulo}\n\n\
         > **Publicada em:** {data}  \n\
         > **Descrição no portal:** {descricao}  \n\
         > **PDF:** [{nome_pdf}](<pdf/{nome_pdf}>) · [link no portal]({url})  \n\
         > **Resumo gerado em:** {agora} pelo {autor}. Confira no PDF antes de usar como referência.\n\n\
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

fn pasta_pendentes(args: &Args) -> PathBuf {
    args.saida.join("pendentes-cowork")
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
