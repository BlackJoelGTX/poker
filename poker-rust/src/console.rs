//! Utilidades de consola específicas de Windows.
//!
//! El código escribe UTF-8; para que los acentos y los palos ♠♥♦♣ se vean bien
//! en la consola clásica de Windows cambiamos la página de códigos a 65001.

#[cfg(windows)]
pub fn enable_utf8() {
    unsafe extern "system" {
        fn SetConsoleOutputCP(code_page: u32) -> i32;
        fn SetConsoleCP(code_page: u32) -> i32;
    }
    unsafe {
        let _ = SetConsoleOutputCP(65_001);
        let _ = SetConsoleCP(65_001);
    }
}

#[cfg(not(windows))]
pub fn enable_utf8() {}
