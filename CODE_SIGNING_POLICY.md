# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## What is signed

Only the Windows installer (`.msi`) published in the [Releases](https://github.com/nickmaglowsch/lobby-companion/releases) of this repository, and the application executable inside it (`lobby-companion.exe`).
Every signed file is built by GitHub Actions from the source code in this repository ([`.github/workflows/release.yml`](.github/workflows/release.yml)), on GitHub-hosted runners, without manual steps.
The repository contains no proprietary components; third-party dependencies are open source (Rust crates and npm packages listed in `Cargo.lock` and `package-lock.json`).

## Team roles

| Role | Members |
|---|---|
| Committers and reviewers | [nickmaglowsch](https://github.com/nickmaglowsch) |
| Approvers | [nickmaglowsch](https://github.com/nickmaglowsch) |

Every release signing request is approved manually by an approver in SignPath. All team members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it, with the following exceptions, which are the program's core function:

- **League of Legends client, on the same computer** (`127.0.0.1`): the program reads the champion select session and writes the rune page, summoner spells and item set the user asked it to import and, only when the user clicks a suggestion, the ban or the (not locked in) champion selection. This traffic never leaves the computer.
- **Themes** are files in the program's own settings folder (`themes/`). They cannot use the network, and nothing about them is sent anywhere: the "copy instructions" button only fills the clipboard, and exporting only writes to the Downloads folder. **Theme store**: only when the user opens it (or clicks Publish, which reads the list), the program downloads the list, the pictures and the chosen themes from GitHub Pages (`nickmaglowsch.github.io/lobby-companion-themes`), the same files for every user, with nothing about the user in the request. Publishing a theme copies it to the clipboard and opens GitHub in the browser: the user pastes and sends it with their own account.
- **Team scout** (in-game overlay, on by default, can be turned off): once a Summoner's Rift game is starting, the program asks the League client on the same computer for the rank, recent games and champion mastery of the other players of that game, on both teams, that the game shows (the client gets them from Riot). Their internal ids are kept in memory only while this is read; nothing is saved, and nothing is transferred to anyone else unless the user turns on the OP.GG option below (names are only read for it). Players hidden by the game and private profiles are skipped.
- **OP.GG** (`mcp-api.op.gg`, **off by default**, only if the user turns it on): once a Summoner's Rift game is starting, the program sends the Riot ID (game name and tag) and region of each of those visible players, on both teams except the user, to OP.GG to get their season win rate: at most one request per player per game. Riot IDs are kept in memory only for the request and are never displayed or saved. Players hidden by the game and private profiles are never sent. With the same option on, the home screen also sends the user's own Riot ID and region to OP.GG to read the user's own rank history (`lp_histories`, solo queue), the peak of the current season and the final and peak rank of each past season, at most once every 30 minutes, in a single request; the points and season end dates are saved in the local profile file, like the ranks the program reads from the client.
- **Home screen and post-game analysis**: the program asks the League client on the same computer for the user's own rank, recent games and the details and timeline of those games, and saves the user's own rank history and match results in a file on the local computer (`profile.json`), together with the account's display name, icon and level. Other players in those games appear only as champions; their names and ids are never read or saved, and nothing is transferred to anyone else. To show the average of the next rank, it requests from lolalytics the statistics of the champion played, filtered by lane and rank tier.
- **lolalytics.com** (`a1.lolalytics.com`): when the user locks or searches for a champion, opens the home screen, the tier list or a game's analysis, or plays a Summoner's Rift game with the live comparison on (it is by default, and can be turned off), the program requests that champion's build statistics (for the tier list, those of the lane). The request contains only the champion, lane, rank tier, region and patch filters. No account name, Riot ID, PUUID, email or any other personal or device identifier is sent. Responses are cached locally for 6 hours.
- **arammayhem.com**: only in ARAM: Mayhem, the program downloads two public dataset files (augment pick rates and champion combos, CC BY 4.0), the same for every user. The request carries no champion, account or device information. Files are cached locally for 12 hours.
- **Screen reading (off by default, opt-in)**: in ARAM: Mayhem, the program can read the augment names shown on the game window with the text recognition built into Windows. Only that strip of the screen is captured, it stays in memory and is discarded; nothing is saved or transferred.

The program has no telemetry, analytics, ads or auto-update, and stores its settings and cache only on the local computer.

---

# Política de assinatura de código (pt-BR)

Assinatura de código gratuita fornecida por [SignPath.io](https://about.signpath.io/), certificado da [SignPath Foundation](https://signpath.org/).

Só o instalador `.msi` das *Releases* deste repositório (e o `lobby-companion.exe` dentro dele) é assinado, sempre gerado pelo GitHub Actions a partir deste código, e cada assinatura de release é aprovada manualmente no SignPath. Papéis: [nickmaglowsch](https://github.com/nickmaglowsch) é autor, revisor e aprovador.

**Privacidade:** o programa só se comunica com o cliente do League no próprio computador (`127.0.0.1`), com o lolalytics.com, mandando apenas campeão, lane, elo, região e patch, e com o arammayhem.com (só no ARAM: Desordem), de onde baixa dois arquivos públicos iguais para todos, sem mandar nada. Na tela inicial e no fim de partida, o programa pede ao mesmo cliente o seu elo, o seu histórico e as partidas que você jogou, e guarda a sua evolução e os seus resultados num arquivo no seu computador (com o nome, o ícone e o nível da sua conta); dos outros jogadores só o campeão, nunca nomes ou identificadores. No scout do overlay (ligado por padrão, dá para desligar), com a partida começando, o programa pede ao cliente do League no mesmo computador o elo, as partidas recentes e a maestria dos outros jogadores da partida, dos dois times, que o jogo mostra; os identificadores internos ficam só na memória durante a leitura, nada é salvo. Só se o usuário ligar a opção do OP.GG (desligada por padrão), o Riot ID e a região desses jogadores, menos o usuário, são mandados ao OP.GG para saber o win rate da temporada, no máximo uma vez por jogador por partida; não são mostrados nem salvos, e quem o jogo esconde e perfis privados nunca são mandados. Com a mesma opção ligada, a tela inicial manda ao OP.GG o Riot ID e a região do próprio usuário, no máximo uma vez a cada 30 minutos, para ler a evolução do elo dele na solo, o pico da temporada e o elo final e o pico das temporadas passadas, numa consulta só, que ficam no mesmo arquivo do computador. Fora isso, nenhum nome, Riot ID, PUUID, e-mail ou identificador do computador é enviado a terceiros. Sem telemetria, propaganda ou atualização automática.
