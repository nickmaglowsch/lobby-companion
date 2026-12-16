# Lobby Companion

Companion **leve** de League of Legends para Windows: builds do [lolalytics](https://lolalytics.com) na seleção de campeões, overlay na partida e análise depois dela.

**[Site e download](https://nickmaglowsch.github.io/lobby-companion/)** · [Última versão](https://github.com/nickmaglowsch/lobby-companion/releases/latest/download/LobbyCompanion-setup.exe)

## O que faz

**Na seleção de campeões**
- Quando você trava o campeão, importa para o cliente a **página de runas**, os **feitiços** (o Flash fica na tecla que você usa) e um **conjunto de itens** com o WR (ou WPA) de cada bloco no título.
- Build completo na janela: runas, habilidades, inícios, botas, núcleo de 3 itens, itens por posição e situacionais. Quando o campeão tem mais de uma build viável, dá para escolher qual importar.
- **Confronto** contra um campeão escolhido, **composição** de dano dos dois times e **runas próprias**: várias páginas com nome por campeão, montadas na janela até sem o cliente aberto.
- **Sugestão de bans e de picks** pelo seu time, pelos inimigos visíveis e pelo seu pool, em **WPA** (quanto muda a chance de vitória) ou **WR**. Clicar num ban bane, só na sua vez. Clicar num pick seleciona o campeão **sem travar**.
- **Seu plano**: o que as suas partidas guardadas na mesma rota dizem para não repetir, como regras curtas (o hábito que mais se repete, a janela de tempo em que você mais morre cedo, onde, como e por que você mais morre, e o hábito que você já corrigiu). Só estatística das suas partidas; dá para desligar.
- **ARAM e ARAM: Desordem**: o modo da sala é reconhecido sozinho. No Desordem, as melhores cartas para o seu campeão e a sua build, sem win rate, com dados do [arammayhem.com](https://arammayhem.com/data/) (CC BY 4.0).

**Na partida** (overlay opcional, só com a API oficial do jogo)
- A sua regra da vez no começo da partida (também na janela, na tela de carregamento) e, com ouro parado no bolso há 2 minutos, um lembrete de voltar e gastar, sempre num momento calmo.
- Próximo item do build, próxima habilidade, CS por minuto, suas estatísticas, você contra o oponente da rota e aviso de berloque.
- Volta de inibidores, dragão e Barão.
- Comparação ao vivo com a média do seu campeão em outro elo, no mesmo minuto.
- Com o Tab: diferença de ouro em itens por rota, gráfico dos times e o **scout** dos dois times (elo, sequência, jogos com o campeão). Quem o jogo esconde não aparece.
- **Widgets de navegador**: até 8 páginas da web que você escolher, por cima do jogo.
- Desligados por padrão: o timer dos feitiços inimigos, marcado à mão com Alt+clique (a Riot não aprovou este recurso: use por sua conta e risco), e o WR da temporada pelo [OP.GG](https://op.gg).
- **Dicas de macro com o seu agente de IA** (MCP, opcional): o seu Claude (ou outro agente com MCP) recebe os dados da partida que você já vê, sem nomes, e é chamado nos momentos importantes (dragão e Barão para nascer, placas caindo, torre, inibidor, objetivo). Ele destaca a decisão e dá opções, nunca uma ordem. Veja [como ligar](#dicas-de-macro-com-o-seu-agente-de-ia-mcp).
- Em tela cheia nenhuma janela aparece por cima do jogo. Por isso, com o overlay ligado, o app troca o jogo para "Sem bordas" antes da partida.

**Fora da partida**
- **Tela inicial**: a próxima partida com **um foco** (a sua regra da vez e em quantas partidas você a cumpriu), elo na solo e na flex com a evolução partida a partida, temporadas passadas e as suas ranqueadas contra a média do próximo elo. Uma **regra de parada** opcional (derrotas na sessão ou horário), desligada por padrão, que só avisa: nunca impede de jogar.
- **Fim de partida**: a janela abre na análise, com o desempenho contra o elo escolhido, chance de vitória ao longo do tempo, mortes com a causa de cada uma (em desvantagem, antes de objetivo, primeira na luta, avançado demais, ouro sem gastar, vingança), placar e gráficos, **um foco** para a próxima partida (o ponto que mais custou, como regra do que fazer e quando) e se você cumpriu a regra que levou para esta, em que fase ela foi perdida, objetivos e lutas sem você e os momentos para rever no replay. Só estatística: sem IA e sem nota.
- **Progresso**: pilares para focar, metas e conquistas das suas últimas partidas.
- **Tier list** por lane e elo, com busca e ordenação.
- **Temas** para a janela e o overlay, com um estúdio de prévias ao vivo, uma [skill](skills/lobby-companion-theme/SKILL.md) para pedir o tema a uma IA e a [loja da comunidade](https://nickmaglowsch.github.io/lobby-companion-themes/).
- A caixa da opção do jogo "mostrar todos os timers no minimapa", nas configurações.

A janela abre sozinha na seleção e no fim da partida. O X só a esconde na bandeja. Ela segue o idioma do cliente, em todos os 28 que ele oferece; dá para fixar um nas configurações.

## O que ele nunca faz

- **Nunca age por você**: não trava campeão, não aceita fila nem escolhe carta. No cliente, ele só escreve:
  - runas (`/lol-perks/v1/pages`, `/currentpage`);
  - conjuntos de itens (`/lol-item-sets/…`);
  - feitiços (`/lol-champ-select/v1/session/my-selection`);
  - o ban e a pré-seleção no seu clique (`/lol-champ-select/v1/session/actions/{id}`, nunca travando o pick);
  - a opção dos timers da selva (`/lol-game-settings/…`).

  A lista está congelada num teste (`WRITE_ALLOW` em `src-tauri/src/lcu/mod.rs`).
- **Só mexe no que é dele**: o que ele cria leva `LC:` no nome, e os seus conjuntos e páginas ficam intactos.
- **Não injeta nada no jogo**, não lê a memória dele e não manda tecla nem clique.
- **Não guarda nem mostra nomes de outros jogadores**, a não ser os que o jogo já mostra, e esses ficam só na memória.
- **Não dá nota, ranking nem elo estimado.**

**Privacidade:** o app fala com o cliente do League no seu PC e com estes serviços:
- o lolalytics: campeão, lane, elo e filtros, nada pessoal, com cache de 6 h e no máximo 1 requisição por segundo;
- o arammayhem.com: só no Desordem;
- o OP.GG: só se você ligar, com o Riot ID dos jogadores que o jogo mostra;
- o GitHub: para saber se há versão nova, e dá para desligar.
- o seu agente de IA: só se você configurar o MCP, com os dados da partida sem nomes de jogadores.

Detalhes na [política](CODE_SIGNING_POLICY.md).

> Não afiliado à Riot Games, ao lolalytics nem ao OP.GG. O lolalytics não tem API pública: o app usa o mesmo JSON que o site e sempre linka a página original.

## Instalar

1. Baixe o instalador pelo [site](https://nickmaglowsch.github.io/lobby-companion/) ou em *Releases*. Quando houver o `.msi` assinado, prefira ele: é o que o Smart App Control aceita.
2. Abra o cliente do League. O ícone no topo da janela fica colorido quando o app acha o cliente.
3. Entre numa fila e trave o campeão: runas, feitiços e itens entram sozinhos. Fora da seleção, a busca (Ctrl+K) mostra o build de qualquer campeão.

Quando sai versão nova, aparece um aviso na janela e na bandeja. Nada é instalado sem o seu clique.

## Dicas de macro com o seu agente de IA (MCP)

O executável também é um servidor [MCP](https://modelcontextprotocol.io) por stdio (`lobby-companion --mcp`). Ele lê só a API oficial da partida (`127.0.0.1:2999`), tira os nomes dos jogadores e não escreve nada. A janela do app não precisa estar aberta.

No Claude Desktop, em `claude_desktop_config.json`. O caminho é o do instalador `.exe`; troque `<você>` pelo seu usuário do Windows. Com o `.msi`, o app fica em `C:\Program Files\Lobby Companion\lobby-companion.exe`:

```json
{
  "mcpServers": {
    "lobby-companion": {
      "command": "C:\\Users\\<você>\\AppData\\Local\\Lobby Companion\\lobby-companion.exe",
      "args": ["--mcp"]
    }
  }
}
```

No Claude Code: `claude mcp add lobby-companion -- "C:\Users\<você>\AppData\Local\Lobby Companion\lobby-companion.exe" --mcp`.

Alguns agentes cortam uma chamada de ferramenta em 60 s (o Claude Desktop, por exemplo): por isso a espera padrão é de 50 s, e o agente chama de novo.

Na partida, use o prompt **`macro_coach`** do servidor (no Claude Code, `/mcp__lobby-companion__macro_coach português`). O agente chama a ferramenta `wait_for_moment` em laço. Ela segura a resposta até o próximo momento importante e devolve o momento junto com o estado da partida. A cada momento, o agente responde em até 3 linhas: qual decisão está na mesa e 2 ou 3 opções. A ferramenta `game_state` devolve o estado na hora.

- **Momentos fixos** (Summoner's Rift, regras do patch 26.1): 1:30, 3:15, 4:00 (dragão às 5:00), 7:00 (Vastilarvas às 8:00), 13:00 e 14:00 (placas), 19:00 (Barão às 20:00), 25:00 e 30:00.
- **Acontecimentos**: dragão, Barão e Arauto abatidos, torre e inibidor caídos, ace, e 1 minuto antes do dragão e do Barão voltarem.

**Configurar o prompt e os gatilhos.** `lobby-companion --mcp-config > mcp.json` gera o arquivo padrão. Mude o que quiser e salve como `%LOCALAPPDATA%\dev.nickmaglowsch.lobbycompanion\mcp.json`, ou aponte para ele com `--mcp --config <arquivo>`. Campo que faltar fica no padrão. O arquivo pode estar em UTF-8 ou UTF-16 (o `>` do PowerShell grava assim). A regra da Riot (apontar a decisão e dar opções, nunca uma ordem) vai sempre junto e não sai pelo arquivo.

| Campo | O que é |
|---|---|
| `prompt` | Texto do prompt `macro_coach`; `{language}` vira o idioma pedido. |
| `instructions` | Instruções que o agente recebe ao conectar. |
| `moments` | Momentos fixos: `{"id": "dragao", "at": "4:00", "about": "o que dizer ao agente"}` (`at` em m:ss ou minutos; `id` opcional). Lista vazia = nenhum. |
| `anyMap` | `true` para os momentos fixos valerem fora do Summoner's Rift. |
| `events` | Acontecimentos que chamam o agente: `dragon`, `baron`, `herald`, `inhibitor`, `turret`, `ace`, `respawn`. Lista vazia = nenhum. |
| `respawnLeadSeconds` | Quanto antes da volta do dragão e do Barão avisar (60, máximo 240). |
| `graceSeconds` | Momento que passou há mais que isso não é avisado (45, de 5 a 600). |
| `waitSeconds` | Espera do `wait_for_moment` quando o agente não diz (50, máximo 600). |

Para só trocar os tempos sem arquivo: `--mcp --momentos 1:30,4:00,14,20` (m:ss ou minutos; valem em qualquer mapa). Se o arquivo tiver erro, o servidor usa o padrão e avisa o agente, que repassa o aviso a você.
- **O que o agente recebe**: relógio; o seu campeão, ouro, itens, KDA e CS; os aliados e os inimigos (campeão, rota, nível, itens, ouro em itens, morto e em quanto volta); dragões e Barões abatidos, timers, torres perdidas e inibidores caídos. Nada de nomes, Riot IDs, recarga de feitiço ou ultimate inimigo, nota ou elo estimado.
- Os dados da partida vão para o provedor do seu agente. A Riot não aprova "apps that dictate player decisions", mas permite destacar decisões e oferecer opções. Por isso o prompt pede opções, nunca uma ordem.

## Desenvolvimento

Pré-requisitos (Windows): [Rust](https://rustup.rs), Visual Studio Build Tools com "Desenvolvimento para desktop com C++", Node 22.

```bash
npm install
npm run tauri dev     # app com recarga
npm run dev           # só a interface no navegador, com dados de exemplo
npm test              # testes da interface
cd src-tauri && cargo test
```

- **Regras do projeto, comandos de diagnóstico e o mapa de cada área**: [CLAUDE.md](CLAUDE.md) e [`.claude/rules/`](.claude/rules/).
- **Como abrir um PR**: [CONTRIBUTING.md](CONTRIBUTING.md).
- **Interface**: [docs/ui.md](docs/ui.md) e o [design system](docs/design-system.md).
- **Versões**: cada merge na `main` publica uma versão nova sozinho (`auto-release.yml`). Não troque a versão à mão.

**[Code signing policy](CODE_SIGNING_POLICY.md)** · Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/). Em andamento: veja [docs/SIGNING.md](docs/SIGNING.md).

## Licença

MIT. League of Legends é marca da Riot Games, Inc. Dados de builds: lolalytics.com. Cartas do Desordem: arammayhem.com (CC BY 4.0). Temporada no scout (opcional): OP.GG.
