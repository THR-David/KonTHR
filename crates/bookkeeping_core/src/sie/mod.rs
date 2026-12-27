pub mod encoding;
pub mod exporter;
pub mod importer;
pub mod parser;

pub use encoding::*;
pub use exporter::*;
pub use importer::*;
pub use parser::*;

#[cfg(test)]
mod roundtrip_tests {
    use super::*;
    use crate::db::initialize_database;

    #[tokio::test]
    async fn test_sie4_import_export_roundtrip() {
        let pool = initialize_database("sqlite::memory:").await.unwrap();
        let sample = encode_cp437(
            "#FLAGGA 0\r\n\
             #PROGRAM \"Test\" 1.0\r\n\
             #FORMAT PC8\r\n\
             #GEN 20260101\r\n\
             #SIETYP 4\r\n\
             #ORGNR 850101-1234\r\n\
             #FNAMN \"Åsa's Snickeri & Trä\"\r\n\
             #RAR 0 20250101 20251231\r\n\
             #KPTYP BAS2024\r\n\
             #VALUTA SEK\r\n\
             #KONTO 1930 \"Företagskonto\"\r\n\
             #KONTO 3001 \"Försäljning 25%\"\r\n\
             #KONTO 2611 \"Utgående moms 25%\"\r\n\
             #IB 0 1930 25000.00\r\n\
             #IB 0 2010 -25000.00\r\n\
             #VER A 1 20250315 \"Försäljning bord\" 20250315\r\n\
             {\r\n\
                #TRANS 1930 {} 12500.00 20250315\r\n\
                #TRANS 3001 {} -10000.00 20250315\r\n\
                #TRANS 2611 {} -2500.00 20250315\r\n\
             }\r\n",
        );

        let summary = import_sie4_into_db(&pool, &sample).await.unwrap();
        assert_eq!(summary.imported_fiscal_years, 1);
        assert_eq!(summary.imported_opening_balances, 2);
        assert_eq!(summary.imported_verifiers, 1);
        assert_eq!(summary.imported_transactions, 3);

        let (filename, exported) = export_sie4_from_db(&pool, summary.fiscal_year_id)
            .await
            .unwrap();
        assert_eq!(filename, "konthr_2025-01-01_2025-12-31.se");

        let reparsed = parse_sie4(&exported).unwrap();
        assert_eq!(reparsed.company_name.as_deref(), Some("Åsa's Snickeri & Trä"));
        assert_eq!(reparsed.org_number.as_deref(), Some("850101-1234"));
        assert_eq!(reparsed.opening_balances.len(), 2);
        assert_eq!(reparsed.verifiers.len(), 1);
        assert_eq!(reparsed.verifiers[0].description, "Försäljning bord");
        assert_eq!(reparsed.verifiers[0].transactions.len(), 3);
    }
}
