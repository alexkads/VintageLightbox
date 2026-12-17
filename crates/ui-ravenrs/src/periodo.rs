//! 📅 **O período da lista** (#82): os atalhos e a conversão para o filtro, lidos do app de
//! sempre (`crates/ui-gpui/src/sessoes/periodo.rs`) sem mudar o código dele (regra 0 da #51).
//! Prancheta `Periodo`: `DateRangePicker` com `preset`.

use biblioteca_core::sessoes::FaixaDeDatas;
use chrono::{Datelike, NaiveDate};
use ravenrs::prelude::*;

/// O dia do RavenRS a partir do dia do chrono.
pub fn dia(data: NaiveDate) -> Date {
    Date::new(data.year(), data.month() as u8, data.day() as u8)
        .unwrap_or_else(|| Date::from_days(0))
}

/// O dia de hoje, no fuso da máquina (o do estúdio).
pub fn hoje() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// `YYYY-MM-DD`, como o filtro compara.
pub fn iso(data: Date) -> String {
    format!("{:04}-{:02}-{:02}", data.year(), data.month(), data.day())
}

/// Só hoje: como a lista abre (dono, 18/09/2026).
pub fn so_hoje(hoje: NaiveDate) -> DateRange {
    DateRange::new(dia(hoje), dia(hoje))
}

/// Os atalhos do app de sempre. "Tudo" é o "x" do campo, que volta a "Todo o período".
pub fn atalhos(hoje: NaiveDate) -> Vec<(&'static str, DateRange)> {
    let ha = |dias: i64| dia(hoje - chrono::Duration::days(dias));
    let agora = dia(hoje);
    vec![
        ("Hoje", DateRange::new(agora, agora)),
        ("Ontem", DateRange::new(ha(1), ha(1))),
        ("7 dias", DateRange::new(ha(6), agora)),
        ("30 dias", DateRange::new(ha(29), agora)),
        ("Trimestre", DateRange::new(ha(89), agora)),
        ("Semestre", DateRange::new(ha(179), agora)),
        ("Ano", DateRange::new(ha(364), agora)),
    ]
}

/// O período escolhido como o filtro do `biblioteca-core` o lê; nenhum é o arquivo inteiro.
pub fn faixa(periodo: Option<DateRange>) -> Option<FaixaDeDatas> {
    periodo.map(|p| FaixaDeDatas {
        de: iso(p.start),
        ate: iso(p.end),
    })
}

/// O campo do período, com os atalhos ao lado do calendário.
pub fn campo(valor: Binding<Option<DateRange>>, hoje: NaiveDate) -> DateRangePicker {
    let mut campo = DateRangePicker::new(valor, dia(hoje))
        .today(dia(hoje))
        .placeholder("Todo o período")
        .label("Período")
        .width(280.0);
    for (nome, faixa) in atalhos(hoje) {
        campo = campo.preset(nome, faixa);
    }
    campo
}

#[cfg(test)]
mod testes {
    use super::*;

    fn d(texto: &str) -> NaiveDate {
        NaiveDate::parse_from_str(texto, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn os_atalhos_sao_os_do_app_de_sempre() {
        let hoje = d("2026-12-16");
        let atalhos = atalhos(hoje);
        let nomes: Vec<&str> = atalhos.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            nomes,
            [
                "Hoje",
                "Ontem",
                "7 dias",
                "30 dias",
                "Trimestre",
                "Semestre",
                "Ano"
            ]
        );
        let sete = faixa(Some(atalhos[2].1)).unwrap();
        assert_eq!(
            (sete.de.as_str(), sete.ate.as_str()),
            ("2026-12-10", "2026-12-16")
        );
        let ontem = faixa(Some(atalhos[1].1)).unwrap();
        assert_eq!(
            (ontem.de.as_str(), ontem.ate.as_str()),
            ("2026-12-15", "2026-12-15")
        );
        let ano = faixa(Some(atalhos[6].1)).unwrap();
        assert_eq!(ano.de, "2025-12-17");
    }

    #[test]
    fn sem_periodo_e_o_arquivo_inteiro() {
        assert_eq!(faixa(None), None);
        let hoje = faixa(Some(so_hoje(d("2026-01-05")))).unwrap();
        assert_eq!(
            (hoje.de.as_str(), hoje.ate.as_str()),
            ("2026-01-05", "2026-01-05")
        );
    }
}
