# Privacidad y sesiones largas

## Qué se cifra

| Dato | Cómo se guarda |
|---|---|
| Texto, nombres, títulos e índice de búsqueda | SQLite cifrado con SQLCipher |
| Audio, si se decide conservarlo | Opus en bloques cifrados con XChaCha20-Poly1305 |
| Audio temporal de una sesión en curso | Igual que el anterior; se borra al terminar |
| Clave | Almacén de credenciales de Windows, o el llavero del escritorio en Linux, mediante `keyring` |

La clave se genera al azar en el primer uso. No hay contraseña: la app abre con la sesión de Windows del usuario.

**Código de recuperación.** Si se pierde el perfil de Windows, se pierde la clave y el historial no se puede abrir. En el primer uso la app ofrece guardar un código que la restaura.

## De qué protege

| Situación | Protegido |
|---|---|
| Alguien copia los archivos o saca el disco | Sí |
| Otro usuario de la misma PC | Sí, salvo un administrador que tome control de la cuenta |
| Un programa malicioso en la misma sesión | No: puede pedir la clave o leer la memoria |
| La PC desbloqueada y la app abierta | No |
| Un TXT o SRT exportado | No: se exporta sin cifrar y la app lo avisa |

El texto y el audio se descifran en memoria mientras se usan. Nunca se escriben descifrados en disco ni en los registros de la app.

## Micrófono y otras personas

- El micrófono viene apagado. Mientras está activo, la ventana y la bandeja lo muestran.
- Silenciado, no se guarda nada de su sonido.
- Antes de la primera captura en vivo, la app recuerda avisar a las demás personas y pedir su permiso. Es un recordatorio, no asesoría legal: las reglas cambian según el país.

## Guardar el audio

- Viene activado, siempre cifrado; se puede desactivar.
- Formato: Opus mono a unos 24 kbps, cerca de 11 MB por hora. Sin comprimir serían unos 115 MB.
- Se borra solo a los 30 días; se puede elegir 7, 30, 90 o nunca.
- El texto se conserva hasta que el usuario lo borre.
- El archivo original no se copia ni se modifica. Se recuerda su ruta, dentro del historial cifrado, para volver a abrirlo.

## Sesiones de horas

Meta inicial: **12 horas** por sesión o archivo, por comprobar en la prueba de resistencia.

1. El audio se escribe en bloques cifrados, no en un solo archivo ni en memoria.
2. Cada bloque transcrito queda guardado. Tras un cierre inesperado se retoma desde el último.
3. La RAM no crece con la duración: solo se cargan los bloques en uso.
4. Un archivo importado se lee por partes, muestra avance y se puede pausar.
5. La ventana dibuja solo las líneas visibles.
6. Antes de empezar se comprueba el espacio libre; si se agota, la sesión se cierra guardando lo hecho.

Las personas se separan de corrido, no por partes, para que "Persona 1" no cambie de número. Falta comprobarlo con audios de más de una hora.
