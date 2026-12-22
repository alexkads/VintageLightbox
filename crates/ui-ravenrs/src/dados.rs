//! 📋 O que a Beta lê: a sessão do site, a conta e a lista de sessões.
//!
//! # A mesma consulta e o mesmo recorte do app de sempre
//!
//! - **A sessão do site** vem do mesmo chaveiro (`infrastructure::CofreDoSistema`):
//!   a Beta não pede login. Sem sessão válida, a tela diz "Entre pelo
//!   VintageLightbox para usar a Beta" (o login na Beta é de outra fase).
//! - **A lista** é o `GET /pos-venda/galerias` do mesmo cliente
//!   (`PosVendaApiHttp::galerias`), com o mesmo espelho em disco, então sem
//!   rede ela mostra o que o app de sempre leu por último.
//! - **O recorte** é o da tela de Sessões (`crates/ui-gpui/src/sessoes/tela.rs`,
//!   `para_o_core`): o estúdio desta máquina (`sessao-nova.json`) e o local da
//!   conta. Filtro, totais e situação são as funções do `biblioteca-core`, as
//!   mesmas que o app de sempre e o site usam.
//!
//! O que a Beta lê de arquivo do app (`pos-venda.json`, `sessao-nova.json`) ela
//! lê como ele grava, sem mudar o código dele (regra 0 da #51): os formatos
//! estão repetidos aqui, e só para leitura.

use std::path::Path;
use std::sync::Arc;

use biblioteca_core::acesso::Acesso;
use biblioteca_core::dinheiro;
use biblioteca_core::local::LocalDaSessao;
use biblioteca_core::sessoes::{
    ContagemDeFotos, PagoNoCaixa, ResumoDoFotolivro, SessaoFotografica, Totais,
};
use domain::services::pos_venda::{Estudio, GaleriaDoPainel, PosVendaApi, Sessao};
use infrastructure::paths::AppPaths;
use serde::Deserialize;

/// A API de produção, quando o `pos-venda.json` não diz outra.
pub const BASE_PADRAO: &str = "https://api.recordarfotos.com.br";
/// O serviço do chaveiro da pilha local (`ui-gpui/src/main.rs`, `cofre_da_sessao`).
const SERVICO_DA_PILHA_LOCAL: &str = "br.com.recordarfotos.vintagelightbox.local";

/// O `pos-venda.json` do app de sempre, só o que a Beta usa.
#[derive(Debug, Default, Deserialize)]
struct Configuracao {
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    site_url: Option<String>,
}

/// O endereço da API e do site, como o app de sempre os resolve
/// (`ui_gpui::pos_venda::config::ler`): o arquivo, e por cima as variáveis.
pub fn enderecos(catalogo: &Path) -> (String, Option<String>) {
    let config: Configuracao = std::fs::read_to_string(catalogo.join("pos-venda.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let base = std::env::var("VLB_POS_VENDA_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or(config.base_url)
        .unwrap_or_else(|| BASE_PADRAO.to_string());
    let site = std::env::var("VLB_SITE_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or(config.site_url);
    (base.trim().to_string(), site)
}

/// O nome da pasta do espelho de um endereço (`ui_gpui::sincronizacao::pasta_do_endereco`).
pub fn pasta_do_endereco(base: &str) -> String {
    let sem_esquema = base.split("://").nth(1).unwrap_or(base);
    let nome: String = sem_esquema
        .trim_end_matches('/')
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    if nome.is_empty() {
        "sem-endereco".into()
    } else {
        nome
    }
}

/// O cliente do site, montado como o do app de sempre.
pub fn cliente(catalogo: &Path) -> Arc<infrastructure::PosVendaApiHttp> {
    let (base, site) = enderecos(catalogo);
    let local = base.contains("://localhost") || base.contains("://127.0.0.1");
    let cofre: Arc<dyn domain::services::pos_venda::CofreDeSessao> =
        if let Some(arquivo) = cofre_em_arquivo() {
            arquivo
        } else if local {
            Arc::new(infrastructure::CofreDoSistema::com_servico(
                SERVICO_DA_PILHA_LOCAL,
            ))
        } else {
            Arc::new(infrastructure::CofreDoSistema::novo())
        };
    let espelho = infrastructure::pos_venda::EspelhoEmDisco::novo(
        catalogo
            .join("Espelho do site")
            .join(pasta_do_endereco(&base)),
    );
    let mut api = infrastructure::PosVendaApiHttp::nova(base)
        .com_espelho(Arc::new(espelho))
        .com_cofre(cofre);
    if let Some(site) = site {
        api = api.com_site(site);
    }
    Arc::new(api)
}

/// 🔧 Só em depuração: `VLB_SESSAO_ARQUIVO=<caminho>` troca o chaveiro por um
/// arquivo, como o roteiro do app de sempre (`ui_gpui::depuracao::CofreEmArquivo`),
/// para um teste nunca parar no diálogo do chaveiro do macOS. O binário do
/// balcão (release) nem olha a variável.
fn cofre_em_arquivo() -> Option<Arc<dyn domain::services::pos_venda::CofreDeSessao>> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let arquivo = std::path::PathBuf::from(std::env::var_os("VLB_SESSAO_ARQUIVO")?);
    Some(Arc::new(CofreEmArquivo(arquivo)))
}

#[derive(Debug, serde::Serialize, Deserialize)]
struct SessaoNoArquivo {
    access_token: String,
    refresh_token: String,
    access_vence_em: i64,
    refresh_vence_em: i64,
}

#[derive(Debug)]
struct CofreEmArquivo(std::path::PathBuf);

impl domain::services::pos_venda::CofreDeSessao for CofreEmArquivo {
    fn guardar(&self, sessao: &Sessao) {
        let guardada = SessaoNoArquivo {
            access_token: sessao.access_token.clone(),
            refresh_token: sessao.refresh_token.clone(),
            access_vence_em: sessao.access_vence_em,
            refresh_vence_em: sessao.refresh_vence_em,
        };
        if let Ok(texto) = serde_json::to_string(&guardada) {
            let _ = std::fs::write(&self.0, texto);
        }
    }

    fn ler(&self) -> Option<Sessao> {
        let g: SessaoNoArquivo = serde_json::from_slice(&std::fs::read(&self.0).ok()?).ok()?;
        Some(Sessao {
            access_token: g.access_token,
            refresh_token: g.refresh_token,
            access_vence_em: g.access_vence_em,
            refresh_vence_em: g.refresh_vence_em,
        })
    }

    fn esquecer(&self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Quem está logado (`/auth/me`): o pé da barra e o recorte do local.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conta {
    pub nome: Option<String>,
    pub email: String,
    pub acesso: Option<Acesso>,
}

impl Conta {
    /// O nome que o pé da barra mostra: o do cadastro, ou o e-mail.
    pub fn nome_na_tela(&self) -> String {
        self.nome
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| self.email.clone())
    }
}

/// O `/auth/me` lido como o painel do app de sempre o lê (`app/painel.rs`).
pub fn conta_da_resposta(resposta: &serde_json::Value) -> Option<Conta> {
    // No topo ou dentro de `user`/`data`: o servidor já respondeu nos quatro.
    let usuario = ["", "/user", "/data", "/data/user"]
        .iter()
        .filter_map(|p| resposta.pointer(p))
        .find(|v| v.get("email").is_some())?;
    let email = usuario.get("email")?.as_str()?.to_string();
    let nome = ["nome", "name"]
        .iter()
        .find_map(|c| usuario.get(*c).and_then(|v| v.as_str()))
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string);
    Some(Conta {
        nome,
        email,
        acesso: acesso_da_resposta(usuario),
    })
}

/// Só o que o recorte da lista usa do `acesso`: o local da conta.
fn acesso_da_resposta(usuario: &serde_json::Value) -> Option<Acesso> {
    let acesso = usuario.get("acesso")?;
    acesso.get("permissoes")?;
    let textos = |v: Option<&serde_json::Value>| -> Vec<String> {
        v.and_then(|v| v.as_array())
            .map(|lista| {
                lista
                    .iter()
                    .filter_map(|i| i.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let booleano = |campo: &str| acesso.get(campo).and_then(|v| v.as_bool());
    Some(Acesso {
        admin: booleano("admin").unwrap_or(false),
        permissoes: textos(acesso.get("permissoes")),
        local_padrao: acesso
            .get("local_padrao")
            .and_then(|v| v.as_str())
            .and_then(LocalDaSessao::ler)
            .unwrap_or_default(),
        pode_mudar_local: booleano("pode_mudar_local").unwrap_or(false),
        lista_no_local_padrao: booleano("lista_no_local_padrao").unwrap_or(false),
        locais_ocultos: textos(acesso.get("locais_ocultos"))
            .iter()
            .filter_map(|t| LocalDaSessao::ler(t))
            .collect(),
        ..Acesso::default()
    })
}

/// O estúdio desta máquina, como a tela de Sessões o guardou
/// (`sessao-nova.json`: `estudio_id` e `ver_todos`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
pub struct Lembranca {
    #[serde(default)]
    pub estudio_id: Option<String>,
    #[serde(default)]
    pub ver_todos: bool,
}

pub fn lembranca(catalogo: &Path) -> Lembranca {
    std::fs::read_to_string(catalogo.join("sessao-nova.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// O que a abertura leu do site.
#[derive(Debug, Clone, PartialEq)]
pub enum Carga {
    /// Ainda lendo.
    Lendo,
    /// Sem sessão válida no chaveiro: a Beta não pede login.
    SemSessao,
    /// A lista, com o que dá nome ao recorte.
    Pronta(Box<Lista>),
    /// O site recusou ou não respondeu, sem espelho para mostrar.
    Falhou(String),
}

/// O que a tela de Sessões precisa, já recortado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lista {
    pub sessoes: Vec<SessaoFotografica>,
    pub conta: Option<Conta>,
    /// O estúdio que recorta a lista, se há um.
    pub estudio: Option<Estudio>,
}

/// Lê tudo da abertura. Bloqueia: roda no tokio, fora da janela.
pub async fn carregar(api: &infrastructure::PosVendaApiHttp, catalogo: &Path) -> Carga {
    let sessao: Sessao = match api.retomar_sessao().await {
        Ok(Some(sessao)) => sessao,
        Ok(None) => return Carga::SemSessao,
        Err(erro) => {
            tracing::warn!(%erro, "a sessão do site não voltou");
            return Carga::SemSessao;
        }
    };
    let conta = match api.pedir_json(&sessao, "GET", "/auth/me", None).await {
        Ok(resposta) => conta_da_resposta(&resposta),
        Err(erro) => {
            tracing::warn!(%erro, "o /auth/me não respondeu");
            None
        }
    };
    let estudios = api.estudios(&sessao).await.unwrap_or_default();
    let galerias = match api.galerias(&sessao).await {
        Ok(galerias) => galerias,
        Err(erro) => return Carga::Falhou(erro.to_string()),
    };
    let guardada = lembranca(catalogo);
    let estudio = if guardada.ver_todos {
        None
    } else {
        guardada
            .estudio_id
            .as_deref()
            .and_then(|id| estudios.iter().find(|e| e.id == id).cloned())
    };
    let local = local_da_lista(conta.as_ref().and_then(|c| c.acesso.as_ref()));
    let sessoes = recortar(&galerias, estudio.as_ref().map(|e| e.id.as_str()), local);
    Carga::Pronta(Box::new(Lista {
        sessoes,
        conta,
        estudio,
    }))
}

/// 📍 O local da lista: o padrão da conta. Escolher outro é gesto da barra de
/// Sessões, de outra fase.
pub fn local_da_lista(acesso: Option<&Acesso>) -> LocalDaSessao {
    acesso.map(|a| a.local_padrao).unwrap_or_default()
}

fn local_da_galeria(g: &GaleriaDoPainel) -> LocalDaSessao {
    g.local
        .as_deref()
        .and_then(LocalDaSessao::ler)
        .unwrap_or_default()
}

/// As galerias do estúdio desta máquina (a sem estúdio aparece em todas) e do
/// local, traduzidas para o `biblioteca-core` — o `para_o_core` do app de sempre.
pub fn recortar(
    galerias: &[GaleriaDoPainel],
    estudio: Option<&str>,
    local: LocalDaSessao,
) -> Vec<SessaoFotografica> {
    galerias
        .iter()
        .filter(|g| match (estudio, &g.estudio_id) {
            (Some(meu), Some(dela)) => meu == dela,
            _ => true,
        })
        .filter(|g| local_da_galeria(g) == local)
        .map(|g| SessaoFotografica {
            sem_estudio: g.estudio_id.is_none(),
            local: local_da_galeria(g),
            como_conheceu: None,
            parceiro: None,
            id: g.id.clone(),
            titulo: g.titulo.clone(),
            email: g.email.clone(),
            whatsapp: g.whatsapp.clone(),
            criada_em_iso: g.criada_em_iso.clone(),
            expira_em: g.expira_em,
            user_id: g.user_id.clone(),
            fotos: ContagemDeFotos {
                levadas_no_balcao: g.fotos.levadas_no_balcao,
                disponiveis: g.fotos.disponiveis,
                compradas: g.fotos.compradas,
                apagadas: g.fotos.apagadas,
            },
            totais: g.totais.as_ref().map(|t| Totais {
                balcao: dinheiro::ler_campo(&t.balcao).unwrap_or(0),
                pos_venda: dinheiro::ler_campo(&t.pos_venda).unwrap_or(0),
            }),
            fotolivro: g.fotolivro.as_ref().map(|f| ResumoDoFotolivro {
                email_enviado_em: f.email_enviado_em.clone(),
                email_aberto_em: f.email_aberto_em.clone(),
                whatsapp_enviado_em: f.whatsapp_enviado_em.clone(),
                whatsapp_pendente: f.whatsapp_pendente.clone(),
            }),
            caixa: g.caixa.as_ref().map(|c| PagoNoCaixa {
                vendas: c.vendas,
                bruto_centavos: c.bruto_centavos,
                estornado_centavos: c.estornado_centavos,
                liquido_centavos: c.liquido_centavos,
                por_forma: c.por_forma.clone(),
            }),
        })
        .collect()
}

/// O catálogo do app: o mesmo do app de sempre (`VLB_CATALOG` incluso).
pub fn catalogo() -> std::path::PathBuf {
    AppPaths::catalog_root()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_pasta_do_espelho_e_a_do_app_de_sempre() {
        assert_eq!(
            pasta_do_endereco("https://api.recordarfotos.com.br"),
            "api-recordarfotos-com-br"
        );
        assert_eq!(
            pasta_do_endereco("http://localhost:8080/"),
            "localhost-8080"
        );
    }

    #[test]
    fn o_auth_me_da_o_nome_o_email_e_o_local() {
        let resposta = serde_json::json!({
            "email": "balcao@recordarfotos.com.br",
            "name": "Balcão Gramado",
            "acesso": {"admin": false, "permissoes": ["sessoes"], "local_padrao": "EXTERNO"}
        });
        let conta = conta_da_resposta(&resposta).unwrap();
        assert_eq!(conta.nome_na_tela(), "Balcão Gramado");
        assert_eq!(
            local_da_lista(conta.acesso.as_ref()),
            LocalDaSessao::Externo
        );
    }

    #[test]
    fn sem_lembranca_a_lista_nao_recorta_estudio() {
        let pasta = tempfile::tempdir().unwrap();
        assert_eq!(lembranca(pasta.path()), Lembranca::default());
        std::fs::write(
            pasta.path().join("sessao-nova.json"),
            r#"{"estudio_id":"e1","ver_todos":true}"#,
        )
        .unwrap();
        assert!(lembranca(pasta.path()).ver_todos);
    }
}
