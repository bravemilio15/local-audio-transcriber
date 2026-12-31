# Diseño visual

Estado: aprobado, con un prototipo navegable en claro, oscuro y ventana pequeña.

## Principios

- **El texto es el protagonista.** Pocas cajas, pocos bordes y sin adornos.
- **Una acción principal por pantalla.** Lo secundario va en "Más opciones": memoria de la GPU, separar personas, marcar sonidos, guardar audio.
- **Un solo color de acento,** para el botón principal y lo seleccionado.
- Referencias: Apple por el tema, el contraste y la profundidad; Tesla por la simplicidad. No se copian sus marcas ni sus pantallas.

## Colores

| Uso | Claro | Oscuro |
|---|---|---|
| Fondo | `#F6F3EC` | `#262524` |
| Paneles | `#FCFAF5` | `#302E2C` |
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

La bolita con sus ondas, sin borde. [`iconos.py`](diseno/iconos.py) dibuja todos los tamaños; hasta 32 px usa una versión simplificada. Junto al reloj cambia según lo que pasa: azul lista, con punto rojo grabando, naranja sin sonido y gris en pausa.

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
| Guardado | Verde | Círculo con visto | Se aquieta |
| Aviso | Ámbar | Triángulo con exclamación | Lenta |
| Error | Rojo | Octágono con equis | Casi quieta |

| Color | Claro | Oscuro | Contraste mínimo |
|---|---|---|---|
| Verde | `#3B6B4B` | `#9AC7A6` | 5,6:1 |
| Ámbar | `#7D5716` | `#E2BC78` | 5,8:1 |
| Rojo | `#9C3B34` | `#EDA299` | 6,1:1 |

El color nunca va solo: siempre lo acompañan un símbolo y un texto. Los campos con error muestran el mensaje debajo.

## Íconos de la interfaz

Trazo redondeado, en SVG. **Nunca se usan emojis ni símbolos de texto.** Cada mensaje tiene su propia forma, para distinguirlo sin depender del color.

| Uso | Forma |
|---|---|
| Correcto | Círculo relleno con visto |
| Error | Octágono relleno con equis |
| Aviso | Triángulo relleno con exclamación |
| Duda | Círculo sin relleno con exclamación; al tocarlo se abre la explicación |

## Bolita flotante

Mide 56 px, y 50 en reposo. No tiene borde: solo líquido y sombra. Quieta muestra las ondas del icono, vivas; al moverla queda sola. Las ondas brotan de una burbuja que sube, crecen hasta ser barras y, al irse, se deshacen. En reposo lo hacen cada 18 segundos.

Los colores de estado suben desde abajo como un líquido.

| Estado | Color | Marca | Movimiento |
|---|---|---|---|
| Reposo | Azul, algo transparente | Ondas | Laten despacio |
| Cursor encima | Azul | Ondas | Crece y se mueve |
| Agarrada | Azul | | Se estira como una gota |
| Escondida | Azul, más transparente | | Asoma la mitad |
| Pegada a la pared | Azul, a media transparencia | Ondas | Aplastada y quieta. Sale y brilla cuando el cursor se acerca; con un clic o un jalón se estira y se desprende |
| Preparando | De gris a azul | | Se llena |
| Escuchando | Azul | Ondas, punto rojo y hora | Las ondas siguen la voz |
| Sin sonido | Naranja | Altavoz tachado | Lenta |
| En pausa | Gris | Dos barras y hora | Quieta |
| Soltar un audio | Azul | Flecha y borde a trazos | Se abre |
| Procesando | Azul | Ondas y arco | Las ondas corren |
| Guardado | Verde | Visto | Doce segundos y vuelve a reposo |
| Error | Rojo | Equis | Quieta |

## Colores por estado

| Elemento | Estado | Claro | Oscuro |
|---|---|---|---|
| Botón principal | Normal | `#2F5F8A` | `#8FB8DB` |
| | Encima | `#274F74` | `#A6C8E5` |
| | Pulsado | `#1F405E` | `#7AA6CC` |
| | Desactivado | `#E9E5DB` | `#363633` |
| Fila | Encima | `#EEEAE0` | `#393735` |
| | Pulsada | `#E6E1D5` | `#43403D` |
| | Elegida | `#E1E9EF` | `#34424E` |
| Campo | Borde | `#8A857A` | `#8B877D` |
| Fondo de mensaje | Correcto | `#E3ECE2` | `#2F3B32` |
| | Aviso | `#F3E8D0` | `#40382A` |
| | Error | `#F5E1DD` | `#442F2C` |

El foco del teclado es un contorno de 2 px con el color de acento.

**Personas (hasta 8), siempre con su nombre:**
claro `#2F5F8A` `#94502B` `#1D6A6A` `#6B4E96` `#5E6420` `#9A3F6B` `#56616B` `#7A3B7A`;
oscuro `#8FB8DB` `#E3A987` `#7FC4C0` `#B9A3E0` `#C0C67A` `#E39ABF` `#B3BFC9` `#D39BD3`.

## Avisos

Cada aviso dice qué pasó y qué hacer. No interrumpen: salen arriba del texto y se van solos si el problema se resuelve.

| Situación | Tipo | Salida |
|---|---|---|
| Micrófono desconectado | Aviso | Sigue con el de la PC; Cambiar |
| Windows bloquea el micrófono | Error | Abrir ajustes |
| No se oye nada (10 segundos al empezar, un minuto después) | Aviso | Revisar el volumen de la app |
| Eco | Aviso | Usar audífonos |
| Poco espacio en el disco | Aviso | Horas que alcanzan; Liberar |
| Poca memoria de GPU | Aviso | Cambia al modo ligero |
| Sin NVIDIA | Aviso | Modo ligero; Detalles |
| El motor se cerró | Error | El audio está a salvo; Reintentar |
| Versión nueva | Información | Actualizar cuando se quiera |

La única ventana que detiene es la que pide avisar a otras personas antes de grabar.

## Movimiento

| Momento | Qué pasa | Duración |
|---|---|---|
| Abrir la app | Crece la esfera y el contenido entra en orden | 0,6 s |
| Primera descarga | La esfera se llena según el avance | Real |
| Cambiar de sección | Lo anterior se funde y lo nuevo sube 12 px | 0,3 s |
| Llega una frase | Aparece con un desenfoque corto | 0,3 s |
| Soltar un archivo | La zona crece y la página flota | 0,4 s |
| Procesar | Cada paso termina con un visto que se dibuja | 0,4 s |
| Guardar | Aparece la página y se dibuja el visto | 0,5 s |
| Reproducir | El resaltado sigue cada palabra | Real |
| Abrir una duda | La explicación se despliega debajo | 0,25 s |
| Borrar | La fila se cierra y aparece "Deshacer" | 0,25 s |
| Confirmación | La ventana crece y el fondo se oscurece | 0,4 s |
| Error o aviso | Baja suave, sin sacudidas | 0,3 s |
| Tema | Los colores se funden | 0,2 s |
| Botones | Cambian de color y se hunden un poco | 0,1 s |

Curva: `cubic-bezier(.2, .8, .2, 1)`. Salir es más rápido que entrar, nada bloquea los clics y no se anima lo que se repite mucho: escribir, buscar o moverse con el teclado.

## Formatos

| Uso | Formato |
|---|---|
| Íconos dentro de la app | SVG en el código |
| App y bandeja en Windows | ICO con 16, 24, 32, 48, 64 y 256 px |
| Extensión de Chrome | PNG de 16, 32, 48 y 128 px; Chrome no admite SVG ni WebP aquí |
| Esfera | Canvas 2D, dibujada en vivo |
| Fotos o capturas, si las hay | WebP |

Reglas de la esfera: 30 cuadros por segundo como máximo, sin dibujar con la ventana cerrada u oculta, y quieta si Windows tiene las animaciones desactivadas. Falta medir su uso de GPU con el modelo cargado.

## Fuentes

- [Tauri: íconos](https://v2.tauri.app/develop/icons/)
- [Chrome: íconos de extensiones](https://developer.chrome.com/docs/extensions/reference/manifest/icons)
- [Apple: Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode)
- [Microsoft: tamaños de pantalla y puntos de corte](https://learn.microsoft.com/en-us/windows/apps/design/layout/screen-sizes-and-breakpoints-for-responsive-design)
- [Nielsen Norman Group: modo oscuro y modo claro](https://www.nngroup.com/articles/dark-mode/)
