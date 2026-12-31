use laravel::config::Section;

/// Where `scripts/backup` keeps its backups, so the admin can say when the last one was made.
#[derive(Debug, Clone, Section)]
pub struct Backups {
    /// `BACKUP_DIR`, read as the script reads it; unset or blank means `~/seymour-backups`.
    #[env("BACKUP_DIR")]
    pub dir: Option<String>,
}
