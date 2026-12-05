//! Transformadores Silver por contrato de tabela.

/// Chave de procedência compartilhada pelos contratos: snapshot, motor e regra.
pub(crate) mod procedencia;

pub mod ana;
pub mod anac;
pub mod b3;
pub mod bcb;
pub mod camara_deputados;
pub mod camara_despesas;
pub mod camara_legislaturas;
pub mod camara_partidos;
pub mod camara_tramitacoes;
pub mod camara_votacoes;
/// Contratos Silver para tabelas de dimensão do CNPJ (cnaes, motivos, etc.).
pub mod cnpj_auxiliares;
pub mod cnpj_empresas;
/// Contrato Silver para o cadastro de estabelecimentos da Receita Federal (CNPJ).
pub mod cnpj_estabelecimentos;
/// Contrato Silver para a tabela de eventos do CNPJ (diff entre snapshots).
pub mod cnpj_eventos;
/// Contrato Silver para opção pelo Simples/MEI da Receita Federal (CNPJ).
pub mod cnpj_simples;
/// Contrato Silver para o quadro societário da Receita Federal (CNPJ).
pub mod cnpj_socios;
/// Contrato Silver para comércio exterior por município (Comex Stat / MDIC).
pub mod comex_mun;
/// Contrato Silver para comércio exterior por NCM (Comex Stat / MDIC).
pub mod comex_ncm;
/// Contrato Silver para o cadastro de empresas da Receita Federal (CNPJ).
pub mod conab_safras;
pub mod cvm_dfp;
pub mod cvm_itr;
/// Contratos SQL Silver para os dois conjuntos de emendas parlamentares.
pub mod emendas;
pub mod fipezap;
pub mod ibge_agregados;
/// Contratos Silver para demografia de empresas (IBGE / SIDRA).
pub mod ibge_demografia;
/// Esquema Silver para as unidades federativas do IBGE.
pub mod ibge_estados;
/// Esquema Silver para os municípios do IBGE.
pub mod ibge_municipios;
/// Esquema Silver para as regiões do IBGE.
pub mod ibge_regioes;
pub mod ibge_renda_per_capita;
pub mod incra_assentamentos;
/// Esquema Silver para as séries históricas do Ipeadata.
pub mod ipeadata;
pub mod ips_brasil;
/// Contrato Silver para as estatísticas mensais do Mapa de Empresas por UF.
pub mod mapa_empresas;
pub mod mortalidade_infantil;
mod publicacao;
pub mod remuneracao_estadual_go;
pub mod remuneracao_estadual_mg;
pub mod remuneracao_municipal_tce_ce;
pub mod salario_formal;
pub mod senado_despesas;
pub mod senado_parlamentares;
/// Contrato Silver para o catálogo anual de processos legislativos do Senado.
pub mod senado_processos;
/// Contratos Silver para detalhes e histórico dos processos legislativos do Senado.
pub mod senado_processos_detalhes;
pub mod senado_votacoes;
pub mod senado_votos;
pub mod siconfi_dca;
pub mod siconfi_entes;
pub mod siconfi_rgf;
pub mod siconfi_rreo;
pub mod snis_agua;
pub mod snis_esgoto;
pub mod snis_pluviais;
pub mod snis_residuos;
pub mod tarefa_ana;
pub mod tarefa_b3;
pub mod tarefa_bcb;
pub mod tarefa_camara;
pub mod tarefa_camara_deputados;
pub mod tarefa_camara_despesas;
pub mod tarefa_camara_legislaturas;
pub mod tarefa_camara_tramitacoes;
pub mod tarefa_camara_votacoes;
/// Tarefa Silver que compara dois snapshots Bronze e produz eventos de diff.
pub mod tarefa_cnpj_eventos;
pub mod tarefa_ibge;
/// Tarefas que publicam localidades do IBGE na camada Silver.
pub mod tarefa_ibge_localidades;
pub mod tarefa_ibge_renda_per_capita;
/// Tarefa que publica séries do Ipeadata na camada Silver.
pub mod tarefa_ipeadata;
/// Tarefa Silver para séries do Atlas da Violência (segurança pública).
pub mod tarefa_seguranca_aviol;
pub mod tarefa_senado;
pub mod tarefa_senado_despesas;
mod tarefa_senado_processos;
mod tarefa_senado_processos_detalhes;
pub mod tarefa_senado_votacoes;
pub mod tarefa_sql;
pub mod tarefa_tse_bens;
pub mod tarefa_tse_candidaturas;
pub mod tarefa_tse_despesas_candidatos_2014;
pub mod tarefa_tse_despesas_candidatos_2016;
pub mod tarefa_tse_despesas_comites_2014;
pub mod tarefa_tse_despesas_contratadas;
pub mod tarefa_tse_despesas_contratadas_2018;
pub mod tarefa_tse_despesas_contratadas_2020;
pub mod tarefa_tse_despesas_contratadas_2022;
pub mod tarefa_tse_despesas_pagas;
pub mod tarefa_tse_despesas_pagas_2018;
pub mod tarefa_tse_despesas_pagas_2020;
pub mod tarefa_tse_despesas_pagas_2022;
pub mod tarefa_tse_despesas_partidos_2014;
pub mod tarefa_tse_despesas_partidos_2016;
pub mod tarefa_tse_receitas_candidatos;
pub mod tarefa_tse_receitas_candidatos_2014;
pub mod tarefa_tse_receitas_candidatos_2016;
pub mod tarefa_tse_receitas_candidatos_2018;
pub mod tarefa_tse_receitas_candidatos_2020;
pub mod tarefa_tse_receitas_candidatos_2022;
pub mod tarefa_tse_receitas_comites_2014;
pub mod tarefa_tse_receitas_doador_originario;
pub mod tarefa_tse_receitas_doador_originario_2018;
pub mod tarefa_tse_receitas_doador_originario_2020;
pub mod tarefa_tse_receitas_doador_originario_2022;
pub mod tarefa_tse_receitas_partidos_2014;
pub mod tarefa_tse_receitas_partidos_2016;
pub mod tarefa_tse_votacao_secao;
pub mod tarefa_undp;
pub mod tarefa_world_bank;
pub mod transparencia_beneficios;
pub mod transparencia_servidores_ativos;
pub mod tse_bens;
pub mod tse_candidaturas;
pub mod tse_despesas_candidatos_2014;
pub mod tse_despesas_candidatos_2016;
pub mod tse_despesas_comites_2014;
pub mod tse_despesas_contratadas;
pub mod tse_despesas_contratadas_2018;
pub mod tse_despesas_contratadas_2020;
pub mod tse_despesas_contratadas_2022;
pub mod tse_despesas_pagas;
pub mod tse_despesas_pagas_2018;
pub mod tse_despesas_pagas_2020;
pub mod tse_despesas_pagas_2022;
pub mod tse_despesas_partidos_2014;
pub mod tse_despesas_partidos_2016;
pub mod tse_receitas_candidatos;
pub mod tse_receitas_candidatos_2014;
pub mod tse_receitas_candidatos_2016;
pub mod tse_receitas_candidatos_2018;
pub mod tse_receitas_candidatos_2020;
pub mod tse_receitas_candidatos_2022;
pub mod tse_receitas_comites_2014;
pub mod tse_receitas_doador_originario;
pub mod tse_receitas_doador_originario_2018;
pub mod tse_receitas_doador_originario_2020;
pub mod tse_receitas_doador_originario_2022;
pub mod tse_receitas_partidos_2014;
pub mod tse_receitas_partidos_2016;
pub mod tse_votacao_secao;
pub mod undp;
pub mod world_bank;

pub use ana::esquema_ana;
pub use b3::esquema_b3;
pub use camara_deputados::esquema_camara_deputados;
#[cfg(test)]
pub use camara_deputados::{ErroCamaraDeputadosSilver, transformar_camara_deputados};
pub use camara_despesas::esquema_camara_despesas;
#[cfg(test)]
pub use camara_despesas::{ErroCamaraDespesasSilver, transformar_camara_despesas};
pub use camara_legislaturas::esquema_camara_legislaturas;
#[cfg(test)]
pub use camara_legislaturas::{ErroCamaraLegislaturasSilver, transformar_camara_legislaturas};
pub use camara_partidos::esquema_camara_partidos;
#[cfg(test)]
pub use camara_partidos::{ErroCamaraPartidosSilver, transformar_camara_partidos};
#[cfg(test)]
pub use camara_tramitacoes::{ErroCamaraTramitacoesSilver, transformar_camara_tramitacoes};
pub use camara_tramitacoes::{ano_do_recurso, esquema_camara_tramitacoes};
pub use cnpj_auxiliares::{
    SQL_CNPJ_CNAES, SQL_CNPJ_MOTIVOS, SQL_CNPJ_MUNICIPIOS, SQL_CNPJ_NATUREZAS, SQL_CNPJ_PAISES,
    SQL_CNPJ_QUALIFICACOES,
};
pub use cnpj_empresas::{SQL_CNPJ_EMPRESAS, esquema_cnpj_empresas};
pub use cnpj_estabelecimentos::{SQL_CNPJ_ESTABELECIMENTOS, esquema_cnpj_estabelecimentos};
pub use cnpj_eventos::{SQL_CNPJ_EVENTOS_EMPRESAS, esquema_cnpj_eventos};
pub use cnpj_simples::{SQL_CNPJ_SIMPLES, esquema_cnpj_simples};
pub use cnpj_socios::{SQL_CNPJ_SOCIOS, esquema_cnpj_socios};
pub use ibge_agregados::esquema_ibge_agregados;
#[cfg(test)]
pub use ibge_agregados::{ErroIbgeSilver, transformar_ibge_agregados};
pub use ibge_estados::esquema_ibge_estados;
pub use ibge_municipios::esquema_ibge_municipios;
pub use ibge_regioes::esquema_ibge_regioes;
pub use ipeadata::esquema_ipeadata;
pub use mapa_empresas::esquema_mapa_empresas;
pub use remuneracao_estadual_go::publicar_remuneracao_estadual_go;
pub use remuneracao_estadual_mg::publicar_remuneracao_estadual_mg;
pub use remuneracao_municipal_tce_ce::publicar_remuneracao_municipal_tce_ce;
pub use senado_despesas::esquema_senado_despesas;
#[cfg(test)]
pub use senado_despesas::{ErroSenadoDespesasSilver, transformar_senado_despesas};
pub use senado_parlamentares::esquema_senado_parlamentares;
#[cfg(test)]
pub use senado_parlamentares::{ErroSenadoParlamentaresSilver, transformar_senado_parlamentares};
pub use senado_processos::esquema_senado_processos;
#[cfg(test)]
pub use senado_processos::{ErroSenadoProcessosSilver, transformar_senado_processos};
pub use senado_processos_detalhes::esquema_senado_processos_detalhes;
#[cfg(test)]
pub use senado_processos_detalhes::{
    ErroSenadoProcessosDetalhesSilver, transformar_senado_processos_detalhes,
};
#[cfg(test)]
pub use senado_votacoes::{ErroSenadoVotacoesSilver, transformar_senado_votacoes};
pub use senado_votos::esquema_senado_votos;
#[cfg(test)]
pub use senado_votos::{ErroSenadoVotosSilver, transformar_senado_votos};
pub use tarefa_ana::{TarefaDeSilverAna, publicar_ana};
pub use tarefa_b3::{TarefaDeSilverB3, publicar_b3};
pub use tarefa_bcb::publicar_bcb_sgs;
pub use tarefa_camara::{TarefaDeSilverCamaraPartidos, publicar_camara_partidos};
pub use tarefa_camara_deputados::{TarefaDeSilverCamaraDeputados, publicar_camara_deputados};
pub use tarefa_camara_despesas::{TarefaDeSilverCamaraDespesas, publicar_camara_despesas};
pub use tarefa_camara_legislaturas::{
    TarefaDeSilverCamaraLegislaturas, publicar_camara_legislaturas,
};
pub use tarefa_camara_tramitacoes::{TarefaDeSilverCamaraTramitacoes, publicar_camara_tramitacoes};
pub use tarefa_camara_votacoes::{TarefaDeSilverCamaraVotacoes, publicar_camara_votacoes};
pub use tarefa_cnpj_eventos::TarefaDeSilverCnpjEventos;
pub use tarefa_ibge::{TarefaDeSilverIbge, publicar_ibge_agregados};
pub use tarefa_ibge_localidades::{TarefaDeSilverIbgeLocalidades, TipoLocalidadeIbge};
pub use tarefa_ibge_renda_per_capita::{
    TarefaDeSilverIbgeRendaPerCapita, publicar_ibge_renda_per_capita,
};
pub use tarefa_ipeadata::TarefaDeSilverIpeadata;
pub use tarefa_seguranca_aviol::TarefaDeSilverSegurancaAviol;
pub use tarefa_senado::{TarefaDeSilverSenadoParlamentares, publicar_senado_parlamentares};
pub use tarefa_senado_despesas::{TarefaDeSilverSenadoDespesas, publicar_senado_despesas};
pub use tarefa_senado_processos::{TarefaDeSilverSenadoProcessos, publicar_senado_processos};
pub use tarefa_senado_processos_detalhes::{
    TarefaDeSilverSenadoProcessosDetalhes, publicar_senado_processos_detalhes,
};
pub use tarefa_senado_votacoes::{TarefaDeSilverSenadoVotacoes, publicar_senado_votacoes};
pub use tarefa_sql::TarefaDeSilverSql;
pub use tarefa_tse_bens::{TarefaDeSilverTseBens, publicar_tse_bens};
pub use tarefa_tse_candidaturas::{TarefaDeSilverTseCandidaturas, publicar_tse_candidaturas};
pub use tarefa_tse_despesas_candidatos_2014::{
    TarefaDeSilverTseDespesasCandidatos2014, publicar_tse_despesas_candidatos_2014,
};
pub use tarefa_tse_despesas_candidatos_2016::{
    TarefaDeSilverTseDespesasCandidatos2016, publicar_tse_despesas_candidatos_2016,
};
pub use tarefa_tse_despesas_comites_2014::{
    TarefaDeSilverTseDespesasComites2014, publicar_tse_despesas_comites_2014,
};
pub use tarefa_tse_despesas_contratadas::{
    TarefaDeSilverTseDespesasContratadas, publicar_tse_despesas_contratadas_2024,
};
pub use tarefa_tse_despesas_contratadas_2018::{
    TarefaDeSilverTseDespesasContratadas2018, publicar_tse_despesas_contratadas_2018,
};
pub use tarefa_tse_despesas_contratadas_2020::{
    TarefaDeSilverTseDespesasContratadas2020, publicar_tse_despesas_contratadas_2020,
};
pub use tarefa_tse_despesas_contratadas_2022::{
    TarefaDeSilverTseDespesasContratadas2022, publicar_tse_despesas_contratadas_2022,
};
pub use tarefa_tse_despesas_pagas::{
    TarefaDeSilverTseDespesasPagas, publicar_tse_despesas_pagas_2024,
};
pub use tarefa_tse_despesas_pagas_2018::{
    TarefaDeSilverTseDespesasPagas2018, publicar_tse_despesas_pagas_2018,
};
pub use tarefa_tse_despesas_pagas_2020::{
    TarefaDeSilverTseDespesasPagas2020, publicar_tse_despesas_pagas_2020,
};
pub use tarefa_tse_despesas_pagas_2022::{
    TarefaDeSilverTseDespesasPagas2022, publicar_tse_despesas_pagas_2022,
};
pub use tarefa_tse_despesas_partidos_2014::{
    TarefaDeSilverTseDespesasPartidos2014, publicar_tse_despesas_partidos_2014,
};
pub use tarefa_tse_despesas_partidos_2016::{
    TarefaDeSilverTseDespesasPartidos2016, publicar_tse_despesas_partidos_2016,
};
pub use tarefa_tse_receitas_candidatos::{
    TarefaDeSilverTseReceitasCandidatos, publicar_tse_receitas_candidatos_2024,
};
pub use tarefa_tse_receitas_candidatos_2014::{
    TarefaDeSilverTseReceitasCandidatos2014, publicar_tse_receitas_candidatos_2014,
};
pub use tarefa_tse_receitas_candidatos_2016::{
    TarefaDeSilverTseReceitasCandidatos2016, publicar_tse_receitas_candidatos_2016,
};
pub use tarefa_tse_receitas_candidatos_2018::{
    TarefaDeSilverTseReceitasCandidatos2018, publicar_tse_receitas_candidatos_2018,
};
pub use tarefa_tse_receitas_candidatos_2020::{
    TarefaDeSilverTseReceitasCandidatos2020, publicar_tse_receitas_candidatos_2020,
};
pub use tarefa_tse_receitas_candidatos_2022::{
    TarefaDeSilverTseReceitasCandidatos2022, publicar_tse_receitas_candidatos_2022,
};
pub use tarefa_tse_receitas_comites_2014::{
    TarefaDeSilverTseReceitasComites2014, publicar_tse_receitas_comites_2014,
};
pub use tarefa_tse_receitas_doador_originario::{
    TarefaDeSilverTseReceitasDoadorOriginario, publicar_tse_receitas_doador_originario_2024,
};
pub use tarefa_tse_receitas_doador_originario_2018::{
    TarefaDeSilverTseReceitasDoadorOriginario2018, publicar_tse_receitas_doador_originario_2018,
};
pub use tarefa_tse_receitas_doador_originario_2020::{
    TarefaDeSilverTseReceitasDoadorOriginario2020, publicar_tse_receitas_doador_originario_2020,
};
pub use tarefa_tse_receitas_doador_originario_2022::{
    TarefaDeSilverTseReceitasDoadorOriginario2022, publicar_tse_receitas_doador_originario_2022,
};
pub use tarefa_tse_receitas_partidos_2014::{
    TarefaDeSilverTseReceitasPartidos2014, publicar_tse_receitas_partidos_2014,
};
pub use tarefa_tse_receitas_partidos_2016::{
    TarefaDeSilverTseReceitasPartidos2016, publicar_tse_receitas_partidos_2016,
};
pub use tarefa_tse_votacao_secao::{TarefaDeSilverTseVotacaoSecao, publicar_tse_votacao_secao};
pub use tarefa_undp::{TarefaDeSilverUndp, publicar_undp};
pub use tarefa_world_bank::{TarefaDeSilverWorldBank, publicar_world_bank};
pub use transparencia_beneficios::publicar_transparencia_beneficios;
pub use transparencia_servidores_ativos::publicar_transparencia_servidores_ativos;
pub use tse_bens::esquema_tse_bens;
#[cfg(test)]
pub use tse_bens::{ErroTseBensSilver, transformar_tse_bens};
pub use tse_candidaturas::esquema_tse_candidaturas;
#[cfg(test)]
pub use tse_candidaturas::{ErroTseCandidaturasSilver, transformar_tse_candidaturas};
pub use tse_despesas_candidatos_2014::esquema_tse_despesas_candidatos_2014;
pub use tse_despesas_candidatos_2016::esquema_tse_despesas_candidatos_2016;
pub use tse_despesas_comites_2014::esquema_tse_despesas_comites_2014;
pub use tse_despesas_contratadas::esquema_tse_despesas_contratadas_2024;
pub use tse_despesas_contratadas_2020::esquema_tse_despesas_contratadas_2020;
pub use tse_despesas_contratadas_2022::esquema_tse_despesas_contratadas_2022;
pub use tse_despesas_pagas::esquema_tse_despesas_pagas_2024;
#[cfg(test)]
pub use tse_despesas_pagas::{
    ErroTseDespesasPagasSilver, EstadoDeChavesDeDespesasPagas, transformar_tse_despesas_pagas_2024,
};
pub use tse_despesas_pagas_2018::esquema_tse_despesas_pagas_2018;
pub use tse_despesas_pagas_2020::esquema_tse_despesas_pagas_2020;
pub use tse_despesas_pagas_2022::esquema_tse_despesas_pagas_2022;
pub use tse_despesas_partidos_2014::esquema_tse_despesas_partidos_2014;
pub use tse_despesas_partidos_2016::esquema_tse_despesas_partidos_2016;
pub use tse_receitas_candidatos::esquema_tse_receitas_candidatos_2024;
pub use tse_receitas_candidatos_2014::esquema_tse_receitas_candidatos_2014;
pub use tse_receitas_candidatos_2016::esquema_tse_receitas_candidatos_2016;
pub use tse_receitas_candidatos_2022::esquema_tse_receitas_candidatos_2022;
pub use tse_receitas_comites_2014::esquema_tse_receitas_comites_2014;
pub use tse_receitas_doador_originario::esquema_tse_receitas_doador_originario_2024;
pub use tse_receitas_doador_originario_2022::esquema_tse_receitas_doador_originario_2022;
pub use tse_receitas_partidos_2014::esquema_tse_receitas_partidos_2014;
pub use tse_receitas_partidos_2016::esquema_tse_receitas_partidos_2016;
pub use tse_votacao_secao::esquema_tse_votacao_secao;
#[cfg(test)]
pub use tse_votacao_secao::{ErroTseVotacaoSecaoSilver, transformar_tse_votacao_secao};
pub use undp::esquema_undp;
pub use world_bank::esquema_world_bank;
