//! El logo de cada programa, tal como lo muestra Windows en la barra de tareas.

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, SIZE},
        Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP, ReleaseDC},
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY},
    },
    core::{HSTRING, PWSTR},
};

/// Suficiente para verse nítido en pantallas con escala de 200 %.
const SIZE_PX: i32 = 96;

/// Dónde busca Windows el logo: las apps de la Store se nombran por su identidad, no por su archivo.
fn place(process: HANDLE) -> Option<HSTRING> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    if unsafe { GetApplicationUserModelId(process, &mut length, Some(PWSTR(buffer.as_mut_ptr()))) }.is_ok() {
        let id = String::from_utf16_lossy(&buffer[..length.saturating_sub(1) as usize]);
        return Some(HSTRING::from(format!("shell:AppsFolder\\{id}")));
    }
    let mut length = buffer.len() as u32;
    unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length) }.ok()?;
    Some(HSTRING::from_wide(&buffer[..length as usize]))
}

fn pixels(bitmap: HBITMAP) -> Option<(Vec<u8>, usize)> {
    unsafe {
        let screen = GetDC(None);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        // La primera llamada solo pregunta el tamaño.
        let known = GetDIBits(screen, bitmap, 0, 0, None, &mut info, DIB_RGB_COLORS) != 0;
        let (width, height) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight.abs());
        let mut data = vec![0u8; (width.max(0) * height * 4) as usize];
        info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height; // de arriba hacia abajo
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let read = known && GetDIBits(screen, bitmap, 0, height as u32, Some(data.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) == height;
        ReleaseDC(None, screen);
        (read && width > 0 && height > 0).then_some((data, width as usize))
    }
}

fn picture(place: &HSTRING) -> Option<Vec<u8>> {
    let size = SIZE { cx: SIZE_PX, cy: SIZE_PX };
    let bitmap = unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(place, None).ok()?;
        item.GetImage(size, SIIGBF_ICONONLY).ok()?
    };
    let found = pixels(bitmap);
    let _ = unsafe { DeleteObject(bitmap.into()) };
    let (data, width) = found?;
    crate::image::png(&data, width)
}

pub fn of_process(pid: u32) -> Option<Vec<u8>> {
    let place = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let place = place(process);
        let _ = CloseHandle(process);
        place?
    };
    picture(&place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(image: Option<Vec<u8>>, name: &str) {
        let image = image.unwrap_or_else(|| panic!("sin logo: {name}"));
        assert!(image.starts_with(b"\x89PNG") && image.len() > 200, "{name}: {} bytes", image.len());
        if let Ok(folder) = std::env::var("LOGOS") {
            std::fs::write(format!("{folder}/{name}.png"), image).unwrap();
        }
    }

    #[test]
    fn lee_el_logo_de_un_programa_y_de_uno_de_la_store() {
        crate::windows::com();
        check(of_process(std::process::id()), "prueba");
        check(picture(&HSTRING::from("C:\\Windows\\explorer.exe")), "explorador");
        // Ajustes de Windows: viene siempre y está empaquetada como las de la Store.
        check(
            picture(&HSTRING::from(
                "shell:AppsFolder\\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            )),
            "ajustes",
        );
        assert!(of_process(u32::MAX).is_none());
    }
}
