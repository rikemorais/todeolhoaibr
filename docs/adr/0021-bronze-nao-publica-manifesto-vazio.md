# 0021. Bronze não publica manifesto com zero partes

- **Status:** Aceito
- **Data:** 2026-11-28

## Contexto

Quando um decodificador Bronze não produz nenhuma parte (ex.: formato de arquivo
não reconhecido), a tarefa publicava um manifesto vazio e atualizava o ponteiro
`_ultima_versao.json` apontando para essa execução com zero partes. Como o
ponteiro registra a versão Raw que foi processada, execuções futuras comparavam a
versão e concluíam "sem alterações na origem", impedindo que o dado fosse
reprocessado mesmo após a correção do decodificador.

Isso aconteceu na prática com `snis-pluviais` e `snis-residuos`: o decodificador
SNIS não suportava ZIPs aninhados nem cabeçalhos com `Código IBGE` em vez de
`cod_IBGE`. Após corrigir o decodificador, o bronze não reprocessava porque o
manifesto vazio já estava publicado com a mesma versão Raw.

## Decisão

Se o decodificador retornar zero partes, a tarefa Bronze retorna um
`ResumoDaTarefa` default (zero partes, zero bytes) **sem publicar manifesto nem
atualizar o ponteiro**. Assim a versão Raw permanece não processada e uma
execução futura com um decodificador corrigido reprocessará o recurso.

## Consequências

- **Melhora:** correções de decodificador não exigem intervenção manual para
  limpar manifestos órfãos.
- **Piora:** se um recurso Raw legitimamente não contém dados decodificáveis, o
  bronze tentará decodificá-lo em toda execução. Aceitável: o custo de uma
  decodificação vazia é desprezível comparado ao risco de travar um recurso.
- **Aceita-se:** logs mostrarão `0 parte(s), 0 bytes` repetidamente para
  recursos sem dados. Se isso se tornar ruidoso, um filtro de log ou uma lista
  de exclusão pode ser adicionado no futuro.

## Alternativas consideradas

- **Marcar a versão com flag `vazio=true`:** exigiria mudar o formato do
  ponteiro e a lógica de idempotência — complexidade desproporcional.
- **Retornar erro quando zero partes:** impediria o `refinar --todas` de
  continuar com as fontes seguintes.
