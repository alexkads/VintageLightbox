//! Repository Traits
//!
//! Define os contratos para persistência de dados seguindo Repository Pattern.
//! Implementados nas camadas de infraestrutura.

use crate::{
    entities::{Collection, Photo},
    value_objects::{CollectionId, PhotoId},
    DomainResult,
};
use async_trait::async_trait;

/// O que muda na foto, dentro de [`PhotoRepository::alterar`].
pub type MudancaNaFoto = Box<dyn FnOnce(&mut Photo) -> DomainResult<()> + Send>;

/// Repository para persistência de Photos
#[async_trait]
pub trait PhotoRepository: Send + Sync {
    /// Salva uma foto
    async fn save(&self, photo: &Photo) -> DomainResult<()>;

    /// Busca uma foto por ID
    async fn find_by_id(&self, id: &PhotoId) -> DomainResult<Option<Photo>>;

    /// Lista todas as fotos
    async fn find_all(&self) -> DomainResult<Vec<Photo>>;

    /// Atualiza uma foto existente
    ///
    /// ⚠️ **Não toca na revelação local** (`edit_locais`): ela tem gravação
    /// própria, [`Self::atualizar_locais`]. Cada `update` reescreve a linha a
    /// partir de uma leitura, e os escritores da revelação (sincronização,
    /// revelação padrão, a Revelação) rodam em tarefas que terminam na ordem que
    /// quiserem: se as máscaras andassem aqui, qualquer um deles poderia
    /// devolver ao banco a versão velha delas.
    async fn update(&self, photo: &Photo) -> DomainResult<()>;

    /// Lê a foto, aplica a mudança e grava, **num passo só**. `PhotoNotFound`
    /// se ela não existe; com `Err` na mudança, nada é gravado.
    ///
    /// 🚨 **É este o caminho de toda mudança numa foto do catálogo, e não
    /// `find_by_id` + `update`.** O `update` regrava a linha inteira, e cada
    /// tecla grava numa tarefa própria: o `5` e o `B` dados em seguida liam a
    /// mesma foto, e o que gravava por último devolvia o valor velho do outro
    /// — a foto levada reaparecia sem a marca ao reabrir o app (02/dez/2026).
    ///
    /// O padrão serve aos dublês, que não têm concorrência; o repositório de
    /// verdade segura uma mudança de cada vez.
    async fn alterar(&self, id: &PhotoId, mudanca: MudancaNaFoto) -> DomainResult<Photo> {
        let mut photo = self
            .find_by_id(id)
            .await?
            .ok_or(crate::DomainError::PhotoNotFound)?;
        mudanca(&mut photo)?;
        self.update(&photo).await?;
        Ok(photo)
    }

    /// Grava **só** a revelação local (máscaras e retoques) de uma foto — `None`
    /// apaga. `PhotoNotFound` se a foto não existe.
    async fn atualizar_locais(&self, _id: &PhotoId, _locais: Option<&str>) -> DomainResult<()> {
        Err(crate::DomainError::InfrastructureError(
            "este repositório não guarda a revelação local".into(),
        ))
    }

    /// Remove uma foto
    async fn delete(&self, id: &PhotoId) -> DomainResult<()>;

    /// Verifica se uma foto existe
    async fn exists(&self, id: &PhotoId) -> DomainResult<bool>;

    /// Busca uma foto pelo content hash (SHA-256)
    /// Retorna None se não encontrar nenhuma foto com esse hash
    async fn find_by_content_hash(&self, hash: &str) -> DomainResult<Option<Photo>>;

    /// Busca pelo content hash uma foto **desta sessão** — `None` é o lote sem
    /// sessão, que também é um lugar e não enxerga as fotos das sessões.
    ///
    /// 🚨 **É esta a conferência de duplicata da importação, e não
    /// [`find_by_content_hash`](Self::find_by_content_hash).** Procurar no
    /// catálogo inteiro pularia a foto que está em **outra** sessão ou num
    /// rascunho abandonado: ela sumiria da sessão nova contada como feita. O
    /// site também não pula foto por existir em outra galeria.
    ///
    /// O padrão recusa, como [`trocar_sessao`](Self::trocar_sessao): um dublê
    /// que não o declare não deve fingir que confere.
    async fn find_by_content_hash_na_sessao(
        &self,
        hash: &str,
        sessao_id: Option<String>,
    ) -> DomainResult<Option<Photo>> {
        let _ = (hash, sessao_id);
        Err(crate::DomainError::InvalidOperation(
            "este repositório não confere duplicata por sessão".into(),
        ))
    }

    /// Passa para `para` as fotos da sessão `de`, **mexendo só na sessão**.
    /// Devolve quantas mudaram.
    ///
    /// 🚨 **Não é `find_all` + `update`**, e é o motivo de existir: a troca
    /// corre com o balcão classificando em cima (a cópia em segundo plano da
    /// nova sessão), e regravar a foto inteira com uma leitura de antes apagava
    /// a nota e o corte gravados no meio.
    ///
    /// O padrão recusa: só o repositório de verdade sabe fazer isso numa
    /// tacada, e um dublê de teste que não o declare não deve fingir que sabe.
    async fn trocar_sessao(&self, de: &str, para: &str) -> DomainResult<usize> {
        let _ = (de, para);
        Err(crate::DomainError::InvalidOperation(
            "este repositório não troca sessão".into(),
        ))
    }
}

/// Repository para persistência de Collections
#[async_trait]
pub trait CollectionRepository: Send + Sync {
    /// Salva uma coleção
    async fn save(&self, collection: &Collection) -> DomainResult<()>;

    /// Busca uma coleção por ID
    async fn find_by_id(&self, id: &CollectionId) -> DomainResult<Option<Collection>>;

    /// Lista todas as coleções
    async fn find_all(&self) -> DomainResult<Vec<Collection>>;

    /// Atualiza uma coleção existente
    async fn update(&self, collection: &Collection) -> DomainResult<()>;

    /// Remove uma coleção
    async fn delete(&self, id: &CollectionId) -> DomainResult<()>;

    /// Busca coleções que contêm uma foto específica
    async fn find_by_photo(&self, photo_id: &PhotoId) -> DomainResult<Vec<Collection>>;
}

// /// Trait para repositório de fotos
// pub trait PhotoRepository {
//     fn save(&self, photo: &Photo) -> DomainResult<()>;
//     fn find_by_id(&self, id: PhotoId) -> DomainResult<Option<Photo>>;
//     fn find_all(&self) -> DomainResult<Vec<Photo>>;
//     fn delete(&self, id: PhotoId) -> DomainResult<()>;
// }

use crate::entities::{Preset, PresetId};

/// Repository para persistência de Presets
#[async_trait]
pub trait PresetRepository: Send + Sync {
    /// Salva um preset
    async fn save(&self, preset: &Preset) -> DomainResult<()>;

    /// Busca um preset por ID
    async fn find_by_id(&self, id: &PresetId) -> DomainResult<Option<Preset>>;

    /// Lista todos os presets
    async fn find_all(&self) -> DomainResult<Vec<Preset>>;

    /// Remove um preset
    async fn delete(&self, id: &PresetId) -> DomainResult<()>;
}

/// Onde mora a revelação de uma foto que **só existe no site**, até ela subir.
///
/// # Por que ela não vai para `photos`
///
/// A foto aberta a partir de uma sessão do pós-venda tem o id `site:<uuid>` e
/// não é linha do catálogo: ela vive no storage da nuvem, e esta máquina nunca
/// a importou. Até 8/set/2026 isso significava que revelá-la não gravava nada —
/// `SavePhotoEditsUseCase` respondia `PhotoNotFound` a cada gesto, e a tela não
/// tinha como saber (o `Gravador` não devolve `Result`, de propósito).
///
/// # O que ela é, e o que ela não é
///
/// 🔑 **É o depósito do trabalho ainda não enviado** — o equivalente ao que o
/// site guarda no navegador (`lib/biblioteca/local.ts`). Os `ajustes` são
/// **opacos** aqui: o JSON que sobe para a API e volta dela, com os 53 por nome
/// e o enquadramento com prefixo `corte_`. Quem conhece os nomes é o motor.
///
/// 🚨 **Não é catálogo**: nada aqui faz a foto aparecer na Biblioteca. E **não é
/// cache**: ninguém regenera o que está guardado — é trabalho do operador.
///
/// A linha sai quando a revelação sobe ([`Self::esquecer`]): a partir daí a
/// verdade é o servidor, e guardar as duas abriria a pergunta de qual vale.
#[async_trait]
pub trait RevelacoesDoSiteRepository: Send + Sync {
    /// Guarda (ou substitui) a revelação desta foto do site.
    async fn guardar(&self, foto_no_site: &str, ajustes: &str) -> DomainResult<()>;

    /// Todas as que ainda não subiram, como `(id no site, ajustes em JSON)`.
    ///
    /// Lidas de uma vez na abertura do app, como os presets: são poucas — o que
    /// está aqui é o que o operador revelou e ainda não salvou na galeria.
    async fn todas(&self) -> DomainResult<Vec<(String, String)>>;

    /// Tira esta foto do depósito — ela subiu, e o servidor passou a ser a
    /// verdade.
    async fn esquecer(&self, foto_no_site: &str) -> DomainResult<()>;

    /// Guarda (ou, com `None`, apaga) a revelação **local** desta foto do site —
    /// máscaras e retoques, em JSON (`locais_do_site`, migration 024).
    ///
    /// 🔑 **Não é apagada por [`Self::esquecer`]**: as máscaras ainda não sobem
    /// ao site, e salvar na galeria não pode levá-las embora desta máquina.
    ///
    /// O padrão não guarda nada — é o depósito de quem não conhece máscara.
    async fn guardar_locais(&self, _foto_no_site: &str, _locais: Option<&str>) -> DomainResult<()> {
        Ok(())
    }

    /// Todas as revelações locais de fotos do site, como `(id no site, JSON)`.
    async fn locais_de_todas(&self) -> DomainResult<Vec<(String, String)>> {
        Ok(Vec::new())
    }
}

/// ⏱️ As sessões da ferramenta de desempenho (`crate::desempenho`), no SQLite
/// do catálogo (migration 025).
///
/// 🔑 **Gravar é um lote só**, numa transação: a sessão, as métricas e a
/// amostra de quadros entram juntas ou não entram. Quem grava é uma tarefa de
/// fundo depois do "Salvar" — nunca o caminho do quadro.
#[async_trait]
pub trait DesempenhoRepository: Send + Sync {
    /// Grava (ou substitui, pelo id) uma sessão inteira.
    async fn salvar(&self, sessao: &crate::desempenho::SessaoDeDesempenho) -> DomainResult<()>;

    /// Os cabeçalhos, da mais nova para a mais antiga.
    async fn listar(&self, limite: u32) -> DomainResult<Vec<crate::desempenho::CabecalhoDaSessao>>;

    /// Uma sessão com métricas e quadros.
    async fn carregar(
        &self,
        id: &str,
    ) -> DomainResult<Option<crate::desempenho::SessaoDeDesempenho>>;

    /// A mesma operação em todas as sessões guardadas — de qualquer sistema.
    async fn comparar(
        &self,
        operacao: &str,
    ) -> DomainResult<Vec<crate::desempenho::LinhaDeComparacao>>;

    async fn apagar(&self, id: &str) -> DomainResult<()>;
}
