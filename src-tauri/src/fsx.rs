//! Arquivos em disco que mais de um módulo grava (cache, configurações, perfil, temas…).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Grava num temporário ao lado e troca pelo nome final: quem lê (outra tarefa, ou o app na
/// próxima abertura) nunca vê o arquivo pela metade, e duas gravações do mesmo arquivo ao mesmo
/// tempo não se misturam (cada uma tem o seu temporário; vale a última troca).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = PathBuf::from(tmp);
    let r = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}
