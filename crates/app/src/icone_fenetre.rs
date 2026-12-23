//! L'icône de Studio dans le coin de sa fenêtre et dans la barre des tâches, sous Windows.
//! Sous Linux, c'est le fichier `.desktop` qui la donne.

use rune::WindowHandle;

#[cfg(not(windows))]
pub fn poser(_: &WindowHandle) {}

#[cfg(windows)]
pub fn poser(fenetre: &WindowHandle) {
    use rune::raw_window_handle::RawWindowHandle;
    use std::ffi::c_void;
    use std::ptr::null;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadImageW(module: *mut c_void, nom: *const u16, genre: u32, l: i32, h: i32, options: u32) -> *mut c_void;
        fn SendMessageW(fenetre: *mut c_void, message: u32, a: usize, b: isize) -> isize;
        fn GetSystemMetrics(quoi: i32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(nom: *const u16) -> *mut c_void;
    }
    const WM_SETICON: u32 = 0x80;
    const IMAGE_ICON: u32 = 1;
    /// Windows garde l'icône et la rend lui-même.
    const LR_SHARED: u32 = 0x8000;
    /// Numéro que `build.rs` donne à l'icône dans le programme.
    const NUMERO: *const u16 = std::ptr::without_provenance(1);

    let _ = fenetre.with_raw_handle(|h| {
        let RawWindowHandle::Win32(w) = h.as_raw() else { return };
        let fenetre = w.hwnd.get() as *mut c_void;
        // Petite pour le coin de la fenêtre, grande pour la barre des tâches.
        for (place, large, haute) in [(0, 49, 50), (1, 11, 12)] {
            // SAFETY: la fenêtre est vivante pendant cet appel, et l'icône vient de ce programme.
            unsafe {
                let icone = LoadImageW(GetModuleHandleW(null()), NUMERO, IMAGE_ICON, GetSystemMetrics(large), GetSystemMetrics(haute), LR_SHARED);
                if !icone.is_null() {
                    SendMessageW(fenetre, WM_SETICON, place, icone as isize);
                }
            }
        }
    });
}
