//! Contratos Silver para demografia de empresas (IBGE / SIDRA).

/// Natalidade e mortalidade de empresas por porte.
pub mod natalidade_mortalidade_porte {
    /// Identificador da regra Silver.
    pub const REGRA: &str = "ibge-demografia-natalidade-mortalidade-porte-v1";
    /// SQL de transformação bronze → silver.
    pub const SQL: &str =
        include_str!("../../sql/silver/ibge_demografia_natalidade_mortalidade_porte.sql");
}

/// Natalidade e mortalidade de empresas por UF.
pub mod natalidade_mortalidade_uf {
    /// Identificador da regra Silver.
    pub const REGRA: &str = "ibge-demografia-natalidade-mortalidade-uf-v1";
    /// SQL de transformação bronze → silver.
    pub const SQL: &str =
        include_str!("../../sql/silver/ibge_demografia_natalidade_mortalidade_uf.sql");
}

/// Sobrevivência de empresas por porte.
pub mod sobrevivencia_porte {
    /// Identificador da regra Silver.
    pub const REGRA: &str = "ibge-demografia-sobrevivencia-porte-v1";
    /// SQL de transformação bronze → silver.
    pub const SQL: &str = include_str!("../../sql/silver/ibge_demografia_sobrevivencia_porte.sql");
}

/// Sobrevivência de empresas por UF.
pub mod sobrevivencia_uf {
    /// Identificador da regra Silver.
    pub const REGRA: &str = "ibge-demografia-sobrevivencia-uf-v1";
    /// SQL de transformação bronze → silver.
    pub const SQL: &str = include_str!("../../sql/silver/ibge_demografia_sobrevivencia_uf.sql");
}
