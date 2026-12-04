# Design system

O design system do Lobby Companion fica no Claude:
**https://claude.ai/artifact/9iDRx74LCCTR1uF2usvXb3#components**

É a referência visual para quem desenha o app (designer, ou alguém pedindo uma tela ao Claude "usando o
design system Lobby Companion"). Qualquer pessoa com o link vê; **só os mantenedores do Lobby Companion
editam** (botão Share da página).

## O que tem

- **Tokens** com os nomes das variáveis CSS do app (`gold` = `var(--gold)`), em dois temas: Hextec (o
  principal) e Voltagem. A nota de cada cor diz o campo do tema que a controla (`colors.accent`,
  `effects.buttonBg`…). Escala de texto, espaços, cantos, bordas e tamanhos da janela e dos ícones.
- **Fontes**: a Cinzel dos títulos do Hextec.
- **Peças comuns** com prévia ao vivo: cartão (`.lc-card`), título, rótulo (`.lc-label`), botões, seletor
  (`.lc-seg`), campos, faixa de números (`.lc-stats`), anel (`Gauge`) e barras de diferença (`GapBars`).
  São HTML feito à mão com o CSS real dessas peças, não os componentes Svelte.
- **Telas**: prints do modo navegador (`npm run dev`, 720 × 636, escala 2, dados de exemplo) de cada tela
  no Hextec e duas no Voltagem.
- **Guia escrito**: tom dos textos, regras de cor, texto e alinhamento (as deste [ui.md](ui.md)),
  ícones e o que o design não pode mudar (nada de nota ou MMR, nada que aja pelo jogador, regras do
  overlay, nomes de outros jogadores, créditos, marca de outros apps).

## Do design para o app

- **Cor, fonte, canto, degradê**: mudança no tema. O Hextec e o Voltagem moram no
  [lobby-companion-themes](https://github.com/nickmaglowsch/lobby-companion-themes) (`themes/hextec.json`,
  `themes/voltagem.json`) e o app baixa a versão nova sozinho.
- **Algo que o tema ainda não tem**: campo novo em `src/lib/theme/schema.ts`, com o padrão igual ao
  visual de hoje, numa versão do app; só depois o tema pode usar.
- **Estrutura de uma tela** (o que aparece, em que ordem): código em `src/lib/views/`, em PR, seguindo o
  [ui.md](ui.md).

## Manter em dia

O design system **não se atualiza sozinho**. Foi montado de `main@4aba807` e dos temas oficiais em
`lobby-companion-themes@ba395b9` (2026-12-02). Quando mudar um tema oficial, uma peça comum
(`src/routes/+page.svelte`, `Gauge.svelte`, `GapBars.svelte`) ou uma tela, peça ao Claude para refazer
os arquivos que mudaram e publicar uma versão nova do artefato (slug
`468a43a3-b3c2-4e13-89e6-c77602977b16`, tipo Design System).

O **site** (`site/`) também segue o design system: `site/assets/lc.css` tem os tokens do Hextec e a
cópia das peças comuns. Mudou o Hextec ou uma peça comum, mude o `lc.css` junto. Os prints das telas saem do `node .github/scripts/site-shots.mjs`, e a seção
"Experimente um tema da loja" do site veste os temas da loja com as mesmas variáveis do app.
