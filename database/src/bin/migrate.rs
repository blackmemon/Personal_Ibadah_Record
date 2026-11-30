//! Release step: `migrate` applies every pending migration to the configured database.

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let settings = match configs::Settings::from_env() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    match database::Db::open(&settings.db_path()).await {
        Ok(db) => match db.migrate().await {
            Ok(()) => println!("database is at schema version {}", db.schema_version().await.unwrap_or(0)),
            Err(e) => {
                eprintln!("migration failed: {e}");
                std::process::exit(1);
            }
        },
        Err(e) => {
            eprintln!("could not open the database: {e}");
            std::process::exit(1);
        }
    }
}
