; Registra la app en Windows para que otras le envien audios: "Abrir con", clic derecho
; "Transcribir", "Enviar a" y Aplicaciones predeterminadas. Solo para este usuario y sin
; cambiar el programa con el que ya se abre cada archivo. Sin tildes: asi NSIS no las dana.

!define TIPO "TranscriptorLocal.audio"
!define CLASES "Software\Classes"
!define APP "${CLASES}\Applications\transcriptor-local.exe"
!define FICHA "Software\TranscriptorLocal"

; La misma lista que EXTENSIONS en crates/adapters/media-files (una prueba lo comprueba).
!macro CadaFormato Accion
  !insertmacro ${Accion} ogg
  !insertmacro ${Accion} opus
  !insertmacro ${Accion} oga
  !insertmacro ${Accion} mp3
  !insertmacro ${Accion} m4a
  !insertmacro ${Accion} aac
  !insertmacro ${Accion} wav
  !insertmacro ${Accion} flac
  !insertmacro ${Accion} mp4
  !insertmacro ${Accion} mov
  !insertmacro ${Accion} mkv
  !insertmacro ${Accion} webm
!macroend

!macro Registrar Ext
  WriteRegStr HKCU "${APP}\SupportedTypes" ".${Ext}" ""
  WriteRegStr HKCU "${CLASES}\.${Ext}\OpenWithProgids" "${TIPO}" ""
  WriteRegStr HKCU "${FICHA}\Capabilities\FileAssociations" ".${Ext}" "${TIPO}"
  WriteRegStr HKCU "${CLASES}\SystemFileAssociations\.${Ext}\shell\TranscriptorLocal" "" "Transcribir"
  WriteRegStr HKCU "${CLASES}\SystemFileAssociations\.${Ext}\shell\TranscriptorLocal" "Icon" "$INSTDIR\transcriptor-local.exe,0"
  WriteRegStr HKCU "${CLASES}\SystemFileAssociations\.${Ext}\shell\TranscriptorLocal\command" "" '"$INSTDIR\transcriptor-local.exe" "%1"'
!macroend

!macro Olvidar Ext
  DeleteRegValue HKCU "${CLASES}\.${Ext}\OpenWithProgids" "${TIPO}"
  DeleteRegKey HKCU "${CLASES}\SystemFileAssociations\.${Ext}\shell\TranscriptorLocal"
!macroend

!macro AvisarWindows
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "${APP}" "FriendlyAppName" "Transcriptor local"
  WriteRegStr HKCU "${APP}\DefaultIcon" "" "$INSTDIR\transcriptor-local.exe,0"
  WriteRegStr HKCU "${APP}\shell\open\command" "" '"$INSTDIR\transcriptor-local.exe" "%1"'
  WriteRegStr HKCU "${CLASES}\${TIPO}" "" "Audio o video"
  WriteRegStr HKCU "${CLASES}\${TIPO}\shell\open\command" "" '"$INSTDIR\transcriptor-local.exe" "%1"'
  WriteRegStr HKCU "${FICHA}\Capabilities" "ApplicationName" "Transcriptor local"
  WriteRegStr HKCU "${FICHA}\Capabilities" "ApplicationDescription" "Pasa a texto audios y videos, sin internet"
  WriteRegStr HKCU "Software\RegisteredApplications" "Transcriptor local" "${FICHA}\Capabilities"
  !insertmacro CadaFormato Registrar
  CreateShortcut "$SENDTO\Transcriptor local.lnk" "$INSTDIR\transcriptor-local.exe"
  !insertmacro AvisarWindows
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro CadaFormato Olvidar
  DeleteRegKey HKCU "${APP}"
  DeleteRegKey HKCU "${CLASES}\${TIPO}"
  DeleteRegKey HKCU "${FICHA}"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Transcriptor local"
  Delete "$SENDTO\Transcriptor local.lnk"
  !insertmacro AvisarWindows
!macroend
