use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

pub struct Saida {
    pub sucesso: bool,
    pub codigo: String,
    pub stdout: String,
    pub stderr: String,
}

/// Executa sem abrir janela, captura stdout/stderr e mata o processo se passar do tempo.
pub fn executar(mut comando: Command, nome: &str, timeout: Duration) -> Result<Saida> {
    comando
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    sem_janela(&mut comando);

    let mut filho = comando
        .spawn()
        .with_context(|| format!("não foi possível iniciar o {nome}"))?;
    let stdout = ler_em_segundo_plano(filho.stdout.take());
    let stderr = ler_em_segundo_plano(filho.stderr.take());

    let inicio = Instant::now();
    let status = loop {
        if let Some(status) = filho.try_wait()? {
            break status;
        }
        if inicio.elapsed() > timeout {
            let _ = filho.kill();
            let _ = filho.wait();
            bail!("{nome} excedeu o tempo limite de {} s", timeout.as_secs());
        }
        thread::sleep(Duration::from_millis(500));
    };

    Ok(Saida {
        sucesso: status.success(),
        codigo: status.code().map_or("sem código".into(), |c| c.to_string()),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

pub fn ultimas_linhas(texto: &str, n: usize) -> String {
    let linhas: Vec<&str> = texto.trim().lines().collect();
    linhas[linhas.len().saturating_sub(n)..].join(" | ")
}

fn ler_em_segundo_plano<R: Read + Send + 'static>(fonte: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut fonte) = fonte {
            let _ = fonte.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[cfg(windows)]
fn sem_janela(comando: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    comando.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn sem_janela(_: &mut Command) {}
