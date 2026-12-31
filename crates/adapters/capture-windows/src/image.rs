//! Prepara el logo que entrega Windows: quita el borde vacío y lo guarda como PNG.

/// Recorta lo transparente y lo deja cuadrado. `None` si no hay nada que ver.
fn trim(bgra: &[u8], width: usize) -> Option<(Vec<u8>, usize)> {
    let height = bgra.len() / 4 / width;
    let alpha = |x: usize, y: usize| bgra[(y * width + x) * 4 + 3];
    // Los iconos muy antiguos no traen transparencia: todo cuenta como visible.
    let solid = bgra.iter().skip(3).step_by(4).all(|a| *a == 0);
    let seen = |x: usize, y: usize| solid || alpha(x, y) > 8;
    let rows: Vec<usize> = (0..height).filter(|y| (0..width).any(|x| seen(x, *y))).collect();
    let columns: Vec<usize> = (0..width).filter(|x| (0..height).any(|y| seen(*x, y))).collect();
    let (top, bottom, left, right) = (*rows.first()?, *rows.last()?, *columns.first()?, *columns.last()?);
    let (w, h) = (right - left + 1, bottom - top + 1);
    let side = w.max(h);
    let (dx, dy) = ((side - w) / 2, (side - h) / 2);
    let mut out = vec![0; side * side * 4];
    for y in 0..h {
        for x in 0..w {
            let from = ((top + y) * width + left + x) * 4;
            let to = ((dy + y) * side + dx + x) * 4;
            let a = if solid { 255 } else { bgra[from + 3] };
            // Windows entrega cada color ya multiplicado por la transparencia, y en orden azul, verde, rojo.
            let color = |c: u8| {
                if a == 0 { 0 } else { (c as u32 * 255 / a as u32).min(255) as u8 }
            };
            out[to..to + 4].copy_from_slice(&[color(bgra[from + 2]), color(bgra[from + 1]), color(bgra[from]), a]);
        }
    }
    Some((out, side))
}

pub fn png(bgra: &[u8], width: usize) -> Option<Vec<u8>> {
    let (rgba, side) = trim(bgra, width)?;
    let mut file = vec![];
    let mut encoder = png::Encoder::new(&mut file, side as u32, side as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorta_y_centra() {
        // 4x4 vacío, con dos puntos rojos a media transparencia en la segunda fila.
        let mut image = vec![0u8; 64];
        for x in [1, 2] {
            image[(4 + x) * 4..(4 + x) * 4 + 4].copy_from_slice(&[0, 0, 128, 128]);
        }
        let (out, side) = trim(&image, 4).unwrap();
        assert_eq!(side, 2);
        assert_eq!(&out[..8], &[255, 0, 0, 128, 255, 0, 0, 128]);
        assert!(png(&image, 4).unwrap().starts_with(b"\x89PNG"));
    }

    #[test]
    fn un_icono_sin_transparencia_se_ve_entero() {
        let (out, side) = trim(&[10, 20, 30, 0].repeat(4), 2).unwrap();
        assert_eq!((side, &out[..4]), (2, &[30, 20, 10, 255][..]));
        assert!(trim(&[0, 0, 0, 0, 0, 0, 0, 9], 2).unwrap().1 == 1);
    }
}
