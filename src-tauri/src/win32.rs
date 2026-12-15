//! Chamadas do Windows do overlay e dos widgets de navegador: achar a janela do jogo e a área de
//! desenho dela, ler o primeiro plano, o cursor e o estado de uma tecla, pôr uma janela nossa no topo
//! ou devolver o primeiro plano a uma janela, e a área de transferência. Só leitura do jogo: nada de
//! tecla, clique, injeção ou memória de outro processo.

/// Área de desenho do jogo em pixels físicos da tela e se ele está em primeiro plano.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub foreground: bool,
}

#[cfg(windows)]
mod imp {
    use super::GameRect;
    use windows_sys::Win32::Foundation::{GlobalFree, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetCursorPos, GetForegroundWindow, HWND_TOPMOST, IsIconic,
        SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
        SetWindowPos,
    };

    /// Texto ASCII terminado em zero para UTF-16, na compilação (o laço não aloca nada).
    const fn wide<const N: usize>(s: &[u8; N]) -> [u16; N] {
        let mut out = [0u16; N];
        let mut i = 0;
        while i < N {
            out[i] = s[i] as u16;
            i += 1;
        }
        out
    }
    /// Título da janela do jogo (classe `RiotWindowClass`).
    static TITLE: [u16; 30] = wide(b"League of Legends (TM) Client\0");

    fn find() -> HWND {
        // SAFETY: só procura a janela pelo título (texto terminado em zero, estático).
        unsafe { FindWindowW(std::ptr::null(), TITLE.as_ptr()) }
    }

    /// Área de desenho da janela do jogo (`foreground` = ele mesmo em primeiro plano) e a janela que
    /// está em primeiro plano agora (quem chama decide se uma janela dele também conta como o jogo).
    pub fn game_rect() -> Option<(GameRect, isize)> {
        let hwnd = find();
        // SAFETY: chamadas Win32 só de leitura, com buffers válidos durante a chamada.
        unsafe {
            if hwnd.is_null() || IsIconic(hwnd) != 0 {
                return None;
            }
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(hwnd, &mut r) == 0 {
                return None;
            }
            let mut p = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut p) == 0 {
                return None;
            }
            let (w, h) = ((r.right - r.left).max(0), (r.bottom - r.top).max(0));
            // Em tela cheia, fora do jogo (Alt+Tab) a janela fica com 1×1: conta como escondida.
            if w < 100 || h < 100 {
                return None;
            }
            let fg = GetForegroundWindow();
            let rect = GameRect {
                x: p.x,
                y: p.y,
                w: w.unsigned_abs(),
                h: h.unsigned_abs(),
                foreground: fg == hwnd,
            };
            Some((rect, fg as isize))
        }
    }

    /// Jogo aberto (mesmo minimizado).
    pub fn game_running() -> bool {
        !find().is_null()
    }

    /// Janela do jogo (0 = fechado).
    pub fn game_window() -> isize {
        find() as isize
    }

    /// Janela em primeiro plano agora.
    pub fn foreground() -> isize {
        // SAFETY: só lê qual janela está em primeiro plano.
        unsafe { GetForegroundWindow() as isize }
    }

    /// Devolve o primeiro plano a uma janela (o jogo, quando o mouse sai de um widget de navegador
    /// que ganhou o foco). Não manda tecla nem clique: só troca a janela ativa.
    pub fn activate(hwnd: isize) -> bool {
        // SAFETY: a janela pode ter fechado; aí a chamada só falha.
        hwnd != 0 && unsafe { SetForegroundWindow(hwnd as HWND) } != 0
    }

    /// Põe a janela (nossa) no topo das que ficam sempre por cima, sem ativar nem mostrar. O Tauri
    /// só mexe na ordem quando a opção muda; o overlay no modo de ajuste ganha o foco e sobe.
    pub fn raise(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        // SAFETY: só muda a ordem da janela; assíncrono, não espera a thread dela.
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }

    /// Tecla segurada agora (só leitura do estado do teclado).
    pub fn key_down(vk: u32) -> bool {
        let Ok(vk) = i32::try_from(vk) else {
            return false;
        };
        // SAFETY: só lê o estado da tecla.
        // Bit mais alto ligado (valor negativo) = tecla segurada.
        unsafe { GetAsyncKeyState(vk) < 0 }
    }

    /// Posição do cursor na tela, em pixels físicos.
    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: só lê a posição, com buffer válido durante a chamada.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    /// Põe o texto na área de transferência. `false` = outro programa está com ela aberta.
    pub fn copy(text: &str) -> bool {
        const CF_UNICODETEXT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: a memória é alocada com o tamanho do texto, copiada com ela travada, e passa a
        // ser do sistema se `SetClipboardData` der certo (senão é liberada aqui).
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return false;
            }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(wide.as_slice()));
            let mut ok = false;
            if !mem.is_null() {
                let dst = GlobalLock(mem).cast::<u16>();
                if !dst.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    GlobalUnlock(mem);
                    ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
                }
                if !ok {
                    GlobalFree(mem);
                }
            }
            CloseClipboard();
            ok
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::GameRect;
    pub fn game_window() -> isize {
        0
    }
    pub fn foreground() -> isize {
        0
    }
    pub fn activate(_hwnd: isize) -> bool {
        false
    }
    pub fn raise(_hwnd: isize) {}
    /// Fora do Windows (desenvolvimento) não há jogo: o overlay só abre no modo de ajuste.
    pub fn game_rect() -> Option<(GameRect, isize)> {
        None
    }
    pub fn game_running() -> bool {
        false
    }
    pub fn key_down(_vk: u32) -> bool {
        false
    }
    pub fn cursor() -> Option<(i32, i32)> {
        None
    }
    pub fn copy(_text: &str) -> bool {
        false
    }
}

pub use imp::*;
