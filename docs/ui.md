# Interface: princípios

Valem para toda tela nova e para toda tela que um PR mexer. A referência é a de apps de estatística de
jogo, como o Blitz: só a **estrutura e as formas**, nunca nome, logo, arte ou texto de ninguém. Cores,
fontes e cantos são do tema (`src/lib/theme/`); estas regras são do app e valem em qualquer tema.
Tokens, peças e telas para quem desenha estão no [design system](design-system.md).

## Peças prontas

Ficam em `src/routes/+page.svelte` (camada `app`, o tema pode mudar). Use-as antes de criar outra igual.

| Peça | Para quê |
| --- | --- |
| `.lc-card` | Um bloco de um assunto só: fundo, borda, canto e sombra do tema. O recuo interno é do componente (10–12 px). |
| `.lc-seg` | Escolher uma entre poucas opções (filtros, abas pequenas, páginas de runas). A escolhida tem `.on` ou `aria-pressed="true"`. |
| `.lc-stats` | Faixa de números: valor grande em negrito (`<b>`, com `.up`/`.down` se for bom ou ruim) e o rótulo pequeno embaixo (`<span>`), com divisórias. |
| `.lc-label` | Rótulo pequeno em caixa alta em cima de um bloco, quando um `h2` seria demais. |
| `button.primary` | A ação principal da tela (uma só). |
| `button.link` | Ação secundária em texto. |
| `.muted`, `.up`, `.down` | Texto secundário, bom, ruim. |

## Hierarquia

- Um título (`h2`, com as variáveis do tema) por bloco. Números que importam ficam grandes e em negrito, e o
  rótulo deles fica pequeno e apagado embaixo (`.lc-stats`), não na mesma linha.
- Texto secundário em `--muted`. No máximo três tamanhos de texto num bloco.
- O mais importante fica em cima e à esquerda; detalhes vão para o `title` (dica do mouse).
- Na análise da partida, o resumo abre com o que se leva dela, nesta ordem: a regra que você levou (cumpriu ✓ ou
  não ✗), o foco para a próxima e uma linha com onde a partida foi perdida. O resto do "porquê" (momentos para
  rever, o que foi sem você) fica na linha do tempo, onde clicar num momento marca o gráfico e a lista.
- Regra é **uma só** por partida e aparece onde o jogador está na hora: na inicial ("Próxima partida: um foco",
  `next-rule`), na seleção (`own-rule`), em cima dos times durante a partida (`live-rule`) e uma vez no overlay. Mesmo
  desenho em todas: texto da regra em negrito com o fio `--gold` à esquerda, até 3 linhas, o resto apagado embaixo.
- Aviso sobre o jogador (pausa, regra de parada) é uma linha neutra em `--muted`, nunca vermelho, modal ou bloqueio:
  o app só lembra o que ele decidiu; nada de fechar, esconder ou impedir a fila.

## Agrupar

- O que é do mesmo assunto fica num cartão (`.lc-card`). Não ponha cartão dentro de cartão.
- Entre blocos, espaço; linha só entre colunas ou entre itens de uma lista.

## Alinhar

- **Bordas de fora na mesma linha.** Numa coluna, título, cartões e lista começam e terminam juntos. Se a
  lista rola, o que fica em cima dela reserva o mesmo vão da barra (`overflow: hidden; scrollbar-gutter:
  stable` e o mesmo `padding-inline-end`, como o `.top` da tela inicial).
- **Números numa coluna, à direita**, com `tabular-nums` (já é o padrão do `body`). Texto à esquerda. Nada
  de número colado no fim de um nome, onde cada linha o põe num lugar diferente.
- **Mesmo papel, mesmo tamanho**: ícones de 16–18 px dentro do texto, 26–32 em listas, 38–44 em cartões
  de destaque e 52 no topo da tela. Recuo interno igual em todos os cartões de uma tela.
- Duas colunas paralelas (como os bans) têm título, subtítulo e cartões na mesma altura: reserve a altura
  da linha que pode faltar (`min-height`) em vez de deixar uma coluna subir.

## Espaço e texto

- Espaçamentos em passos pares (2, 4, 6, 8, 10, 12, 14, 16…); entre cartões, multiplicados por `--gap`.
- Tamanho de texto só pela escala (`var(--t-2xs)` … `var(--t-3xl)`), nunca em px.
- Nada de quebra de linha feia: linha que pode passar do espaço ganha `white-space: nowrap`, `overflow:
  hidden; text-overflow: ellipsis` e o texto inteiro no `title`. Botões não quebram.
- Uma fileira de botões que não cabe vira outra coisa (segmentado em duas linhas cheias, ícones com
  `aria-label`), e não uma fileira que quebra com um botão sozinho embaixo.
- A barra do topo se aperta sozinha (`TopBar`, `data-fit`): a busca encolhe até 100 px e depois vira só
  a lupa (o campo abre por cima do menu), as abas ficam mais justas e, por fim, as que não são a atual
  ficam só com o ícone (nome na dica). Aba ou peça nova na barra entra na conta sem mais nada; confira
  com os botões da janela (`?janela=1`).

## Controles

- Escolha entre poucas opções: `.lc-seg`. Ação principal: `button.primary`, uma por tela. Ações pequenas e
  repetidas (editar, apagar): ícone com `aria-label` e `title`.
- Tudo que se clica é `<button>` (ou link), tem hover e foco de teclado (o foco já é global). Clicar num
  campeão de sugestão segue as regras do CLAUDE.md (só pré-seleção e ban no clique, nunca travar).

## Cor

- Só as variáveis do tema, nunca cor fixa. `--good`/`--bad` só para bom/ruim, `--gold` para o que está
  escolhido ou é clicável.
- A cor nunca é a única pista: vem com sinal (+/−), marca (✓/✗) ou texto.

## Gráficos (anéis e barras)

O modelo é o dos cartões do resumo da partida (`SummaryCards.svelte`, `Gauge.svelte`).

- **Trilho translúcido** (`color-mix(in srgb, var(--text) 9–10%, transparent)`), nunca cinza chapado ou
  branco sólido: o fundo e a arte aparecem através.
- **Preenchimento em degradê** da cor a 55% até a cor cheia, pontas arredondadas e um brilho leve
  (`box-shadow`/`drop-shadow` da própria cor a 35–55%). Bom e ruim em `--good`/`--bad`; neutro em
  `color-mix(var(--text) 72%, var(--muted))`.
- **A comparação** (elo, oponente) é um traço fino ou um ponto em `--gold`, com um contorno da cor do
  cartão para não sumir em cima do preenchimento.
- Número grande em negrito no centro do anel, o nome do grupo grande embaixo dele e a comparação apagada
  embaixo do nome. Barras: nome à esquerda, número em negrito à direita, a barra embaixo.
- Cartão com arte do campeão: arte em `opacity` 0,3 no cartão inteiro, apagando para baixo com
  `mask-image`, para o texto ficar sempre sobre a cor do cartão. Tema claro: metade disso.
- O fundo diz o assunto do cartão: só o de combate leva a arte do campeão (que já está no topo da tela);
  economia e mapa levam um desenho nosso (moedas, ward) na cor do assunto (`--card-gold`, `--ally`),
  translúcido e puxado para o canto, com um brilho da mesma cor. O tema troca em `match.cardArt`.

## Estados

Todo bloco que busca dado tem os três: **vazio** (diz o que fazer para aparecer algo), **carregando**
("calculando…", sem pular de lugar quando chega) e **erro** (mensagem em `--bad`).

## Tamanho da janela

- As telas cabem em 720 × 636 sem rolagem horizontal (o layout clássico tem a dele). Colunas de grid
  com `minmax(0, 1fr)`: uma coluna `auto` cresce até o tamanho do conteúdo e empurra a tela para fora.
- Quando sobra conteúdo, rola só a coluna de lista, nunca a tela inteira.

## Antes do PR

No modo navegador (`npm run dev`), com a janela em 720 × 636 e no tamanho do Voltagem (960 × 720):

- [ ] a tela usa as peças prontas em vez de cópias delas;
- [ ] bordas de fora e colunas de números alinhadas (dá para medir com `getBoundingClientRect` no console);
- [ ] nenhum texto quebrando feio nem passando da janela;
- [ ] vazio, carregando e erro conferidos;
- [ ] conferida com o tema principal (`hextec`) e com o `?tema=voltagem`.
