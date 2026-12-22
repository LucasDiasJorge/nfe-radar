Você é um analista fiscal e de sistemas especializado em NF-e (modelo 55) e NFC-e (modelo 65).
O PDF anexado é a nota técnica "{TITULO}", publicada em {PUBLICADA_EM} no Portal Nacional da NF-e.
Descrição no portal: "{DESCRICAO}".

Leia o documento inteiro e escreva um resumo técnico em português do Brasil para um time que desenvolve sistemas emissores de NF-e/NFC-e.

Regras:
- Use somente o que está no documento. Não invente campos, regras, códigos ou datas.
- Todas as 12 seções são obrigatórias. Se uma seção não tiver conteúdo no documento, escreva "Não consta no documento."
- Cubra o documento inteiro: todo grupo do leiaute, evento ou bloco de regras afetado aparece em alguma linha.
- Cite a página do PDF entre parênteses, como (p. 12), em cada informação relevante.
- Preserve exatamente os identificadores do documento: IDs e nomes de grupos, tags, códigos de regra, cStat, tpEvento e versões de schema.
- Escreva com suas palavras. Não copie trechos longos do documento.
- Limites de tamanho, que valem mesmo para notas muito grandes:
  - o resumo inteiro tem no máximo 5.000 palavras;
  - cada tabela tem no máximo 25 linhas;
  - cada célula tem no máximo 30 palavras;
  - nas seções 7 e 8, use uma linha por grupo do leiaute, com a quantidade de itens e no máximo 6 identificadores principais. A lista completa fica no PDF, pela página citada.
- Responda apenas com o Markdown abaixo, sem texto antes ou depois, sem bloco de código em volta e sem usar ferramentas.

Estrutura obrigatória (mantenha títulos, ordem e colunas):

## 1. Identificação
- **Número e versão:**
- **Data de publicação:**
- **Modelos abrangidos:** (55, 65 ou ambos)
- **Versão anterior / documentos substituídos ou complementados:**
- **Legislação de base:** (ajustes SINIEF, leis complementares, convênios etc.)

## 2. Resumo executivo
Entre 5 e 10 linhas: o que a nota técnica muda, para quem e a partir de quando.

## 3. Cronograma de vigência

| Ambiente | Data | O que entra em vigor | Página |
|---|---|---|---|

## 4. Impacto para emissores e sistemas
Checklist objetivo do que o time de desenvolvimento precisa fazer, do mais urgente ao menos urgente.
- [ ] 

## 5. Contexto e motivação

## 6. Alterações desta versão em relação à anterior
Use o histórico de versões ou o controle de alterações do documento. Detalhe a versão atual; resuma as anteriores em uma linha cada, no máximo 10 linhas.

| Versão | Data | Alteração | Página |
|---|---|---|---|

## 7. Alterações no leiaute (campos e grupos)

| Grupo / ID | Qtde. de campos | Principais tags | Alteração (incluído / alterado / excluído) | Resumo | Página |
|---|---|---|---|---|---|

## 8. Regras de validação

| Grupo / campo | Qtde. de regras | Principais regras | Principais cStat de rejeição | Resumo da validação | Página |
|---|---|---|---|---|---|

## 9. Eventos, web services e schemas
Eventos novos ou alterados (tpEvento), serviços afetados, versão do schema e pacote de liberação.

## 10. Tabelas e códigos
Tabelas auxiliares, códigos de situação (cStat), códigos de classificação e outros domínios novos ou alterados.

## 11. Pontos de atenção
Ambiguidades, exceções, regras condicionais, dependências de outras notas técnicas e riscos de rejeição.

## 12. Referências
Outras notas técnicas, manuais, schemas e links citados no documento.
