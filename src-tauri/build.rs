fn main() {
    official_achievements();
    tauri_build::build()
}

/// As conquistas moram no repositório `lobby-companion-achievements`: o `npm run build` baixa a
/// versão publicada para `official/achievements.json` (`scripts/official-achievements.mjs`, fora do
/// git) e ela vai embutida no executável, a reserva para a primeira abertura sem internet. Sem o
/// arquivo (`cargo test`, CI do Rust), o catálogo embutido fica vazio e o app baixa na hora.
fn official_achievements() {
    const FILE: &str = "official/achievements.json";
    /// O mesmo `MAX_BYTES` de `src/achievements.rs`.
    const MAX_BYTES: usize = 512 * 1024;
    // Só a pasta (versionada com o `.gitkeep`): vigiar um arquivo que falta recompila sempre.
    println!("cargo:rerun-if-changed=official");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let text = std::fs::read_to_string(FILE).unwrap_or_else(|_| "{}".into());
    if text != "{}"
        && (text.len() > MAX_BYTES || !text.contains("\"lobby-companion-achievements/1\""))
    {
        println!(
            "cargo:warning={FILE} não parece um catálogo de conquistas: o app abre sem as embutidas"
        );
    }
    std::fs::write(out.join("achievements.json"), text).expect("achievements.json no OUT_DIR");
}
