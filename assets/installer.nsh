; La app se llamaba «Nexo Presence»: si iniciaba con Windows, se conserva con el nombre nuevo.
!macro customInstall
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Nexo Presence"
  ${if} $0 != ""
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Nexo Presence"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Moonly Presence" '"$INSTDIR\${APP_EXECUTABLE_FILENAME}" --hidden'
  ${endIf}
!macroend

; Al desinstalar (no al actualizar) se quita el inicio con Windows.
!macro customUnInstall
  ${ifNot} ${isUpdated}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Moonly Presence"
  ${endIf}
!macroend
