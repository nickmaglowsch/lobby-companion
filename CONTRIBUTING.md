# Como contribuir

As regras do projeto (o que o app pode ler, escrever e mostrar) estão no [CLAUDE.md](CLAUDE.md), com o detalhe de cada área em [`.claude/rules/`](.claude/rules/) e as que dá para conferir em testes (`src-tauri/src/guards.rs`, `scripts/check-rules.mjs`). Elas valem para todo PR.

## Antes de abrir o PR

1. **Recurso novo vai para o site no mesmo PR** (`site/index.html`). Cada merge na `main` publica uma versão, então o site precisa contar o que ela traz no dia em que sai:
   - um cartão ou seção com o que o recurso faz, onde aparece, se vem ligado ou desligado e o risco, se houver;
   - uma imagem em `site/img/`, tirada do modo navegador (`npm run dev`) com dados de exemplo;
   - os textos que deixaram de ser verdade, corrigidos: "O que ele nunca faz", as perguntas e os limites do overlay;
   - o site conferido no computador e no celular.

   Correção ou mudança interna que o usuário não vê não precisa disso.
2. **Tela nova ou mexida segue os [princípios de interface](docs/ui.md)**: peças prontas (`.lc-card`, `.lc-seg`, `.lc-stats`), tudo alinhado, cabendo em 720 × 636, e a lista de conferência do fim do arquivo.
3. **README** atualizado, e o **CLAUDE.md** (ou o arquivo da área em `.claude/rules/`) se mudou alguma regra ou fato verificado; regra que dá para conferir no código vira teste. Se mudou o que o app lê ou envia, também a [política de privacidade](CODE_SIGNING_POLICY.md).
4. **Textos da janela e do Rust nos 22 idiomas** (os testes falham sem).
5. Tudo limpo:

   ```bash
   npm run check
   npm run build
   cd src-tauri
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

## No PR

- Diga o que foi conferido e **o que não foi** (por exemplo, o que só dá para ver numa partida).
- Não troque a versão à mão: o bot faz isso no merge. A label `minor` ou `major` sobe esse nível.
- O título vira a linha das notas da versão: escreva para quem usa o app.
- O PR entra por auto-merge (`gh pr merge --auto --merge`), com o CI verde.
