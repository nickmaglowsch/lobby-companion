//! Cartas oferecidas no ARAM: Desordem: lê o nome delas na tela e diz a ordem para o seu campeão.
//!
//! Nenhuma API entrega a oferta (conferido em 2026-11-30: das 1455 funções e 915 eventos do `/help`
//! do cliente nenhum trata disso, e o `allgamedata` de uma partida também não; o evento do Overwolf
//! só existe dentro da plataforma dele). A pedido do usuário (2026-11-30), o app lê a tela:
//! - **opcional, desligado por padrão** (`OverlaySettings.offered`), só no Desordem e só com o jogo
//!   em primeiro plano;
//! - copia da tela só a faixa onde os nomes ficam, por `BitBlt` da área da janela do jogo (nada é
//!   lido do processo, injetado ou enganchado), e o texto sai do leitor do próprio Windows
//!   (`Windows.Media.Ocr`), neste PC; a imagem fica na memória e é descartada, nunca gravada nem
//!   enviada;
//! - só mostra a posição (1º, 2º, 3º) e o motivo de cada carta: sem win rate, sem clicar em nada.
//!
//! Onde ficam: `clientstates/gameplay/ux/lol/kiwi/kiwiaugmentselection/uibase` (CommunityDragon,
//! 2026-11-30). Cartas de 364×586 numa lista centralizada de x 94 a 1506; âncora embaixo no centro
//! (0.5, 1); ignora a escala da interface. A altura do arquivo não bate com o jogo (`hud.rs` usa a
//! medida num print de 2560×1080). O espaço entre as cartas não está no arquivo: a posição de cada
//! uma sai de onde o nome dela foi lido.

use crate::hud::{self, Rect};
use crate::mayhem::{Ranked, Tag};
use serde::Serialize;

/// Um pedaço de texto lido, em pixels da área do jogo.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub x: f64,
    pub w: f64,
    pub y: f64,
    pub h: f64,
}

/// Uma carta oferecida que o app reconheceu.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    /// Meio da carta e o topo dela, em pixels físicos da área do jogo.
    pub x: f64,
    pub y: f64,
    pub name: String,
    /// 1 = a melhor das oferecidas; `None` = carta sem dados (não entra na ordem).
    pub place: Option<usize>,
    pub tag: Tag,
    /// Armadilha para o campeão.
    pub avoid: bool,
    /// Não combina com a sua build.
    pub off: bool,
}

/// Espaço (em unidades de 1600×1200) que separa o nome de uma carta do da vizinha. As palavras do
/// mesmo nome ficam a menos de 15; os nomes de cartas vizinhas, a 76 ou mais.
const CARD_GAP: f64 = 45.0;
/// Menos que isso reconhecido não é a tela das cartas.
const MIN_CARDS: usize = 2;
const MAX_CARDS: usize = 4;

/// Minúsculas, sem acentos, espaços e pontuação: o que sobra de "Eu, Rei!" é "eurei".
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            let c = match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' | 'ă' => 'a',
                'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => 'e',
                'í' | 'ì' | 'î' | 'ï' | 'ı' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ő' => 'o',
                'ú' | 'ù' | 'û' | 'ü' | 'ű' | 'ů' => 'u',
                'ç' | 'ć' | 'č' => 'c',
                'ñ' | 'ń' | 'ň' => 'n',
                'ś' | 'š' | 'ş' | 'ș' => 's',
                'ź' | 'ż' | 'ž' => 'z',
                'ý' => 'y',
                'ł' => 'l',
                'ř' => 'r',
                'ť' | 'ţ' | 'ț' => 't',
                'ď' => 'd',
                'ğ' => 'g',
                c => c,
            };
            c.is_alphanumeric().then_some(c)
        })
        .collect()
}

/// Distância de edição (letras trocadas, a mais ou a menos).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (cur + 1).min(row[j] + 1).min(prev + usize::from(ca != cb));
            prev = cur;
        }
    }
    row[b.len()]
}

/// A carta com esse nome, tolerando erros de leitura: até uma letra a cada cinco, e nenhuma outra
/// carta tão perto quanto ela. Na dúvida, `None` (carta sem selo é melhor que selo na errada).
pub fn match_name<'a>(read: &str, cards: &'a [Ranked]) -> Option<&'a Ranked> {
    let read: Vec<char> = normalize(read).chars().collect();
    if read.len() < 2 {
        return None;
    }
    let mut best: Option<(&Ranked, usize)> = None;
    let mut tie = false;
    for card in cards {
        let name: Vec<char> = card.norm.chars().collect();
        let max = name.len() / 5;
        if name.len().abs_diff(read.len()) > max {
            continue;
        }
        let d = distance(&read, &name);
        if d > max {
            continue;
        }
        match best {
            Some((_, b)) if d > b => {}
            Some((_, b)) if d == b => tie = true,
            _ => {
                best = Some((card, d));
                tie = false;
            }
        }
    }
    best.filter(|_| !tie).map(|(c, _)| c)
}

/// Um grupo de palavras na mesma coluna (uma carta): as linhas, de cima para baixo.
struct Column {
    /// Linhas da coluna: `(x do meio, texto)`.
    lines: Vec<(f64, String)>,
}

/// Junta as palavras em colunas (uma por carta) pelo espaço horizontal entre elas, e cada coluna em
/// linhas: embaixo do nome fica a etiqueta da carta ("Dano", "Geral"…).
fn group(mut words: Vec<Word>, gap: f64) -> Vec<Column> {
    words.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut groups: Vec<Vec<Word>> = Vec::new();
    let mut right = f64::NEG_INFINITY;
    for w in words {
        if w.x - right > gap {
            groups.push(Vec::new());
        }
        right = right.max(w.x + w.w);
        if let Some(g) = groups.last_mut() {
            g.push(w);
        }
    }
    groups
        .into_iter()
        .map(|g| {
            // As palavras já estão da esquerda para a direita: cada uma entra na linha em que cabe.
            let mut lines: Vec<(f64, f64, Vec<Word>)> = Vec::new();
            for w in g {
                let mid = w.y + w.h / 2.0;
                match lines
                    .iter_mut()
                    .find(|(y, h, _)| (mid - *y).abs() < h.max(w.h) * 0.5)
                {
                    Some((_, _, l)) => l.push(w),
                    None => lines.push((mid, w.h, vec![w])),
                }
            }
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            let lines = lines
                .into_iter()
                .map(|(_, _, l)| {
                    let left = l.iter().map(|w| w.x).fold(f64::INFINITY, f64::min);
                    let right = l.iter().map(|w| w.x + w.w).fold(0.0, f64::max);
                    let text: Vec<&str> = l.iter().map(|w| w.text.as_str()).collect();
                    ((left + right) / 2.0, text.join(" "))
                })
                .collect();
            Column { lines }
        })
        .collect()
}

/// A carta de uma coluna: a primeira linha que é o nome de uma carta, ou duas seguidas (nome
/// quebrado em duas linhas).
fn match_column<'a>(c: &Column, cards: &'a [Ranked]) -> Option<(f64, &'a Ranked)> {
    let one = c
        .lines
        .iter()
        .find_map(|(x, text)| Some((*x, match_name(text, cards)?)));
    one.or_else(|| {
        c.lines.windows(2).find_map(|w| {
            let text = format!("{} {}", w[0].1, w[1].1);
            Some(((w[0].0 + w[1].0) / 2.0, match_name(&text, cards)?))
        })
    })
}

/// Das palavras lidas na faixa dos nomes, as cartas oferecidas e a ordem entre elas. Vazio se não
/// parece a tela das cartas.
pub fn offered(words: Vec<Word>, cards: &[Ranked], w: f64, h: f64) -> Vec<Offered> {
    let found: Vec<(f64, &Ranked)> = group(words, CARD_GAP * hud::ui_scale(w, h))
        .into_iter()
        .filter_map(|c| match_column(&c, cards))
        .collect();
    if !(MIN_CARDS..=MAX_CARDS).contains(&found.len()) {
        return Vec::new();
    }
    let top = hud::augment_top(w, h);
    let place = |c: &Ranked| {
        let mine = c.order?;
        let better = found
            .iter()
            .filter_map(|(_, o)| o.order)
            .filter(|o| *o < mine)
            .count();
        Some(better + 1)
    };
    found
        .iter()
        .map(|(x, c)| Offered {
            x: *x,
            y: top,
            name: c.name.clone(),
            place: place(c),
            tag: c.tag,
            avoid: c.avoid,
            off: c.off,
        })
        .collect()
}

/// O que está marcado na tela. Uma leitura pior que a anterior (vazia ou com menos cartas) pode ser
/// só a animação: precisa se repetir para valer, e então troca mesmo (rerrolou para uma carta que
/// não reconhecemos: o selo da antiga não pode ficar em cima dela).
#[derive(Default)]
pub struct Shown {
    cards: Vec<Offered>,
    worse: u32,
}

/// Leituras piores seguidas até valerem.
const CONFIRM: u32 = 2;

impl Shown {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Recebe a leitura nova; `Some` = mudou o que deve aparecer.
    pub fn update(&mut self, found: Vec<Offered>) -> Option<&[Offered]> {
        let same = found.len() == self.cards.len()
            && found.iter().zip(&self.cards).all(|(a, b)| {
                // O motivo também: a build muda com a tela das cartas aberta.
                (&a.name, a.place, a.tag, a.avoid, a.off)
                    == (&b.name, b.place, b.tag, b.avoid, b.off)
                    && (a.x - b.x).abs() < 4.0
            });
        if same {
            self.worse = 0;
            return None;
        }
        if found.len() < self.cards.len() {
            self.worse += 1;
            if self.worse < CONFIRM {
                return None;
            }
        }
        self.worse = 0;
        self.cards = found;
        Some(&self.cards)
    }
}

/// Faixa da tela copiada: onde ficam os nomes das cartas.
pub fn band(w: f64, h: f64) -> Rect {
    hud::augment_names(w, h)
}

#[cfg(windows)]
pub mod win {
    use super::{Rect, Word};
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap,
    };
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Storage::{FileAccessMode, StorageFile};
    use windows::core::HSTRING;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY,
        SelectObject, SetStretchBltMode, StretchBlt,
    };

    /// Imagem BGRA em memória e quantas vezes ela foi ampliada.
    pub struct Image {
        pub pixels: Vec<u8>,
        pub w: i32,
        pub h: i32,
        pub zoom: f64,
    }

    /// O leitor acerta mais com letras grandes: amplia até esta largura.
    const TARGET_W: f64 = 2400.0;

    /// Copia da tela o retângulo (pixels físicos), ampliado para a leitura.
    pub fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<Image> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let zoom = (TARGET_W / f64::from(w)).clamp(1.0, 2.0);
        let (dw, dh) = (
            (f64::from(w) * zoom).round() as i32,
            (f64::from(h) * zoom).round() as i32,
        );
        let mut pixels = vec![0u8; usize::try_from(dw * dh * 4).ok()?];
        // SAFETY: GDI com handles criados e liberados aqui; `pixels` tem dw×dh×4 bytes, o tamanho
        // que o cabeçalho (32 bits, de cima para baixo) pede ao `GetDIBits`.
        let ok = unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if screen.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, dw, dh);
            let old = SelectObject(dc, bmp);
            SetStretchBltMode(dc, HALFTONE);
            let copied = StretchBlt(dc, 0, 0, dw, dh, screen, x, y, w, h, SRCCOPY) != 0;
            // O bitmap não pode estar selecionado durante o `GetDIBits`.
            SelectObject(dc, old);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: dw,
                biHeight: -dh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let lines = GetDIBits(
                dc,
                bmp,
                0,
                dh.unsigned_abs(),
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            copied && lines == dh
        };
        ok.then_some(Image {
            pixels,
            w: dw,
            h: dh,
            zoom,
        })
    }

    /// Leitor do Windows no idioma do cliente ("pt-BR"); sem ele, o do perfil do usuário.
    pub fn engine(locale: &str) -> Option<OcrEngine> {
        let lang = Language::CreateLanguage(&HSTRING::from(locale.replace('_', "-"))).ok();
        lang.and_then(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
            .or_else(|| OcrEngine::TryCreateFromUserProfileLanguages().ok())
    }

    fn recognize(
        engine: &OcrEngine,
        bmp: &SoftwareBitmap,
        zoom: f64,
    ) -> windows::core::Result<Vec<Word>> {
        let mut out = Vec::new();
        for line in engine.RecognizeAsync(bmp)?.join()?.Lines()? {
            for w in line.Words()? {
                let r = w.BoundingRect()?;
                out.push(Word {
                    text: w.Text()?.to_string(),
                    x: f64::from(r.X) / zoom,
                    w: f64::from(r.Width) / zoom,
                    y: f64::from(r.Y) / zoom,
                    h: f64::from(r.Height) / zoom,
                });
            }
        }
        Ok(out)
    }

    /// Palavras da imagem, em pixels da área copiada (sem a ampliação).
    pub fn read(engine: &OcrEngine, img: &Image) -> windows::core::Result<Vec<Word>> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&img.pixels)?;
        let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            img.w,
            img.h,
            BitmapAlphaMode::Ignore,
        )?;
        recognize(engine, &bmp, img.zoom)
    }

    /// Print em arquivo (PNG, JPG…): tamanho e as palavras da faixa dos nomes (diagnóstico).
    pub fn read_file(
        engine: &OcrEngine,
        path: &str,
    ) -> windows::core::Result<(f64, f64, Vec<Word>)> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
        let stream = file.OpenAsync(FileAccessMode::Read)?.join()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let bmp = decoder
            .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore)?
            .join()?;
        let (w, h) = (f64::from(bmp.PixelWidth()?), f64::from(bmp.PixelHeight()?));
        let b = super::band(w, h);
        let words = recognize(engine, &bmp, 1.0)?;
        Ok((w, h, inside(words, &b)))
    }

    fn inside(words: Vec<Word>, b: &Rect) -> Vec<Word> {
        words
            .into_iter()
            .filter(|w| {
                let (cx, cy) = (w.x + w.w / 2.0, w.y + w.h / 2.0);
                cx >= b.x && cx <= b.x + b.w && cy >= b.y && cy <= b.y + b.h
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, order: Option<usize>, tag: Tag) -> Ranked {
        Ranked {
            name: name.into(),
            norm: normalize(name),
            order,
            tag,
            avoid: false,
            off: false,
        }
    }

    fn cards() -> Vec<Ranked> {
        vec![
            card("Manopla Adornada", Some(3), Tag::Class),
            card("Eureca", Some(1), Tag::Strong),
            card("Eu, Rei!", Some(9), Tag::Popular),
            card("Golias", Some(5), Tag::Combo),
            card("Sifão", Some(7), Tag::Popular),
            card("Tufão", Some(8), Tag::Popular),
            card("Carta Nova", None, Tag::Popular),
        ]
    }

    fn word(text: &str, x: f64, w: f64) -> Word {
        Word {
            text: text.into(),
            x,
            w,
            y: 20.0,
            h: 20.0,
        }
    }

    #[test]
    fn names_match_despite_reading_errors() {
        let c = cards();
        let m = |s: &str| match_name(s, &c).map(|x| x.name.as_str());
        assert_eq!(m("Manopla Adornada"), Some("Manopla Adornada"));
        assert_eq!(m("MANOPLA ADORNADA"), Some("Manopla Adornada"));
        assert_eq!(m("Manop1a Ad0rnada"), Some("Manopla Adornada"));
        assert_eq!(m("Eureca"), Some("Eureca"));
        assert_eq!(m("Eu, Rei!"), Some("Eu, Rei!"));
        assert_eq!(m("Sifao"), Some("Sifão"));
        // na dúvida, nada: a duas cartas da mesma distância, longe de todas ou curto demais
        assert_eq!(m("Sufão"), None);
        assert_eq!(m("Lista de jogadores"), None);
        assert_eq!(m("E"), None);
        assert_eq!(m(""), None);
        assert_eq!(normalize("Öl & Çà!"), "olca");
        assert_eq!(normalize("ジュエル ガントレット"), "ジュエルガントレット");
    }

    #[test]
    fn offered_cards_are_ordered_among_themselves() {
        let words = vec![
            // fora de ordem, como o leitor pode devolver
            word("Adornada", 480.0, 100.0),
            word("Golias", 1250.0, 80.0),
            word("Manopla", 370.0, 100.0),
            word("Eureca", 840.0, 80.0),
        ];
        let o = offered(words, &cards(), 1920.0, 1080.0);
        let got: Vec<(&str, Option<usize>)> =
            o.iter().map(|x| (x.name.as_str(), x.place)).collect();
        assert_eq!(
            got,
            [
                ("Manopla Adornada", Some(2)),
                ("Eureca", Some(1)),
                ("Golias", Some(3))
            ]
        );
        assert_eq!(o[0].x, 475.0);
        assert_eq!(o[1].tag, Tag::Strong);
        assert!(o.iter().all(|x| x.y > 0.0 && x.y < 540.0));
    }

    #[test]
    fn unknown_card_gets_no_place_and_one_card_is_not_the_screen() {
        let two = vec![
            word("Golias", 400.0, 80.0),
            word("Carta", 900.0, 50.0),
            word("Nova", 960.0, 50.0),
        ];
        let o = offered(two, &cards(), 1920.0, 1080.0);
        assert_eq!(
            o.iter().map(|x| x.place).collect::<Vec<_>>(),
            [Some(1), None]
        );
        assert!(offered(vec![word("Golias", 400.0, 80.0)], &cards(), 1920.0, 1080.0).is_empty());
        assert!(offered(Vec::new(), &cards(), 1920.0, 1080.0).is_empty());
        let chat = vec![word("boa", 400.0, 40.0), word("sorte", 900.0, 50.0)];
        assert!(offered(chat, &cards(), 1920.0, 1080.0).is_empty());
    }

    #[test]
    fn the_label_below_the_name_does_not_get_in_the_way() {
        // Como no print de 2560×1080: nome e, embaixo, a etiqueta da carta.
        let at = |text: &str, x: f64, w: f64, y: f64, h: f64| Word {
            text: text.into(),
            x,
            w,
            y,
            h,
        };
        let words = vec![
            at("Golias", 860.0, 100.0, 434.0, 20.0),
            at("Geral", 893.0, 36.0, 464.0, 12.0),
            at("Manopla", 1160.0, 110.0, 435.0, 22.0),
            at("Adornada", 1278.0, 120.0, 434.0, 22.0),
            at("Dano", 1262.0, 34.0, 464.0, 12.0),
            at("Eureca", 1590.0, 110.0, 434.0, 20.0),
            at("Velocidade", 1614.0, 62.0, 464.0, 12.0),
        ];
        let o = offered(words, &cards(), 2560.0, 1080.0);
        let got: Vec<(&str, Option<usize>)> =
            o.iter().map(|x| (x.name.as_str(), x.place)).collect();
        assert_eq!(
            got,
            [
                ("Golias", Some(3)),
                ("Manopla Adornada", Some(2)),
                ("Eureca", Some(1))
            ]
        );
    }

    #[test]
    fn a_worse_reading_must_repeat_and_never_leaves_an_old_mark() {
        let read = |names: &[&str]| {
            let words = names
                .iter()
                .enumerate()
                .map(|(i, n)| word(n, 400.0 + 400.0 * i as f64, 90.0))
                .collect();
            offered(words, &cards(), 1920.0, 1080.0)
        };
        let names = |o: &[Offered]| o.iter().map(|x| x.name.clone()).collect::<Vec<_>>();
        let mut s = Shown::default();
        assert!(s.update(Vec::new()).is_none());
        let all = read(&["Golias", "Eureca", "Sifão"]);
        assert_eq!(s.update(all.clone()).map(<[_]>::len), Some(3));
        assert!(s.update(all.clone()).is_none(), "nada mudou");
        // uma leitura ruim no meio da animação não apaga nada
        assert!(s.update(Vec::new()).is_none());
        assert!(s.update(all.clone()).is_none());
        // rerrolou a do meio para uma que não reconhecemos: o selo da Eureca sai na segunda leitura
        let two = read(&["Golias", "???", "Sifão"]);
        assert!(s.update(two.clone()).is_none());
        assert_eq!(
            s.update(two).map(names),
            Some(vec!["Golias".to_string(), "Sifão".to_string()])
        );
        // rerrolou para uma conhecida: troca na hora
        let new = read(&["Golias", "Tufão", "Sifão"]);
        assert_eq!(s.update(new).map(<[_]>::len), Some(3));
        // escolheu: a tela fecha
        assert!(s.update(Vec::new()).is_none());
        assert_eq!(s.update(Vec::new()).map(<[_]>::len), Some(0));
        assert!(s.is_empty());
    }

    #[test]
    fn two_line_names_read_top_to_bottom() {
        let mut bottom = word("Adornada", 400.0, 100.0);
        bottom.y = 45.0;
        let g = group(vec![bottom, word("Manopla", 405.0, 90.0)], 40.0);
        assert_eq!(g.len(), 1);
        let all = cards();
        let (_, card) = match_column(&g[0], &all).unwrap();
        assert_eq!(card.name, "Manopla Adornada");
    }

    #[test]
    fn band_is_centered_and_anchored_to_the_bottom() {
        for (w, h) in [
            (1920.0, 1080.0),
            (2560.0, 1080.0),
            (2560.0, 1600.0),
            (1024.0, 768.0),
        ] {
            let b = band(w, h);
            assert!((b.x + b.w / 2.0 - w / 2.0).abs() < 1.0, "{w}x{h}: {b:?}");
            assert!(b.x >= 0.0 && b.x + b.w <= w && b.y > 0.0 && b.y + b.h < h);
            assert!(hud::augment_top(w, h) < b.y);
        }
        // Print de 2560×1080: meio do nome em 444 (arquivo: 448 a 478), descrição a partir de 500.
        let b = band(2560.0, 1080.0);
        assert!(
            b.y < 426.0 && b.y + b.h > 478.0 && b.y + b.h < 500.0,
            "{b:?}"
        );
        assert!((hud::augment_top(2560.0, 1080.0) - 192.0).abs() < 2.0);
    }
}
