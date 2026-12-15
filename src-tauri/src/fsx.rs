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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_writes_never_mix_and_leave_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("lc-atomic-{}", std::process::id()));
        let path = dir.join("icons").join("x.png");
        // Várias gravações do mesmo arquivo ao mesmo tempo: no fim, uma delas inteira.
        let threads: Vec<_> = (0..8u8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || write_atomic(&path, &[i; 4096]))
            })
            .collect();
        for t in threads {
            // No Windows, trocar enquanto outra troca acontece pode falhar: o arquivo continua
            // inteiro (de outra gravação) e o temporário sai.
            let _ = t.join().unwrap();
        }
        let got = std::fs::read(&path).unwrap();
        assert_eq!(got.len(), 4096);
        assert!(got.iter().all(|b| *b == got[0]));
        let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "sobrou arquivo temporário");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
