---
paths:
  - "src/**/*.svelte"
  - "src/routes/**"
  - "src/lib/i18n/**"
  - "src-tauri/locales/**"
  - "src-tauri/src/i18n.rs"
  - "src-tauri/src/main_window.rs"
  - "docs/**"
---

# Interface da janela, idiomas e janela principal

- **CSS do app fica em `@layer app`** (preprocessador em `svelte.config.js`): o do tema, fora da camada, vence sem especificidade. Componente novo usa as variáveis (`--panel`, `--r-md`, `--fs`…), nunca cor fixa, e `data-ui` se for um bloco que se queira estilizar (lista `HOOKS`; nome de classe não é estável). **Texto pela escala** (2026-12-02, pedido do usuário: tipografia e espaçamento melhores): todo `font-size` da janela é `var(--t-2xs|xs|sm|md|base|lg|xl|2xl|3xl)` (10, 11, 12, 13, 14, 16, 19, 24 e 32 px × `--fs`, definidos em `+page.svelte`), nunca um `calc(Npx * var(--fs))` solto; espaçamentos em passos pares (2, 4, 6, 8, 10, 12, 14, 16…). Fonte padrão `Segoe UI Variable Text` (Windows 11; no 10 cai na `Segoe UI`). Overlay (`--k`) e estúdio ficaram de fora.
- **Princípios de interface** (`docs/ui.md`, pedido do usuário em 2026-12-02: "coisas alinhadas" e princípios de UI/UX para os recursos novos seguirem): toda tela nova ou mexida usa as peças comuns de `+page.svelte` antes de copiar estilo (`.lc-card` bloco, `.lc-seg` escolha entre poucas opções, `.lc-stats` número grande com rótulo embaixo, `.lc-label`), alinha as bordas de fora de cada coluna (o que fica em cima de uma lista que rola reserva o vão da barra com `scrollbar-gutter: stable`) e os números numa coluna à direita, não deixa texto nem fileira de botões quebrar feio (ellipsis + `title`, ícone com `aria-label`), tem vazio/carregando/erro e cabe em 720×636 sem rolagem horizontal (grid com `minmax(0, 1fr)`, nunca coluna `auto` solta: a tela de partida passava da janela por isso). A lista de conferência do fim do `docs/ui.md` vale antes de todo PR com interface.
- **Design system para o designer** (`docs/design-system.md`, pedido do usuário em 2026-12-02): artefato do Claude (tipo Design System, `https://claude.ai/artifact/9iDRx74LCCTR1uF2usvXb3`, leitura pública, edição só dos mantenedores) com tokens (nomes = variáveis CSS, temas Hextec e Voltagem), peças comuns em HTML com o CSS de `+page.svelte`/`Gauge`/`GapBars`, prints das telas e o guia. **Não sincroniza sozinho**: mudou tema oficial, peça comum ou tela, refazer e republicar.
- **Busca de campeão única** (2026-12-09; `src/lib/champSearch.ts`): a lupa, o Enter do confronto e do clássico (`app.findChampion`) e o filtro da tier list (`matches`) usam a mesma conta. As iniciais saem também das maiúsculas do nome interno do cliente ("mf", "tk", "j4" em qualquer idioma) e uma tabela curta de apelidos pelo nome interno (`NICKNAMES`: ww, lb, gp, asol, ez) vale como iniciais.
- **Fase do cliente na barra do topo** (2026-12-09; `TopBar.svelte`): fora da seleção, o texto da fase (na fila, partida encontrada, em partida, cliente fechado) fica apagado ao lado da marca, com as chaves que já existiam. É a primeira peça a sair quando a barra aperta (`data-chip`, antes de a busca encolher).

**Janela sem a moldura do Windows** (pedido do usuário em 2026-12-02: "integrada ao app, como no Claude"): a principal nasce com `decorations(false)` + `shadow(true)` (borda, sombra e cantos do Windows 11 continuam; redimensionar pela borda é do próprio Tauri). A barra do topo (`TopBar`, `data-tauri-drag-region="deep"`) arrasta e maximiza no clique duplo (botões, campos e a busca não); minimizar/maximizar/fechar ficam em `WindowControls.svelte`, fixos no canto, fora da barra e com `data-lc-safe` (tema nenhum some com o fechar). Fechar = o X de antes (vai para a bandeja). Com o menu ao lado, uma faixa de 32 px no topo arrasta. Permissões só da `main` em `capabilities/window.json`. Sem o *snap layouts* ao parar o mouse no maximizar (Win+Z continua). No navegador e nas prévias não aparecem (`?janela=1` mostra). O estúdio e o overlay ficaram como estavam.

**Idiomas** (`i18n.rs`, `src/lib/i18n/`): os 28 locales do cliente; o idioma vem da configuração `language` ("" = automático), senão do último locale lido do cliente (`clientLocale`, guardado nas configurações), senão do sistema (`sys-locale`), senão `en_US` (`i18n::resolve`). O backend manda o locale em uso em `Snapshot.locale`; a janela carrega `src/lib/i18n/locales/<arquivo>.json` pelo módulo `virtual:locales` (plugin `compactLocales` em `vite.config.js`: cada idioma vira a lista dos textos na ordem do `en.json`, texto igual ao inglês vira buraco; os JSON continuam a fonte) (`t()`, `pct`/`pts`/`num` com `Intl`, `dir="rtl"` no árabe). Mensagens do Rust, bandeja e o que vai para o cliente (nome da página de runas, blocos do conjunto de itens) usam `src-tauri/locales/<arquivo>.json` (`t!`, `Lang::pct`). Variantes dividem arquivo: `en_*` → `en`, `es_MX`/`es_AR` → `es_MX`, `zh_MY` → `zh_CN` (22 arquivos de cada lado). Inglês é o fallback de chave; os testes de `i18n.rs` conferem que todo arquivo (dos dois lados) tem as chaves e os `{params}` do `en.json`. Texto novo: chave no `en.json` e no `pt_BR.json` **e** nos outros 20 (o teste falha sem). Nomes de campeões, itens e runas vêm do cliente, no idioma dele: não traduzir.
- **Idioma do cliente**: só `GET /riotclient/region-locale` (`RegionLocale {locale, region, webLanguage, webRegion}`, schema do LCU; usamos `locale`, ex. "pt_BR"), a cada conexão (`app::detect_locale`). Formato do schema conferido na lcu-schema em 2026-11-26; **não conferido no cliente real** (`cargo run -- --diag` mostra a resposta). Lista de locales: ddragon `languages.json` (28, com `ar_AE`; `zh_MY` usa chinês simplificado). Os prefixos `LC:`/`lc-` nunca são traduzidos (é por eles que o app acha o que é dele).

A janela principal abre na seleção e no fim da partida e **continua aberta durante a partida** (pedido do usuário em 2026-12-01: a opção `closeInGame`, que a destruía em `GameStart`/`InProgress`, saiu; um `closeInGame` antigo no `settings.json` é ignorado); fechada pelo X, o processo fica na bandeja ouvindo o WebSocket. **A janela não é destruída no X** (`main_window.rs`, pedido do usuário em 2026-12-03: "app snappy", a bandeja mostrava ~1 s de tela vazia): ela some (`hide_on_close`) e a bandeja só mostra de novo (~20 ms, medido no release; antes 400–560 ms recriando o WebView2). Escondida, a página para de desenhar (`SetIsVisible(false)`) e o WebView2 recebe `MemoryUsageTargetLevel` baixo (memória em uso de ~520 para ~125 MB); escondida há 20 min com o cliente do LoL fechado, é destruída (volta aos ~35 MB da bandeja). Na primeira abertura nasce escondida com o fundo do tema e aparece no `main_ready` (a página desenhou) ou em 2,5 s. Como a página continua viva, ela volta na tela em que estava.

## Modo navegador (`npm run dev`)
```
npm run dev                            # só a UI no navegador (dados sintéticos de src/lib/mock.ts, ícones do CommunityDragon; o mock só existe no vite dev, fora do build)
                                       # ?layout=phase|grid|tabs|classic&fase=bans|picks|build para ver cada layout/etapa
                                       # fase=bans também liga "sua vez de banir" (clicar numa sugestão "bane")
                                       # &own=0 começa sem página própria (o mock tem uma para o Cho'Gath na selva)
                                       # &lang=ja_JP (qualquer locale do cliente; padrão pt_BR) para ver cada idioma
                                       # ?tela=progresso&aba=overview|achievements|records a tela de progresso; &foco=1 (com ?overlay=1) a meta e o aviso de conquista
                                       # ?tela=inicio|tiers|partida a tela inicial, a tier list ou a de fim de partida (&aba=summary|scoreboard|stats|graphs|timeline)
                                       # &dialogo=config&secao=app|data|import|draft|overlay|runes|about as configurações
                                       # ?overlay=1 a janela do overlay com o quadro de exemplo de 1920×1080 (&edit=0 sem o modo de ajuste, &tab=0 sem o placar)
                                       # &feiticos=1 (com ?overlay=1) o timer dos feitiços inimigos, desligado por padrão
                                       # &carregando=1 (com ?overlay=1) a tela de carregamento, só com o scout; &opgg=1 com a temporada do OP.GG
                                       # ?tema=voltagem qualquer tela com um tema; ?estudio=1 o estúdio; &dialogo=config|runas as janelas por cima
                                       # &modo=aram|mayhem a janela (ou o overlay) como numa sala desse modo
                                       # &jogo=1 a partida começou (times com nomes inventados e link do OP.GG)
                                       # &janela=1 os botões da janela (minimizar, maximizar, fechar), que só aparecem no app
                                       # ?web=1 a barra de um widget de navegador (com o mouse em cima); &secao=webs nas configurações
```
