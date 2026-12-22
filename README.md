# NF-e Radar

![Rust](https://img.shields.io/badge/Rust-edition_2024-e8a33d?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-Agendador_de_Tarefas-0078d4)
![Copilot CLI](https://img.shields.io/badge/GitHub_Copilot-CLI-24292f?logo=githubcopilot&logoColor=white)

Job em Rust que vigia as [Notas Técnicas do Portal da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=04BIflQt1aY=), baixa a vigente mais recente e gera um resumo técnico em **Markdown e PDF** com o GitHub Copilot CLI.

![Resumo gerado para a NT 2025.002 v.1.61](docs/img/resumo.png)

## Começo rápido

```powershell
npm i -g @github/copilot
copilot login
cargo run
```

Pré-requisitos: Windows, Rust estável com suporte à edition 2024, Node.js, Copilot CLI autenticado e Edge ou Chrome.

## Fluxo

```mermaid
flowchart TD
    A["Portal::listar_vigentes"] --> B["mais_recente"]
    B --> C{"NT_numero_versao_data.md existe?"}
    C -- "não, ou --forcar" --> D["Portal::baixar (PDF)"]
    D --> E["Copilot::resumir"]
    E --> F{"12 seções?"}
    F -- não --> X["ERRO no job.log<br/>ultima-resposta-invalida.md"]
    F -- sim --> G["gravar_atomico (.md)"]
    C -- sim --> H{"pdf_desatualizado?"}
    G --> H
    H -- sim --> I["gerar_pdf (Edge headless)"]
    H -- não --> Z["fim"]
    I --> Z
```

A versão com o trecho de código de cada etapa está em [docs/fluxo.html](docs/fluxo.html) (baixe ou clone e abra no navegador).

[![Fluxo do código](docs/img/fluxo.png)](docs/fluxo.html)

## Mapa do código

| Arquivo | Responsabilidade | Pontos de entrada |
|---|---|---|
| [src/main.rs](src/main.rs) | CLI, orquestração, log e escrita atômica | `Args`, `executar`, `gerar_resumo`, `gravar_atomico` |
| [src/portal.rs](src/portal.rs) | HTTP, parsing da lista e download | `Portal`, `NotaTecnica`, `parse_vigentes`, `mais_recente` |
| [src/copilot.rs](src/copilot.rs) | Chamada do Copilot CLI e validação da resposta | `Copilot::resumir`, `validar_estrutura` |
| [src/processo.rs](src/processo.rs) | Subprocesso sem janela, com timeout | `executar` |
| [src/visualizacao.rs](src/visualizacao.rs) | Markdown → HTML → PDF | `pdf_desatualizado`, `gerar_pdf` |
| [src/prompt.md](src/prompt.md) | Prompt com as 12 seções (embutido via `include_str!`) | |
| [src/resumo.css](src/resumo.css) | Estilo do PDF, A4 paisagem (embutido) | |
| [agendar.ps1](agendar.ps1) | Build release e tarefa agendada | |

## Decisões de implementação

| Decisão | Motivo |
|---|---|
| TLS nativo (Schannel) em vez de rustls | O portal recusa o handshake do rustls |
| `ureq` com cookie jar | Sem cookie, o redirect do portal entra em loop |
| `--context long_context` | O PDF entra como páginas; na janela padrão o CLI compacta o histórico e perde o anexo |
| `--available-tools ""` | O modelo só lê o anexo: sem shell, escrita ou web |
| Validar as 12 seções antes de gravar | Resposta incompleta nunca vira "já resumida" |
| `.tmp` + `rename` | Um `.md` pela metade nunca fica com o nome final |
| Perfil próprio no Edge headless | Sem ele, o processo se conecta ao Edge aberto e sai sem imprimir |
| Esperar o `%%EOF` por até 2 min | O `msedge.exe` encerra antes de o filho terminar o PDF |

## Uso

```powershell
cargo run                    # com console, mostra o log na tela
cargo run -- --forcar        # resume de novo a nota mais recente
cargo run -- --help          # todas as opções
```

| Opção | Padrão |
|---|---|
| `--saida` | `%USERPROFILE%\Documents\Notas Tecnicas NF-e` |
| `--modelo` | `claude-opus-5.5` |
| `--contexto` | `long_context` |
| `--timeout-min` | `45` |
| `--forcar` | desligado |
| `--copilot-loader` | `npm-loader.js` do npm global |
| `--node` | `node.exe` do npm global, senão o do `PATH` |
| `--navegador` | Edge instalado, senão Chrome |

Para refazer só o PDF (por exemplo, depois de mudar o CSS), recompile, apague o `.pdf` do resumo e rode de novo. Se você editar o `.md` à mão, o PDF é refeito sozinho.

### Saída

```text
Notas Tecnicas NF-e\
  NT_2025.002_v.1.61_2026-12-09.md   resumo
  NT_2025.002_v.1.61_2026-12-09.pdf  resumo em PDF
  pdf\NT_2025.002_v1.61_RTC.pdf      PDF original
  logs\job.log                       uma linha por etapa de cada execução
  logs\copilot\                      log do Copilot CLI
```

## Agendar (3 vezes ao dia)

```powershell
.\agendar.ps1                                    # 08:00, 13:00 e 18:00
.\agendar.ps1 -Horarios '07:30','12:30','17:30'  # outros horários
.\agendar.ps1 -Saida 'D:\Fiscal\NTs'             # outra pasta
.\agendar.ps1 -Remover                           # remove a tarefa
```

O script compila em release, copia o executável para `%LOCALAPPDATA%\nfe-nota-tecnica-resumo\` e registra a tarefa `\TaskFlow\Resumo da Nota Tecnica NF-e`:

- Logon interativo, para usar o login do Copilot CLI do seu usuário.
- Executa assim que possível se o PC estava desligado no horário.
- Não abre duas instâncias ao mesmo tempo.
- Limite de execução de 1 hora. O executável de release não abre janela.

## Testes

```powershell
cargo test
```

Cobrem o parsing da lista, a escolha da nota mais recente, o nome dos arquivos, a validação da resposta do modelo e a geração do HTML. Não acessam a rede.

## Limitações

- O resumo é gerado por IA: **confira no PDF oficial** antes de usar como referência.
- Só a nota vigente mais recente é resumida a cada execução.
- O resumo vai até cerca de 5.000 palavras, com tabelas de no máximo 25 linhas. O detalhe item a item fica no PDF, pela página citada.
- O parsing depende do HTML do portal; se o layout mudar, o job registra o erro no log.
- A NT 2025.002 (98 páginas) levou cerca de 14 minutos. Cada resumo consome requisições premium do Copilot; quando a nota já foi resumida, a execução leva cerca de 1 segundo.
