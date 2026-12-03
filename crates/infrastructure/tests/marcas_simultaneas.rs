//! ✋ **`5` e `B` em seguida na mesma foto: as duas marcas ficam.**
//!
//! Cada tecla grava numa tarefa própria. Quando cada uma lia a foto inteira e
//! regravava a linha inteira, a que terminava por último devolvia ao catálogo
//! o valor velho da outra, calada: a foto levada reaparecia sem a marca ao
//! reabrir o app (e2e `o_app_fecha_no_meio_da_subida…`, 02/dez/2026).

use std::sync::Arc;

use domain::{
    entities::Photo,
    repositories::PhotoRepository,
    value_objects::{FilePath, Flag, PhotoId, Rating},
};
use infrastructure::{create_pool, run_migrations, PhotoRepositoryImpl};
use use_cases::{MarcarCompradaUseCase, RatePhotoUseCase, SetFlagUseCase};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_nota_a_levada_e_a_bandeira_simultaneas_ficam_todas() {
    let pasta = tempfile::tempdir().unwrap();
    let url = format!("sqlite:{}?mode=rwc", pasta.path().join("c.db").display());
    let pool = create_pool(&url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let repo: Arc<dyn PhotoRepository> = Arc::new(PhotoRepositoryImpl::new(pool));

    let mut perdidas = Vec::new();
    for volta in 0..100 {
        let foto = Photo::new(FilePath::new(format!("/fotos/{volta}.jpg")).unwrap());
        let id: PhotoId = foto.id();
        repo.save(&foto).await.unwrap();

        let (nota, levada, bandeira) = (
            RatePhotoUseCase::new(repo.clone()),
            MarcarCompradaUseCase::new(repo.clone()),
            SetFlagUseCase::new(repo.clone()),
        );
        let a = tokio::spawn(async move { nota.execute(id, Rating::new(5).unwrap()).await });
        let b = tokio::spawn(async move { levada.execute(id, true).await });
        let c = tokio::spawn(async move { bandeira.execute(id, Flag::Pick).await });
        a.await.unwrap().unwrap();
        b.await.unwrap().unwrap();
        c.await.unwrap().unwrap();

        let lida = repo.find_by_id(&id).await.unwrap().unwrap();
        let ficou = (
            lida.rating().map(|r| r.value()),
            lida.comprada_em().is_some(),
            lida.flag().is_some(),
        );
        if ficou != (Some(5), true, true) {
            perdidas.push((volta, ficou));
        }
    }
    assert!(
        perdidas.is_empty(),
        "{} de 100 fotos perderam marca: {perdidas:?}",
        perdidas.len()
    );
}
