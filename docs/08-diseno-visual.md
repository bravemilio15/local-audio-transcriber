# Diseño visual

Estado: dirección aprobada. Las pantallas actuales son una primera propuesta y deben rehacerse con estas reglas.

## Principios

- **El texto es el protagonista.** Pocas cajas, pocos bordes y sin adornos.
- **Una acción principal por pantalla.** Lo secundario va en "Más opciones": memoria de la GPU, separar personas, marcar sonidos, guardar audio.
- **Un solo color de acento,** para el botón principal y lo seleccionado.
- Referencias: Apple por el tema, el contraste y la profundidad; Tesla por la simplicidad. No se copian sus marcas ni sus pantallas.

## Colores

| Uso | Claro | Oscuro |
|---|---|---|
| Fondo | `#F6F3EC` | `#262624` |
| Paneles | `#FCFAF5` | `#30302D` |
| Texto | `#2B2A27` | `#ECE8DF` |
| Texto secundario | `#66625A` | `#B3AEA3` |
| Acento | `#2F5F8A` | `#8FB8DB` |

Contraste calculado sobre fondo y paneles: texto entre 10,8:1 y 13,8:1; secundario entre 5,5:1 y 6,9:1; acento entre 6,1:1 y 7,3:1. Mínimo admitido: 4,5:1. No se usan blanco ni negro puros.

## Tema

Sigue el tema de Windows por defecto. En Ajustes se puede elegir **Sistema, Claro u Oscuro**. Apple desaconseja un ajuste propio; se agrega para poder leer en claro con Windows en oscuro.

## Adaptación a la ventana

Se diseña según el ancho de la ventana, no de la pantalla, en píxeles efectivos.

| Ancho | Qué se ve |
|---|---|
| Menos de 640 | Una columna y menú compacto |
| 640 a 1007 | Menú de íconos y contenido |
| 1008 o más | Menú completo, lista y texto |
| Muy ancha | Igual, con el ancho de línea del texto limitado |

Se respetan la escala de Windows (125 %, 150 %) y el tamaño de letra elegido.

## Usabilidad

- Todo se puede usar con teclado y el foco siempre se ve.
- Botones de al menos 44 px de alto.
- Al borrar una transcripción se puede deshacer; "Borrar todo" pide confirmación.
- Cada error dice qué pasó y qué hacer.

## Pendiente

- Ícono.
- Animaciones.
- Pantallas rehechas en claro, oscuro y ventana pequeña.

## Fuentes

- [Apple: Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode)
- [Microsoft: tamaños de pantalla y puntos de corte](https://learn.microsoft.com/en-us/windows/apps/design/layout/screen-sizes-and-breakpoints-for-responsive-design)
- [Nielsen Norman Group: modo oscuro y modo claro](https://www.nngroup.com/articles/dark-mode/)
