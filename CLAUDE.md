# Fontes de dados

Ao adicionar uma fonte ao catálogo de ingestão, inclua-a em `executar --todas`. Para isso, mantenha `FonteDeDados::sob_demanda()` no valor padrão (`false`) e verifique que a fonte participa da seleção. Reserve `sob_demanda = true` apenas para fontes legadas cuja exclusão já esteja documentada.
