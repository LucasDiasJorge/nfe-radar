# NF-e Radar

![Rust](https://img.shields.io/badge/Rust-edition_2024-e8a33d?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-Agendador_de_Tarefas-0078d4)
![Copilot CLI](https://img.shields.io/badge/GitHub_Copilot-CLI-24292f?logo=githubcopilot&logoColor=white)

Job em Rust que vigia as [Notas Técnicas do Portal da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=04BIflQt1aY=), baixa a vigente mais recente e gera um resumo técnico em **Markdown e PDF**. O resumo pode ser feito pelo GitHub Copilot CLI (padrão) ou pelo Microsoft Copilot Cowork (veja [Usar o Copilot Cowork](#usar-o-copilot-cowork)).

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
| [src/main.rs](src/main.rs) | CLI, orquestração, log e escrita atômica | `Args`, `Provedor`, `executar`, `resumir_com_copilot`, `enviar_ao_cowork`, `importar_do_cowork`, `gravar_atomico` |
| [src/portal.rs](src/portal.rs) | HTTP, parsing da lista e download | `Portal`, `NotaTecnica`, `parse_vigentes`, `mais_recente` |
| [src/resumo.rs](src/resumo.rs) | Prompt e validação, iguais para os dois provedores | `montar_prompt`, `limpar_resposta`, `validar_estrutura` |
| [src/copilot.rs](src/copilot.rs) | Chamada do Copilot CLI | `Copilot::resumir` |
| [src/cowork.rs](src/cowork.rs) | Fila no OneDrive e busca do resumo do Cowork | `Cowork::enfileirar`, `Cowork::buscar_resumo`, `Pendente` |
| [src/processo.rs](src/processo.rs) | Subprocesso sem janela, com timeout | `executar` |
| [src/visualizacao.rs](src/visualizacao.rs) | Markdown → HTML → PDF | `pdf_desatualizado`, `gerar_pdf` |
| [src/prompt.md](src/prompt.md) | Prompt com as 12 seções (embutido via `include_str!`) | |
| [src/resumo.css](src/resumo.css) | Estilo do PDF, A4 paisagem (embutido) | |
| [cowork/SKILL.md](cowork/SKILL.md) | Skill para enviar ao Cowork | |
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
| `--provedor` | `copilot` (ou `cowork`) |
| `--pasta-cowork` | `%OneDriveCommercial%\Documents\Cowork` (só no `cowork`) |
| `--modelo` | `claude-opus-5.5` (só no `copilot`) |
| `--contexto` | `long_context` (só no `copilot`) |
| `--timeout-min` | `45` (só no `copilot`) |
| `--forcar` | desligado (só no `copilot`) |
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
  pendentes-cowork\                  notas enviadas ao Cowork e ainda sem resumo
```

## Usar o Copilot Cowork

O Cowork não tem API nem CLI, então o job não consegue chamá-lo. A troca é feita por arquivos no OneDrive de trabalho:

```mermaid
flowchart LR
    J1["job (08:00)"] -- "PDF + prompt" --> F["OneDrive: Documents/Cowork/nfe-notas-tecnicas/fila"]
    F --> C["Cowork, prompt agendado (08:30)<br/>skill Resumo de Nota Técnica NF-e"]
    C -- "NOME.md" --> R["OneDrive: Documents/Cowork/nfe-notas-tecnicas/resumos"]
    R --> J2["job (13:00): valida as 12 seções,<br/>importa, gera o PDF e limpa a fila"]
```

O prompt de 12 seções vai na fila junto com o PDF e é gerado a partir do mesmo [src/prompt.md](src/prompt.md). Por isso o formato é igual nos dois provedores. O resumo do Cowork passa pela mesma validação e, depois, pela mesma geração de PDF.

### Configuração (uma vez)

1. **Sincronize o OneDrive de trabalho** nesta máquina. A pasta usada é `Documents\Cowork` do OneDrive de trabalho, a mesma em que o Cowork guarda as skills e os arquivos que gera. Por padrão ela vem de `%OneDriveCommercial%\Documents\Cowork`; se for outra, passe `-PastaCowork`.
2. **Skill:** o `agendar.ps1 -Provedor cowork` copia [cowork/SKILL.md](cowork/SKILL.md) para `Documents\Cowork\skills\nfe-nota-tecnica-resumo\`, onde o Cowork encontra as skills sozinho no início de cada sessão. Não envie a skill de novo por **Plugins** > **Upload**, para não ficar duplicada.
3. **Crie o prompt agendado:** em **Automations** > **Create**, escolha o modelo **Claude Opus 5.5** (em agendamentos, "Auto" usa o modelo padrão) e cole:

   > Todos os dias às 08:30, 13:30 e 18:30, use a skill "Resumo de Nota Técnica NF-e" para processar a fila de notas técnicas no meu OneDrive.

   Ative com **Activate and run now** na primeira vez, para aprovar a gravação de arquivos e marcar **Always allow**.
4. **Troque o provedor do job** (também copia a skill):

   ```powershell
   .\agendar.ps1 -Provedor cowork
   ```

### Como acompanhar

- `logs\job.log` mostra cada etapa: `enviada para a fila do Cowork`, `aguardando o Cowork: NOME`, `resumo importado do Cowork`.
- Se o Cowork salvar o arquivo fora de `resumos\`, o job procura `NOME.md` em toda a pasta `Cowork` (exceto `skills`).
- Se faltar alguma seção no resumo do Cowork, o job registra `ERRO`, termina com código 1 e tenta de novo na execução seguinte. Se o erro persistir, apague o `.md` do Cowork para ele refazer.
- `--forcar` não vale no modo Cowork. Para refazer um resumo, apague o `.md` na pasta de saída e o `.md` na pasta do Cowork.
- Para voltar ao GitHub Copilot: `.\agendar.ps1` (o provedor padrão é `copilot`).

## Agendar (3 vezes ao dia)

```powershell
.\agendar.ps1                                    # 08:00, 13:00 e 18:00
.\agendar.ps1 -Horarios '07:30','12:30','17:30'  # outros horários
.\agendar.ps1 -Saida 'D:\Fiscal\NTs'             # outra pasta
.\agendar.ps1 -Provedor cowork                   # resumo pelo Copilot Cowork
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

Cobrem o parsing da lista, a escolha da nota mais recente, o nome dos arquivos, a validação da resposta do modelo, a geração do HTML, a fila do Cowork e a busca do resumo dele. Não acessam a rede.

## Limitações

- O resumo é gerado por IA: **confira no PDF oficial** antes de usar como referência.
- Só a nota vigente mais recente é resumida a cada execução.
- O resumo vai até cerca de 5.000 palavras, com tabelas de no máximo 25 linhas. O detalhe item a item fica no PDF, pela página citada.
- O parsing depende do HTML do portal; se o layout mudar, o job registra o erro no log.
- A NT 2025.002 (98 páginas) levou cerca de 14 minutos. Cada resumo consome requisições premium do Copilot; quando a nota já foi resumida, a execução leva cerca de 1 segundo.

## Licença

[MIT](LICENSE).
