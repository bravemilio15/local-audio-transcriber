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

## Ícono

Página con voz: un documento con ondas de sonido. Archivos maestros: [`icono.svg`](diseno/icono.svg) y [`icono-16.svg`](diseno/icono-16.svg), una versión simplificada para 16 a 24 px.

## Animación

Una sola pieza animada: una esfera fluida que reacciona al volumen real. Movimiento suave, sin rebote. El resto son transiciones de 0,2 a 0,4 s.

## Estados

| Estado | Color | Símbolo | Esfera |
|---|---|---|---|
| Lista | Azul | Ondas | Muy lenta |
| Cargando el modelo | Azul | Ondas | Se llena según el avance |
| Escuchando | Azul | Ondas | Sigue el volumen |
| Sin sonido | Gris | Ondas | Casi quieta |
| En pausa | Gris | Pausa | Quieta |
| Procesando | Azul | Ondas | Rápida |
| Guardado | Verde | Visto | Se aquieta |
| Aviso | Ámbar | ! | Lenta |
| Error | Rojo | ✕ | Casi quieta |

| Color | Claro | Oscuro | Contraste mínimo |
|---|---|---|---|
| Verde | `#3B6B4B` | `#9AC7A6` | 5,6:1 |
| Ámbar | `#7D5716` | `#E2BC78` | 5,8:1 |
| Rojo | `#9C3B34` | `#EDA299` | 6,1:1 |

El color nunca va solo: siempre lo acompañan un símbolo y un texto. Los campos con error muestran el mensaje debajo.

## Formatos

| Uso | Formato |
|---|---|
| Íconos dentro de la app | SVG en el código |
| App y bandeja en Windows | ICO con 16, 24, 32, 48, 64 y 256 px |
| Extensión de Chrome | PNG de 16, 32, 48 y 128 px; Chrome no admite SVG ni WebP aquí |
| Esfera | Canvas 2D, dibujada en vivo |
| Fotos o capturas, si las hay | WebP |

Reglas de la esfera: 30 cuadros por segundo como máximo, sin dibujar con la ventana cerrada u oculta, y quieta si Windows tiene las animaciones desactivadas. Falta medir su uso de GPU con el modelo cargado.

## Pendiente

- Pantallas rehechas en claro, oscuro y ventana pequeña.

## Fuentes

- [Tauri: íconos](https://v2.tauri.app/develop/icons/)
- [Chrome: íconos de extensiones](https://developer.chrome.com/docs/extensions/reference/manifest/icons)
- [Apple: Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode)
- [Microsoft: tamaños de pantalla y puntos de corte](https://learn.microsoft.com/en-us/windows/apps/design/layout/screen-sizes-and-breakpoints-for-responsive-design)
- [Nielsen Norman Group: modo oscuro y modo claro](https://www.nngroup.com/articles/dark-mode/)
