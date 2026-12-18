//! 📸 As fotos para a Projeção vintage do app de sempre (#99): as que estão neste computador, de
//! **uma ou várias sessões**, reveladas.
//!
//! É a mesma regra da Projeção da Beta (`crates/ui-ravenrs/src/projecao/fotos.rs`, #63/#68), para
//! as duas interfaces montarem o mesmo vídeo das mesmas fotos:
//!
//! - **Quais ([`Origem`]):** as escolhidas uma a uma, de qualquer sessão, ou o atalho de uma
//!   sessão inteira, sem as marcadas como Reject, na ordem da importação.
//! - **Reveladas, nunca o bruto:** cada uma passa pelo `ExportPhotoUseCase`, o mesmo caminho do
//!   "Exportar" do app, para um JPEG em `<catálogo>/Projeção/.fotos/`, que todas as projeções
//!   dividem. O bruto, os parâmetros e os caches da Revelação não mudam (contrato da foto).
//! - **Reaproveitadas:** enquanto a revelação da foto não muda ([`chave_da_revelacao`]), o JPEG
//!   já exportado serve.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::entities::Photo;
use domain::repositories::PhotoRepository;
use domain::value_objects::{ExportOptions, Flag};
use use_cases::ExportPhotoUseCase;

/// O lado maior da foto revelada: o do maior formato do vídeo (1280), com folga para o
/// enquadramento da sala 3D.
pub const LADO_MAIOR: u32 = 1920;

/// Uma foto do carrossel: de onde veio e onde está a revelada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FotoDaProjecao {
    /// O id no catálogo.
    pub id: String,
    /// O nome do arquivo original, para a tela.
    pub nome: String,
    /// O JPEG revelado, dentro da pasta da Projeção.
    pub revelada: PathBuf,
}

/// De onde vêm as fotos de uma Projeção.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origem {
    /// As fotos de uma sessão, sem Reject, na ordem da importação (o atalho das Sessões).
    Sessao(String),
    /// As fotos escolhidas, de qualquer sessão, na ordem da escolha.
    Fotos(Vec<String>),
}

/// Uma foto do catálogo para a escolha: de que sessão é e onde está a miniatura.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FotoDoCatalogo {
    pub id: String,
    pub nome: String,
    pub sessao: Option<String>,
    pub importada: chrono::DateTime<chrono::Utc>,
    /// A miniatura do catálogo, se o app de sempre já a fez; senão, o original.
    pub miniatura: PathBuf,
}

/// As reveladas de todas as projeções: `<catálogo>/Projeção/.fotos/`.
pub fn pasta_das_reveladas(catalogo: &Path) -> PathBuf {
    catalogo.join("Projeção").join(".fotos")
}

/// A pasta de uma Projeção, onde ficam os vídeos: `<catálogo>/Projeção/<título>/`.
pub fn pasta_da_projecao(catalogo: &Path, titulo: &str) -> PathBuf {
    let titulo: String = titulo
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let titulo = titulo.trim();
    let titulo = if titulo.is_empty() {
        "Projeção"
    } else {
        titulo
    };
    catalogo.join("Projeção").join(titulo)
}

/// Todas as fotos do catálogo que podem entrar num vídeo (sem Reject), da importação mais nova
/// para a mais velha.
pub fn listar(fotos: Vec<Photo>) -> Vec<FotoDoCatalogo> {
    let mut lista: Vec<FotoDoCatalogo> = fotos
        .into_iter()
        .filter(|f| f.flag() != Some(Flag::Reject))
        .map(|f| FotoDoCatalogo {
            id: f.id().to_string(),
            nome: nome_de(&f),
            sessao: f.sessao().map(str::to_owned),
            importada: f.imported_at(),
            miniatura: f
                .thumbnail_path()
                .map(|m| m.as_path().to_path_buf())
                .filter(|m| m.is_file())
                .unwrap_or_else(|| f.file_path().as_path().to_path_buf()),
        })
        .collect();
    lista.sort_by(|a, b| {
        b.importada
            .cmp(&a.importada)
            .then_with(|| a.nome.cmp(&b.nome))
    });
    lista
}

/// As fotos da origem, na ordem do carrossel.
pub fn da_origem(fotos: Vec<Photo>, origem: &Origem) -> Vec<Photo> {
    match origem {
        Origem::Sessao(sessao_id) => escolher(fotos, sessao_id),
        Origem::Fotos(ids) => {
            let mut por_id: std::collections::HashMap<String, Photo> =
                fotos.into_iter().map(|f| (f.id().to_string(), f)).collect();
            ids.iter().filter_map(|id| por_id.remove(id)).collect()
        }
    }
}

/// As fotos da sessão que entram no carrossel, na ordem: da sessão, sem Reject, por importação
/// (e pelo nome, no empate).
pub fn escolher(fotos: Vec<Photo>, sessao_id: &str) -> Vec<Photo> {
    let mut escolhidas: Vec<Photo> = fotos
        .into_iter()
        .filter(|f| f.sessao() == Some(sessao_id) && f.flag() != Some(Flag::Reject))
        .collect();
    escolhidas.sort_by(|a, b| {
        a.imported_at()
            .cmp(&b.imported_at())
            .then_with(|| nome_de(a).cmp(&nome_de(b)))
    });
    escolhidas
}

fn nome_de(foto: &Photo) -> String {
    foto.file_path()
        .as_path()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A chave da revelação de uma foto: os parâmetros inteiros da Revelação, o original (caminho,
/// tamanho e data) e o lado maior pedido. Mudou a chave, a foto se revela de novo.
///
/// ⚠️ Não usa `Photo::modified_at`: o repositório o marca na hora da leitura (a reconstrução
/// chama `definir_sessao`), e mexer nisso fica fora da Projeção.
pub fn chave_da_revelacao(foto: &Photo) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    foto.parametros().unwrap_or_default().hash(&mut hasher);
    let original = foto.file_path().as_path();
    original.hash(&mut hasher);
    if let Ok(meta) = std::fs::metadata(original) {
        meta.len().hash(&mut hasher);
        meta.modified().ok().hash(&mut hasher);
    }
    LADO_MAIOR.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// O JPEG revelado ainda serve? Serve se existe e a chave guardada ao lado é a de agora.
pub fn revelada_em_dia(revelada: &Path, chave: &str) -> bool {
    revelada.is_file()
        && std::fs::read_to_string(revelada.with_extension("chave"))
            .is_ok_and(|guardada| guardada.trim() == chave)
}

/// Abre o catálogo do app (sem migrations: quem migra é a abertura do app) e devolve o
/// repositório das fotos.
pub async fn abrir_catalogo(catalogo: &Path) -> Result<Arc<dyn PhotoRepository>, String> {
    let banco = catalogo.join("vintage_lightbox.db");
    if !banco.is_file() {
        return Err("o catálogo deste computador ainda não tem fotos".into());
    }
    let url = format!("sqlite:{}?mode=rw", banco.to_string_lossy());
    let pool = infrastructure::create_pool(&url)
        .await
        .map_err(|e| format!("o catálogo não abriu: {e}"))?;
    Ok(Arc::new(infrastructure::PhotoRepositoryImpl::new(pool)))
}

/// Revela as fotos da origem para `destino`, uma a uma, dizendo a cada uma quantas já estão
/// prontas. Uma foto que não revela fica de fora, com o motivo no log: as outras seguem.
pub async fn revelar(
    repositorio: Arc<dyn PhotoRepository>,
    origem: &Origem,
    destino: &Path,
    mut andamento: impl FnMut(usize, usize),
) -> Result<Vec<FotoDaProjecao>, String> {
    let todas = repositorio
        .find_all()
        .await
        .map_err(|e| format!("o catálogo não leu: {e}"))?;
    let escolhidas = da_origem(todas, origem);
    std::fs::create_dir_all(destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    let exportar = ExportPhotoUseCase::new(
        repositorio,
        Arc::new(infrastructure::ImageExporterImpl::new()),
    );
    let opcoes = ExportOptions::default()
        .with_quality(92)
        .with_longest_edge(LADO_MAIOR);
    let total = escolhidas.len();
    let mut prontas = Vec::with_capacity(total);
    for (i, foto) in escolhidas.iter().enumerate() {
        let id = foto.id().to_string();
        let revelada = destino.join(format!("{id}.jpg"));
        let chave = chave_da_revelacao(foto);
        let saiu = revelada_em_dia(&revelada, &chave)
            || (exportar
                .execute(foto.id(), revelada.to_string_lossy().into_owned(), &opcoes)
                .await
                .map_err(|e| eprintln!("🎞️ [Projeção] a foto {id} não revelou: {e}"))
                .is_ok()
                && std::fs::write(revelada.with_extension("chave"), &chave).is_ok());
        if saiu && revelada.is_file() {
            prontas.push(FotoDaProjecao {
                id,
                nome: nome_de(foto),
                revelada,
            });
        }
        andamento(i + 1, total);
    }
    Ok(prontas)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_pasta_da_projecao_tem_o_titulo() {
        let pasta = pasta_da_projecao(Path::new("/cat"), "Instagram: dezembro");
        assert_eq!(pasta, Path::new("/cat/Projeção/Instagram- dezembro"));
        let sem_titulo = pasta_da_projecao(Path::new("/cat"), " ");
        assert_eq!(sem_titulo, Path::new("/cat/Projeção/Projeção"));
    }
}
