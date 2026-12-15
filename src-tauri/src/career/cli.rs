//! Comandos de terminal da carreira (`--perfil`, `--partida`, `--progresso`, `--plano`): só GET no
//! cliente, nada é gravado.

use super::*;

/// O cliente e a sua conta, para os comandos de terminal (só GET).
async fn cli_account(store: &mut Store) -> Option<(Lcu, &mut profile::Account)> {
    let Some(lcu) = crate::lcu::discover().and_then(|c| Lcu::new(&c).ok()) else {
        println!("cliente: fechado (lockfile não encontrado)");
        return None;
    };
    let me = lcu
        .get("/lol-summoner/v1/current-summoner")
        .await
        .unwrap_or_default();
    let Some(a) = store.log_in(&me) else {
        println!("conta: não lida");
        return None;
    };
    Some((lcu, a))
}

/// `--progresso`: os fatos das suas 20 últimas partidas do Rift e o progresso que sairia deles,
/// com o foco que o app sugeriria. Só GET; nada é gravado.
pub async fn progress_cli() {
    let mut store = Store::default();
    let Some((lcu, a)) = cli_account(&mut store).await else {
        return;
    };
    let lines = profile::parse_history(&lcu.get(HISTORY).await.unwrap_or_default());
    for line in lines.into_iter().filter(Line::counts_with_lane) {
        let Some(game) = fetch(&lcu, line.id).await else {
            println!("{}: o cliente não respondeu", line.id);
            continue;
        };
        let Some(i) = game.find(line.pid, line.team, line.champion) else {
            continue;
        };
        let full = Line::from_game(&game, i);
        println!(
            "{} {} {}: {:?}",
            line.id,
            line.lane,
            if line.win { "vitória" } else { "derrota" },
            full.facts()
        );
        a.merge(full);
    }
    let catalog = crate::achievements::current();
    let (mut p, _) = progress::compute(&a.games, &a.focus, None, now(), &catalog);
    if p.games >= AUTO_FOCUS {
        a.focus = vec![FocusChoice {
            pillar: p.suggested,
            since: now() - 7 * 86_400_000,
            suggested: true,
            lane: progress::main_lane(&a.games),
        }];
        p = progress::compute(&a.games, &a.focus, None, now(), &catalog).0;
        println!(
            "(foco de exemplo: {:?} valendo desde 7 dias atrás)",
            p.suggested
        );
    }
    println!("{p:#?}");
}

/// `--plano [rota] [campeão]`: o "Seu plano" (`history.rs`) das partidas guardadas no
/// `profile.json` da última conta vista, para a rota (sem ela, a mais jogada nas 20 últimas do Rift)
/// e o campeão (id; 0 = nenhum). Só lê o arquivo: nada vai ao cliente e nada é gravado. Sem nomes.
pub fn plan_cli(lane: Option<String>, champion: i64) {
    let path = std::env::var_os("APPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("dev.nickmaglowsch.lobbycompanion")
        .join("profile.json");
    let Some(store) = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Store>(&b).ok())
    else {
        return println!("profile.json: ausente ou ilegível");
    };
    let Some(a) = store.current() else {
        return println!("conta: nenhuma guardada");
    };
    let rift = a.games.iter().filter(|g| g.counts_with_lane());
    let with_deaths = rift
        .clone()
        .filter(|g| g.facts().is_some_and(|f| f.deaths_log.is_some()))
        .count();
    let with_tags = rift
        .clone()
        .filter(|g| g.facts().is_some_and(|f| f.v >= FACTS_V))
        .count();
    println!(
        "partidas guardadas: {} ({} do Rift, {with_deaths} com as mortes, {with_tags} com as causas, {} perdidas no cliente)",
        a.games.len(),
        rift.count(),
        a.games.iter().filter(|g| g.gone).count()
    );
    let lane = lane.or_else(|| progress::main_lane(&a.games));
    let index = lane
        .as_deref()
        .and_then(|l| crate::scout::LANES.iter().position(|x| *x == l));
    println!("rota pedida: {lane:?}");
    let plan = crate::history::plan(&a.games, index, champion);
    println!("{plan:#?}");
    match &plan.tag {
        Some(t) => println!("causa mais comum: {} ({} de {})", t.key.id(), t.n, t.total),
        None => println!("causa mais comum: nenhuma acima do corte"),
    }
    match &plan.rule {
        Some(r) => println!(
            "regra ativa: {} (cumprida em {} das {} partidas com ela em que dava para conferir)",
            r.rule, r.kept, r.games
        ),
        None => println!("regra ativa: nenhuma"),
    }
    match &plan.lost_phase {
        Some(p) => println!(
            "fase em que o ouro mais cai nas derrotas: {:?} ({} de {})",
            p.key, p.n, p.total
        ),
        None => println!("fase das derrotas: nenhuma acima do corte"),
    }
    // A regra de cada partida guardada, como a análise mostraria (as 20 mais novas do Rift).
    for l in a.games.iter().filter(|g| g.counts_with_lane()).take(20) {
        println!(
            "{} {} {}: {:?}",
            l.id,
            l.lane,
            if l.win { "vitória" } else { "derrota" },
            crate::history::game_rule(&a.games, l.id)
        );
    }
}

/// `--perfil`: o seu elo, o histórico e a comparação com o próximo elo. `--partida [id]`: a análise
/// (da última, sem o id). Só GET; nada é gravado.
pub async fn cli(id: Option<i64>, home: bool) {
    let mut store = Store::default();
    let Some((lcu, a)) = cli_account(&mut store).await else {
        return;
    };
    if let Ok(r) = lcu.get(RANKED).await {
        profile::record_ranks(a, &r, now());
    }
    for line in profile::parse_history(&lcu.get(HISTORY).await.unwrap_or_default()) {
        a.merge(line);
    }
    let assets = crate::assets::Assets::load(&lcu).await.unwrap_or_default();
    let name = |id: i64| {
        assets
            .champion(id)
            .map_or_else(|| id.to_string(), |c| c.name.clone())
    };
    let slug = |id: i64| assets.champion(id).map(|c| lolalytics_slug(&c.alias));
    let lola = Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    if home {
        for l in Ladder::ALL {
            println!("{l:?}: {:?} → {}", a.rank(l), a.target(l));
            let mut refs = BTreeMap::new();
            for (champion, lane) in a.combos(l).into_iter().take(MAX_COMBOS) {
                let Some(slug) = slug(champion) else { continue };
                let r = averages::fetch(&lola, &slug, &lane, a.target(l)).await;
                println!(
                    "  {} {lane}: {:?}",
                    name(champion),
                    r.as_ref().map(|r| r.as_ref().map(|r| &r.averages))
                );
                if let Ok(Some(r)) = r {
                    refs.insert((champion, lane), r);
                }
            }
            println!("{:#?}", a.compare(l, &refs));
        }
        for g in &a.games {
            println!(
                "{} fila {} {} {} {} {}/{}/{} CS {} ouro {} {}",
                g.id,
                g.queue,
                if g.remake {
                    "refeita"
                } else if g.win {
                    "vitória"
                } else {
                    "derrota"
                },
                name(g.champion),
                g.lane,
                g.kills,
                g.deaths,
                g.assists,
                g.cs,
                g.gold,
                g.patch
            );
        }
        if let Ok(v) = lcu.get(LP).await {
            println!("PDL: {:?}", profile::parse_lp(&v, int(&v, "gameId")));
        }
        return;
    }
    let Some(line) = a
        .games
        .iter()
        .find(|g| id.map_or(!g.remake && g.map == RIFT_MAP, |id| g.id == id))
        .cloned()
    else {
        return println!("partida: não está no seu histórico");
    };
    let Some(game) = fetch(&lcu, line.id).await else {
        return println!("partida: o cliente não respondeu");
    };
    let Some(i) = game.find(line.pid, line.team, line.champion) else {
        return println!("partida: você não foi achado nela");
    };
    let line = Line::from_game(&game, i);
    // Só com as 20 do histórico do cliente (sem o `profile.json`): a regra sai das que têm os fatos.
    a.merge(line.clone());
    let context = Context::of(a, line, None, false);
    let reference = context.reference(&lola, slug(context.line.champion)).await;
    let r = context.review(&game, i, reference);
    println!("{r:#?}");
    for d in &r.deaths {
        let tags: Vec<&str> = d.tags.iter().map(|t| t.id()).collect();
        println!(
            "morte {}:{:02} {:?}: causas {tags:?}, ouro no bolso {:?}",
            d.t / 60_000,
            d.t / 1000 % 60,
            d.kind,
            d.gold
        );
    }
    match &r.focus {
        Some(f) => println!(
            "foco: ponto {} → regra {} (momentos {:?})",
            f.tip, f.rule, f.times
        ),
        None => println!("foco: nenhum (sem pontos a melhorar)"),
    }
    let clock = |t: i64| format!("{}:{:02}", t / 60_000, t / 1000 % 60);
    match &r.lost_phase {
        Some(p) => println!("perdida em: {:?} (ouro do time {:+})", p.phase, p.gold),
        None => println!("perdida em: — (vitória ou fora do Rift)"),
    }
    for m in &r.missed {
        println!(
            "sem você {} {:?} {:?}: {}",
            clock(m.t),
            m.kind,
            m.objective,
            if m.dead {
                "você estava morto".to_string()
            } else {
                format!("a {} u", m.distance)
            }
        );
    }
    let replay: Vec<String> = r
        .replay
        .iter()
        .map(|m| format!("{} {:?}", clock(m.t), m.kind))
        .collect();
    println!("para rever: {replay:?}; boa para rever: {}", r.close);
    match &r.rule {
        Some(x) => println!(
            "regra da partida: {} → {} (cumprida em {} das {})",
            x.rule,
            if x.kept { "cumpriu" } else { "não cumpriu" },
            x.kept_games,
            x.games
        ),
        None => println!("regra da partida: nenhuma (ou não dá para conferir pelos fatos)"),
    }
}
