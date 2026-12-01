//! Raiz de composição: único lugar que liga as abstrações às implementações concretas.

mod menu;

use std::env;
use std::io::{self, IsTerminal, Write};
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::{Datelike, Utc};
use clap::{Args, Parser, Subcommand};
use todeolho_fontes::catalogo;
use todeolho_infraestrutura::{
    ArmazenamentoS3, ClienteDespacho, ClienteFtp, ClienteHttpComRetentativas, ConfiguracaoS3,
    HistoricoS3, PoliticaDeRetentativas,
};
use todeolho_nucleo::{
    ArmazenamentoRaw, Camada, CatalogoDeFontes, ContextoDeExecucao, DagDeIngestao,
    DescricaoDeFonte, DescricaoDeTarefa, DispachadorDeExecucoes, EstadoDaTarefa, EstadoRegistrado,
    ExecutorDeDag, FiltroDeTarefas, FonteDeDados, ObservadorDeExecucao, PedidoDeExecucao,
    PerfilHttp, ProgressoDaTarefa, RegistradorDeExecucao, RegistroDeExecucao, RegistroDeFonte,
    RegistroDeTarefa, RelatorioDaExecucao, RespostaDeDespacho, ResultadoDaTarefa, Tarefa,
    TarefaPlanejada,
};
use todeolho_refino::{
    ConfiguracaoExecutorSql, EntradaSilver, EntradaSilverParticionada, FiltrosSqlEmendas,
    FonteDeRefino, SQL_CNPJ_CNAES, SQL_CNPJ_EMPRESAS, SQL_CNPJ_ESTABELECIMENTOS,
    SQL_CNPJ_EVENTOS_EMPRESAS, SQL_CNPJ_MOTIVOS, SQL_CNPJ_MUNICIPIOS, SQL_CNPJ_NATUREZAS,
    SQL_CNPJ_PAISES, SQL_CNPJ_QUALIFICACOES, SQL_CNPJ_SIMPLES, SQL_CNPJ_SOCIOS, SQL_EMENDAS_CGU,
    SQL_EMENDAS_SIGA_BRASIL, SQL_EMENDAS_TESOURO, SQL_EMENDAS_TRANSFEREGOV, SnapshotBronze,
    TarefaDeBronze, TarefaDeGoldSql, TarefaDeSilverBcb, TarefaDeSilverCamaraDeputados,
    TarefaDeSilverCamaraDespesas, TarefaDeSilverCamaraLegislaturas, TarefaDeSilverCamaraPartidos,
    TarefaDeSilverCamaraTramitacoes, TarefaDeSilverCamaraVotacoes, TarefaDeSilverCnpjEventos,
    TarefaDeSilverIbge, TarefaDeSilverIbgeLocalidades, TarefaDeSilverIbgeRendaPerCapita,
    TarefaDeSilverIpeadata, TarefaDeSilverSegurancaAviol, TarefaDeSilverSenadoDespesas,
    TarefaDeSilverSenadoParlamentares, TarefaDeSilverSenadoProcessos,
    TarefaDeSilverSenadoProcessosDetalhes, TarefaDeSilverSenadoVotacoes, TarefaDeSilverSql,
    TarefaDeSilverTseBens, TarefaDeSilverTseCandidaturas, TarefaDeSilverTseDespesasCandidatos2014,
    TarefaDeSilverTseDespesasCandidatos2016, TarefaDeSilverTseDespesasComites2014,
    TarefaDeSilverTseDespesasContratadas, TarefaDeSilverTseDespesasContratadas2018,
    TarefaDeSilverTseDespesasContratadas2020, TarefaDeSilverTseDespesasContratadas2022,
    TarefaDeSilverTseDespesasPagas, TarefaDeSilverTseDespesasPagas2018,
    TarefaDeSilverTseDespesasPagas2020, TarefaDeSilverTseDespesasPagas2022,
    TarefaDeSilverTseDespesasPartidos2014, TarefaDeSilverTseDespesasPartidos2016,
    TarefaDeSilverTseReceitasCandidatos, TarefaDeSilverTseReceitasCandidatos2014,
    TarefaDeSilverTseReceitasCandidatos2016, TarefaDeSilverTseReceitasCandidatos2018,
    TarefaDeSilverTseReceitasCandidatos2020, TarefaDeSilverTseReceitasCandidatos2022,
    TarefaDeSilverTseReceitasComites2014, TarefaDeSilverTseReceitasDoadorOriginario,
    TarefaDeSilverTseReceitasDoadorOriginario2018, TarefaDeSilverTseReceitasDoadorOriginario2020,
    TarefaDeSilverTseReceitasDoadorOriginario2022, TarefaDeSilverTseReceitasPartidos2014,
    TarefaDeSilverTseReceitasPartidos2016, TarefaDeSilverTseVotacaoSecao, TipoLocalidadeIbge,
    catalogo_refino, esquema_cnpj_eventos, resolver_tabelas_silver_misto,
};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const ERRO_DE_ARMAZENAMENTO: &str = "não foi possível acessar o armazenamento; ele está no ar?";

#[derive(Parser)]
#[command(
    name = "todeolho",
    version,
    about = "Tô De Olho Aí: ingestão de dados públicos"
)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Abre o menu para escolher o que ingerir, mostrando o espaço necessário
    Selecionar,
    /// Lista as fontes de dados disponíveis
    Listar,
    /// Mostra a ordem de execução da DAG de uma fonte, sem acessar a rede
    Plano {
        /// Nome da fonte (veja `todeolho listar`)
        fonte: String,
    },
    /// Executa a ingestão sem o menu e grava os dados na camada Raw
    Executar(ArgumentosDeExecucao),
    /// Refina dados para o medalhão (`bronze`, `silver` ou `gold`, em Parquet)
    Refinar {
        /// Camada de destino (`bronze`, `silver` ou `gold`)
        camada: String,
        /// Fonte de refino (veja o catálogo do refino, ex.: `camara-despesas`)
        fonte: Option<String>,
        /// Refina todas as fontes do catálogo de refino
        #[arg(long, conflicts_with = "fonte")]
        todas: bool,
        /// Repete a reconciliação a cada N segundos (0 ou ausente: roda uma vez).
        /// Como o bronze é idempotente, passadas sem mudança são quase instantâneas.
        #[arg(long, value_name = "SEGUNDOS")]
        intervalo: Option<u64>,
        /// Restringe fontes compatíveis, como --filtro ano=2024 --filtro uf=AC,RO
        #[arg(long = "filtro", value_name = "NOME=VALORES")]
        filtros: Vec<String>,
    },
    /// Inicia o painel web com o histórico das execuções
    Painel {
        /// Endereço em que o painel fica disponível
        #[arg(long, default_value = "0.0.0.0:8080")]
        endereco: SocketAddr,
    },
}

#[derive(Args)]
struct ArgumentosDeExecucao {
    /// Nome da fonte a ingerir
    fonte: Option<String>,
    /// Ingere as fontes do catálogo, exceto as muito grandes, que só rodam pelo nome
    #[arg(long)]
    todas: bool,
    /// Restringe a fonte, como --filtro ano=2022,2024 --filtro uf=AC
    #[arg(long = "filtro", value_name = "NOME=VALORES")]
    filtros: Vec<String>,
    /// Não pede confirmação. A verificação de espaço continua valendo
    #[arg(long)]
    sim: bool,
}

/// Uma fonte com as tarefas que foram selecionadas nela.
struct FonteSelecionada {
    nome: String,
    tarefas: Vec<TarefaPlanejada>,
    perfil_http: PerfilHttp,
    tls_nativo: bool,
    tempo_sem_dados: Option<std::time::Duration>,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("TODEOLHO_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .init();

    match rodar(Cli::parse()).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(erro) => {
            eprintln!("erro: {erro:#}");
            ExitCode::FAILURE
        }
    }
}

/// Devolve `false` quando alguma tarefa não foi concluída.
async fn rodar(cli: Cli) -> Result<bool> {
    match cli.comando {
        Comando::Selecionar => selecionar().await,
        Comando::Listar => {
            let fontes = catalogo();
            // Alinha a coluna pelo nome mais longo, para nomes de qualquer tamanho.
            let largura = fontes.iter().map(|f| f.nome().len()).max().unwrap_or(0);
            for fonte in &fontes {
                println!("{:<largura$} {}", fonte.nome(), fonte.descricao());
            }
            Ok(true)
        }
        Comando::Plano { fonte } => {
            let fonte = buscar_fonte(&fonte)?;
            for (indice, nivel) in fonte.montar_dag()?.niveis()?.iter().enumerate() {
                println!("nível {}: {}", indice + 1, nivel.join(", "));
            }
            Ok(true)
        }
        Comando::Executar(argumentos) => executar_sem_menu(argumentos).await,
        Comando::Refinar {
            camada,
            fonte,
            todas,
            intervalo,
            filtros,
        } => refinar(camada, fonte, todas, intervalo, filtros).await,
        Comando::Painel { endereco } => {
            let historico = Arc::new(historico()?);
            historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
            todeolho_painel::servir_completo(
                endereco,
                historico.clone(),
                Some(historico),
                Some(Arc::new(CatalogoCombinado)),
                Some(Arc::new(DispachadorCombinado)),
            )
            .await?;
            Ok(true)
        }
    }
}

struct CatalogoCombinado;

impl CatalogoDeFontes for CatalogoCombinado {
    fn fontes(&self) -> Vec<DescricaoDeFonte> {
        let refino = catalogo_refino();
        let nomes_refino: std::collections::HashSet<&str> =
            refino.iter().map(|f| f.fonte_raw).collect();

        catalogo()
            .into_iter()
            .map(|fonte| {
                let nome = fonte.nome().to_owned();
                let tarefas: Vec<DescricaoDeTarefa> = fonte
                    .criar_tarefas()
                    .iter()
                    .map(|t| DescricaoDeTarefa {
                        nome: t.tarefa.nome().to_owned(),
                        depende_de: t.depende_de.clone(),
                    })
                    .collect();

                let mut camadas = vec!["raw".to_owned()];
                if nomes_refino.contains(nome.as_str()) {
                    camadas.push("bronze".to_owned());
                }

                DescricaoDeFonte {
                    descricao: fonte.descricao().to_owned(),
                    sob_demanda: fonte.sob_demanda(),
                    nome,
                    camadas,
                    tarefas,
                }
            })
            .collect()
    }
}

struct DispachadorCombinado;

#[async_trait::async_trait]
impl DispachadorDeExecucoes for DispachadorCombinado {
    async fn despachar(
        &self,
        fonte: &str,
        pedido: &PedidoDeExecucao,
    ) -> Result<RespostaDeDespacho, todeolho_nucleo::ErroDeIngestao> {
        let nome = fonte.to_owned();
        let camadas = pedido.camadas.clone();
        let mut ids = Vec::new();

        for camada in &camadas {
            let id = format!(
                "{}-{}",
                Utc::now().format("%Y%m%dT%H%M%SZ"),
                Uuid::new_v4().simple()
            );
            ids.push(id.clone());

            let nome_clonado = nome.clone();
            let camada = *camada;
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("falha ao criar runtime para despacho");
                if let Err(erro) = rt.block_on(despachar_execucao(nome_clonado.clone(), camada)) {
                    eprintln!("falha ao despachar execução {nome_clonado} ({camada:?}): {erro:#}");
                }
            });
        }

        Ok(RespostaDeDespacho { ids })
    }
}

async fn despachar_execucao(nome: String, camada: Camada) -> Result<()> {
    match camada {
        Camada::Raw => {
            let fonte = buscar_fonte(&nome)?;
            let tarefas = fonte.criar_tarefas();
            let selecionada = FonteSelecionada {
                nome,
                perfil_http: fonte.perfil_http_das_tarefas(&tarefas),
                tls_nativo: fonte.usar_tls_nativo(),
                tempo_sem_dados: fonte.tempo_sem_dados(),
                tarefas,
            };
            let contexto = preparar_contexto().await?;
            executar(vec![selecionada], contexto, true).await?;
        }
        Camada::Bronze => {
            let fontes = fontes_de_refino(Some(nome), false)?;
            let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
            let raw: Arc<dyn ArmazenamentoRaw> =
                Arc::new(ArmazenamentoS3::novo(configuracao_s3("raw")?)?);
            let bronze: Arc<dyn ArmazenamentoRaw> =
                Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
            bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
            passada(&fontes, &raw_s3, &raw, &bronze, false).await?;
        }
        Camada::Silver => {
            eprintln!("despacho de silver pelo painel ainda não implementado: {nome}");
        }
        Camada::Gold => {
            bail!("despacho de gold pelo painel ainda não implementado: {nome}");
        }
    }
    Ok(())
}

fn buscar_fonte(nome: &str) -> Result<Box<dyn FonteDeDados>> {
    let fontes = catalogo();
    let disponiveis: Vec<String> = fontes.iter().map(|f| f.nome().to_owned()).collect();
    match fontes.into_iter().find(|fonte| fonte.nome() == nome) {
        Some(fonte) => Ok(fonte),
        None => bail!(
            "fonte desconhecida: {nome}. Disponíveis: {}",
            disponiveis.join(", ")
        ),
    }
}

async fn selecionar() -> Result<bool> {
    if !io::stdin().is_terminal() {
        bail!("o menu precisa de um terminal. Sem terminal, use: todeolho executar <fonte> --sim");
    }

    let fontes = catalogo();
    let opcoes: Vec<menu::OpcaoDeFonte> = fontes
        .iter()
        .map(|fonte| menu::OpcaoDeFonte {
            nome: fonte.nome().to_owned(),
            tarefas: fonte
                .criar_tarefas()
                .iter()
                .map(|tarefa| menu::OpcaoDeTarefa {
                    etiquetas: tarefa.etiquetas.clone(),
                })
                .collect(),
        })
        .collect();

    let mut entrada = io::stdin().lock();
    let Some(escolha) = menu::escolher(&opcoes, &mut entrada, &mut io::stdout())? else {
        println!("Nada foi executado.");
        return Ok(true);
    };
    drop(entrada);

    let contexto = preparar_contexto().await?;

    let mut selecionadas = Vec::with_capacity(escolha.len());
    for (indice, filtro) in escolha {
        let fonte = &fontes[indice];
        let tarefas = filtro.aplicar(fonte.criar_tarefas())?;
        selecionadas.push(FonteSelecionada {
            nome: fonte.nome().to_owned(),
            perfil_http: fonte.perfil_http_das_tarefas(&tarefas),
            tls_nativo: fonte.usar_tls_nativo(),
            tempo_sem_dados: fonte.tempo_sem_dados(),
            tarefas,
        });
    }
    executar(selecionadas, contexto, false).await
}

async fn executar_sem_menu(argumentos: ArgumentosDeExecucao) -> Result<bool> {
    let selecionadas = match (argumentos.fonte, argumentos.todas) {
        (Some(_), true) => bail!("informe uma fonte ou --todas, não os dois"),
        (None, false) => bail!("informe uma fonte ou --todas"),
        (None, true) => {
            if !argumentos.filtros.is_empty() {
                bail!("--filtro só vale para uma fonte específica");
            }
            catalogo()
                .into_iter()
                .filter(|fonte| !fonte.sob_demanda())
                .map(|fonte| {
                    let tarefas = fonte.criar_tarefas();
                    FonteSelecionada {
                        nome: fonte.nome().to_owned(),
                        perfil_http: fonte.perfil_http_das_tarefas(&tarefas),
                        tls_nativo: fonte.usar_tls_nativo(),
                        tempo_sem_dados: fonte.tempo_sem_dados(),
                        tarefas,
                    }
                })
                .collect()
        }
        (Some(nome), false) => {
            let fonte = buscar_fonte(&nome)?;
            let filtro = FiltroDeTarefas::a_partir_de(&argumentos.filtros)?;
            let tarefas = filtro.aplicar(fonte.criar_tarefas())?;
            vec![FonteSelecionada {
                nome,
                perfil_http: fonte.perfil_http_das_tarefas(&tarefas),
                tls_nativo: fonte.usar_tls_nativo(),
                tempo_sem_dados: fonte.tempo_sem_dados(),
                tarefas,
            }]
        }
    };

    let contexto = preparar_contexto().await?;
    executar(selecionadas, contexto, argumentos.sim).await
}

async fn preparar_contexto() -> Result<ContextoDeExecucao> {
    let armazenamento = Arc::new(ArmazenamentoS3::novo(configuracao_s3("raw")?)?);
    armazenamento
        .preparar()
        .await
        .context(ERRO_DE_ARMAZENAMENTO)?;

    let iniciada_em = Utc::now();
    Ok(ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento,
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    })
}

fn contexto_para_fonte(
    contexto: &ContextoDeExecucao,
    perfil: PerfilHttp,
    tls_nativo: bool,
    tempo_sem_dados: Option<std::time::Duration>,
) -> Result<ContextoDeExecucao> {
    let segredo = perfil
        .credencial
        .map(|credencial| obrigatoria(credencial.variavel))
        .transpose()?;
    let politica = PoliticaDeRetentativas::default();
    let http: Arc<dyn todeolho_nucleo::ClienteHttp> =
        Arc::new(ClienteHttpComRetentativas::com_perfil_e_tls(
            politica,
            perfil,
            segredo.as_deref(),
            tls_nativo,
            tempo_sem_dados,
        )?);
    let ftp: Arc<dyn todeolho_nucleo::ClienteHttp> = Arc::new(ClienteFtp::novo(politica));
    Ok(ContextoDeExecucao {
        http: Arc::new(ClienteDespacho::novo(http, ftp)),
        ..contexto.clone()
    })
}

async fn executar(
    selecionadas: Vec<FonteSelecionada>,
    contexto: ContextoDeExecucao,
    sem_confirmacao: bool,
) -> Result<bool> {
    let mut dags = Vec::with_capacity(selecionadas.len());
    let mut contextos = Vec::with_capacity(selecionadas.len());
    for fonte in selecionadas {
        let contexto_da_fonte = contexto_para_fonte(
            &contexto,
            fonte.perfil_http,
            fonte.tls_nativo,
            fonte.tempo_sem_dados,
        )?;
        dags.push(DagDeIngestao::construir(&fonte.nome, fonte.tarefas)?);
        contextos.push(contexto_da_fonte);
    }

    let quantidade: usize = dags
        .iter()
        .map(|d| d.niveis().map_or(0, |n| n.iter().map(|l| l.len()).sum()))
        .sum();
    println!("\nSelecionado: {quantidade} tarefa(s)");

    if !sem_confirmacao && !confirmar()? {
        println!("Nada foi executado.");
        return Ok(true);
    }

    match contexto.armazenamento.descartar_envios_incompletos().await {
        Ok(0) => {}
        Ok(quantidade) => {
            println!("Espaço recuperado de {quantidade} transferência(s) interrompida(s).")
        }
        Err(erro) => {
            eprintln!("Atenção: não foi possível limpar transferências interrompidas: {erro}")
        }
    }

    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(
                &contexto.id_execucao,
                Camada::Raw,
                contexto.iniciada_em,
                &dags,
            )?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });

    let executor = ExecutorDeDag::novo(concorrencia()?);

    let mut sucesso = true;
    for (dag, contexto_da_fonte) in dags.iter().zip(&contextos) {
        if cancelamento.is_cancelled() {
            break;
        }
        let relatorio = executor
            .executar_com_cancelamento(
                dag,
                contexto_da_fonte,
                registrador.as_ref(),
                cancelamento.clone(),
            )
            .await?;
        imprimir(&relatorio);
        sucesso &= relatorio.sucesso();
    }
    registrador.concluir().await;

    if cancelamento.is_cancelled() {
        println!(
            "\nexecução interrompida pelo painel: {}",
            contexto.id_execucao
        );
    } else {
        println!("\nexecução: {}", contexto.id_execucao);
    }
    Ok(sucesso)
}

/// Decodifica a camada Raw de uma fonte para o bronze (Parquet), reusando o executor e o painel.
async fn refinar(
    camada: String,
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
    filtros: Vec<String>,
) -> Result<bool> {
    if camada == "silver" {
        if fonte.as_deref() == Some("tse-prestacao-contas") {
            if !filtros.is_empty() {
                bail!("--filtro não está disponível para `silver tse-prestacao-contas`");
            }
            return refinar_tse_prestacao_contas_silver(fonte, todas, intervalo).await;
        }
        if fonte.as_deref() == Some("tse-votacao-secao") {
            return refinar_tse_votacao_secao_silver(fonte, todas, intervalo, filtros).await;
        }
        if fonte.as_deref() == Some("mapa_empresas") {
            if !filtros.is_empty() {
                bail!("--filtro não está disponível para `silver mapa_empresas`");
            }
            return refinar_mapa_empresas_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("emendas") {
            return refinar_emendas_silver(intervalo, filtros).await;
        }
        if fonte.as_deref() == Some("emendas-cgu") {
            return refinar_emendas_cgu_silver(intervalo, filtros).await;
        }
        if fonte.as_deref() == Some("emendas-tesouro") {
            return refinar_emendas_tesouro_silver(intervalo, filtros).await;
        }
        if fonte.as_deref() == Some("emendas-transferegov") {
            return refinar_emendas_transferegov_silver(intervalo, filtros).await;
        }
        if fonte.as_deref() == Some("emendas-siga-brasil") {
            return refinar_emendas_siga_brasil_silver(intervalo, filtros).await;
        }
        if !filtros.is_empty() {
            bail!("--filtro só vale para fontes com filtros Silver implementados");
        }
        if todas {
            if fonte.is_some() {
                bail!("informe uma fonte ou --todas, não os dois");
            }
            return refinar_todas_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("senado-parlamentares") {
            return refinar_senado_silver(fonte, todas, intervalo, TipoSilverSenado::Parlamentares)
                .await;
        }
        if fonte.as_deref() == Some("senado-votacoes") {
            return refinar_senado_silver(fonte, todas, intervalo, TipoSilverSenado::Votacoes)
                .await;
        }
        if fonte.as_deref() == Some("senado-processos-detalhes") {
            return refinar_senado_silver(
                fonte,
                todas,
                intervalo,
                TipoSilverSenado::ProcessosDetalhes,
            )
            .await;
        }
        if fonte.as_deref() == Some("senado-processos") {
            return refinar_senado_silver(fonte, todas, intervalo, TipoSilverSenado::Processos)
                .await;
        }
        if fonte.as_deref() == Some("senado-despesas") {
            return refinar_senado_silver(fonte, todas, intervalo, TipoSilverSenado::Despesas)
                .await;
        }
        if fonte.as_deref() == Some("tse-candidaturas") {
            return refinar_tse_silver(fonte, todas, intervalo, TipoSilverTse::Candidaturas).await;
        }
        if fonte.as_deref() == Some("tse-bens") {
            return refinar_tse_silver(fonte, todas, intervalo, TipoSilverTse::Bens).await;
        }
        if fonte.as_deref() == Some("camara-partidos") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Partidos)
                .await;
        }
        if fonte.as_deref() == Some("camara-despesas") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Despesas)
                .await;
        }
        if fonte.as_deref() == Some("camara-legislaturas") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Legislaturas)
                .await;
        }
        if fonte.as_deref() == Some("camara-deputados") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Deputados)
                .await;
        }
        if fonte.as_deref() == Some("camara-votacoes") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Votacoes)
                .await;
        }
        if fonte.as_deref() == Some("camara-tramitacoes") {
            return refinar_camara_silver(fonte, todas, intervalo, TipoSilverCamara::Tramitacoes)
                .await;
        }
        if fonte.as_deref() == Some("ibge-estados") {
            return refinar_ibge_localidade_silver(
                fonte,
                todas,
                intervalo,
                TipoLocalidadeIbge::Estados,
            )
            .await;
        }
        if fonte.as_deref() == Some("ibge-regioes") {
            return refinar_ibge_localidade_silver(
                fonte,
                todas,
                intervalo,
                TipoLocalidadeIbge::Regioes,
            )
            .await;
        }
        if fonte.as_deref() == Some("ibge-municipios") {
            return refinar_ibge_localidade_silver(
                fonte,
                todas,
                intervalo,
                TipoLocalidadeIbge::Municipios,
            )
            .await;
        }
        if fonte.as_deref() == Some("ibge-renda-per-capita") {
            return refinar_ibge_renda_per_capita_silver(fonte, todas, intervalo).await;
        }
        if fonte.as_deref() == Some("ipeadata") {
            return refinar_ipeadata_silver(fonte, todas, intervalo).await;
        }
        if fonte.as_deref() == Some("seguranca-aviol") {
            return refinar_seguranca_aviol_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("world-bank") {
            return refinar_world_bank_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("undp") {
            return refinar_undp_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("ana") {
            return refinar_ana_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("anac") {
            return refinar_anac_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("b3") {
            return refinar_b3_silver(intervalo).await;
        }
        if let Some(tabela) = fonte.as_deref().and_then(|f| f.strip_prefix("cnpj-")) {
            if !filtros.is_empty() {
                bail!("--filtro não está disponível para `silver cnpj-*`");
            }
            return refinar_cnpj_silver(intervalo, tabela).await;
        }
        if fonte.as_deref() == Some("conab-safras") {
            return refinar_conab_safras_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("cvm-dfp") {
            return refinar_cvm_dfp_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("cvm-itr") {
            return refinar_cvm_itr_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("fipezap") {
            return refinar_fipezap_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("incra-assentamentos") {
            return refinar_incra_assentamentos_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("ips-brasil") {
            return refinar_ips_brasil_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("mortalidade-infantil") {
            return refinar_mortalidade_infantil_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("salario-formal") {
            return refinar_salario_formal_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("siconfi-dca") {
            return refinar_siconfi_dca_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("siconfi-entes") {
            return refinar_siconfi_entes_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("siconfi-rgf") {
            return refinar_siconfi_rgf_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("siconfi-rreo") {
            return refinar_siconfi_rreo_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("snis-agua") {
            return refinar_snis_agua_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("snis-esgoto") {
            return refinar_snis_esgoto_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("snis-pluviais") {
            return refinar_snis_pluviais_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("snis-residuos") {
            return refinar_snis_residuos_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("remuneracao-estadual-mg") {
            return refinar_remuneracao_estadual_mg_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("remuneracao-estadual-go") {
            return refinar_remuneracao_estadual_go_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("remuneracao-municipal-tce-ce") {
            return refinar_tce_ce_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("transparencia-beneficios") {
            return refinar_transparencia_beneficios_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("transparencia-servidores-ativos") {
            return refinar_transparencia_servidores_ativos_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("comex-mun") {
            return refinar_comex_mun_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("comex-ncm") {
            return refinar_comex_ncm_silver(intervalo).await;
        }
        if fonte.as_deref() == Some("ibge-demografia-empresas") {
            return refinar_ibge_demografia_silver(intervalo).await;
        }
        if fonte
            .as_deref()
            .is_some_and(|nome| nome.starts_with("ibge-"))
        {
            return refinar_ibge_silver(fonte, todas, intervalo).await;
        }
        return refinar_bcb_silver(fonte, todas, intervalo).await;
    }
    if camada == "gold" {
        if !filtros.is_empty() {
            bail!("--filtro não está disponível para a camada gold");
        }
        return refinar_gold(fonte, todas, intervalo).await;
    }
    if !filtros.is_empty() {
        bail!("--filtro só vale para `silver tse-votacao-secao`");
    }
    if camada != "bronze" {
        bail!("camada desconhecida: {camada}. Disponíveis: bronze, silver e gold.");
    }
    let fontes = fontes_de_refino(fonte, todas)?;

    // Um cliente S3 concreto para listar os recursos (`listar_chaves` não está no trait) e
    // um por porta para as tarefas; o bronze é a camada de escrita.
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let raw: Arc<dyn ArmazenamentoRaw> = Arc::new(ArmazenamentoS3::novo(configuracao_s3("raw")?)?);
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|segundos| *segundos > 0) {
        // Rodada única: refina tudo que existe (as reaproveitadas aparecem no painel).
        None => passada(&fontes, &raw_s3, &raw, &bronze, false).await,
        // Reconciliação: repete e, para não poluir o painel, só registra execução nas
        // passadas em que há trabalho (pré-checagem por recurso).
        Some(segundos) => {
            println!(
                "Agendador do bronze: reconciliando {} fonte(s) a cada {segundos}s. Ctrl+C para sair.",
                fontes.len()
            );
            loop {
                if let Err(erro) = passada(&fontes, &raw_s3, &raw, &bronze, true).await {
                    eprintln!("Atenção: falha na passada de reconciliação: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

/// Publica as tabelas de prestação de contas do TSE que têm contrato Silver validado.
async fn refinar_tse_prestacao_contas_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
) -> Result<bool> {
    if todas || fonte.as_deref() != Some("tse-prestacao-contas") {
        bail!(
            "prestação de contas deve ser selecionada explicitamente: silver tse-prestacao-contas"
        );
    }
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_tse_prestacao_contas_silver(&bronze, &silver, false).await,
        Some(segundos) => {
            println!(
                "Agendador Silver prestação de contas TSE: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_tse_prestacao_contas_silver(&bronze, &silver, true).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver da prestação de contas: {erro:#}"
                    );
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_tse_prestacao_contas_silver(
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut tarefas = Vec::new();

    const RECURSO_2014: &str = "prestacao-contas/ano=2014";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2014)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2014")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa = TarefaDeSilverTseDespesasComites2014::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2014,
        )
        .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseReceitasComites2014::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2014,
        )
        .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseDespesasCandidatos2014::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2014,
        )
        .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseReceitasCandidatos2014::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2014,
        )
        .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseDespesasPartidos2014::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2014,
        )
        .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa =
            TarefaDeSilverTseReceitasPartidos2014::nova(Arc::clone(bronze), snapshot, RECURSO_2014)
                .expect("o contrato aceita somente a prestação de contas de 2014");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    } else {
        println!("Bronze 2014 ausente; prestação de contas de 2014 não será refinada.");
    }

    const RECURSO_2016: &str = "prestacao-contas/ano=2016";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2016)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2016")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa = TarefaDeSilverTseDespesasCandidatos2016::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2016,
        )
        .expect("o contrato aceita somente a prestação de contas de 2016");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseReceitasCandidatos2016::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2016,
        )
        .expect("o contrato aceita somente a prestação de contas de 2016");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseDespesasPartidos2016::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2016,
        )
        .expect("o contrato aceita somente a prestação de contas de 2016");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }

        let tarefa = TarefaDeSilverTseReceitasPartidos2016::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2016,
        )
        .expect("o contrato aceita somente a prestação de contas de 2016");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    } else {
        println!("Bronze 2016 ausente; prestação de contas de 2016 não será refinada.");
    }

    const RECURSO_2018: &str = "prestacao-contas/ano=2018";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2018)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2018")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa = TarefaDeSilverTseDespesasContratadas2018::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2018,
        )
        .expect("o contrato aceita somente a prestação de contas de 2018");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
        let tarefa_pagas = TarefaDeSilverTseDespesasPagas2018::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2018,
        )
        .expect("o contrato aceita somente a prestação de contas de 2018");
        if !somente_pendentes || tarefa_pagas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_pagas));
        }
        let tarefa_receitas = TarefaDeSilverTseReceitasCandidatos2018::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2018,
        )
        .expect("o contrato aceita somente a prestação de contas de 2018");
        if !somente_pendentes || tarefa_receitas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_receitas));
        }
        let tarefa_doador = TarefaDeSilverTseReceitasDoadorOriginario2018::nova(
            Arc::clone(bronze),
            snapshot,
            RECURSO_2018,
        )
        .expect("o contrato aceita somente a prestação de contas de 2018");
        if !somente_pendentes || tarefa_doador.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_doador));
        }
    } else {
        println!("Bronze 2018 ausente; despesas e receitas de 2018 não serão refinadas.");
    }

    const RECURSO_2020: &str = "prestacao-contas/ano=2020";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2020)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2020")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa_despesas_contratadas = TarefaDeSilverTseDespesasContratadas2020::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2020,
        )
        .expect("o contrato aceita somente a prestação de contas de 2020");
        if !somente_pendentes
            || tarefa_despesas_contratadas
                .pendente(silver.as_ref())
                .await?
        {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas_contratadas));
        }
        let tarefa_despesas_pagas = TarefaDeSilverTseDespesasPagas2020::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2020,
        )
        .expect("o contrato aceita somente a prestação de contas de 2020");
        if !somente_pendentes || tarefa_despesas_pagas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas_pagas));
        }
        let tarefa_receitas_candidatos = TarefaDeSilverTseReceitasCandidatos2020::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2020,
        )
        .expect("o contrato aceita somente a prestação de contas de 2020");
        if !somente_pendentes || tarefa_receitas_candidatos.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_receitas_candidatos));
        }
        let tarefa_doador_originario = TarefaDeSilverTseReceitasDoadorOriginario2020::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2020,
        )
        .expect("o contrato aceita somente a prestação de contas de 2020");
        if !somente_pendentes || tarefa_doador_originario.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_doador_originario));
        }
    } else {
        println!("Bronze 2020 ausente; prestação de contas de 2020 não será refinada.");
    }

    const RECURSO_2022: &str = "prestacao-contas/ano=2022";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2022)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2022")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa_despesas_contratadas = TarefaDeSilverTseDespesasContratadas2022::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2022,
        )
        .expect("o contrato aceita somente a prestação de contas de 2022");
        if !somente_pendentes
            || tarefa_despesas_contratadas
                .pendente(silver.as_ref())
                .await?
        {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas_contratadas));
        }
        let tarefa_despesas_pagas = TarefaDeSilverTseDespesasPagas2022::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2022,
        )
        .expect("o contrato aceita somente a prestação de contas de 2022");
        if !somente_pendentes || tarefa_despesas_pagas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas_pagas));
        }
        let tarefa_receitas_candidatos = TarefaDeSilverTseReceitasCandidatos2022::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2022,
        )
        .expect("o contrato aceita somente a prestação de contas de 2022");
        if !somente_pendentes || tarefa_receitas_candidatos.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_receitas_candidatos));
        }
        let tarefa = TarefaDeSilverTseReceitasDoadorOriginario2022::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2022,
        )
        .expect("o contrato aceita somente a prestação de contas de 2022");
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    } else {
        println!(
            "Bronze 2022 ausente; contratos de prestação de contas de 2022 não serão refinados."
        );
    }

    const RECURSO_2024: &str = "prestacao-contas/ano=2024";
    if let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", RECURSO_2024)
        .await
        .context("não foi possível ler snapshot Bronze da prestação de contas de 2024")?
    {
        let snapshot = Arc::new(snapshot);
        let tarefa_despesas = TarefaDeSilverTseDespesasPagas::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2024,
        )
        .expect("o contrato aceita somente a prestação de contas de 2024");
        let tarefa_despesas_contratadas = TarefaDeSilverTseDespesasContratadas::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2024,
        )
        .expect("o contrato aceita somente a prestação de contas de 2024");
        let tarefa_receitas = TarefaDeSilverTseReceitasCandidatos::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2024,
        )
        .expect("o contrato aceita somente a prestação de contas de 2024");
        let tarefa_doador_originario = TarefaDeSilverTseReceitasDoadorOriginario::nova(
            Arc::clone(bronze),
            Arc::clone(&snapshot),
            RECURSO_2024,
        )
        .expect("o contrato aceita somente a prestação de contas de 2024");
        if !somente_pendentes || tarefa_despesas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas));
        }
        if !somente_pendentes
            || tarefa_despesas_contratadas
                .pendente(silver.as_ref())
                .await?
        {
            tarefas.push(TarefaPlanejada::nova(tarefa_despesas_contratadas));
        }
        if !somente_pendentes || tarefa_receitas.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_receitas));
        }
        if !somente_pendentes || tarefa_doador_originario.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa_doador_originario));
        }
    } else {
        println!(
            "Bronze 2024 ausente; tabelas de prestação de contas de 2024 não serão refinadas."
        );
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver da prestação de contas TSE (recursos em dia).");
        return Ok(true);
    }
    let dag = DagDeIngestao::construir("tse-prestacao-contas", tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dags = vec![dag];
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Refina votos por seção de forma explícita, pois os recursos somam mais de 16 GB.
async fn refinar_tse_votacao_secao_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
    filtros: Vec<String>,
) -> Result<bool> {
    if todas || fonte.as_deref() != Some("tse-votacao-secao") {
        bail!("votação por seção deve ser selecionada explicitamente: silver tse-votacao-secao");
    }
    let (anos, ufs) = filtros_tse_votacao_secao(&filtros)?;
    let definicao = catalogo_refino()
        .into_iter()
        .find(|item| item.nome == "tse-votacao-secao")
        .context("fonte tse-votacao-secao ausente do catálogo de refino")?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => {
            passada_tse_votacao_secao(&definicao, &raw_s3, &bronze, &silver, false, &anos, &ufs)
                .await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver votação por seção: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_tse_votacao_secao(
                    &definicao, &raw_s3, &bronze, &silver, true, &anos, &ufs,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação da Silver TSE: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

fn filtros_tse_votacao_secao(filtros: &[String]) -> Result<(Vec<u16>, Vec<String>)> {
    let mut anos = Vec::new();
    let mut ufs = Vec::new();
    for filtro in filtros {
        let (nome, valores) = filtro
            .split_once('=')
            .context("filtro deve usar NOME=VALORES")?;
        if nome != "ano" && nome != "uf" {
            bail!("filtro desconhecido para votação por seção: {nome}; use ano e uf");
        }
        for valor in valores.split(',') {
            if valor.is_empty() {
                bail!("valor vazio no filtro {nome}");
            }
            match nome {
                "ano" => anos.push(
                    valor
                        .parse()
                        .with_context(|| format!("ano inválido: {valor}"))?,
                ),
                "uf" if valor.len() == 2 && valor.bytes().all(|b| b.is_ascii_uppercase()) => {
                    ufs.push(valor.to_owned())
                }
                "uf" => bail!("UF inválida: {valor}; use sigla maiúscula de dois caracteres"),
                _ => unreachable!(),
            }
        }
    }
    anos.sort_unstable();
    anos.dedup();
    ufs.sort();
    ufs.dedup();
    Ok((anos, ufs))
}

async fn passada_tse_votacao_secao(
    fonte: &todeolho_refino::FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
    anos: &[u16],
    ufs: &[String],
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, fonte).await? {
        let Some((ano, uf)) =
            todeolho_refino::silver::tarefa_tse_votacao_secao::ano_uf_do_recurso(&recurso)
        else {
            continue;
        };
        if (!anos.is_empty() && !anos.contains(&ano)) || (!ufs.is_empty() && !ufs.contains(&uf)) {
            continue;
        }
        let Some(tarefa) = TarefaDeSilverTseVotacaoSecao::nova(
            Arc::clone(bronze),
            Arc::new(
                match SnapshotBronze::vigente(bronze.as_ref(), "tse", &recurso)
                    .await
                    .context("não foi possível ler snapshot Bronze")?
                {
                    Some(snapshot) => snapshot,
                    None => continue,
                },
            ),
            &recurso,
        ) else {
            continue;
        };
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!(
            "Nada a refinar na Silver de votação por seção (recursos filtrados ausentes ou em dia)."
        );
        return Ok(true);
    }
    let dag = DagDeIngestao::construir("tse-votacao-secao", tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dags = vec![dag];
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Reconcilia todas as fontes Silver atualmente suportadas no mesmo agendador.
async fn refinar_todas_silver(intervalo: Option<u64>) -> Result<bool> {
    match intervalo.filter(|segundos| *segundos > 0) {
        None => {
            let bcb = refinar_bcb_silver(None, true, None).await?;
            let ibge = refinar_ibge_silver(None, true, None).await?;
            let senado =
                refinar_senado_silver(None, true, None, TipoSilverSenado::Parlamentares).await?;
            let senado_votacoes =
                refinar_senado_silver(None, true, None, TipoSilverSenado::Votacoes).await?;
            let senado_processos_detalhes =
                refinar_senado_silver(None, true, None, TipoSilverSenado::ProcessosDetalhes)
                    .await?;
            let senado_processos =
                refinar_senado_silver(None, true, None, TipoSilverSenado::Processos).await?;
            let senado_despesas =
                refinar_senado_silver(None, true, None, TipoSilverSenado::Despesas).await?;
            let tse_candidaturas =
                refinar_tse_silver(None, true, None, TipoSilverTse::Candidaturas).await?;
            let tse_bens = refinar_tse_silver(None, true, None, TipoSilverTse::Bens).await?;
            let camara_partidos =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Partidos).await?;
            let camara_legislaturas =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Legislaturas).await?;
            let camara_deputados =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Deputados).await?;
            let camara_votacoes =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Votacoes).await?;
            let camara_despesas =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Despesas).await?;
            let camara_tramitacoes =
                refinar_camara_silver(None, true, None, TipoSilverCamara::Tramitacoes).await?;
            let ibge_regioes = refinar_ibge_localidade_silver(
                Some("ibge-regioes".into()),
                false,
                None,
                TipoLocalidadeIbge::Regioes,
            )
            .await?;
            let ibge_estados = refinar_ibge_localidade_silver(
                Some("ibge-estados".into()),
                false,
                None,
                TipoLocalidadeIbge::Estados,
            )
            .await?;
            let ibge_municipios = refinar_ibge_localidade_silver(
                Some("ibge-municipios".into()),
                false,
                None,
                TipoLocalidadeIbge::Municipios,
            )
            .await?;
            let ipeadata = refinar_ipeadata_silver(Some("ipeadata".into()), false, None).await?;
            let seguranca_aviol = refinar_seguranca_aviol_silver(None).await?;
            let ibge_renda_per_capita =
                refinar_ibge_renda_per_capita_silver(None, true, None).await?;
            let world_bank = refinar_world_bank_silver(None).await?;
            let undp = refinar_undp_silver(None).await?;
            let ana = refinar_ana_silver(None).await?;
            let anac = refinar_anac_silver(None).await?;
            let b3 = refinar_b3_silver(None).await?;
            let mapa_empresas = refinar_mapa_empresas_silver(None).await?;
            let mg = refinar_remuneracao_estadual_mg_silver(None).await?;
            let go = refinar_remuneracao_estadual_go_silver(None).await?;
            let tce_ce = refinar_tce_ce_silver(None).await?;
            let beneficios = refinar_transparencia_beneficios_silver(None).await?;
            let transparencia = refinar_transparencia_servidores_ativos_silver(None).await?;
            let conab_safras = refinar_conab_safras_silver(None).await?;
            let cvm_dfp = refinar_cvm_dfp_silver(None).await?;
            let cvm_itr = refinar_cvm_itr_silver(None).await?;
            let fipezap = refinar_fipezap_silver(None).await?;
            let incra = refinar_incra_assentamentos_silver(None).await?;
            let ips_brasil = refinar_ips_brasil_silver(None).await?;
            let mortalidade = refinar_mortalidade_infantil_silver(None).await?;
            let salario = refinar_salario_formal_silver(None).await?;
            let siconfi_dca = refinar_siconfi_dca_silver(None).await?;
            let siconfi_entes = refinar_siconfi_entes_silver(None).await?;
            let siconfi_rgf = refinar_siconfi_rgf_silver(None).await?;
            let siconfi_rreo = refinar_siconfi_rreo_silver(None).await?;
            let snis_agua = refinar_snis_agua_silver(None).await?;
            let snis_esgoto = refinar_snis_esgoto_silver(None).await?;
            let snis_pluviais = refinar_snis_pluviais_silver(None).await?;
            let snis_residuos = refinar_snis_residuos_silver(None).await?;
            let comex_mun = refinar_comex_mun_silver(None).await?;
            let comex_ncm = refinar_comex_ncm_silver(None).await?;
            let ibge_demografia = refinar_ibge_demografia_silver(None).await?;
            Ok(bcb
                && ibge
                && senado
                && senado_votacoes
                && senado_processos_detalhes
                && senado_processos
                && senado_despesas
                && tse_candidaturas
                && tse_bens
                && camara_partidos
                && camara_legislaturas
                && camara_deputados
                && camara_votacoes
                && camara_despesas
                && camara_tramitacoes
                && ibge_regioes
                && ibge_estados
                && ibge_municipios
                && ipeadata
                && seguranca_aviol
                && ibge_renda_per_capita
                && world_bank
                && undp
                && ana
                && anac
                && b3
                && mapa_empresas
                && mg
                && go
                && tce_ce
                && beneficios
                && transparencia
                && conab_safras
                && cvm_dfp
                && cvm_itr
                && fipezap
                && incra
                && ips_brasil
                && mortalidade
                && salario
                && siconfi_dca
                && siconfi_entes
                && siconfi_rgf
                && siconfi_rreo
                && snis_agua
                && snis_esgoto
                && snis_pluviais
                && snis_residuos
                && comex_mun
                && comex_ncm
                && ibge_demografia)
        }
        Some(segundos) => {
            println!(
                "Agendador Silver: reconciliando todas as fontes a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = refinar_bcb_silver(None, true, None).await {
                    eprintln!("Atenção: falha na reconciliação Silver BCB: {erro:#}");
                }
                if let Err(erro) = refinar_ibge_silver(None, true, None).await {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE: {erro:#}");
                }
                if let Err(erro) =
                    refinar_senado_silver(None, true, None, TipoSilverSenado::Parlamentares).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Senado: {erro:#}");
                }
                if let Err(erro) =
                    refinar_senado_silver(None, true, None, TipoSilverSenado::Processos).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Senado catálogo: {erro:#}");
                }
                if let Err(erro) =
                    refinar_senado_silver(None, true, None, TipoSilverSenado::Votacoes).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Senado votações: {erro:#}");
                }
                if let Err(erro) =
                    refinar_senado_silver(None, true, None, TipoSilverSenado::ProcessosDetalhes)
                        .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Senado processos: {erro:#}");
                }
                if let Err(erro) =
                    refinar_senado_silver(None, true, None, TipoSilverSenado::Despesas).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver despesas do Senado: {erro:#}"
                    );
                }
                if let Err(erro) =
                    refinar_tse_silver(None, true, None, TipoSilverTse::Candidaturas).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver candidaturas do TSE: {erro:#}"
                    );
                }
                if let Err(erro) = refinar_tse_silver(None, true, None, TipoSilverTse::Bens).await {
                    eprintln!("Atenção: falha na reconciliação Silver bens do TSE: {erro:#}");
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Partidos).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Câmara: {erro:#}");
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Legislaturas).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Câmara: {erro:#}");
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Deputados).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Câmara: {erro:#}");
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Votacoes).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Câmara votações: {erro:#}");
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Despesas).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver despesas da Câmara: {erro:#}"
                    );
                }
                if let Err(erro) =
                    refinar_camara_silver(None, true, None, TipoSilverCamara::Tramitacoes).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver tramitações da Câmara: {erro:#}"
                    );
                }
                if let Err(erro) = refinar_ibge_localidade_silver(
                    Some("ibge-regioes".into()),
                    false,
                    None,
                    TipoLocalidadeIbge::Regioes,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE regiões: {erro:#}");
                }
                if let Err(erro) = refinar_ibge_localidade_silver(
                    Some("ibge-estados".into()),
                    false,
                    None,
                    TipoLocalidadeIbge::Estados,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE estados: {erro:#}");
                }
                if let Err(erro) = refinar_ibge_localidade_silver(
                    Some("ibge-municipios".into()),
                    false,
                    None,
                    TipoLocalidadeIbge::Municipios,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE municípios: {erro:#}");
                }
                if let Err(erro) =
                    refinar_ipeadata_silver(Some("ipeadata".into()), false, None).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Ipeadata: {erro:#}");
                }
                if let Err(erro) = refinar_seguranca_aviol_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver Segurança AVIOL: {erro:#}");
                }
                if let Err(erro) = refinar_ibge_renda_per_capita_silver(None, true, None).await {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver IBGE renda per capita: {erro:#}"
                    );
                }
                if let Err(erro) = refinar_mapa_empresas_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver Mapa de Empresas: {erro:#}");
                }
                if let Err(erro) = refinar_anac_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver ANAC: {erro:#}");
                }
                if let Err(erro) = refinar_conab_safras_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver CONAB safras: {erro:#}");
                }
                if let Err(erro) = refinar_cvm_dfp_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver CVM DFP: {erro:#}");
                }
                if let Err(erro) = refinar_cvm_itr_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver CVM ITR: {erro:#}");
                }
                if let Err(erro) = refinar_fipezap_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver FipeZAP: {erro:#}");
                }
                if let Err(erro) = refinar_incra_assentamentos_silver(None).await {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver INCRA assentamentos: {erro:#}"
                    );
                }
                if let Err(erro) = refinar_ips_brasil_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver IPS Brasil: {erro:#}");
                }
                if let Err(erro) = refinar_mortalidade_infantil_silver(None).await {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver mortalidade infantil: {erro:#}"
                    );
                }
                if let Err(erro) = refinar_salario_formal_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver salário formal: {erro:#}");
                }
                if let Err(erro) = refinar_siconfi_dca_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SICONFI DCA: {erro:#}");
                }
                if let Err(erro) = refinar_siconfi_entes_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SICONFI entes: {erro:#}");
                }
                if let Err(erro) = refinar_siconfi_rgf_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SICONFI RGF: {erro:#}");
                }
                if let Err(erro) = refinar_siconfi_rreo_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SICONFI RREO: {erro:#}");
                }
                if let Err(erro) = refinar_snis_agua_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SNIS água: {erro:#}");
                }
                if let Err(erro) = refinar_snis_esgoto_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SNIS esgoto: {erro:#}");
                }
                if let Err(erro) = refinar_snis_pluviais_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SNIS pluviais: {erro:#}");
                }
                if let Err(erro) = refinar_snis_residuos_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver SNIS resíduos: {erro:#}");
                }
                if let Err(erro) = refinar_comex_mun_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver Comex município: {erro:#}");
                }
                if let Err(erro) = refinar_comex_ncm_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver Comex NCM: {erro:#}");
                }
                if let Err(erro) = refinar_ibge_demografia_silver(None).await {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE demografia: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TipoSilverTse {
    Candidaturas,
    Bens,
}

impl TipoSilverTse {
    fn nome(self) -> &'static str {
        match self {
            Self::Candidaturas => "tse-candidaturas",
            Self::Bens => "tse-bens",
        }
    }

    fn criar_tarefa(
        self,
        bronze: Arc<dyn ArmazenamentoRaw>,
        snapshot: Arc<SnapshotBronze>,
        recurso: &str,
    ) -> TarefaSilverTse {
        match self {
            Self::Candidaturas => TarefaSilverTse::Candidaturas(
                TarefaDeSilverTseCandidaturas::nova(bronze, snapshot, recurso)
                    .expect("recurso de candidaturas deve declarar ano"),
            ),
            Self::Bens => TarefaSilverTse::Bens(
                TarefaDeSilverTseBens::nova(bronze, snapshot, recurso)
                    .expect("recurso de bens deve declarar ano"),
            ),
        }
    }
}

enum TarefaSilverTse {
    Candidaturas(TarefaDeSilverTseCandidaturas),
    Bens(TarefaDeSilverTseBens),
}

#[async_trait::async_trait]
impl Tarefa for TarefaSilverTse {
    fn nome(&self) -> &str {
        match self {
            Self::Candidaturas(tarefa) => tarefa.nome(),
            Self::Bens(tarefa) => tarefa.nome(),
        }
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<todeolho_nucleo::ResumoDaTarefa, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Candidaturas(tarefa) => tarefa.executar(contexto).await,
            Self::Bens(tarefa) => tarefa.executar(contexto).await,
        }
    }
}

impl TarefaSilverTse {
    async fn pendente(
        &self,
        silver: &dyn ArmazenamentoRaw,
    ) -> Result<bool, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Candidaturas(tarefa) => tarefa.pendente(silver).await,
            Self::Bens(tarefa) => tarefa.pendente(silver).await,
        }
    }
}

/// Publica e reconcilia os consolidados anuais TSE suportados na Silver.
async fn refinar_tse_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
    tipo: TipoSilverTse,
) -> Result<bool> {
    if fonte.as_deref().is_some_and(|nome| nome != tipo.nome()) {
        bail!("a camada silver aceita a fonte '{}'", tipo.nome());
    }
    if todas && fonte.is_some() {
        bail!("informe uma fonte ou --todas, não os dois");
    }
    let definicao = catalogo_refino()
        .into_iter()
        .find(|item| item.nome == tipo.nome())
        .with_context(|| format!("fonte {} ausente do catálogo de refino", tipo.nome()))?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_tse_silver(&definicao, &raw_s3, &bronze, &silver, false, tipo).await,
        Some(segundos) => {
            println!(
                "Agendador Silver TSE: reconciliando {} a cada {segundos}s. Ctrl+C para sair.",
                tipo.nome()
            );
            loop {
                if let Err(erro) =
                    passada_tse_silver(&definicao, &raw_s3, &bronze, &silver, true, tipo).await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver {}: {erro:#}",
                        tipo.nome()
                    );
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_tse_silver(
    fonte: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
    tipo: TipoSilverTse,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, fonte).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "tse", &recurso)
            .await
            .with_context(|| format!("não foi possível ler o snapshot Bronze {}", tipo.nome()))?
        else {
            continue;
        };
        let tarefa = tipo.criar_tarefa(Arc::clone(bronze), Arc::new(snapshot), &recurso);
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!(
            "Nada a refinar na Silver {} (recursos em dia ou não ingeridos).",
            tipo.nome()
        );
        return Ok(true);
    }
    let dag = DagDeIngestao::construir(tipo.nome(), tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dags = vec![dag];
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

#[derive(Clone, Copy)]
enum TipoSilverCamara {
    Despesas,
    Tramitacoes,
    Partidos,
    Legislaturas,
    Deputados,
    Votacoes,
}

impl TipoSilverCamara {
    fn nome(self) -> &'static str {
        match self {
            Self::Despesas => "camara-despesas",
            Self::Tramitacoes => "camara-tramitacoes",
            Self::Partidos => "camara-partidos",
            Self::Legislaturas => "camara-legislaturas",
            Self::Deputados => "camara-deputados",
            Self::Votacoes => "camara-votacoes",
        }
    }

    fn criar_tarefa(
        self,
        bronze: Arc<dyn ArmazenamentoRaw>,
        snapshot: Arc<SnapshotBronze>,
        recurso: &str,
    ) -> TarefaSilverCamara {
        match self {
            Self::Despesas => TarefaSilverCamara::Despesas(
                TarefaDeSilverCamaraDespesas::nova(bronze, snapshot, recurso)
                    .expect("recursos da fonte despesas devem declarar ano"),
            ),
            Self::Tramitacoes => TarefaSilverCamara::Tramitacoes(
                TarefaDeSilverCamaraTramitacoes::nova(bronze, snapshot, recurso)
                    .expect("recursos de tramitações devem declarar ano"),
            ),
            Self::Partidos => TarefaSilverCamara::Partidos(TarefaDeSilverCamaraPartidos::nova(
                bronze, snapshot, recurso,
            )),
            Self::Legislaturas => TarefaSilverCamara::Legislaturas(
                TarefaDeSilverCamaraLegislaturas::nova(bronze, snapshot, recurso),
            ),
            Self::Deputados => TarefaSilverCamara::Deputados(TarefaDeSilverCamaraDeputados::nova(
                bronze, snapshot, recurso,
            )),
            Self::Votacoes => TarefaSilverCamara::Votacoes(
                TarefaDeSilverCamaraVotacoes::nova(bronze, snapshot, recurso)
                    .expect("recursos da fonte votacoes devem identificar um dos sete conjuntos"),
            ),
        }
    }
}

enum TarefaSilverCamara {
    Despesas(TarefaDeSilverCamaraDespesas),
    Tramitacoes(TarefaDeSilverCamaraTramitacoes),
    Partidos(TarefaDeSilverCamaraPartidos),
    Legislaturas(TarefaDeSilverCamaraLegislaturas),
    Deputados(TarefaDeSilverCamaraDeputados),
    Votacoes(TarefaDeSilverCamaraVotacoes),
}

#[async_trait::async_trait]
impl Tarefa for TarefaSilverCamara {
    fn nome(&self) -> &str {
        match self {
            Self::Despesas(tarefa) => tarefa.nome(),
            Self::Tramitacoes(tarefa) => tarefa.nome(),
            Self::Partidos(tarefa) => tarefa.nome(),
            Self::Legislaturas(tarefa) => tarefa.nome(),
            Self::Deputados(tarefa) => tarefa.nome(),
            Self::Votacoes(tarefa) => tarefa.nome(),
        }
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<todeolho_nucleo::ResumoDaTarefa, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Despesas(tarefa) => tarefa.executar(contexto).await,
            Self::Tramitacoes(tarefa) => tarefa.executar(contexto).await,
            Self::Partidos(tarefa) => tarefa.executar(contexto).await,
            Self::Legislaturas(tarefa) => tarefa.executar(contexto).await,
            Self::Deputados(tarefa) => tarefa.executar(contexto).await,
            Self::Votacoes(tarefa) => tarefa.executar(contexto).await,
        }
    }
}

impl TarefaSilverCamara {
    async fn pendente(
        &self,
        silver: &dyn ArmazenamentoRaw,
    ) -> Result<bool, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Despesas(tarefa) => tarefa.pendente(silver).await,
            Self::Tramitacoes(tarefa) => tarefa.pendente(silver).await,
            Self::Partidos(tarefa) => tarefa.pendente(silver).await,
            Self::Legislaturas(tarefa) => tarefa.pendente(silver).await,
            Self::Deputados(tarefa) => tarefa.pendente(silver).await,
            Self::Votacoes(tarefa) => tarefa.pendente(silver).await,
        }
    }
}

/// Publica um dos cadastros Câmara atualmente suportados na Silver.
async fn refinar_camara_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
    tipo: TipoSilverCamara,
) -> Result<bool> {
    if fonte.as_deref().is_some_and(|nome| nome != tipo.nome()) {
        bail!("a camada silver aceita a fonte '{}'", tipo.nome());
    }
    if todas && fonte.is_some() {
        bail!("informe uma fonte ou --todas, não os dois");
    }
    let definicao = catalogo_refino()
        .into_iter()
        .find(|item| item.nome == tipo.nome())
        .with_context(|| format!("fonte {} ausente do catálogo de refino", tipo.nome()))?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_camara_silver(&definicao, &raw_s3, &bronze, &silver, false, tipo).await,
        Some(segundos) => {
            println!(
                "Agendador Silver Câmara: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_camara_silver(&definicao, &raw_s3, &bronze, &silver, true, tipo).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Câmara: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_camara_silver(
    fonte: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
    tipo: TipoSilverCamara,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, fonte).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "camara", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze Câmara")?
        else {
            continue;
        };
        let tarefa = tipo.criar_tarefa(Arc::clone(bronze), Arc::new(snapshot), &recurso);
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver Câmara (recursos em dia ou não ingeridos).");
        return Ok(true);
    }
    let dag = DagDeIngestao::construir(tipo.nome(), tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dags = vec![dag];
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

#[derive(Clone, Copy)]
enum TipoSilverSenado {
    Despesas,
    Parlamentares,
    Votacoes,
    Processos,
    ProcessosDetalhes,
}

impl TipoSilverSenado {
    fn nome(self) -> &'static str {
        match self {
            Self::Despesas => "senado-despesas",
            Self::Parlamentares => "senado-parlamentares",
            Self::Votacoes => "senado-votacoes",
            Self::Processos => "senado-processos",
            Self::ProcessosDetalhes => "senado-processos-detalhes",
        }
    }
}

enum TarefaSilverSenado {
    Despesas(TarefaDeSilverSenadoDespesas),
    Parlamentares(TarefaDeSilverSenadoParlamentares),
    Votacoes(TarefaDeSilverSenadoVotacoes),
    Processos(TarefaDeSilverSenadoProcessos),
    ProcessosDetalhes(TarefaDeSilverSenadoProcessosDetalhes),
}

#[async_trait::async_trait]
impl Tarefa for TarefaSilverSenado {
    fn nome(&self) -> &str {
        match self {
            Self::Despesas(tarefa) => tarefa.nome(),
            Self::Parlamentares(tarefa) => tarefa.nome(),
            Self::Votacoes(tarefa) => tarefa.nome(),
            Self::Processos(tarefa) => tarefa.nome(),
            Self::ProcessosDetalhes(tarefa) => tarefa.nome(),
        }
    }

    async fn executar(
        &self,
        contexto: &ContextoDeExecucao,
    ) -> Result<todeolho_nucleo::ResumoDaTarefa, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Despesas(tarefa) => tarefa.executar(contexto).await,
            Self::Parlamentares(tarefa) => tarefa.executar(contexto).await,
            Self::Votacoes(tarefa) => tarefa.executar(contexto).await,
            Self::Processos(tarefa) => tarefa.executar(contexto).await,
            Self::ProcessosDetalhes(tarefa) => tarefa.executar(contexto).await,
        }
    }
}

impl TarefaSilverSenado {
    async fn pendente(
        &self,
        silver: &dyn ArmazenamentoRaw,
    ) -> Result<bool, todeolho_nucleo::ErroDeIngestao> {
        match self {
            Self::Despesas(tarefa) => tarefa.pendente(silver).await,
            Self::Parlamentares(tarefa) => tarefa.pendente(silver).await,
            Self::Votacoes(tarefa) => tarefa.pendente(silver).await,
            Self::Processos(tarefa) => tarefa.pendente(silver).await,
            Self::ProcessosDetalhes(tarefa) => tarefa.pendente(silver).await,
        }
    }
}

/// Publica os contratos Silver anuais ou por legislatura do Senado.
async fn refinar_senado_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
    tipo: TipoSilverSenado,
) -> Result<bool> {
    if fonte.as_deref().is_some_and(|nome| nome != tipo.nome()) {
        bail!("a camada silver aceita a fonte '{}'", tipo.nome());
    }
    if todas && fonte.is_some() {
        bail!("informe uma fonte ou --todas, não os dois");
    }
    let definicao = catalogo_refino()
        .into_iter()
        .find(|item| item.nome == tipo.nome())
        .with_context(|| format!("fonte {} ausente do catálogo de refino", tipo.nome()))?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_senado_silver(&definicao, &raw_s3, &bronze, &silver, false, tipo).await,
        Some(segundos) => {
            println!(
                "Agendador Silver Senado: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_senado_silver(&definicao, &raw_s3, &bronze, &silver, true, tipo).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Senado: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

/// Executa uma rodada Silver Senado e omite passadas vazias do painel.
async fn passada_senado_silver(
    fonte: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
    tipo: TipoSilverSenado,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, fonte).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "senado", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze Senado")?
        else {
            continue;
        };
        let snapshot = Arc::new(snapshot);
        let novas = match tipo {
            TipoSilverSenado::Despesas => vec![TarefaSilverSenado::Despesas(
                TarefaDeSilverSenadoDespesas::nova(
                    Arc::clone(bronze),
                    Arc::clone(&snapshot),
                    &recurso,
                )
                .context("recurso de despesas sem ano no caminho")?,
            )],
            TipoSilverSenado::Parlamentares => {
                let legislatura = recurso
                    .strip_prefix("parlamentares/legislatura=")
                    .context("recurso de parlamentares sem legislatura no caminho")?
                    .parse::<u16>()
                    .context("legislatura inválida no caminho do recurso Bronze")?;
                vec![TarefaSilverSenado::Parlamentares(
                    TarefaDeSilverSenadoParlamentares::nova(
                        Arc::clone(bronze),
                        Arc::clone(&snapshot),
                        &recurso,
                        legislatura,
                    ),
                )]
            }
            TipoSilverSenado::Votacoes => {
                let Ok(votos) = TarefaDeSilverSenadoVotacoes::nova_votos(
                    Arc::clone(bronze),
                    Arc::clone(&snapshot),
                    &recurso,
                ) else {
                    eprintln!("Atenção: recurso de votação Senado inválido: {recurso}");
                    continue;
                };
                vec![
                    TarefaSilverSenado::Votacoes(TarefaDeSilverSenadoVotacoes::nova_sessoes(
                        Arc::clone(bronze),
                        Arc::clone(&snapshot),
                        &recurso,
                    )),
                    TarefaSilverSenado::Votacoes(votos),
                ]
            }
            TipoSilverSenado::Processos => {
                vec![TarefaSilverSenado::Processos(
                    TarefaDeSilverSenadoProcessos::nova(
                        Arc::clone(bronze),
                        Arc::clone(&snapshot),
                        &recurso,
                    ),
                )]
            }
            TipoSilverSenado::ProcessosDetalhes => {
                vec![TarefaSilverSenado::ProcessosDetalhes(
                    TarefaDeSilverSenadoProcessosDetalhes::nova(
                        Arc::clone(bronze),
                        Arc::clone(&snapshot),
                        &recurso,
                    ),
                )]
            }
        };
        for tarefa in novas {
            if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
                continue;
            }
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver Senado (recursos em dia ou não ingeridos).");
        return Ok(true);
    }
    let dag = DagDeIngestao::construir(tipo.nome(), tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dags = vec![dag];
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Publica as séries BCB/SGS vigentes do bronze para a silver.
async fn refinar_bcb_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
) -> Result<bool> {
    if fonte.as_deref().is_some_and(|nome| nome != "bcb") {
        bail!("a camada silver aceita a fonte 'bcb'");
    }
    if todas && fonte.is_some() {
        bail!("informe uma fonte ou --todas, não os dois");
    }
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_bcb_silver(&raw_s3, &bronze, &silver, false).await,
        Some(segundos) => {
            println!("Agendador Silver BCB: reconciliando a cada {segundos}s. Ctrl+C para sair.");
            loop {
                if let Err(erro) = passada_bcb_silver(&raw_s3, &bronze, &silver, true).await {
                    eprintln!("Atenção: falha na reconciliação Silver: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

/// Executa uma rodada BCB pela DAG e só publica no painel quando há trabalho.
async fn passada_bcb_silver(
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let prefixo = "bcb/series/";
    let chaves = raw_s3
        .listar_chaves(prefixo)
        .await
        .context(ERRO_DE_ARMAZENAMENTO)?;
    let mut recursos: Vec<String> = chaves
        .iter()
        .filter_map(|chave| chave.strip_suffix("/_ultima_versao.json"))
        .filter_map(|recurso| recurso.strip_prefix("bcb/"))
        .map(str::to_owned)
        .collect();
    recursos.sort();
    recursos.dedup();
    let mut tarefas = Vec::new();
    for recurso in recursos {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "bcb", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze")?
        else {
            continue;
        };
        let tarefa = TarefaDeSilverBcb::nova(Arc::clone(bronze), Arc::new(snapshot), recurso);
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver (séries em dia ou não ingeridas).");
        return Ok(true);
    }
    let dag = DagDeIngestao::construir("bcb", tarefas)?;
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let dags = vec![dag];
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Publica agregados IBGE Silver por fonte ou percorre todas as fontes IBGE suportadas.
async fn refinar_ibge_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
) -> Result<bool> {
    if todas && fonte.is_some() {
        bail!("informe uma fonte IBGE ou --todas, não os dois");
    }
    let fontes = fontes_ibge_silver(fonte.as_deref(), todas);
    if fontes.is_empty() {
        bail!("fonte Silver IBGE desconhecida ou ausente; use --todas ou uma fonte ibge-*");
    }

    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => passada_ibge_silver(&fontes, &raw_s3, &bronze, &silver, false).await,
        Some(segundos) => {
            println!(
                "Agendador Silver IBGE: reconciliando {} fonte(s) a cada {segundos}s. Ctrl+C para sair.",
                fontes.len()
            );
            loop {
                if let Err(erro) =
                    passada_ibge_silver(&fontes, &raw_s3, &bronze, &silver, true).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver IBGE: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

fn fontes_ibge_silver(fonte: Option<&str>, todas: bool) -> Vec<FonteDeRefino> {
    const FONTES_COM_CONTRATO_DE_AGREGADOS: &[&str] = &[
        "ibge-ipca",
        "ibge-inpc",
        "ibge-pib-municipios",
        "ibge-pib-trimestral",
        "ibge-pnad-desocupacao",
        "ibge-populacao-municipios",
    ];

    catalogo_refino()
        .into_iter()
        .filter(|item| {
            FONTES_COM_CONTRATO_DE_AGREGADOS.contains(&item.nome)
                && (todas || fonte == Some(item.nome))
        })
        .collect()
}

/// Executa uma rodada Silver IBGE e só registra execução se houver recurso pendente.
async fn passada_ibge_silver(
    fontes: &[FonteDeRefino],
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut dags = Vec::new();
    for fonte in fontes {
        let mut tarefas = Vec::new();
        for recurso in recursos_no_raw(raw_s3, fonte).await? {
            let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "ibge", &recurso)
                .await
                .context("não foi possível ler o snapshot Bronze IBGE")?
            else {
                continue;
            };
            let tarefa = TarefaDeSilverIbge::nova(Arc::clone(bronze), Arc::new(snapshot), &recurso);
            if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
                continue;
            }
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
        if !tarefas.is_empty() {
            dags.push(DagDeIngestao::construir(fonte.nome, tarefas)?);
        }
    }
    if dags.is_empty() {
        println!("Nada a refinar na Silver IBGE (recursos em dia ou não ingeridos).");
        return Ok(true);
    }

    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let executor = ExecutorDeDag::novo(concorrencia()?);
    let mut sucesso = true;
    for dag in &dags {
        let relatorio = executor
            .executar_com_cancelamento(dag, &contexto, registrador.as_ref(), cancelamento.clone())
            .await?;
        imprimir(&relatorio);
        sucesso &= relatorio.sucesso();
    }
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(sucesso)
}

async fn refinar_ibge_renda_per_capita_silver(
    fonte: Option<String>,
    todas: bool,
    intervalo: Option<u64>,
) -> Result<bool> {
    if todas && fonte.is_some() {
        bail!("informe ibge-renda-per-capita ou --todas, não os dois");
    }
    let fontes: Vec<FonteDeRefino> = catalogo_refino()
        .into_iter()
        .filter(|item| {
            item.nome == "ibge-renda-per-capita" && (todas || fonte.as_deref() == Some(item.nome))
        })
        .collect();
    if fontes.is_empty() {
        bail!("fonte Silver ibge-renda-per-capita não encontrada no catálogo");
    }

    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    match intervalo.filter(|segundos| *segundos > 0) {
        None => {
            passada_ibge_renda_per_capita_silver(&fontes, &raw_s3, &bronze, &silver, false).await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver IBGE renda per capita: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_ibge_renda_per_capita_silver(&fontes, &raw_s3, &bronze, &silver, true)
                        .await
                {
                    eprintln!(
                        "Atenção: falha na reconciliação Silver IBGE renda per capita: {erro:#}"
                    );
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_ibge_renda_per_capita_silver(
    fontes: &[FonteDeRefino],
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut dags = Vec::new();
    for fonte in fontes {
        let mut tarefas = Vec::new();
        for recurso in recursos_no_raw(raw_s3, fonte).await? {
            let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "ibge", &recurso)
                .await
                .context("não foi possível ler o snapshot Bronze IBGE renda per capita")?
            else {
                continue;
            };
            let tarefa = TarefaDeSilverIbgeRendaPerCapita::nova(
                Arc::clone(bronze),
                Arc::new(snapshot),
                &recurso,
            );
            if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
                continue;
            }
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
        if !tarefas.is_empty() {
            dags.push(DagDeIngestao::construir(fonte.nome, tarefas)?);
        }
    }
    if dags.is_empty() {
        println!(
            "Nada a refinar na Silver IBGE renda per capita (recursos em dia ou não ingeridos)."
        );
        return Ok(true);
    }

    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let executor = ExecutorDeDag::novo(concorrencia()?);
    let mut sucesso = true;
    for dag in &dags {
        let relatorio = executor
            .executar_com_cancelamento(dag, &contexto, registrador.as_ref(), cancelamento.clone())
            .await?;
        imprimir(&relatorio);
        sucesso &= relatorio.sucesso();
    }
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(sucesso)
}

async fn refinar_ibge_localidade_silver(
    fonte: Option<String>,
    _todas: bool,
    intervalo: Option<u64>,
    tipo: TipoLocalidadeIbge,
) -> Result<bool> {
    let nome_fonte = fonte.as_deref().unwrap_or("ibge-localidade");
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == nome_fonte)
        .context("fonte de refino IBGE localidade não encontrada no catálogo")?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|s| *s > 0) {
        None => {
            passada_ibge_localidade_silver(nome_fonte, item, &raw_s3, &bronze, &silver, tipo, false)
                .await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver {nome_fonte}: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_ibge_localidade_silver(
                    nome_fonte, item, &raw_s3, &bronze, &silver, tipo, true,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver {nome_fonte}: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_ibge_localidade_silver(
    nome_fonte: &str,
    item: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    tipo: TipoLocalidadeIbge,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, item).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "ibge", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze IBGE localidade")?
        else {
            continue;
        };
        let tarefa = TarefaDeSilverIbgeLocalidades::nova(
            Arc::clone(bronze),
            Arc::new(snapshot),
            &recurso,
            tipo,
        );
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver {nome_fonte} (em dia ou não ingerido).");
        return Ok(true);
    }
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dag = DagDeIngestao::construir(nome_fonte, tarefas)?;
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(
                &contexto.id_execucao,
                Camada::Silver,
                iniciada_em,
                std::slice::from_ref(&dag),
            )?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let executor = ExecutorDeDag::novo(concorrencia()?);
    let relatorio = executor
        .executar_com_cancelamento(&dag, &contexto, registrador.as_ref(), cancelamento.clone())
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

async fn refinar_ipeadata_silver(
    _fonte: Option<String>,
    _todas: bool,
    intervalo: Option<u64>,
) -> Result<bool> {
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == "ipeadata")
        .context("fonte ipeadata não encontrada no catálogo")?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|s| *s > 0) {
        None => passada_ipeadata_silver(item, &raw_s3, &bronze, &silver, false).await,
        Some(segundos) => {
            println!(
                "Agendador Silver Ipeadata: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_ipeadata_silver(item, &raw_s3, &bronze, &silver, true).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Ipeadata: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_ipeadata_silver(
    item: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, item).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "ipeadata", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze Ipeadata")?
        else {
            continue;
        };
        let tarefa = TarefaDeSilverIpeadata::nova(Arc::clone(bronze), Arc::new(snapshot), &recurso);
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver Ipeadata (em dia ou não ingerido).");
        return Ok(true);
    }
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dag = DagDeIngestao::construir("ipeadata", tarefas)?;
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(
                &contexto.id_execucao,
                Camada::Silver,
                iniciada_em,
                std::slice::from_ref(&dag),
            )?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let executor = ExecutorDeDag::novo(concorrencia()?);
    let relatorio = executor
        .executar_com_cancelamento(&dag, &contexto, registrador.as_ref(), cancelamento.clone())
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

async fn refinar_seguranca_aviol_silver(intervalo: Option<u64>) -> Result<bool> {
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == "seguranca-aviol")
        .context("fonte seguranca-aviol não encontrada no catálogo")?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|s| *s > 0) {
        None => passada_seguranca_aviol_silver(item, &raw_s3, &bronze, &silver, false).await,
        Some(segundos) => {
            println!(
                "Agendador Silver Segurança AVIOL: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_seguranca_aviol_silver(item, &raw_s3, &bronze, &silver, true).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver Segurança AVIOL: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_seguranca_aviol_silver(
    item: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(raw_s3, item).await? {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), "seguranca-aviol", &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze Segurança AVIOL")?
        else {
            continue;
        };
        let tarefa =
            TarefaDeSilverSegurancaAviol::nova(Arc::clone(bronze), Arc::new(snapshot), &recurso);
        if somente_pendentes && !tarefa.pendente(silver.as_ref()).await? {
            continue;
        }
        tarefas.push(TarefaPlanejada::nova(tarefa));
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver Segurança AVIOL (em dia ou não ingerido).");
        return Ok(true);
    }
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let dag = DagDeIngestao::construir("seguranca-aviol", tarefas)?;
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(
                &contexto.id_execucao,
                Camada::Silver,
                iniciada_em,
                std::slice::from_ref(&dag),
            )?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let executor = ExecutorDeDag::novo(concorrencia()?);
    let relatorio = executor
        .executar_com_cancelamento(&dag, &contexto, registrador.as_ref(), cancelamento.clone())
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Resolve quais fontes do catálogo de refino serão processadas.
fn fontes_de_refino(fonte: Option<String>, todas: bool) -> Result<Vec<FonteDeRefino>> {
    match (fonte, todas) {
        (Some(_), true) => bail!("informe uma fonte ou --todas, não os dois"),
        (None, false) => bail!("informe uma fonte ou --todas"),
        (None, true) => Ok(catalogo_refino()),
        (Some(nome), false) => {
            let catalogo = catalogo_refino();
            let disponiveis = catalogo
                .iter()
                .map(|f| f.nome)
                .collect::<Vec<_>>()
                .join(", ");
            match catalogo.into_iter().find(|f| f.nome == nome) {
                Some(fonte) => Ok(vec![fonte]),
                None => bail!("fonte de refino desconhecida: {nome}. Disponíveis: {disponiveis}"),
            }
        }
    }
}

/// Lista os recursos já ingeridos no raw de uma fonte (os que têm ponteiro vigente).
async fn recursos_no_raw(raw_s3: &ArmazenamentoS3, fonte: &FonteDeRefino) -> Result<Vec<String>> {
    let prefixo = format!("{}/{}", fonte.fonte_raw, fonte.prefixo_recurso);
    let chaves = raw_s3
        .listar_chaves(&prefixo)
        .await
        .context(ERRO_DE_ARMAZENAMENTO)?;
    let prefixo_fonte = format!("{}/", fonte.fonte_raw);
    let mut recursos: Vec<String> = chaves
        .iter()
        .filter_map(|chave| chave.strip_suffix("/_ultima_versao.json"))
        .filter_map(|recurso| recurso.strip_prefix(&prefixo_fonte))
        .map(str::to_owned)
        .collect();
    recursos.sort();
    recursos.dedup();
    Ok(recursos)
}

/// Uma passada de refino sobre as `fontes`. Com `so_pendentes`, pula os recursos cujo
/// bronze já está na versão vigente do raw e, se nada sobrar, nem registra execução.
async fn passada(
    fontes: &[FonteDeRefino],
    raw_s3: &ArmazenamentoS3,
    raw: &Arc<dyn ArmazenamentoRaw>,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    so_pendentes: bool,
) -> Result<bool> {
    let mut dags = Vec::new();
    for fonte in fontes {
        let decodificador = fonte.decodificador();
        let mut tarefas = Vec::new();
        for recurso in recursos_no_raw(raw_s3, fonte).await? {
            let tarefa = TarefaDeBronze::nova(
                Arc::clone(raw),
                fonte.fonte_raw,
                recurso,
                Arc::clone(&decodificador),
            );
            if so_pendentes
                && !tarefa
                    .pendente(bronze.as_ref())
                    .await
                    .context(ERRO_DE_ARMAZENAMENTO)?
            {
                continue;
            }
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
        if !tarefas.is_empty() {
            dags.push(DagDeIngestao::construir(fonte.nome, tarefas)?);
        }
    }

    if dags.is_empty() {
        println!("Nada a refinar (recursos em dia ou não ingeridos).");
        return Ok(true);
    }

    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(bronze),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };

    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Bronze, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });

    let executor = ExecutorDeDag::novo(concorrencia()?);
    let mut sucesso = true;
    for dag in &dags {
        let relatorio = executor
            .executar_com_cancelamento(dag, &contexto, registrador.as_ref(), cancelamento.clone())
            .await?;
        imprimir(&relatorio);
        sucesso &= relatorio.sucesso();
    }
    registrador.concluir().await;
    println!("\nexecução: {}", contexto.id_execucao);
    Ok(sucesso)
}

fn confirmar() -> Result<bool> {
    if !io::stdin().is_terminal() {
        bail!("sem terminal para confirmar. Use --sim para executar sem a pergunta");
    }

    print!("\nContinuar? [s/N] ");
    io::stdout().flush()?;
    let mut resposta = String::new();
    io::stdin().read_line(&mut resposta)?;
    Ok(matches!(
        resposta.trim().to_lowercase().as_str(),
        "s" | "sim"
    ))
}

fn historico() -> Result<HistoricoS3> {
    Ok(HistoricoS3::novo(configuracao_s3("execucoes")?)?)
}

fn imprimir(relatorio: &RelatorioDaExecucao) {
    println!("\nfonte: {}", relatorio.fonte);
    for resultado in &relatorio.resultados {
        let situacao = match &resultado.estado {
            EstadoDaTarefa::Concluida(resumo) if resumo.reaproveitada => {
                "ok (sem alterações na origem)".to_owned()
            }
            EstadoDaTarefa::Concluida(resumo) => {
                format!("ok ({} parte(s), {} bytes)", resumo.partes, resumo.bytes)
            }
            EstadoDaTarefa::Falhou(erro) => format!("FALHOU: {erro}"),
            EstadoDaTarefa::Ignorada { causa } => format!("IGNORADA: depende de {causa}"),
            EstadoDaTarefa::Cancelada => "CANCELADA: interrompida pelo painel".to_owned(),
        };
        println!(
            "  {:<14} {:>6.1}s  {situacao}",
            resultado.nome,
            resultado.duracao.as_secs_f64()
        );
    }
}

async fn refinar_gold(
    _fonte: Option<String>,
    todas: bool,
    _intervalo: Option<u64>,
) -> Result<bool> {
    if !todas && _fonte.is_none() {
        bail!("informe uma fonte gold ou --todas");
    }
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    let gold: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("gold")?)?);
    gold.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    struct ContratoGold {
        fonte: &'static str,
        recurso: &'static str,
        regra: &'static str,
        sql: &'static str,
        simples: &'static [EntradaSilver],
        particionadas: &'static [EntradaSilverParticionada],
    }

    static CONTRATOS: &[ContratoGold] = &[
        ContratoGold {
            fonte: "dim",
            recurso: "regioes",
            regra: "gold-dim-regioes-v1",
            sql: include_str!("../../refino/sql/gold/dim_regioes.sql"),
            simples: &[EntradaSilver {
                fonte: "ibge",
                recurso: "regioes",
                nome_tabela: "ibge_regioes",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "estados",
            regra: "gold-dim-estados-v1",
            sql: include_str!("../../refino/sql/gold/dim_estados.sql"),
            simples: &[EntradaSilver {
                fonte: "ibge",
                recurso: "estados",
                nome_tabela: "ibge_estados",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "municipios",
            regra: "gold-dim-municipios-v1",
            sql: include_str!("../../refino/sql/gold/dim_municipios.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "estados",
                    nome_tabela: "ibge_estados",
                },
                EntradaSilver {
                    fonte: "cnpj-municipios",
                    recurso: "2026-10/municipios",
                    nome_tabela: "cnpj_municipios",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "ibge",
                prefixo_recurso: "populacao-municipios",
                nome_tabela: "ibge_populacao_municipios",
            }],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "cnaes",
            regra: "gold-dim-cnaes-v1",
            sql: include_str!("../../refino/sql/gold/dim_cnaes.sql"),
            simples: &[EntradaSilver {
                fonte: "cnpj-cnaes",
                recurso: "2026-10/cnaes",
                nome_tabela: "cnpj_cnaes",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "motivos",
            regra: "gold-dim-motivos-v1",
            sql: include_str!("../../refino/sql/gold/dim_motivos.sql"),
            simples: &[EntradaSilver {
                fonte: "cnpj-motivos",
                recurso: "2026-10/motivos",
                nome_tabela: "cnpj_motivos",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "naturezas",
            regra: "gold-dim-naturezas-v1",
            sql: include_str!("../../refino/sql/gold/dim_naturezas.sql"),
            simples: &[EntradaSilver {
                fonte: "cnpj-naturezas",
                recurso: "2026-10/naturezas",
                nome_tabela: "cnpj_naturezas",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "paises",
            regra: "gold-dim-paises-v1",
            sql: include_str!("../../refino/sql/gold/dim_paises.sql"),
            simples: &[EntradaSilver {
                fonte: "cnpj-paises",
                recurso: "2026-10/paises",
                nome_tabela: "cnpj_paises",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "qualificacoes",
            regra: "gold-dim-qualificacoes-v1",
            sql: include_str!("../../refino/sql/gold/dim_qualificacoes.sql"),
            simples: &[EntradaSilver {
                fonte: "cnpj-qualificacoes",
                recurso: "2026-10/qualificacoes",
                nome_tabela: "cnpj_qualificacoes",
            }],
            particionadas: &[],
        },
        // --- Fase 2: CNPJ unificado ---
        ContratoGold {
            fonte: "cnpj",
            recurso: "empresas",
            regra: "gold-cnpj-empresas-v1",
            sql: include_str!("../../refino/sql/gold/cnpj_empresas.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "cnpj-naturezas",
                    recurso: "2026-10/naturezas",
                    nome_tabela: "cnpj_naturezas",
                },
                EntradaSilver {
                    fonte: "cnpj-qualificacoes",
                    recurso: "2026-10/qualificacoes",
                    nome_tabela: "cnpj_qualificacoes",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "cnpj-empresas",
                prefixo_recurso: "2026-10/empresas",
                nome_tabela: "cnpj_empresas",
            }],
        },
        ContratoGold {
            fonte: "cnpj",
            recurso: "estabelecimentos",
            regra: "gold-cnpj-estabelecimentos-v1",
            sql: include_str!("../../refino/sql/gold/cnpj_estabelecimentos.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "cnpj-cnaes",
                    recurso: "2026-10/cnaes",
                    nome_tabela: "cnpj_cnaes",
                },
                EntradaSilver {
                    fonte: "cnpj-municipios",
                    recurso: "2026-10/municipios",
                    nome_tabela: "cnpj_municipios",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "cnpj-estabelecimentos",
                prefixo_recurso: "2026-10/estabelecimentos",
                nome_tabela: "cnpj_estabelecimentos",
            }],
        },
        ContratoGold {
            fonte: "cnpj",
            recurso: "socios",
            regra: "gold-cnpj-socios-v1",
            sql: include_str!("../../refino/sql/gold/cnpj_socios.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "cnpj-qualificacoes",
                    recurso: "2026-10/qualificacoes",
                    nome_tabela: "cnpj_qualificacoes",
                },
                EntradaSilver {
                    fonte: "cnpj-paises",
                    recurso: "2026-10/paises",
                    nome_tabela: "cnpj_paises",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "cnpj-socios",
                prefixo_recurso: "2026-10/socios",
                nome_tabela: "cnpj_socios",
            }],
        },
        ContratoGold {
            fonte: "cnpj",
            recurso: "por-municipio",
            regra: "gold-cnpj-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/cnpj_por_municipio.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "cnpj-municipios",
                    recurso: "2026-10/municipios",
                    nome_tabela: "cnpj_municipios",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
                EntradaSilver {
                    fonte: "cnpj-simples",
                    recurso: "2026-10/simples",
                    nome_tabela: "cnpj_simples",
                },
            ],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "cnpj-empresas",
                    prefixo_recurso: "2026-10/empresas",
                    nome_tabela: "cnpj_empresas",
                },
                EntradaSilverParticionada {
                    fonte: "cnpj-estabelecimentos",
                    prefixo_recurso: "2026-10/estabelecimentos",
                    nome_tabela: "cnpj_estabelecimentos",
                },
            ],
        },
        // --- Fase 3: Fiscal e orçamentário ---
        ContratoGold {
            fonte: "siconfi",
            recurso: "por-municipio",
            regra: "gold-siconfi-por-municipio-v2",
            sql: include_str!("../../refino/sql/gold/siconfi_por_municipio.sql"),
            simples: &[EntradaSilver {
                fonte: "siconfi-entes",
                recurso: "entes",
                nome_tabela: "siconfi_entes",
            }],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "siconfi-dca",
                    prefixo_recurso: "dca",
                    nome_tabela: "siconfi_dca",
                },
                EntradaSilverParticionada {
                    fonte: "siconfi-rreo",
                    prefixo_recurso: "rreo",
                    nome_tabela: "siconfi_rreo",
                },
                EntradaSilverParticionada {
                    fonte: "siconfi-rgf",
                    prefixo_recurso: "rgf",
                    nome_tabela: "siconfi_rgf",
                },
            ],
        },
        ContratoGold {
            fonte: "emendas",
            recurso: "por-municipio",
            regra: "gold-emendas-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/emendas_por_municipio.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "emendas-siga-brasil",
                    recurso: "favorecidos-pagamento",
                    nome_tabela: "emendas_siga_brasil",
                },
                EntradaSilver {
                    fonte: "emendas-tesouro",
                    recurso: "repasses/tesouro",
                    nome_tabela: "emendas_tesouro",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "emendas-transferegov",
                prefixo_recurso: "transferegov",
                nome_tabela: "emendas_transferegov",
            }],
        },
        ContratoGold {
            fonte: "transparencia",
            recurso: "por-municipio",
            regra: "gold-transparencia-por-municipio-v2",
            sql: include_str!("../../refino/sql/gold/transparencia_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "transparencia-beneficios",
                prefixo_recurso: "beneficios",
                nome_tabela: "transparencia_beneficios",
            }],
        },
        ContratoGold {
            fonte: "remuneracao",
            recurso: "por-municipio",
            regra: "gold-remuneracao-por-municipio-v2",
            sql: include_str!("../../refino/sql/gold/remuneracao_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "remuneracao-municipal-tce-ce",
                prefixo_recurso: "folhas-pagamentos",
                nome_tabela: "tce_ce_folhas_pagamentos",
            }],
        },
        // --- Fase 4: Socioeconômico ---
        ContratoGold {
            fonte: "ibge",
            recurso: "por-municipio",
            regra: "gold-ibge-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/ibge_por_municipio.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "ibge",
                    prefixo_recurso: "pib-municipios",
                    nome_tabela: "ibge_pib_municipios",
                },
                EntradaSilverParticionada {
                    fonte: "ibge",
                    prefixo_recurso: "populacao-municipios",
                    nome_tabela: "ibge_populacao_municipios",
                },
                EntradaSilverParticionada {
                    fonte: "ibge",
                    prefixo_recurso: "renda-per-capita",
                    nome_tabela: "ibge_renda_per_capita",
                },
            ],
        },
        ContratoGold {
            fonte: "desenvolvimento",
            recurso: "por-municipio",
            regra: "gold-desenvolvimento-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/desenvolvimento_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "ipeadata",
                prefixo_recurso: "series",
                nome_tabela: "ipeadata_series",
            }],
        },
        ContratoGold {
            fonte: "saneamento",
            recurso: "por-municipio",
            regra: "gold-saneamento-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/saneamento_por_municipio.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "snis-agua",
                    prefixo_recurso: "agua",
                    nome_tabela: "snis_agua",
                },
                EntradaSilverParticionada {
                    fonte: "snis-esgoto",
                    prefixo_recurso: "esgoto",
                    nome_tabela: "snis_esgoto",
                },
                EntradaSilverParticionada {
                    fonte: "snis-residuos",
                    prefixo_recurso: "residuos",
                    nome_tabela: "snis_residuos",
                },
            ],
        },
        ContratoGold {
            fonte: "ibge",
            recurso: "macro",
            regra: "gold-ibge-macro-v1",
            sql: include_str!("../../refino/sql/gold/ibge_macro.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "ipca",
                    nome_tabela: "ibge_ipca",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "inpc",
                    nome_tabela: "ibge_inpc",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "pib-trimestral",
                    nome_tabela: "ibge_pib_trimestral",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "pnad-desocupacao",
                    nome_tabela: "ibge_pnad_desocupacao",
                },
            ],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "demografia-empresas",
            recurso: "por-uf",
            regra: "gold-demografia-empresas-por-uf-v1",
            sql: include_str!("../../refino/sql/gold/demografia_empresas_por_uf.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ibge-demografia-empresas",
                    recurso: "demografia-empresas/natalidade-mortalidade-uf",
                    nome_tabela: "demog_natalidade_mortalidade_uf",
                },
                EntradaSilver {
                    fonte: "ibge-demografia-empresas",
                    recurso: "demografia-empresas/sobrevivencia-uf",
                    nome_tabela: "demog_sobrevivencia_uf",
                },
            ],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "agro",
            recurso: "por-municipio",
            regra: "gold-agro-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/agro_por_municipio.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "incra-assentamentos",
                    recurso: "assentamentos-csv/projetos",
                    nome_tabela: "incra_assentamentos",
                },
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
            ],
            particionadas: &[EntradaSilverParticionada {
                fonte: "mapa_empresas",
                prefixo_recurso: "movimentacao",
                nome_tabela: "mapa_empresas",
            }],
        },
        // --- Fase 5: Legislativo e Eleitoral ---
        ContratoGold {
            fonte: "tse",
            recurso: "votacao-por-municipio",
            regra: "gold-tse-votacao-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/tse_votacao_por_municipio.sql"),
            simples: &[EntradaSilver {
                fonte: "ibge",
                recurso: "municipios",
                nome_tabela: "ibge_municipios",
            }],
            particionadas: &[EntradaSilverParticionada {
                fonte: "tse",
                prefixo_recurso: "votacao_secao",
                nome_tabela: "tse_votacao_secao",
            }],
        },
        ContratoGold {
            fonte: "tse",
            recurso: "candidaturas-por-municipio",
            regra: "gold-tse-candidaturas-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/tse_candidaturas_por_municipio.sql"),
            simples: &[EntradaSilver {
                fonte: "ibge",
                recurso: "municipios",
                nome_tabela: "ibge_municipios",
            }],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "tse",
                    prefixo_recurso: "candidaturas",
                    nome_tabela: "tse_candidaturas",
                },
                EntradaSilverParticionada {
                    fonte: "tse",
                    prefixo_recurso: "bens",
                    nome_tabela: "tse_bens",
                },
            ],
        },
        ContratoGold {
            fonte: "tse",
            recurso: "financiamento-por-municipio",
            regra: "gold-tse-financiamento-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/tse_financiamento_por_municipio.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2018/receitas-candidatos",
                    nome_tabela: "rc_2018",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2020/receitas-candidatos",
                    nome_tabela: "rc_2020",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2022/receitas-candidatos",
                    nome_tabela: "rc_2022",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2024/receitas-candidatos",
                    nome_tabela: "rc_2024",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2018/despesas-contratadas",
                    nome_tabela: "dc_2018",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2020/despesas-contratadas",
                    nome_tabela: "dc_2020",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2022/despesas-contratadas",
                    nome_tabela: "dc_2022",
                },
                EntradaSilver {
                    fonte: "tse",
                    recurso: "prestacao-contas/ano=2024/despesas-contratadas",
                    nome_tabela: "dc_2024",
                },
            ],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "camara",
            recurso: "despesas-por-deputado",
            regra: "gold-camara-despesas-por-deputado-v1",
            sql: include_str!("../../refino/sql/gold/camara_despesas_por_deputado.sql"),
            simples: &[EntradaSilver {
                fonte: "camara",
                recurso: "deputados",
                nome_tabela: "camara_deputados",
            }],
            particionadas: &[EntradaSilverParticionada {
                fonte: "camara",
                prefixo_recurso: "despesas",
                nome_tabela: "camara_despesas",
            }],
        },
        ContratoGold {
            fonte: "senado",
            recurso: "despesas-por-parlamentar",
            regra: "gold-senado-despesas-por-parlamentar-v1",
            sql: include_str!("../../refino/sql/gold/senado_despesas_por_parlamentar.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "senado",
                    prefixo_recurso: "despesas",
                    nome_tabela: "senado_despesas",
                },
                EntradaSilverParticionada {
                    fonte: "senado",
                    prefixo_recurso: "parlamentares",
                    nome_tabela: "senado_parlamentares",
                },
                EntradaSilverParticionada {
                    fonte: "senado",
                    prefixo_recurso: "votos",
                    nome_tabela: "senado_votos",
                },
            ],
        },
        ContratoGold {
            fonte: "legislativo",
            recurso: "votacoes",
            regra: "gold-legislativo-votacoes-v1",
            sql: include_str!("../../refino/sql/gold/legislativo_votacoes.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "camara",
                    prefixo_recurso: "votacoes/votacoes",
                    nome_tabela: "camara_votacoes",
                },
                EntradaSilverParticionada {
                    fonte: "senado",
                    prefixo_recurso: "votacoes",
                    nome_tabela: "senado_votacoes",
                },
            ],
        },
        // --- Fase 6: Macro e Internacional ---
        ContratoGold {
            fonte: "bcb",
            recurso: "macro",
            regra: "gold-bcb-macro-v1",
            sql: include_str!("../../refino/sql/gold/bcb_macro.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/selic-mensal",
                    nome_tabela: "bcb_selic",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/ipca-mensal",
                    nome_tabela: "bcb_ipca",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/igpm-mensal",
                    nome_tabela: "bcb_igpm",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/cdi-mensal",
                    nome_tabela: "bcb_cdi",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/cambio-dolar-mensal",
                    nome_tabela: "bcb_cambio",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/inpc-mensal",
                    nome_tabela: "bcb_inpc",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/ipca-12-meses",
                    nome_tabela: "bcb_ipca12",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/ibc-br",
                    nome_tabela: "bcb_ibc",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/credito-total-pib",
                    nome_tabela: "bcb_credito",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/divida-liquida-setor-publico-pib",
                    nome_tabela: "bcb_divida",
                },
                EntradaSilver {
                    fonte: "bcb",
                    recurso: "series/inadimplencia-credito-total",
                    nome_tabela: "bcb_inadimplencia",
                },
            ],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "internacional",
            recurso: "indicadores",
            regra: "gold-indicadores-internacionais-v1",
            sql: include_str!("../../refino/sql/gold/indicadores_internacionais.sql"),
            simples: &[EntradaSilver {
                fonte: "undp",
                recurso: "indices-compostos",
                nome_tabela: "undp_indices",
            }],
            particionadas: &[EntradaSilverParticionada {
                fonte: "world-bank",
                prefixo_recurso: "indicadores",
                nome_tabela: "wb_indicadores",
            }],
        },
        ContratoGold {
            fonte: "b3",
            recurso: "por-ano",
            regra: "gold-b3-por-ano-v1",
            sql: include_str!("../../refino/sql/gold/b3_por_ano.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "b3",
                prefixo_recurso: "cotahist",
                nome_tabela: "b3_cotahist",
            }],
        },
        ContratoGold {
            fonte: "cvm",
            recurso: "por-empresa",
            regra: "gold-cvm-por-empresa-v1",
            sql: include_str!("../../refino/sql/gold/cvm_por_empresa.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "cvm-dfp",
                    prefixo_recurso: "dfp",
                    nome_tabela: "cvm_dfp",
                },
                EntradaSilverParticionada {
                    fonte: "cvm-itr",
                    prefixo_recurso: "itr",
                    nome_tabela: "cvm_itr",
                },
            ],
        },
        ContratoGold {
            fonte: "comex",
            recurso: "balanca-municipio",
            regra: "gold-comex-balanca-municipio-v2",
            sql: include_str!("../../refino/sql/gold/comex_balanca_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "comex-mun",
                prefixo_recurso: "mun",
                nome_tabela: "comex_mun",
            }],
        },
        ContratoGold {
            fonte: "comex",
            recurso: "balanca-ncm",
            regra: "gold-comex-balanca-ncm-v2",
            sql: include_str!("../../refino/sql/gold/comex_balanca_ncm.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "comex-ncm",
                prefixo_recurso: "ncm",
                nome_tabela: "comex_ncm",
            }],
        },
        // --- Fase 7: Cobertura Completa ---
        ContratoGold {
            fonte: "ana",
            recurso: "estacoes-por-municipio",
            regra: "gold-ana-estacoes-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/ana_estacoes_por_municipio.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ana",
                    recurso: "estacoes-fluviometricas",
                    nome_tabela: "ana_fluvio",
                },
                EntradaSilver {
                    fonte: "ana",
                    recurso: "estacoes-pluviometricas",
                    nome_tabela: "ana_pluvio",
                },
            ],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "legislaturas",
            regra: "gold-dim-legislaturas-v1",
            sql: include_str!("../../refino/sql/gold/dim_legislaturas.sql"),
            simples: &[EntradaSilver {
                fonte: "camara",
                recurso: "legislaturas",
                nome_tabela: "camara_legislaturas",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "dim",
            recurso: "partidos",
            regra: "gold-dim-partidos-v1",
            sql: include_str!("../../refino/sql/gold/dim_partidos.sql"),
            simples: &[EntradaSilver {
                fonte: "camara",
                recurso: "partidos",
                nome_tabela: "camara_partidos",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "camara",
            recurso: "tramitacoes-por-ano",
            regra: "gold-camara-tramitacoes-por-ano-v1",
            sql: include_str!("../../refino/sql/gold/camara_tramitacoes_por_ano.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "camara",
                prefixo_recurso: "tramitacoes",
                nome_tabela: "camara_tramitacoes",
            }],
        },
        ContratoGold {
            fonte: "conab",
            recurso: "safras",
            regra: "gold-conab-safras-v1",
            sql: include_str!("../../refino/sql/gold/conab_safras.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "conab-safras",
                prefixo_recurso: "safras",
                nome_tabela: "conab_safras",
            }],
        },
        ContratoGold {
            fonte: "emendas",
            recurso: "cgu-por-ano",
            regra: "gold-emendas-cgu-por-ano-v1",
            sql: include_str!("../../refino/sql/gold/emendas_cgu_por_ano.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "emendas-cgu",
                prefixo_recurso: "cgu",
                nome_tabela: "emendas_cgu",
            }],
        },
        ContratoGold {
            fonte: "remuneracao",
            recurso: "estadual",
            regra: "gold-remuneracao-estadual-v2",
            sql: include_str!("../../refino/sql/gold/remuneracao_estadual.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "remuneracao-estadual-go",
                    prefixo_recurso: "uf=GO",
                    nome_tabela: "rem_go",
                },
                EntradaSilverParticionada {
                    fonte: "remuneracao-estadual-mg",
                    prefixo_recurso: "uf=MG",
                    nome_tabela: "rem_mg",
                },
            ],
        },
        ContratoGold {
            fonte: "senado",
            recurso: "processos-por-ano",
            regra: "gold-senado-processos-por-ano-v1",
            sql: include_str!("../../refino/sql/gold/senado_processos_por_ano.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "senado",
                prefixo_recurso: "processos",
                nome_tabela: "senado_processos",
            }],
        },
        ContratoGold {
            fonte: "snis",
            recurso: "pluviais-por-municipio",
            regra: "gold-snis-pluviais-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/snis_pluviais_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "snis-pluviais",
                prefixo_recurso: "pluviais",
                nome_tabela: "snis_pluviais",
            }],
        },
        ContratoGold {
            fonte: "transparencia",
            recurso: "servidores-por-orgao",
            regra: "gold-transparencia-servidores-por-orgao-v1",
            sql: include_str!("../../refino/sql/gold/transparencia_servidores_por_orgao.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "transparencia-servidores-ativos",
                prefixo_recurso: "servidores-ativos",
                nome_tabela: "servidores_ativos",
            }],
        },
        ContratoGold {
            fonte: "seguranca",
            recurso: "por-municipio",
            regra: "gold-seguranca-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/seguranca_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "seguranca-aviol",
                prefixo_recurso: "atlas-violencia",
                nome_tabela: "seguranca_aviol",
            }],
        },
        ContratoGold {
            fonte: "anac",
            recurso: "por-municipio",
            regra: "gold-anac-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/anac_por_municipio.sql"),
            simples: &[EntradaSilver {
                fonte: "anac",
                recurso: "dados-estatisticos/etapa-basica",
                nome_tabela: "anac",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "ips",
            recurso: "por-municipio",
            regra: "gold-ips-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/ips_por_municipio.sql"),
            simples: &[EntradaSilver {
                fonte: "ips-brasil",
                recurso: "tabela-dados/brasil",
                nome_tabela: "ips_brasil",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "fipezap",
            recurso: "por-cidade",
            regra: "gold-fipezap-por-cidade-v1",
            sql: include_str!("../../refino/sql/gold/fipezap_por_cidade.sql"),
            simples: &[EntradaSilver {
                fonte: "fipezap",
                recurso: "preco-m2/cidades",
                nome_tabela: "fipezap",
            }],
            particionadas: &[],
        },
        ContratoGold {
            fonte: "mortalidade-infantil",
            recurso: "por-municipio",
            regra: "gold-mortalidade-infantil-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/mortalidade_infantil_por_municipio.sql"),
            simples: &[],
            particionadas: &[EntradaSilverParticionada {
                fonte: "mortalidade-infantil",
                prefixo_recurso: "adh",
                nome_tabela: "mortalidade_infantil",
            }],
        },
        ContratoGold {
            fonte: "salario-formal",
            recurso: "por-municipio",
            regra: "gold-salario-formal-por-municipio-v1",
            sql: include_str!("../../refino/sql/gold/salario_formal_por_municipio.sql"),
            simples: &[],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "salario-formal",
                    prefixo_recurso: "cempre/pessoal-assalariado",
                    nome_tabela: "pessoal_assalariado",
                },
                EntradaSilverParticionada {
                    fonte: "salario-formal",
                    prefixo_recurso: "cempre/salarios-remuneracoes",
                    nome_tabela: "salarios_remuneracoes",
                },
            ],
        },
        ContratoGold {
            fonte: "scorecard",
            recurso: "cidades",
            regra: "gold-scorecard-cidades-v1",
            sql: include_str!("../../refino/sql/gold/scorecard_cidades.sql"),
            simples: &[
                EntradaSilver {
                    fonte: "ibge",
                    recurso: "municipios",
                    nome_tabela: "ibge_municipios",
                },
                EntradaSilver {
                    fonte: "ips-brasil",
                    recurso: "tabela-dados/brasil",
                    nome_tabela: "ips_brasil",
                },
                EntradaSilver {
                    fonte: "fipezap",
                    recurso: "preco-m2/cidades",
                    nome_tabela: "fipezap",
                },
                EntradaSilver {
                    fonte: "anac",
                    recurso: "dados-estatisticos/etapa-basica",
                    nome_tabela: "anac",
                },
            ],
            particionadas: &[
                EntradaSilverParticionada {
                    fonte: "seguranca-aviol",
                    prefixo_recurso: "atlas-violencia",
                    nome_tabela: "seguranca_aviol",
                },
                EntradaSilverParticionada {
                    fonte: "ibge",
                    prefixo_recurso: "renda-per-capita",
                    nome_tabela: "ibge_renda_per_capita",
                },
                EntradaSilverParticionada {
                    fonte: "mortalidade-infantil",
                    prefixo_recurso: "adh",
                    nome_tabela: "mortalidade_infantil",
                },
                EntradaSilverParticionada {
                    fonte: "snis-agua",
                    prefixo_recurso: "agua",
                    nome_tabela: "snis_agua",
                },
                EntradaSilverParticionada {
                    fonte: "snis-esgoto",
                    prefixo_recurso: "esgoto",
                    nome_tabela: "snis_esgoto",
                },
                EntradaSilverParticionada {
                    fonte: "salario-formal",
                    prefixo_recurso: "cempre/pessoal-assalariado",
                    nome_tabela: "pessoal_assalariado",
                },
                EntradaSilverParticionada {
                    fonte: "salario-formal",
                    prefixo_recurso: "cempre/salarios-remuneracoes",
                    nome_tabela: "salarios_remuneracoes",
                },
            ],
        },
    ];

    let id_execucao = Uuid::new_v4().to_string();
    let iniciada_em = Utc::now();

    let fontes: Vec<RegistroDeFonte> = CONTRATOS
        .iter()
        .map(|c| {
            let nome_tarefa = format!("gold_{}_{}", c.fonte, c.recurso);
            RegistroDeFonte {
                nome: nome_tarefa.clone(),
                tarefas: vec![RegistroDeTarefa {
                    nome: nome_tarefa,
                    nivel: 0,
                    depende_de: Vec::new(),
                    estado: EstadoRegistrado::Pendente,
                    iniciada_em: None,
                    duracao_ms: None,
                    partes: None,
                    bytes: None,
                    bytes_baixados: None,
                    bytes_total: None,
                    detalhe: None,
                }],
            }
        })
        .collect();

    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    let registro = RegistroDeExecucao {
        id: id_execucao.clone(),
        camada: Camada::Gold,
        iniciada_em,
        atualizada_em: iniciada_em,
        concluida_em: None,
        fontes,
    };
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(registro, historico.clone()).com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });

    let mut processados = 0usize;
    let mut sucesso = true;
    for contrato in CONTRATOS {
        if cancelamento.is_cancelled() {
            break;
        }
        let nome_tarefa = format!("gold_{}_{}", contrato.fonte, contrato.recurso);
        let silver_ref = Arc::clone(&silver);
        let simples = contrato.simples;
        let particionadas = contrato.particionadas;
        let resolvedor: todeolho_refino::gold::tarefa::ResolvedorSilver =
            Box::new(move |silver_arm| {
                Box::pin(async move {
                    let dir = std::env::temp_dir()
                        .join(format!("todeolho-gold-resolve-{}", uuid::Uuid::new_v4()));
                    std::fs::create_dir_all(&dir).map_err(|e| {
                        todeolho_nucleo::ErroDeIngestao::Manifesto {
                            recurso: "gold".into(),
                            detalhe: format!("falha ao criar diretório temporário: {e}"),
                        }
                    })?;
                    resolver_tabelas_silver_misto(silver_arm, simples, particionadas, &dir).await
                })
            });

        let mut tarefa = TarefaDeGoldSql::nova(
            silver_ref,
            contrato.fonte,
            contrato.recurso,
            contrato.regra,
            contrato.sql,
            resolvedor,
        );
        if contrato.fonte == "cnpj" && contrato.recurso == "por-municipio" {
            tarefa = tarefa.com_executor(ConfiguracaoExecutorSql {
                limite_memoria_bytes: 4096 * 1024 * 1024,
                limite_spill_bytes: 8 * 1024 * 1024 * 1024,
                ..ConfiguracaoExecutorSql::default()
            });
        }

        let pendente = match tarefa.pendente(gold.as_ref()).await {
            Ok(p) => p,
            Err(erro) => {
                let msg = format!("{erro:#}");
                println!(
                    "  gold_{}_{}:  FALHOU ao verificar: {msg}",
                    contrato.fonte, contrato.recurso
                );
                let resultado = ResultadoDaTarefa {
                    nome: nome_tarefa.clone(),
                    estado: EstadoDaTarefa::Falhou(msg),
                    duracao: Duration::ZERO,
                };
                registrador
                    .tarefa_finalizada(&nome_tarefa, &resultado)
                    .await;
                sucesso = false;
                continue;
            }
        };
        if !pendente {
            println!("  gold_{}_{}:  em dia", contrato.fonte, contrato.recurso);
            let resultado = ResultadoDaTarefa {
                nome: nome_tarefa.clone(),
                estado: EstadoDaTarefa::Concluida(todeolho_nucleo::ResumoDaTarefa {
                    partes: 0,
                    bytes: 0,
                    reaproveitada: true,
                    motivo: None,
                }),
                duracao: Duration::ZERO,
            };
            registrador
                .tarefa_finalizada(&nome_tarefa, &resultado)
                .await;
            continue;
        }

        registrador
            .tarefa_iniciada(
                &nome_tarefa,
                &nome_tarefa,
                Arc::new(ProgressoDaTarefa::default()),
            )
            .await;

        println!(
            "  gold_{}_{}:  processando...",
            contrato.fonte, contrato.recurso
        );
        let inicio = std::time::Instant::now();
        let http = match ClienteHttpComRetentativas::novo(PoliticaDeRetentativas::default()) {
            Ok(h) => Arc::new(h),
            Err(erro) => {
                let duracao = inicio.elapsed();
                let msg = format!("{erro:#}");
                println!(
                    "  gold_{}_{}:  FALHOU (HTTP): {msg}",
                    contrato.fonte, contrato.recurso
                );
                let resultado = ResultadoDaTarefa {
                    nome: nome_tarefa.clone(),
                    estado: EstadoDaTarefa::Falhou(msg),
                    duracao,
                };
                registrador
                    .tarefa_finalizada(&nome_tarefa, &resultado)
                    .await;
                sucesso = false;
                continue;
            }
        };
        let contexto = ContextoDeExecucao {
            armazenamento: Arc::clone(&gold),
            id_execucao: id_execucao.clone(),
            iniciada_em,
            http,
            progresso: None,
        };
        match tarefa.executar(&contexto).await {
            Ok(resumo) => {
                let duracao = inicio.elapsed();
                if resumo.reaproveitada {
                    println!(
                        "  gold_{}_{}:  reaproveitada",
                        contrato.fonte, contrato.recurso
                    );
                } else {
                    println!(
                        "  gold_{}_{}:  {} parte(s), {} bytes",
                        contrato.fonte, contrato.recurso, resumo.partes, resumo.bytes
                    );
                    processados += 1;
                }
                let resultado = ResultadoDaTarefa {
                    nome: nome_tarefa.clone(),
                    estado: EstadoDaTarefa::Concluida(todeolho_nucleo::ResumoDaTarefa {
                        partes: resumo.partes,
                        bytes: resumo.bytes,
                        reaproveitada: resumo.reaproveitada,
                        motivo: None,
                    }),
                    duracao,
                };
                registrador
                    .tarefa_finalizada(&nome_tarefa, &resultado)
                    .await;
            }
            Err(erro) => {
                let duracao = inicio.elapsed();
                let msg = format!("{erro:#}");
                println!(
                    "  gold_{}_{}:  FALHOU: {msg}",
                    contrato.fonte, contrato.recurso
                );
                let resultado = ResultadoDaTarefa {
                    nome: nome_tarefa.clone(),
                    estado: EstadoDaTarefa::Falhou(msg),
                    duracao,
                };
                registrador
                    .tarefa_finalizada(&nome_tarefa, &resultado)
                    .await;
                sucesso = false;
            }
        }
    }
    registrador.concluir().await;

    if cancelamento.is_cancelled() {
        println!("\nexecução gold interrompida pelo painel.");
    } else if processados > 0 {
        println!("Gold: {processados} dimensão(ões) publicada(s).");
    } else {
        println!("Gold: todas as dimensões em dia.");
    }
    Ok(sucesso)
}

/// Configuração do armazenamento para um dos buckets: `raw` ou `execucoes`.
fn configuracao_s3(bucket: &str) -> Result<ConfiguracaoS3> {
    let variavel_do_bucket = format!("TODEOLHO_S3_BUCKET_{}", bucket.to_uppercase());
    Ok(ConfiguracaoS3 {
        endpoint: obrigatoria("TODEOLHO_S3_ENDPOINT")?,
        regiao: env::var("TODEOLHO_S3_REGIAO").unwrap_or_else(|_| "sa-east-1".to_owned()),
        bucket: env::var(variavel_do_bucket).unwrap_or_else(|_| bucket.to_owned()),
        chave_de_acesso: obrigatoria("TODEOLHO_S3_CHAVE_DE_ACESSO")?,
        chave_secreta: obrigatoria("TODEOLHO_S3_CHAVE_SECRETA")?,
    })
}

fn obrigatoria(nome: &str) -> Result<String> {
    env::var(nome).with_context(|| format!("variável de ambiente ausente: {nome}"))
}

fn concorrencia() -> Result<usize> {
    match env::var("TODEOLHO_CONCORRENCIA") {
        Ok(valor) => valor
            .parse()
            .with_context(|| format!("TODEOLHO_CONCORRENCIA inválida: {valor}")),
        Err(_) => Ok(2),
    }
}

/// Cria as tarefas de um contrato SQL percorrendo os recursos disponíveis no Raw.
struct ArmazenamentosParaSilver<'a> {
    raw: &'a ArmazenamentoS3,
    bronze: &'a Arc<dyn ArmazenamentoRaw>,
    silver: &'a Arc<dyn ArmazenamentoRaw>,
}

async fn passada_generica_silver(
    nome_catalogo: &str,
    regra: &'static str,
    sql: &'static str,
    item: &FonteDeRefino,
    armazenamentos: ArmazenamentosParaSilver<'_>,
    somente_pendentes: bool,
    filtros_emendas: Option<&FiltrosSqlEmendas>,
) -> Result<bool> {
    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(armazenamentos.raw, item).await? {
        let Some(snapshot) =
            SnapshotBronze::vigente(armazenamentos.bronze.as_ref(), item.fonte_raw, &recurso)
                .await
                .context("não foi possível ler o snapshot Bronze")?
        else {
            continue;
        };
        let destino_filtrado = filtros_emendas
            .filter(|f| !f.anos.is_empty() || !f.ufs.is_empty())
            .map(|f| {
                let mut partes = Vec::new();
                if !f.anos.is_empty() {
                    partes.push(format!("ano={}", f.anos.join(",")));
                }
                if !f.ufs.is_empty() {
                    partes.push(format!("uf={}", f.ufs.join(",")));
                }
                format!("{recurso}/filtros/{}", partes.join("/"))
            });
        let regra_filtrada = filtros_emendas
            .map(|f| format!("{regra}|ano={}|uf={}", f.anos.join(","), f.ufs.join(",")));
        let mut tarefa = TarefaDeSilverSql::nova_para_contrato(
            Arc::clone(armazenamentos.bronze),
            Arc::new(snapshot),
            nome_catalogo,
            recurso,
            destino_filtrado,
            regra_filtrada.as_deref().unwrap_or(regra),
            sql,
        );
        if item.fonte_raw != nome_catalogo {
            tarefa = tarefa.com_fonte_bronze(item.fonte_raw);
        }
        if let Some(filtros) = filtros_emendas {
            tarefa = tarefa.com_filtros_emendas(filtros.clone());
        }
        if !somente_pendentes || tarefa.pendente(armazenamentos.silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver {nome_catalogo} (em dia ou não ingerido).");
        return Ok(true);
    }
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(armazenamentos.silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let dag = DagDeIngestao::construir(nome_catalogo, tarefas)?;
    let dags = vec![dag];
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

/// Inicializa armazenamento e chama `passada_generica_silver` para uma fonte.
async fn refinar_fonte_silver(
    nome_catalogo: &str,
    regra: &'static str,
    sql: &'static str,
    intervalo: Option<u64>,
) -> Result<bool> {
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == nome_catalogo)
        .context(format!("fonte {nome_catalogo} não encontrada no catálogo"))?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|s| *s > 0) {
        None => {
            passada_generica_silver(
                nome_catalogo,
                regra,
                sql,
                item,
                ArmazenamentosParaSilver {
                    raw: &raw_s3,
                    bronze: &bronze,
                    silver: &silver,
                },
                false,
                None,
            )
            .await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver {nome_catalogo}: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_generica_silver(
                    nome_catalogo,
                    regra,
                    sql,
                    item,
                    ArmazenamentosParaSilver {
                        raw: &raw_s3,
                        bronze: &bronze,
                        silver: &silver,
                    },
                    true,
                    None,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver {nome_catalogo}: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn refinar_fonte_silver_com_filtros_emendas(
    nome_catalogo: &str,
    regra: &'static str,
    sql: &'static str,
    intervalo: Option<u64>,
    filtros: &FiltrosSqlEmendas,
) -> Result<bool> {
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == nome_catalogo)
        .context(format!("fonte {nome_catalogo} não encontrada no catálogo"))?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    match intervalo.filter(|segundos| *segundos > 0) {
        None => {
            passada_generica_silver(
                nome_catalogo,
                regra,
                sql,
                item,
                ArmazenamentosParaSilver {
                    raw: &raw_s3,
                    bronze: &bronze,
                    silver: &silver,
                },
                false,
                Some(filtros),
            )
            .await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver {nome_catalogo}: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_generica_silver(
                    nome_catalogo,
                    regra,
                    sql,
                    item,
                    ArmazenamentosParaSilver {
                        raw: &raw_s3,
                        bronze: &bronze,
                        silver: &silver,
                    },
                    true,
                    Some(filtros),
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver {nome_catalogo}: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn refinar_emendas_silver(intervalo: Option<u64>, filtros: Vec<String>) -> Result<bool> {
    let filtros = filtros_sql_emendas(&filtros)?;
    let cgu_selecionada = filtros.ufs.is_empty();
    let mut sucesso = true;
    if cgu_selecionada {
        sucesso &= refinar_emendas_cgu_silver(intervalo, filtros_ano(&filtros)).await?;
    } else {
        println!("CGU ignorada: a localidade publicada pela API não tem UF estruturada.");
    }
    sucesso &= refinar_emendas_tesouro_silver(intervalo, filtros_para_tesouro(&filtros)).await?;
    sucesso &=
        refinar_emendas_siga_brasil_silver(intervalo, filtros_para_tesouro(&filtros)).await?;
    Ok(sucesso)
}

async fn refinar_emendas_cgu_silver(intervalo: Option<u64>, filtros: Vec<String>) -> Result<bool> {
    let filtros = filtros_sql_emendas(&filtros)?;
    if !filtros.ufs.is_empty() {
        bail!(
            "a CGU não publica UF estruturada; use o contrato emendas-tesouro para filtrar por UF"
        );
    }
    refinar_fonte_silver_com_filtros_emendas(
        "emendas-cgu",
        "emendas-cgu-autoria-localidade-v1",
        SQL_EMENDAS_CGU,
        intervalo,
        &filtros,
    )
    .await
}

async fn refinar_emendas_tesouro_silver(
    intervalo: Option<u64>,
    filtros: Vec<String>,
) -> Result<bool> {
    let filtros = filtros_sql_emendas(&filtros)?;
    refinar_fonte_silver_com_filtros_emendas(
        "emendas-tesouro",
        "emendas-tesouro-pagamento-municipal-v3",
        SQL_EMENDAS_TESOURO,
        intervalo,
        &filtros,
    )
    .await
}

async fn refinar_emendas_transferegov_silver(
    intervalo: Option<u64>,
    filtros: Vec<String>,
) -> Result<bool> {
    let filtros = filtros_sql_emendas(&filtros)?;
    refinar_fonte_silver_com_filtros_emendas(
        "emendas-transferegov",
        "emendas-transferegov-beneficiario-programa-v2",
        SQL_EMENDAS_TRANSFEREGOV,
        intervalo,
        &filtros,
    )
    .await
}

async fn refinar_emendas_siga_brasil_silver(
    intervalo: Option<u64>,
    filtros: Vec<String>,
) -> Result<bool> {
    let filtros = filtros_sql_emendas(&filtros)?;
    refinar_fonte_silver_com_filtros_emendas(
        "emendas-siga-brasil",
        "emendas-siga-brasil-favorecido-pagamento-v2",
        SQL_EMENDAS_SIGA_BRASIL,
        intervalo,
        &filtros,
    )
    .await
}

fn filtros_ano(filtros: &FiltrosSqlEmendas) -> Vec<String> {
    if filtros.anos.is_empty() {
        Vec::new()
    } else {
        vec![format!("ano={}", filtros.anos.join(","))]
    }
}

fn filtros_para_tesouro(filtros: &FiltrosSqlEmendas) -> Vec<String> {
    let mut saida = filtros_ano(filtros);
    if !filtros.ufs.is_empty() {
        saida.push(format!("uf={}", filtros.ufs.join(",")));
    }
    saida
}

fn filtros_sql_emendas(filtros: &[String]) -> Result<FiltrosSqlEmendas> {
    let mut resultado = FiltrosSqlEmendas::default();
    const UFS: &[&str] = &[
        "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB",
        "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
    ];
    for filtro in filtros {
        let (nome, valores) = filtro
            .split_once('=')
            .context("filtro deve usar NOME=VALORES")?;
        if nome != "ano" && nome != "uf" {
            bail!("filtro desconhecido para emendas: {nome}; use ano e uf");
        }
        for valor in valores.split(',') {
            if valor.is_empty() {
                bail!("valor vazio no filtro {nome}");
            }
            match nome {
                "ano" => {
                    let ano = valor
                        .parse::<u16>()
                        .with_context(|| format!("ano inválido: {valor}"))?;
                    if !(2015..=Utc::now().year() as u16).contains(&ano) {
                        bail!("ano fora da cobertura de emendas: {ano} (2015 em diante)");
                    }
                    resultado.anos.push(ano.to_string());
                }
                "uf" if UFS.contains(&valor) => resultado.ufs.push(valor.to_owned()),
                "uf" => bail!("UF inválida: {valor}; use uma sigla brasileira em maiúsculas"),
                _ => unreachable!(),
            }
        }
    }
    resultado.anos.sort();
    resultado.anos.dedup();
    resultado.ufs.sort();
    resultado.ufs.dedup();
    Ok(resultado)
}

async fn refinar_world_bank_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "world-bank",
        "world-bank-indicador-v1",
        include_str!("../../refino/sql/silver/world_bank.sql"),
        intervalo,
    )
    .await
}

async fn refinar_undp_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "undp",
        "undp-indices-compostos-v1",
        include_str!("../../refino/sql/silver/undp.sql"),
        intervalo,
    )
    .await
}

async fn refinar_ana_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "ana",
        "ana-estacao-v1",
        include_str!("../../refino/sql/silver/ana.sql"),
        intervalo,
    )
    .await
}

async fn refinar_anac_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "anac",
        "anac-etapa-basica-v1",
        include_str!("../../refino/sql/silver/anac_demanda_oferta.sql"),
        intervalo,
    )
    .await
}

async fn refinar_b3_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "b3",
        "b3-cotahist-v1",
        include_str!("../../refino/sql/silver/b3.sql"),
        intervalo,
    )
    .await
}

async fn refinar_cnpj_silver(intervalo: Option<u64>, tabela: &str) -> Result<bool> {
    let (nome_catalogo, regra, sql): (&str, &str, &str) = match tabela {
        "empresas" => ("cnpj-empresas", "cnpj-empresas-v3", SQL_CNPJ_EMPRESAS),
        "estabelecimentos" => (
            "cnpj-estabelecimentos",
            "cnpj-estabelecimentos-v2",
            SQL_CNPJ_ESTABELECIMENTOS,
        ),
        "socios" => ("cnpj-socios", "cnpj-socios-v2", SQL_CNPJ_SOCIOS),
        "simples" => ("cnpj-simples", "cnpj-simples-v2", SQL_CNPJ_SIMPLES),
        "cnaes" => ("cnpj-cnaes", "cnpj-cnaes-v1", SQL_CNPJ_CNAES),
        "motivos" => ("cnpj-motivos", "cnpj-motivos-v1", SQL_CNPJ_MOTIVOS),
        "municipios" => ("cnpj-municipios", "cnpj-municipios-v1", SQL_CNPJ_MUNICIPIOS),
        "naturezas" => ("cnpj-naturezas", "cnpj-naturezas-v1", SQL_CNPJ_NATUREZAS),
        "paises" => ("cnpj-paises", "cnpj-paises-v1", SQL_CNPJ_PAISES),
        "qualificacoes" => (
            "cnpj-qualificacoes",
            "cnpj-qualificacoes-v1",
            SQL_CNPJ_QUALIFICACOES,
        ),
        "eventos" => {
            return refinar_cnpj_eventos(intervalo).await;
        }
        _ => bail!(
            "tabela CNPJ desconhecida: {tabela}. Disponíveis: empresas, estabelecimentos, socios, simples, cnaes, motivos, municipios, naturezas, paises, qualificacoes, eventos"
        ),
    };

    let filtro_tabela = format!("/{tabela}");

    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    let catalogo = catalogo_refino();
    let item_cnpj = catalogo
        .iter()
        .find(|f| f.nome == "cnpj")
        .context("fonte cnpj não encontrada no catálogo")?;

    match intervalo.filter(|s| *s > 0) {
        None => {
            passada_cnpj_silver(
                nome_catalogo,
                regra,
                sql,
                &filtro_tabela,
                item_cnpj,
                &raw_s3,
                &bronze,
                &silver,
                false,
            )
            .await
        }
        Some(segundos) => {
            println!(
                "Agendador Silver {nome_catalogo}: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) = passada_cnpj_silver(
                    nome_catalogo,
                    regra,
                    sql,
                    &filtro_tabela,
                    item_cnpj,
                    &raw_s3,
                    &bronze,
                    &silver,
                    true,
                )
                .await
                {
                    eprintln!("Atenção: falha na reconciliação Silver {nome_catalogo}: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn passada_cnpj_silver(
    nome_catalogo: &str,
    regra: &str,
    sql: &'static str,
    filtro_tabela: &str,
    item_cnpj: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let todos_recursos = recursos_no_raw(raw_s3, item_cnpj).await?;
    let recursos: Vec<&str> = todos_recursos
        .iter()
        .filter(|r| r.contains(&format!("{filtro_tabela}/")) || r.ends_with(filtro_tabela))
        .map(String::as_str)
        .collect();

    let mut tarefas = Vec::new();
    for recurso in recursos {
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), item_cnpj.fonte_raw, recurso)
            .await
            .context("não foi possível ler o snapshot Bronze")?
        else {
            continue;
        };
        let mut tarefa = TarefaDeSilverSql::nova_para_contrato(
            Arc::clone(bronze),
            Arc::new(snapshot),
            nome_catalogo,
            recurso,
            None,
            regra,
            sql,
        )
        .com_executor(ConfiguracaoExecutorSql {
            limite_spill_bytes: 8 * 1024 * 1024 * 1024,
            ..ConfiguracaoExecutorSql::default()
        });
        if item_cnpj.fonte_raw != nome_catalogo {
            tarefa = tarefa.com_fonte_bronze(item_cnpj.fonte_raw);
        }
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    }

    if tarefas.is_empty() {
        println!("Nada a refinar na Silver {nome_catalogo} (em dia ou não ingerido).");
        return Ok(true);
    }

    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let dag = DagDeIngestao::construir(nome_catalogo, tarefas)?;
    let dags = vec![dag];
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

async fn refinar_cnpj_eventos(intervalo: Option<u64>) -> Result<bool> {
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    let catalogo = catalogo_refino();
    let item_cnpj = catalogo
        .iter()
        .find(|f| f.nome == "cnpj")
        .context("fonte cnpj não encontrada no catálogo")?;

    match intervalo.filter(|s| *s > 0) {
        None => passada_cnpj_eventos(item_cnpj, &raw_s3, &bronze, &silver, false).await,
        Some(segundos) => {
            println!(
                "Agendador Silver cnpj-eventos: reconciliando a cada {segundos}s. Ctrl+C para sair."
            );
            loop {
                if let Err(erro) =
                    passada_cnpj_eventos(item_cnpj, &raw_s3, &bronze, &silver, true).await
                {
                    eprintln!("Atenção: falha na reconciliação Silver cnpj-eventos: {erro:#}");
                }
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            }
        }
    }
}

async fn passada_cnpj_eventos(
    item_cnpj: &FonteDeRefino,
    raw_s3: &ArmazenamentoS3,
    bronze: &Arc<dyn ArmazenamentoRaw>,
    silver: &Arc<dyn ArmazenamentoRaw>,
    somente_pendentes: bool,
) -> Result<bool> {
    let todos_recursos = recursos_no_raw(raw_s3, item_cnpj).await?;
    let recursos: Vec<&str> = todos_recursos
        .iter()
        .filter(|r| r.contains("/empresas/"))
        .map(String::as_str)
        .collect();

    let esquema = esquema_cnpj_eventos();
    let mut tarefas = Vec::new();
    for recurso in recursos {
        let Some(snapshot_vigente) =
            SnapshotBronze::vigente(bronze.as_ref(), item_cnpj.fonte_raw, recurso)
                .await
                .context("não foi possível ler o snapshot Bronze vigente")?
        else {
            continue;
        };

        let Some(snapshot_anterior) = SnapshotBronze::anterior(
            bronze.as_ref(),
            item_cnpj.fonte_raw,
            recurso,
            snapshot_vigente.chave_manifesto(),
        )
        .await
        .context("não foi possível localizar o snapshot Bronze anterior")?
        else {
            continue;
        };

        let tarefa = TarefaDeSilverCnpjEventos::nova(
            Arc::clone(bronze),
            Arc::new(snapshot_vigente),
            Arc::new(snapshot_anterior),
            "cnpj-eventos",
            recurso,
            format!(
                "cnpj-eventos/{}",
                recurso.rsplit('/').nth(1).unwrap_or(recurso)
            ),
            "cnpj-eventos-empresas-v1",
            SQL_CNPJ_EVENTOS_EMPRESAS,
            esquema.clone(),
        );
        if !somente_pendentes || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    }

    if tarefas.is_empty() {
        println!(
            "Nada a refinar na Silver cnpj-eventos (em dia, não ingerido ou sem snapshot anterior)."
        );
        return Ok(true);
    }

    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let dag = DagDeIngestao::construir("cnpj-eventos", tarefas)?;
    let dags = vec![dag];
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

async fn refinar_mapa_empresas_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "mapa_empresas",
        "mapa-empresas-estatistica-uf-v1",
        include_str!("../../refino/sql/silver/mapa_empresas.sql"),
        intervalo,
    )
    .await
}

async fn refinar_remuneracao_estadual_mg_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "remuneracao-estadual-mg",
        "remuneracao-estadual-mg-folha-v1",
        include_str!("../../refino/sql/silver/remuneracao_estadual_mg.sql"),
        intervalo,
    )
    .await
}

async fn refinar_remuneracao_estadual_go_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "remuneracao-estadual-go",
        "remuneracao-estadual-go-folha-v1",
        include_str!("../../refino/sql/silver/remuneracao_estadual_go.sql"),
        intervalo,
    )
    .await
}

async fn refinar_tce_ce_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "remuneracao-municipal-tce-ce",
        "tce-ce-folhas-pagamentos-v1",
        include_str!("../../refino/sql/silver/tce_ce.sql"),
        intervalo,
    )
    .await
}

async fn refinar_transparencia_beneficios_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "transparencia-beneficios",
        "transparencia-beneficios-v1",
        include_str!("../../refino/sql/silver/transparencia_beneficios.sql"),
        intervalo,
    )
    .await
}

async fn refinar_transparencia_servidores_ativos_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "transparencia-servidores-ativos",
        "transparencia-servidores-ativos-v1",
        include_str!("../../refino/sql/silver/transparencia_servidores_ativos.sql"),
        intervalo,
    )
    .await
}

async fn refinar_conab_safras_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "conab-safras",
        "conab-safras-produtos-v1",
        include_str!("../../refino/sql/silver/conab_safras.sql"),
        intervalo,
    )
    .await
}

async fn refinar_cvm_dfp_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "cvm-dfp",
        "cvm-dfp-demonstracao-v1",
        include_str!("../../refino/sql/silver/cvm_dfp.sql"),
        intervalo,
    )
    .await
}

async fn refinar_cvm_itr_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "cvm-itr",
        "cvm-itr-demonstracao-v1",
        include_str!("../../refino/sql/silver/cvm_itr.sql"),
        intervalo,
    )
    .await
}

async fn refinar_incra_assentamentos_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "incra-assentamentos",
        "incra-assentamentos-projetos-v1",
        include_str!("../../refino/sql/silver/incra_assentamentos.sql"),
        intervalo,
    )
    .await
}

async fn refinar_fipezap_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "fipezap",
        todeolho_refino::silver::fipezap::REGRA,
        todeolho_refino::silver::fipezap::SQL,
        intervalo,
    )
    .await
}

async fn refinar_ips_brasil_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "ips-brasil",
        "ips-brasil-v1",
        include_str!("../../refino/sql/silver/ips_brasil.sql"),
        intervalo,
    )
    .await
}

async fn refinar_mortalidade_infantil_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "mortalidade-infantil",
        "mortalidade-infantil-adh-v1",
        include_str!("../../refino/sql/silver/mortalidade_infantil.sql"),
        intervalo,
    )
    .await
}

async fn refinar_salario_formal_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "salario-formal",
        "salario-formal-cempre-v1",
        include_str!("../../refino/sql/silver/salario_formal.sql"),
        intervalo,
    )
    .await
}

async fn refinar_siconfi_dca_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "siconfi-dca",
        "siconfi-dca-declaracao-v1",
        include_str!("../../refino/sql/silver/siconfi_dca.sql"),
        intervalo,
    )
    .await
}

async fn refinar_siconfi_entes_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "siconfi-entes",
        "siconfi-entes-cadastro-v1",
        include_str!("../../refino/sql/silver/siconfi_entes.sql"),
        intervalo,
    )
    .await
}

async fn refinar_siconfi_rgf_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "siconfi-rgf",
        "siconfi-rgf-relatorio-v1",
        include_str!("../../refino/sql/silver/siconfi_rgf.sql"),
        intervalo,
    )
    .await
}

async fn refinar_siconfi_rreo_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "siconfi-rreo",
        "siconfi-rreo-relatorio-v1",
        include_str!("../../refino/sql/silver/siconfi_rreo.sql"),
        intervalo,
    )
    .await
}

async fn refinar_snis_agua_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "snis-agua",
        "snis-agua-indicadores-v1",
        include_str!("../../refino/sql/silver/snis_agua.sql"),
        intervalo,
    )
    .await
}

async fn refinar_snis_esgoto_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "snis-esgoto",
        "snis-esgoto-indicadores-v1",
        include_str!("../../refino/sql/silver/snis_esgoto.sql"),
        intervalo,
    )
    .await
}

async fn refinar_snis_pluviais_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "snis-pluviais",
        "snis-pluviais-indicadores-v1",
        include_str!("../../refino/sql/silver/snis_pluviais.sql"),
        intervalo,
    )
    .await
}

async fn refinar_snis_residuos_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "snis-residuos",
        "snis-residuos-indicadores-v1",
        include_str!("../../refino/sql/silver/snis_residuos.sql"),
        intervalo,
    )
    .await
}

async fn refinar_comex_mun_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "comex-mun",
        "comex-municipio-comercio-v1",
        include_str!("../../refino/sql/silver/comex_mun.sql"),
        intervalo,
    )
    .await
}

async fn refinar_comex_ncm_silver(intervalo: Option<u64>) -> Result<bool> {
    refinar_fonte_silver(
        "comex-ncm",
        "comex-ncm-comercio-v1",
        include_str!("../../refino/sql/silver/comex_ncm.sql"),
        intervalo,
    )
    .await
}

async fn refinar_ibge_demografia_silver(intervalo: Option<u64>) -> Result<bool> {
    let catalogo = catalogo_refino();
    let item = catalogo
        .iter()
        .find(|f| f.nome == "ibge-demografia-empresas")
        .context("fonte ibge-demografia-empresas não encontrada no catálogo")?;
    let raw_s3 = ArmazenamentoS3::novo(configuracao_s3("raw")?)?;
    let bronze: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("bronze")?)?);
    let silver: Arc<dyn ArmazenamentoRaw> =
        Arc::new(ArmazenamentoS3::novo(configuracao_s3("silver")?)?);
    bronze.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    silver.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;

    let mut tarefas = Vec::new();
    for recurso in recursos_no_raw(&raw_s3, item).await? {
        let (regra, sql): (&str, &str) = match recurso.as_str() {
            "demografia-empresas/natalidade-mortalidade-porte" => (
                "ibge-demografia-natalidade-mortalidade-porte-v1",
                include_str!(
                    "../../refino/sql/silver/ibge_demografia_natalidade_mortalidade_porte.sql"
                ),
            ),
            "demografia-empresas/natalidade-mortalidade-uf" => (
                "ibge-demografia-natalidade-mortalidade-uf-v1",
                include_str!(
                    "../../refino/sql/silver/ibge_demografia_natalidade_mortalidade_uf.sql"
                ),
            ),
            "demografia-empresas/sobrevivencia-porte" => (
                "ibge-demografia-sobrevivencia-porte-v1",
                include_str!("../../refino/sql/silver/ibge_demografia_sobrevivencia_porte.sql"),
            ),
            "demografia-empresas/sobrevivencia-uf" => (
                "ibge-demografia-sobrevivencia-uf-v1",
                include_str!("../../refino/sql/silver/ibge_demografia_sobrevivencia_uf.sql"),
            ),
            _ => continue,
        };
        let Some(snapshot) = SnapshotBronze::vigente(bronze.as_ref(), item.fonte_raw, &recurso)
            .await
            .context("não foi possível ler o snapshot Bronze")?
        else {
            continue;
        };
        let mut tarefa = TarefaDeSilverSql::nova_para_contrato(
            Arc::clone(&bronze),
            Arc::new(snapshot),
            "ibge-demografia-empresas",
            &recurso,
            None,
            regra,
            sql,
        );
        tarefa = tarefa.com_fonte_bronze("ibge");
        if intervalo.is_none() || tarefa.pendente(silver.as_ref()).await? {
            tarefas.push(TarefaPlanejada::nova(tarefa));
        }
    }
    if tarefas.is_empty() {
        println!("Nada a refinar na Silver ibge-demografia-empresas (em dia ou não ingerido).");
        return Ok(true);
    }
    let iniciada_em = Utc::now();
    let contexto = ContextoDeExecucao {
        id_execucao: format!(
            "{}-{}",
            iniciada_em.format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4().simple()
        ),
        iniciada_em,
        armazenamento: Arc::clone(&silver),
        http: Arc::new(ClienteHttpComRetentativas::novo(
            PoliticaDeRetentativas::default(),
        )?),
        progresso: None,
    };
    let historico = Arc::new(historico()?);
    historico.preparar().await.context(ERRO_DE_ARMAZENAMENTO)?;
    let dag = DagDeIngestao::construir("ibge-demografia-empresas", tarefas)?;
    let dags = vec![dag];
    let registrador = Arc::new(
        RegistradorDeExecucao::novo(
            RegistroDeExecucao::novo(&contexto.id_execucao, Camada::Silver, iniciada_em, &dags)?,
            historico.clone(),
        )
        .com_sinalizador(historico),
    );
    let cancelamento = registrador.token_de_cancelamento();
    registrador.publicar().await;
    tokio::spawn({
        let registrador = Arc::clone(&registrador);
        async move { registrador.manter_batimento().await }
    });
    let relatorio = ExecutorDeDag::novo(concorrencia()?)
        .executar_com_cancelamento(&dags[0], &contexto, registrador.as_ref(), cancelamento)
        .await?;
    imprimir(&relatorio);
    registrador.concluir().await;
    println!("\nexecução Silver: {}", contexto.id_execucao);
    Ok(relatorio.sucesso())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ibge_silver_seleciona_apenas_fontes_com_contrato_de_agregados() {
        let nomes: Vec<_> = fontes_ibge_silver(None, true)
            .iter()
            .map(|fonte| fonte.nome)
            .collect();

        assert_eq!(
            nomes,
            vec![
                "ibge-ipca",
                "ibge-inpc",
                "ibge-pib-municipios",
                "ibge-pib-trimestral",
                "ibge-pnad-desocupacao",
                "ibge-populacao-municipios",
            ]
        );
        assert!(fontes_ibge_silver(Some("ibge-estados"), false).is_empty());
    }
}
