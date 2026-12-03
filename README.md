# Lobby Companion

Companion **leve** de League of Legends para a **seleção de campeões**, com dados do [lolalytics](https://lolalytics.com).
**[Site e download](https://nickmaglowsch.github.io/lobby-companion/)** · [Última versão (Windows)](https://github.com/nickmaglowsch/lobby-companion/releases/latest/download/LobbyCompanion-setup.exe)

Quando você trava o campeão, ele importa para o cliente:

- a **página de runas** (a mais jogada, a de maior win rate ou a **sua**, se você salvou uma para o campeão);
- os **feitiços de invocador** (mantendo o Flash na tecla que você usa);
- um **conjunto de itens** com o **win rate de cada item no título do bloco** (aparece na loja dentro da partida):
  `Início · WR 51,8%`, `Botas · WR 55,4% / 51,7%`, `1º item · WR 53,3% / 53,1%`… até o 5º item.

A janela mostra o build completo: runas, feitiços, ordem de habilidades, inícios, botas e uma tabela de itens por posição (1º, 2º, 3º…) com WR, pick rate e partidas. Trocar a runa, a lane ou um filtro na janela já atualiza o cliente.

- **Confronto:** escolha o campeão do outro lado (retrato do time inimigo ou busca) para ver e importar runas, feitiços e itens daquele confronto (dados globais do lolalytics, amostra menor).
- **Sugestão de bans:** pelos campeões escolhidos ou declarados do seu time, os inimigos que mais derrubam o win rate de vocês, com o motivo de cada um; antes de alguém declarar, pela força geral na sua lane (tier list). **Na sua vez de banir, clicar numa sugestão bane esse campeão no cliente** (marca e trava; só com o seu clique).
- **Sugestão de pick:** para a sua posição, entre os campeões do seu pool (maestria) ou da tier list, somando força na lane, counter contra os inimigos visíveis e sinergia com os aliados. Clicar numa sugestão **seleciona o campeão no cliente, sem travar**, e mostra o build; travar é sempre com você.
- **Métrica das sugestões:** **WPA** (padrão, *win probability added*: quanto a escolha muda a chance de vitória em relação ao campeão típico da lane, ou à vaga sem o banido, no draft atual) ou **WR** (pontos de win rate acima da média, a conta original). Vale também para os itens: em WPA, cada item mostra quanto ganha a mais (ou a menos) que o item típico daquela posição da build, inclusive no título dos blocos da loja, e os situacionais são escolhidos por ele. Dá para trocar no botão **WPA | WR** ao lado dos bans, dos picks e dos itens, durante a seleção.
- **Build mais completo:** núcleo de 3 itens, primeira volta e situacionais (também no conjunto de itens), habilidades até o 6/10, WR das runas alternativas, tendência de WR e perfil de dano.
- **Runas próprias (OTP):** quantas páginas quiser por campeão, cada uma com um nome. No cartão de runas, *+ Nova página* abre um editor na própria janela, que funciona **até sem o cliente do League aberto** (o app guarda uma cópia dos dados das runas da última vez que achou o cliente); *Copiar do cliente* pega a página atual do cliente com o nome que ela tem lá. Todas aparecem pelo nome ao lado de Mais jogada e Maior WR; a escolhida vai para o cliente, com o que cada runa diferente da mais jogada muda em pontos de WR (e a amostra). Fica guardada em `rune-pages.json`, na pasta de configuração do app; dá para editar (runas e nome) ou apagar no cartão de runas, e apagar nas configurações.
- **Composição:** tipo de dano dos dois times e destaque dos itens de armadura/resistência mágica do seu build quando o inimigo concentra um tipo.
- **ARAM e ARAM: Desordem:** o app reconhece o modo da sala (ou você escolhe no seletor). No ARAM, runas, feitiços e itens vêm das partidas de ARAM, e os campeões do banco aparecem com o WR deles. No Desordem, mostra também as **melhores cartas para o seu campeão**, por raridade, com combos e o que evitar, na janela e no overlay (com a tecla do placar). As cartas são ordenadas por combos, popularidade e **pela sua build** (um Kog'Maw de AP e um de velocidade de ataque recebem listas diferentes; na partida, os itens que você compra mudam a ordem), **sem win rate** (a Riot não permite para augments), com dados abertos do [arammayhem.com](https://arammayhem.com/data/) (CC BY 4.0). Opcional e desligado por padrão: o overlay lê na tela o nome das cartas oferecidas e marca a ordem entre elas (a leitura é feita no seu PC, sem salvar nem enviar nada; a Riot não tem regra publicada sobre isso). O app só mostra: trocar de campeão e escolher carta é com você.
- **Idiomas:** a janela, a bandeja e o que vai para o cliente (nome da página de runas, títulos dos blocos do conjunto de itens) seguem **o idioma do cliente do League** sozinhos, em todos os 28 que ele oferece (português, inglês, espanhol, francês, alemão, italiano, polonês, romeno, grego, húngaro, tcheco, russo, turco, japonês, coreano, chinês simplificado e tradicional, tailandês, vietnamita, indonésio e árabe, com as variantes regionais). Dá para fixar um em ⚙ → *Idioma*. Sem o cliente aberto, vale o último idioma visto; na primeira vez, o do sistema (senão inglês). Nomes de campeões, itens e runas vêm do próprio cliente.

- **Overlay na partida** (opcional): próximo item, timer de inibidor, CS por minuto e, com o Tab, diferença de ouro em itens por rota e o gráfico dos times. Em tela cheia janela nenhuma aparece por cima do jogo, então, com o overlay ligado, o app troca para "Sem bordas" antes da partida.
- **Você × outro elo, ao vivo** (no overlay, dá para desligar): embaixo do CS por minuto, o seu CS, abates + assistências e mortes contra a média do seu campeão na sua rota, **no mesmo minuto**, no próximo elo ou no que você escolher. A partir dos 5 minutos, só no Summoner's Rift; fica colorido só o que foge da variação normal entre partidas. É uma média fixa do lolalytics: sem nota, sem elo estimado.
- **Timer dos feitiços inimigos** (opcional, **desligado por padrão**): com o Tab segurado, Alt+clique no feitiço de um inimigo começa a contagem e copia "Ahri Flash ~14:32" para você colar no chat. Marcado à mão, com a recarga base; nunca ultimates. A Riot não aprovou este recurso: use por sua conta e risco.
- **Scout dos dois times** (no overlay, dá para desligar): na tela de carregamento e com o Tab segurado, uma janelinha com o elo solo e flex de cada inimigo e de cada aliado, a sequência de vitórias ou derrotas, quanto joga com o campeão e se está fora da rota. Só no Summoner's Rift, lido do seu cliente, sem nomes e sem salvar nem enviar nada. Quem o jogo esconde (modo streamer) e perfis privados não aparecem. Opcional, **desligado por padrão**: o WR da temporada pelo [OP.GG](https://op.gg), que manda a ele o Riot ID dos jogadores que o jogo mostra.
- **Tela inicial:** o seu elo na solo e na flex com a **evolução** num gráfico com um ponto por ranqueada (o PdL que o cliente avisa no fim de cada uma), cada bolinha na cor do elo e o eixo com os nomes curtos (E2, P4…) (o app guarda cada mudança de PdL a partir de quando você instala, porque o cliente só diz o elo de agora; com o OP.GG ligado, a solo ganha também os registros que o OP.GG guardou de antes, só dos momentos em que o perfil foi atualizado lá, e as duas filas o pico da temporada e o fim e o pico de cada temporada passada). Um clique no gráfico abre a **tela do elo**: a temporada inteira no eixo do tempo (trechos sem registro tracejados, ou um ponto por registro) e as temporadas passadas, com elo final, pico e partidas. As suas últimas ranqueadas **contra o próximo elo** (no Ouro, contra a Platina: a média do lolalytics nos mesmos campeões e rotas, com margem de erro) e o histórico, que vai além das 20 partidas do cliente.
- **Tier list:** os campeões de cada lane (e do ARAM) no elo que você escolher, com a faixa (S+ a D−), o WR e a diferença para a média, pick, ban, quanto o campeão joga na lane e a amostra. Dá para ordenar por qualquer coluna e filtrar pelo nome; clicar mostra o build. Faixas e ordem são do lolalytics.
- **Fim de partida:** a janela abre sozinha na análise (dá para desligar). A aba **Desempenho** compara você com o campeão na rota no elo que você escolher (do Ferro ao Desafiante; o padrão é o próximo), em combate e farm: o seu CS a cada minuto contra a média do elo, o CS de cada fase (rotas, meio e fim de jogo) e um texto do que foi bem e do que foi mal. Nas outras abas: o que dava para melhorar e o que foi bem, os seus números contra o próximo elo, o oponente de rota e a sua média, a chance de vitória ao longo do tempo, as viradas, as suas mortes, o placar, as estatísticas e os gráficos de ouro, CS e nível dos dez (só campeões, sem nomes). Só estatística, sem IA, sem nota. Clicar numa partida do histórico abre a mesma análise.
- **Temas:** troque o visual do app inteiro, janela e overlay: cores, formas, textos, formatos (menu em cima ou ao lado, tier list em tabela, cartões ou faixas…), posição e estilo das janelinhas do overlay e janelinhas próprias. O **estúdio** (botão da paleta) mostra 20 telas ao vivo enquanto você edita. Dá para pedir o tema a **qualquer IA** (o app monta as instruções) ou usar a [skill](skills/lobby-companion-theme/SKILL.md), e compartilhar por um código ou arquivo. A **loja** (no estúdio) mostra os temas de outros jogadores, publicados por pull request no repositório [lobby-companion-themes](https://github.com/nickmaglowsch/lobby-companion-themes) ([galeria](https://nickmaglowsch.github.io/lobby-companion-themes/)). Vem com o padrão e com o **Voltagem**, inspirado no blitz.gg (sem afiliação). Tema não usa a internet e não liga recurso nenhum; ilegível, volta ao padrão pela bandeja.
- **Timers da selva do próprio jogo:** uma caixa nas configurações liga e desliga a opção do League, com o cliente aberto e fora de partida.

A janela abre sozinha na seleção de campeões e **fecha quando a partida começa**, e volta no fim dela com a análise; fora disso, só um ícone na bandeja e o overlay, se ligado.

> Não afiliado à Riot Games nem ao lolalytics. O lolalytics não tem API pública: o app usa o mesmo endpoint JSON que o site usa, com cache de 6 h e no máximo uma requisição por segundo, e sempre linka a página original.

**[Code signing policy](CODE_SIGNING_POLICY.md)** · Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) (em andamento: veja [docs/SIGNING.md](docs/SIGNING.md)). Privacidade: o app só fala com o cliente do League no seu computador, com o lolalytics (campeão, lane, elo e filtros; nada pessoal; na partida, uma consulta para a comparação ao vivo), com o arammayhem.com (só no ARAM: Desordem; dois arquivos iguais para todos, nada pessoal), com o OP.GG (só se você ligar; Riot ID e região dos jogadores que o jogo mostra) e com o GitHub, para saber se há versão nova (pode desligar nas configurações).

## Instalar e usar

1. Baixe o instalador em *Releases* (ou compile, abaixo) e abra o app. Prefira o **`.msi`** quando houver versão assinada: é ele que o Smart App Control aceita.
2. Abra o cliente do League. O ponto verde no topo indica que o app achou o cliente.
3. Entre numa fila. Na seleção de campeões, trave o campeão: runas, feitiços e itens entram sozinhos.
4. Fora da seleção, use a busca (no topo, ou Ctrl+K) para ver o build de qualquer campeão/lane: ela mostra a foto de cada um, ignora acentos e pontuação ("kaisa") e aceita iniciais ("mf", "j4").
5. **Atualizações** (a partir da 0.4.0): quando sai versão nova, aparece um aviso no topo da janela e no menu do ícone da bandeja. **Atualizar agora** baixa o instalador, confere a assinatura do atualizador e instala; o app fecha e abre de novo sozinho. Nada é instalado sem o clique. Da 0.3.x para a 0.4.0 a instalação é manual (as versões antigas não têm o atualizador).

Configurações (na própria janela, ⚙, por seção, com o overlay em cartões): **idioma** (automático, pelo cliente, ou um fixo), **layout** (Por fase, padrão: a janela mostra só a etapa da seleção, bans → escolha → build; Grade: três colunas; Abas; Clássico: a lista completa com rolagem), elo (padrão **Esmeralda+**), região (padrão **global**), período (patch atual / 7 / 30 dias), o que importar, amostra mínima por item, métrica dos bans, picks e itens (WPA ou WR), tecla do Flash, substituir a página atual quando não houver espaço para uma nova.

O app **nunca** trava campeão, aceita fila, age sozinho nem mostra ou guarda nomes de outros jogadores (o scout usa o identificador interno dos jogadores da partida que o jogo mostra, só depois da seleção e só na memória; o Riot ID deles só é lido se você ligar o OP.GG). O único ban é o que você clica na sua vez, e ele só marca um campeão (sem travar) quando você clica numa sugestão de pick. Ele só escreve em:
`/lol-perks/v1/pages`, `/lol-perks/v1/currentpage`, `/lol-item-sets/v1/item-sets/{id}/sets`, `/lol-champ-select/v1/session/my-selection` e, para o ban no clique, `/lol-champ-select/v1/session/actions/{id}` (só a sua ação de ban em andamento e, na pré-seleção, a sua escolha ainda aberta, sem travar).
A página de runas criada se chama `LC: <Campeão> <Lane>` (`LC: <Campeão> <nome da página>` quando é uma página sua; a lane no idioma do app); o conjunto de itens, `LC: …`. O idioma do cliente é lido com um GET (`/riotclient/region-locale`). Salvar a sua página só lê a página atual do cliente. Os seus conjuntos e páginas ficam intactos.

## Desenvolvimento

Pré-requisitos (Windows): [Rust](https://rustup.rs), Visual Studio Build Tools com "Desenvolvimento para desktop com C++", Node 20+.

```bash
npm install
npm run tauri dev        # app com recarga
npm run dev              # só a interface no navegador, com dados sintéticos (?lang=ja_JP etc. para cada idioma)
npm run tauri build      # instalador NSIS em src-tauri/target/release/bundle/
```

**Versões:** cada merge na `main` gera e publica uma versão nova sozinho (`.github/workflows/auto-release.yml`): sobe o último número (label `minor` ou `major` no PR sobe os outros), cria a tag (a versão nova fica só na tag; a `main` exige o CI verde e os PRs entram por auto-merge), roda os testes, gera o instalador e publica a release com o SHA-256; o app avisa os usuários. Mudanças só no site, na documentação ou nos workflows não geram versão.

**Design:** o [design system do app](https://claude.ai/artifact/9iDRx74LCCTR1uF2usvXb3#components) (tokens dos temas Hextec e Voltagem, componentes e telas) fica no Claude, aberto para leitura e editado pelos mantenedores; veja [docs/design-system.md](docs/design-system.md). Regras de interface para telas novas: [docs/ui.md](docs/ui.md).

Diagnóstico pelo terminal (sem abrir janela):

```bash
cd src-tauri
cargo run -- --diag                 # cliente: porta, fase, idioma, inventário de runas, seleção atual
cargo run -- --lola chogath jungle  # build do lolalytics resumido
cargo test
```

Estrutura:

| Caminho | O quê |
|---|---|
| `src-tauri/src/lcu/` | credenciais (lockfile), cliente HTTP com lista de escritas permitidas, WebSocket (WAMP) |
| `src-tauri/src/lola/` | cliente do lolalytics (cache, ritmo) e parser do `build-full` |
| `src-tauri/src/import/` | runas, conjunto de itens, feitiços |
| `src-tauri/src/own_runes.rs` | páginas de runas próprias (`rune-pages.json`) |
| `src-tauri/src/champselect.rs` | leitura da seleção (só o próprio jogador) |
| `src-tauri/src/app.rs` | estado e laço de eventos |
| `src-tauri/src/i18n.rs`, `src-tauri/locales/` | idioma (detecção, mapeamento dos locales) e textos do backend |
| `src/lib/i18n/` | textos e formatação de números da janela, um JSON por idioma |
| `src/` | interface (SvelteKit + TypeScript) |

## Licença

MIT. League of Legends é marca da Riot Games, Inc. Dados de builds: lolalytics.com. Temporada no scout (opcional): OP.GG.
