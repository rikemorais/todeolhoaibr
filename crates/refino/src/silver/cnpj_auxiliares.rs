//! Contratos Silver para tabelas de dimensão do CNPJ (Receita Federal).

/// SQL do contrato `cnpj.cnaes.v1`.
pub const SQL_CNPJ_CNAES: &str = include_str!("../../sql/silver/cnpj_cnaes.sql");

/// SQL do contrato `cnpj.motivos.v1`.
pub const SQL_CNPJ_MOTIVOS: &str = include_str!("../../sql/silver/cnpj_motivos.sql");

/// SQL do contrato `cnpj.municipios.v1`.
pub const SQL_CNPJ_MUNICIPIOS: &str = include_str!("../../sql/silver/cnpj_municipios.sql");

/// SQL do contrato `cnpj.naturezas.v1`.
pub const SQL_CNPJ_NATUREZAS: &str = include_str!("../../sql/silver/cnpj_naturezas.sql");

/// SQL do contrato `cnpj.paises.v1`.
pub const SQL_CNPJ_PAISES: &str = include_str!("../../sql/silver/cnpj_paises.sql");

/// SQL do contrato `cnpj.qualificacoes.v1`.
pub const SQL_CNPJ_QUALIFICACOES: &str = include_str!("../../sql/silver/cnpj_qualificacoes.sql");
