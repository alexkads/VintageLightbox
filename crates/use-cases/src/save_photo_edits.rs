use domain::{repositories::PhotoRepository, value_objects::PhotoId, DomainResult};
use std::sync::Arc;

/// Use Case: Salvar edições de uma foto
pub struct SavePhotoEditsUseCase {
    photo_repository: Arc<dyn PhotoRepository>,
}

impl SavePhotoEditsUseCase {
    pub fn new(photo_repository: Arc<dyn PhotoRepository>) -> Self {
        Self { photo_repository }
    }

    // ⚠️ Dívida reconhecida, não descuido — docs/10-MIGRACAO-GPUI.md §2.1.
    //
    // A cadeia de ajustes de revelação (exposição, contraste, HSL nos 8 canais,
    // detalhe, lente…) viaja como parâmetro solto do controller até o caso de
    // uso. Agrupá-la num tipo é o conserto certo e é **outro commit**: mexe em
    // quatro camadas de uma vez, e a migração para GPUI não depende disso — o
    // plano registra explicitamente que virou dívida, e não pré-requisito.
    //
    // O `allow` fica na função, e não no crate, para que uma assinatura nova
    // longa continue sendo cobrada pelo lint.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute(
        &self,
        id: PhotoId,
        exposure: f32,
        contrast: f32,
        temperature: f32,
        tint: f32,
        highlights: f32,
        shadows: f32,
        whites: f32,
        blacks: f32,
        clarity: f32,
        vibrance: f32,
        saturation: f32,
        tone_curve_shadows: f32,
        tone_curve_darks: f32,
        tone_curve_lights: f32,
        tone_curve_highlights: f32,
        hsl_red_sat: f32,
        hsl_orange_sat: f32,
        hsl_yellow_sat: f32,
        hsl_green_sat: f32,
        hsl_aqua_sat: f32,
        hsl_blue_sat: f32,
        hsl_purple_sat: f32,
        hsl_magenta_sat: f32,
        hsl_red_hue: f32,
        hsl_orange_hue: f32,
        hsl_yellow_hue: f32,
        hsl_green_hue: f32,
        hsl_aqua_hue: f32,
        hsl_blue_hue: f32,
        hsl_purple_hue: f32,
        hsl_magenta_hue: f32,
        hsl_red_lum: f32,
        hsl_orange_lum: f32,
        hsl_yellow_lum: f32,
        hsl_green_lum: f32,
        hsl_aqua_lum: f32,
        hsl_blue_lum: f32,
        hsl_purple_lum: f32,
        hsl_magenta_lum: f32,
        lens_distortion: f32,
        lens_vignette_amount: f32,
        lens_vignette_midpoint: f32,
        nr_luminance: f32,
        nr_color: f32,
        sharpen_amount: f32,
        sharpen_radius: f32,
        split_shadow_hue: f32,
        split_shadow_sat: f32,
        split_highlight_hue: f32,
        split_highlight_sat: f32,
        split_balance: f32,
        grain_amount: f32,
        grain_size: f32,
        crop_x: Option<f32>,
        crop_y: Option<f32>,
        crop_width: Option<f32>,
        crop_height: Option<f32>,
        crop_rotation: Option<i32>,
        crop_angle: Option<f32>,
        crop_flip_h: Option<bool>,
        crop_flip_v: Option<bool>,
        parametros: Option<String>,
    ) -> DomainResult<()> {
        self.photo_repository
            .alterar(
                &id,
                Box::new(move |photo| {
                    photo.set_edits(
                        Some(exposure),
                        Some(contrast),
                        Some(temperature),
                        Some(tint),
                        Some(highlights),
                        Some(shadows),
                        Some(whites),
                        Some(blacks),
                        Some(clarity),
                        Some(vibrance),
                        Some(saturation),
                        Some(tone_curve_shadows),
                        Some(tone_curve_darks),
                        Some(tone_curve_lights),
                        Some(tone_curve_highlights),
                        Some(hsl_red_sat),
                        Some(hsl_orange_sat),
                        Some(hsl_yellow_sat),
                        Some(hsl_green_sat),
                        Some(hsl_aqua_sat),
                        Some(hsl_blue_sat),
                        Some(hsl_purple_sat),
                        Some(hsl_magenta_sat),
                        Some(hsl_red_hue),
                        Some(hsl_orange_hue),
                        Some(hsl_yellow_hue),
                        Some(hsl_green_hue),
                        Some(hsl_aqua_hue),
                        Some(hsl_blue_hue),
                        Some(hsl_purple_hue),
                        Some(hsl_magenta_hue),
                        Some(hsl_red_lum),
                        Some(hsl_orange_lum),
                        Some(hsl_yellow_lum),
                        Some(hsl_green_lum),
                        Some(hsl_aqua_lum),
                        Some(hsl_blue_lum),
                        Some(hsl_purple_lum),
                        Some(hsl_magenta_lum),
                        Some(lens_distortion),
                        Some(lens_vignette_amount),
                        Some(lens_vignette_midpoint),
                        Some(nr_luminance),
                        Some(nr_color),
                        Some(sharpen_amount),
                        Some(sharpen_radius),
                        Some(split_shadow_hue),
                        Some(split_shadow_sat),
                        Some(split_highlight_hue),
                        Some(split_highlight_sat),
                        Some(split_balance),
                        Some(grain_amount),
                        Some(grain_size),
                        crop_x,
                        crop_y,
                        crop_width,
                        crop_height,
                        crop_rotation,
                        crop_angle,
                        crop_flip_h,
                        crop_flip_v,
                    )?;
                    // Os 53 acima são as colunas antigas; a revelação leva os 171 (D7).
                    photo.definir_parametros(parametros);
                    Ok(())
                }),
            )
            .await?;

        Ok(())
    }

    /// Grava a revelação local (máscaras e retoques) — só ela, e à parte dos
    /// ajustes: ver `PhotoRepository::update`. `None` apaga.
    pub async fn salvar_locais(&self, id: PhotoId, locais: Option<String>) -> DomainResult<()> {
        let locais = locais.filter(|l| !l.trim().is_empty());
        self.photo_repository
            .atualizar_locais(&id, locais.as_deref())
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::DomainError;
    use domain::{entities::Photo, value_objects::FilePath};
    use mockall::mock;
    use mockall::predicate::*;

    mock! {
        pub PhotoRepository {}
        #[async_trait::async_trait]
        impl PhotoRepository for PhotoRepository {
            async fn save(&self, photo: &Photo) -> DomainResult<()>;
            async fn find_by_id(&self, id: &PhotoId) -> DomainResult<Option<Photo>>;
            async fn find_all(&self) -> DomainResult<Vec<Photo>>;
            async fn update(&self, photo: &Photo) -> DomainResult<()>;
            async fn delete(&self, id: &PhotoId) -> DomainResult<()>;
            async fn exists(&self, id: &PhotoId) -> DomainResult<bool>;
            async fn find_by_content_hash(&self, hash: &str) -> DomainResult<Option<Photo>>;
        }
    }

    #[tokio::test]
    async fn test_save_edits_success() {
        let mut mock_repo = MockPhotoRepository::new();
        let _photo_id = PhotoId::new();

        let id = PhotoId::new();
        let path = FilePath::new("/test.jpg").unwrap();
        let photo = Photo::with_id(id, path);

        let id_expect = id;
        let photo_clone = photo.clone();

        mock_repo
            .expect_find_by_id()
            .with(eq(id_expect))
            .times(1)
            .returning(move |_| Ok(Some(photo_clone.clone())));

        mock_repo
            .expect_update()
            .withf(|p| {
                p.edit_exposure() == Some(1.0)
                    && p.edit_contrast() == Some(1.2)
                    && p.edit_tone_curve_shadows() == Some(-30.0)
                    && p.edit_tone_curve_highlights() == Some(30.0)
            })
            .times(1)
            .returning(|_| Ok(()));

        let use_case = SavePhotoEditsUseCase::new(Arc::new(mock_repo));
        let result = use_case
            .execute(
                id, 1.0, 1.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -30.0, -10.0, 10.0,
                30.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Sat
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Hue
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Lum
                0.0, 0.0, 0.0, // Lens
                0.0, 0.0, // NR
                0.0, 1.0, // Sharpening (amount, radius)
                0.0, 0.0, 0.0, 0.0,
                0.0, // Tonalização (matiz/sat das duas pontas, balanço)
                0.0, 0.0, // Grão (quantidade, tamanho)
                None, None, None, None, // Crop Rect
                None, None, // Rotation
                None, None, // Flip
                None, // Revelação
            )
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_save_edits_photo_not_found() {
        let mut mock_repo = MockPhotoRepository::new();
        let id = PhotoId::new();

        mock_repo
            .expect_find_by_id()
            .with(eq(id))
            .times(1)
            .returning(|_| Ok(None));

        let use_case = SavePhotoEditsUseCase::new(Arc::new(mock_repo));
        let result = use_case
            .execute(
                id, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Sat
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Hue
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // HSL Lum
                0.0, 0.0, 0.0, // Lens
                0.0, 0.0, // NR
                0.0, 1.0, // Sharpening
                0.0, 0.0, 0.0, 0.0,
                0.0, // Tonalização (matiz/sat das duas pontas, balanço)
                0.0, 0.0, // Grão (quantidade, tamanho)
                None, None, None, None, None, None, None, None, // Crop
                None, // Revelação
            )
            .await;

        match result {
            Err(DomainError::PhotoNotFound) => (),
            _ => panic!("Expected PhotoNotFound error"),
        }
    }
}
