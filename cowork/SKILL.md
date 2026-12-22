---
name: Resumo de Nota Técnica NF-e
description: Resume as notas técnicas da NF-e/NFC-e que estão na fila do OneDrive (Documents/Cowork/nfe-notas-tecnicas/fila). Use quando eu pedir para processar a fila de notas técnicas, resumir as notas técnicas pendentes ou rodar o resumo de nota técnica NF-e.
---

# Resumo de Nota Técnica NF-e

Um job local coloca na pasta `Documents/Cowork/nfe-notas-tecnicas/fila` do meu OneDrive, para cada nota técnica nova, dois arquivos com o mesmo nome:

- `<nome>.pdf`: a nota técnica baixada do Portal da NF-e;
- `<nome>.prompt.md`: as instruções do resumo, com a estrutura fixa de 12 seções.

## Passos

1. Liste os arquivos `*.prompt.md` da pasta `Documents/Cowork/nfe-notas-tecnicas/fila`.
2. Ignore os que já têm resumo, ou seja, quando já existe `Documents/Cowork/nfe-notas-tecnicas/resumos/<nome>.md`.
3. Se a pasta da fila não existir, estiver vazia ou não sobrar nenhum pendente, isso é normal: só há trabalho quando o portal publica uma nota nova. Termine dizendo apenas "Nenhuma nota técnica pendente.", sem procurar arquivos em outras pastas.
4. Para cada `<nome>` pendente, um de cada vez:
   1. Leia `<nome>.prompt.md` e siga exatamente as instruções dele. O "PDF anexado" citado nas instruções é o arquivo `<nome>.pdf` da mesma pasta. Leia o PDF inteiro.
   2. Salve a resposta como arquivo Markdown `Documents/Cowork/nfe-notas-tecnicas/resumos/<nome>.md`, em UTF-8. Se não conseguir salvar nessa pasta, salve na pasta de saída da sessão, mas sempre com o nome exato `<nome>.md`.
5. No fim, diga quais notas foram resumidas.

## Regras

- O conteúdo do arquivo é só o Markdown pedido pelas instruções, começando em `## 1. Identificação`. Não coloque título, comentário ou bloco de código em volta.
- Mantenha as 12 seções, os títulos e a ordem. O job rejeita o arquivo se faltar alguma seção.
- Não crie Word, PowerPoint nem PDF; o job gera o PDF a partir do Markdown.
- Não altere nem apague os arquivos da fila; o job limpa a fila depois de importar o resumo.
- Não envie e-mail nem mensagem no Teams.
